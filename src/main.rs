use eframe::egui;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

#[derive(Clone)]
struct AudioChannel {
    id: String,
    name: String,
    vol: f32,
    muted: bool,
}

struct MixerApp {
    mics: Vec<AudioChannel>,
    apps: Vec<AudioChannel>,
    status: String,
    last_poll: Instant,
    dragging_id: Option<String>,
    bg_texture: Option<egui::TextureHandle>,
    bg_loaded: bool,
    bg_note: String,
}

impl Default for MixerApp {
    fn default() -> Self {
        let mut app = Self {
            mics: Vec::new(),
            apps: Vec::new(),
            status: "init".into(),
            last_poll: Instant::now() - Duration::from_secs(10),
            dragging_id: None,
            bg_texture: None,
            bg_loaded: false,
            bg_note: "drop art -> ~/.local/share/am8-mixer/bg.png".into(),
        };
        app.refresh();
        app
    }
}

fn find_bg_path() -> Option<PathBuf> {
    let base = dirs_bg_dir()?;
    for name in ["bg.png", "bg.jpg", "bg.jpeg", "bg.webp", "krul.png", "krul.jpg"] {
        let p = base.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn dirs_bg_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share/am8-mixer"))
}

fn run_pactl(args: &[&str]) -> Result<String, String> {
    let out = Command::new("pactl")
        .args(args)
        .output()
        .map_err(|e| format!("pactl exec: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn parse_percent(line: &str) -> Option<f32> {
    let pct_pos = line.find('%')?;
    let start = line[..pct_pos]
        .rfind(|c: char| !c.is_ascii_digit())
        .map(|i| i + 1)
        .unwrap_or(0);
    line[start..pct_pos].parse::<f32>().ok()
}

fn parse_apps(raw: &str) -> Vec<AudioChannel> {
    let mut res = Vec::new();
    for block in raw.split("Sink Input #").skip(1) {
        let mut lines = block.lines();
        let id = lines.next().unwrap_or("").trim().to_string();
        if id.is_empty() {
            continue;
        }
        let mut name = format!("App #{id}");
        let mut vol = 100.0;
        let mut muted = false;

        for line in lines {
            let t = line.trim();
            if t.starts_with("application.name =") {
                if let Some(val) = t.split('=').nth(1) {
                    name = val.trim().trim_matches('"').to_string();
                }
            } else if t.starts_with("Volume:") {
                if let Some(v) = parse_percent(t) {
                    vol = v;
                }
            } else if t.starts_with("Mute:") {
                muted = t.contains("yes");
            }
        }
        res.push(AudioChannel { id, name, vol, muted });
    }
    res
}

fn parse_sources(raw: &str) -> Vec<AudioChannel> {
    let mut res = Vec::new();
    for block in raw.split("Source #").skip(1) {
        let mut lines = block.lines();
        let id = lines.next().unwrap_or("").trim().to_string();
        if id.is_empty() {
            continue;
        }
        let mut raw_name = String::new();
        let mut desc = format!("Mic #{id}");
        let mut vol = 100.0;
        let mut muted = false;

        for line in lines {
            let t = line.trim();
            if let Some(v) = t.strip_prefix("Name:") {
                raw_name = v.trim().to_string();
            } else if let Some(v) = t.strip_prefix("Description:") {
                desc = v.trim().to_string();
            } else if t.starts_with("Volume:") {
                if let Some(v) = parse_percent(t) {
                    vol = v;
                }
            } else if t.starts_with("Mute:") {
                muted = t.contains("yes");
            }
        }
        if !raw_name.ends_with(".monitor") {
            res.push(AudioChannel { id, name: desc, vol, muted });
        }
    }
    res
}

fn merge_channels(old: &[AudioChannel], mut fresh: Vec<AudioChannel>, skip_id: Option<&str>) -> Vec<AudioChannel> {
    let old_map: HashMap<&str, &AudioChannel> = old.iter().map(|c| (c.id.as_str(), c)).collect();
    for ch in &mut fresh {
        if Some(ch.id.as_str()) == skip_id {
            if let Some(prev) = old_map.get(ch.id.as_str()) {
                ch.vol = prev.vol;
            }
        }
    }
    fresh
}

impl MixerApp {
    fn ensure_bg(&mut self, ctx: &egui::Context) {
        if self.bg_loaded {
            return;
        }
        self.bg_loaded = true;
        if let Some(path) = find_bg_path() {
            match image::open(&path) {
                Ok(img) => {
                    let rgba = img.grayscale().to_rgba8();
                    let (w, h) = rgba.dimensions();
                    let color_img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                    self.bg_texture = Some(ctx.load_texture("krul_bg", color_img, egui::TextureOptions::LINEAR));
                    self.bg_note = format!("bg: {}", path.file_name().unwrap_or_default().to_string_lossy());
                }
                Err(e) => {
                    self.bg_note = format!("bg err: {e}");
                }
            }
        }
    }

    fn refresh(&mut self) {
        match (run_pactl(&["list", "sources"]), run_pactl(&["list", "sink-inputs"])) {
            (Ok(src), Ok(apps)) => {
                let skip = self.dragging_id.as_deref();
                self.mics = merge_channels(&self.mics, parse_sources(&src), skip);
                self.apps = merge_channels(&self.apps, parse_apps(&apps), skip);
                self.status = format!("mics: {} | apps: {}", self.mics.len(), self.apps.len());
            }
            (Err(e), _) | (_, Err(e)) => {
                self.status = format!("err: {e}");
            }
        }
        self.last_poll = Instant::now();
    }

    fn set_vol(target: &str, id: &str, vol: f32) {
        let pct = format!("{}%", vol.round() as i32);
        let _ = Command::new("pactl").args([target, id, &pct]).spawn();
    }

    fn toggle_mute(target: &str, id: &str) {
        let _ = Command::new("pactl").args([target, id, "toggle"]).spawn();
    }

    fn draw_list(
        ui: &mut egui::Ui,
        channels: &mut [AudioChannel],
        vol_cmd: &str,
        mute_cmd: &str,
        prefix: &str,
        dragging_id: &mut Option<String>,
    ) {
        for ch in channels.iter_mut() {
            let drag_key = format!("{prefix}:{}", ch.id);
            egui::Frame::none()
                .fill(egui::Color32::from_rgba_unmultiplied(12, 12, 14, 155))
                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 36)))
                .rounding(egui::Rounding::same(6.0))
                .inner_margin(egui::Margin::symmetric(8.0, 5.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let label = ch.name.chars().take(20).collect::<String>();
                        ui.add_sized([155.0, 20.0], egui::Label::new(egui::RichText::new(label).color(egui::Color32::from_gray(235))).truncate());

                        let slider = egui::Slider::new(&mut ch.vol, 0.0..=150.0).suffix("%");
                        let resp = ui.add(slider);
                        if resp.drag_started() || resp.has_focus() {
                            *dragging_id = Some(drag_key.clone());
                        }
                        if resp.changed() {
                            MixerApp::set_vol(vol_cmd, &ch.id, ch.vol);
                        }
                        if resp.drag_stopped() && dragging_id.as_deref() == Some(drag_key.as_str()) {
                            *dragging_id = None;
                        }

                        let txt = if ch.muted { "MUTE" } else { "ON" };
                        let btn = egui::Button::new(egui::RichText::new(txt).monospace().size(11.0));
                        if ui.add(btn).clicked() {
                            ch.muted = !ch.muted;
                            MixerApp::toggle_mute(mute_cmd, &ch.id);
                        }
                    });
                });
            ui.add_space(4.0);
        }
    }
}

impl eframe::App for MixerApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ensure_bg(ctx);

        if self.dragging_id.is_none() && self.last_poll.elapsed() >= Duration::from_secs(2) {
            self.refresh();
        }
        ctx.request_repaint_after(Duration::from_millis(500));

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = egui::Color32::TRANSPARENT;
        visuals.window_fill = egui::Color32::TRANSPARENT;
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 28);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 56);
        visuals.widgets.active.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 95);
        visuals.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(240, 240, 245, 200);
        ctx.set_visuals(visuals);

        let rect = ctx.screen_rect();
        let bg_painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("am8_bg")));

        if let Some(tex) = &self.bg_texture {
            bg_painter.image(
                tex.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 95),
            );
        }
        bg_painter.rect_filled(rect, 10.0, egui::Color32::from_rgba_unmultiplied(8, 8, 10, 145));

        egui::CentralPanel::default()
            .frame(egui::Frame::none().inner_margin(egui::Margin::same(12.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("KRUL // AM8 MIXER").monospace().strong().color(egui::Color32::WHITE));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("↻").clicked() {
                            self.refresh();
                        }
                        ui.small(egui::RichText::new(&self.status).color(egui::Color32::from_gray(190)));
                    });
                });
                ui.small(egui::RichText::new(&self.bg_note).color(egui::Color32::from_gray(150)));
                ui.separator();

                ui.label(egui::RichText::new("INPUT / MICS").monospace().color(egui::Color32::from_gray(210)));
                ui.add_space(4.0);
                if self.mics.is_empty() {
                    ui.weak("no input devices");
                }
                MixerApp::draw_list(
                    ui,
                    &mut self.mics,
                    "set-source-volume",
                    "set-source-mute",
                    "mic",
                    &mut self.dragging_id,
                );

                ui.add_space(8.0);
                ui.separator();
                ui.label(egui::RichText::new("APPS").monospace().color(egui::Color32::from_gray(210)));
                ui.add_space(4.0);
                if self.apps.is_empty() {
                    ui.weak("no active audio streams");
                }
                MixerApp::draw_list(
                    ui,
                    &mut self.apps,
                    "set-sink-input-volume",
                    "set-sink-input-mute",
                    "app",
                    &mut self.dragging_id,
                );
            });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([460.0, 500.0])
            .with_transparent(true),
        ..Default::default()
    };
    eframe::run_native("am8-mixer", options, Box::new(|_| Ok(Box::new(MixerApp::default()))))
}
