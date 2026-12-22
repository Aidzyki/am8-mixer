use eframe::egui;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

const BG: egui::Color32 = egui::Color32::from_rgb(11, 14, 20);
const CARD: egui::Color32 = egui::Color32::from_rgb(19, 24, 32);
const SURFACE: egui::Color32 = egui::Color32::from_rgb(28, 35, 48);
const BORDER: egui::Color32 = egui::Color32::from_rgb(42, 52, 68);
const TEXT: egui::Color32 = egui::Color32::from_rgb(230, 237, 243);
const MUTED: egui::Color32 = egui::Color32::from_rgb(130, 142, 160);
const CYAN: egui::Color32 = egui::Color32::from_rgb(34, 211, 238);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(56, 189, 248);
const GREEN: egui::Color32 = egui::Color32::from_rgb(74, 222, 128);
const GREEN_BG: egui::Color32 = egui::Color32::from_rgb(6, 46, 26);
const RED: egui::Color32 = egui::Color32::from_rgb(248, 113, 113);
const RED_BG: egui::Color32 = egui::Color32::from_rgb(54, 17, 22);
const AMBER: egui::Color32 = egui::Color32::from_rgb(250, 204, 21);
const AMBER_BG: egui::Color32 = egui::Color32::from_rgb(46, 36, 8);

#[derive(Clone, PartialEq, Eq)]
enum Tab {
    All,
    Apps,
    Outputs,
    Mics,
}

#[derive(Clone)]
struct AudioDevice {
    id: u32,
    name: String,
    desc: String,
    volume: u32,
    muted: bool,
    is_default: bool,
}

#[derive(Clone)]
struct AppStream {
    id: u32,
    sink_id: u32,
    name: String,
    volume: u32,
    muted: bool,
}

fn pactl_out(args: &[&str]) -> String {
    Command::new("pactl")
        .env("LC_ALL", "C")
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn pactl_run(args: &[&str]) {
    let _ = Command::new("pactl").env("LC_ALL", "C").args(args).status();
}

fn parse_percent(line: &str) -> Option<u32> {
    let pct_pos = line.find('%')?;
    let before = &line[..pct_pos];
    let digits: String = before
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    digits.parse::<u32>().ok().map(|v| v.min(150))
}

fn parse_defaults() -> (String, String) {
    let out = pactl_out(&["info"]);
    let mut def_sink = String::new();
    let mut def_src = String::new();
    for line in out.lines() {
        if let Some(v) = line.strip_prefix("Default Sink:") {
            def_sink = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("Default Source:") {
            def_src = v.trim().to_string();
        }
    }
    (def_sink, def_src)
}

fn parse_devices(kind: &str, header_prefix: &str, default_name: &str, skip_monitors: bool) -> Vec<AudioDevice> {
    let out = pactl_out(&["list", kind]);
    let mut items = Vec::new();
    let mut cur: Option<AudioDevice> = None;

    for raw in out.lines() {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix(header_prefix) {
            if let Some(d) = cur.take() {
                if !skip_monitors || !d.name.ends_with(".monitor") {
                    items.push(d);
                }
            }
            let id = rest.trim().parse::<u32>().unwrap_or(0);
            cur = Some(AudioDevice {
                id,
                name: String::new(),
                desc: String::new(),
                volume: 100,
                muted: false,
                is_default: false,
            });
        } else if let Some(d) = cur.as_mut() {
            if let Some(v) = line.strip_prefix("Name:") {
                d.name = v.trim().to_string();
                d.is_default = d.name == default_name;
            } else if let Some(v) = line.strip_prefix("Description:") {
                d.desc = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("Mute:") {
                d.muted = v.trim() == "yes";
            } else if line.starts_with("Volume:") {
                if let Some(p) = parse_percent(line) {
                    d.volume = p;
                }
            }
        }
    }
    if let Some(d) = cur {
        if !skip_monitors || !d.name.ends_with(".monitor") {
            items.push(d);
        }
    }
    for d in &mut items {
        if d.desc.is_empty() {
            d.desc = d.name.clone();
        }
    }
    items
}

fn parse_apps() -> Vec<AppStream> {
    let out = pactl_out(&["list", "sink-inputs"]);
    let mut items = Vec::new();
    let mut cur: Option<(AppStream, String)> = None;

    for raw in out.lines() {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix("Sink Input #") {
            if let Some((mut app, media)) = cur.take() {
                if app.name.is_empty() {
                    app.name = if media.is_empty() { format!("App #{}", app.id) } else { media };
                }
                items.push(app);
            }
            let id = rest.trim().parse::<u32>().unwrap_or(0);
            cur = Some((
                AppStream {
                    id,
                    sink_id: 0,
                    name: String::new(),
                    volume: 100,
                    muted: false,
                },
                String::new(),
            ));
        } else if let Some((app, media)) = cur.as_mut() {
            if let Some(v) = line.strip_prefix("Sink:") {
                app.sink_id = v.trim().parse::<u32>().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("Mute:") {
                app.muted = v.trim() == "yes";
            } else if line.starts_with("Volume:") {
                if let Some(p) = parse_percent(line) {
                    app.volume = p;
                }
            } else if let Some(v) = line.strip_prefix("application.name = ") {
                app.name = v.trim().trim_matches(char::from(34)).to_string();
            } else if let Some(v) = line.strip_prefix("media.name = ") {
                *media = v.trim().trim_matches(char::from(34)).to_string();
            }
        }
    }
    if let Some((mut app, media)) = cur {
        if app.name.is_empty() {
            app.name = if media.is_empty() { format!("App #{}", app.id) } else { media };
        }
        items.push(app);
    }
    items
}

fn short_name(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = chars[..max_chars.saturating_sub(1)].iter().collect();
        out.push('…');
        out
    }
}

struct MixerApp {
    tab: Tab,
    sinks: Vec<AudioDevice>,
    sources: Vec<AudioDevice>,
    apps: Vec<AppStream>,
    last_refresh: Instant,
    bg_tex: Option<egui::TextureHandle>,
}

impl MixerApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BG;
        visuals.window_fill = BG;
        visuals.extreme_bg_color = SURFACE;
        visuals.widgets.inactive.bg_fill = SURFACE;
        visuals.widgets.inactive.weak_bg_fill = SURFACE;
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, BORDER);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(36, 46, 62);
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, ACCENT);
        visuals.widgets.active.bg_fill = egui::Color32::from_rgb(44, 58, 78);
        visuals.selection.bg_fill = ACCENT;
        visuals.selection.stroke = egui::Stroke::new(1.0, BG);
        cc.egui_ctx.set_visuals(visuals);

        let bg_tex = Self::load_bg(&cc.egui_ctx);
        let mut app = Self {
            tab: Tab::All,
            sinks: Vec::new(),
            sources: Vec::new(),
            apps: Vec::new(),
            last_refresh: Instant::now() - Duration::from_secs(10),
            bg_tex,
        };
        app.refresh();
        app
    }

    fn load_bg(ctx: &egui::Context) -> Option<egui::TextureHandle> {
        let home = std::env::var("HOME").ok()?;
        let path = PathBuf::from(home).join(".local/share/am8-mixer/bg.png");
        let img = image::open(path).ok()?.to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let color_img = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
        Some(ctx.load_texture("am8_bg", color_img, egui::TextureOptions::LINEAR))
    }

    fn refresh(&mut self) {
        let (def_sink, def_src) = parse_defaults();
        self.sinks = parse_devices("sinks", "Sink #", &def_sink, false);
        self.sources = parse_devices("sources", "Source #", &def_src, true);
        self.apps = parse_apps();
        self.last_refresh = Instant::now();
    }

    fn draw_card<R>(ui: &mut egui::Ui, border_col: egui::Color32, add_contents: impl FnOnce(&mut egui::Ui) -> R) {
        egui::Frame::none()
            .fill(CARD)
            .stroke(egui::Stroke::new(1.0, border_col))
            .rounding(egui::Rounding::same(8.0))
            .inner_margin(egui::Margin::symmetric(12.0, 9.0))
            .show(ui, add_contents);
    }

    fn mute_button(ui: &mut egui::Ui, muted: bool) -> bool {
        let (txt, fg, bg, stroke) = if muted {
            ("MUTED", RED, RED_BG, RED)
        } else {
            ("ON", GREEN, GREEN_BG, egui::Color32::from_rgb(22, 101, 52))
        };
        let btn = egui::Button::new(egui::RichText::new(txt).size(11.0).strong().color(fg))
            .fill(bg)
            .stroke(egui::Stroke::new(1.0, stroke))
            .rounding(egui::Rounding::same(6.0))
            .min_size(egui::vec2(56.0, 24.0));
        ui.add(btn).clicked()
    }
}

impl eframe::App for MixerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !ctx.input(|i| i.pointer.any_down()) && self.last_refresh.elapsed() >= Duration::from_millis(1200) {
            self.refresh();
        }
        ctx.request_repaint_after(Duration::from_millis(600));

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin::same(14.0)))
            .show(ctx, |ui| {
                if let Some(tex) = &self.bg_tex {
                    let rect = ui.max_rect();
                    ui.painter().image(
                        tex.id(),
                        rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::from_white_alpha(28),
                    );
                }

                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("KRUL // AM8 MIXER").size(16.0).strong().color(TEXT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let ref_btn = egui::Button::new(egui::RichText::new("↻").size(13.0).color(CYAN))
                            .fill(SURFACE)
                            .stroke(egui::Stroke::new(1.0, BORDER))
                            .rounding(egui::Rounding::same(6.0))
                            .min_size(egui::vec2(28.0, 24.0));
                        if ui.add(ref_btn).clicked() {
                            self.refresh();
                        }
                        ui.label(
                            egui::RichText::new(format!(
                                "apps: {}  •  out: {}  •  mic: {}",
                                self.apps.len(),
                                self.sinks.len(),
                                self.sources.len()
                            ))
                            .size(11.0)
                            .color(MUTED),
                        );
                    });
                });

                ui.add_space(10.0);

                let def_mic = self.sources.iter().find(|s| s.is_default).cloned();
                let def_out = self.sinks.iter().find(|s| s.is_default).cloned();
                let all_apps_muted = !self.apps.is_empty() && self.apps.iter().all(|a| a.muted);

                ui.columns(3, |cols| {
                    let mic_muted = def_mic.as_ref().map(|m| m.muted).unwrap_or(false);
                    let (txt, fg, bg, st) = if mic_muted {
                        ("MIC MUTED", RED, RED_BG, RED)
                    } else {
                        ("MIC LIVE", GREEN, GREEN_BG, GREEN)
                    };
                    if cols[0]
                        .add_sized(
                            [cols[0].available_width(), 32.0],
                            egui::Button::new(egui::RichText::new(txt).size(12.0).strong().color(fg))
                                .fill(bg)
                                .stroke(egui::Stroke::new(1.0, st))
                                .rounding(egui::Rounding::same(7.0)),
                        )
                        .clicked()
                    {
                        pactl_run(&["set-source-mute", "@DEFAULT_SOURCE@", "toggle"]);
                        self.refresh();
                    }

                    let out_muted = def_out.as_ref().map(|s| s.muted).unwrap_or(false);
                    let (txt, fg, bg, st) = if out_muted {
                        ("MASTER MUTED", RED, RED_BG, RED)
                    } else {
                        ("MASTER ON", CYAN, SURFACE, BORDER)
                    };
                    if cols[1]
                        .add_sized(
                            [cols[1].available_width(), 32.0],
                            egui::Button::new(egui::RichText::new(txt).size(12.0).strong().color(fg))
                                .fill(bg)
                                .stroke(egui::Stroke::new(1.0, st))
                                .rounding(egui::Rounding::same(7.0)),
                        )
                        .clicked()
                    {
                        pactl_run(&["set-sink-mute", "@DEFAULT_SINK@", "toggle"]);
                        self.refresh();
                    }

                    let (txt, fg, bg, st) = if all_apps_muted {
                        ("APPS MUTED", AMBER, AMBER_BG, AMBER)
                    } else {
                        ("MUTE APPS", TEXT, SURFACE, BORDER)
                    };
                    if cols[2]
                        .add_sized(
                            [cols[2].available_width(), 32.0],
                            egui::Button::new(egui::RichText::new(txt).size(12.0).strong().color(fg))
                                .fill(bg)
                                .stroke(egui::Stroke::new(1.0, st))
                                .rounding(egui::Rounding::same(7.0)),
                        )
                        .clicked()
                    {
                        let target = if all_apps_muted { "0" } else { "1" };
                        for a in &self.apps {
                            let id_s = a.id.to_string();
                            pactl_run(&["set-sink-input-mute", &id_s, target]);
                        }
                        self.refresh();
                    }
                });

                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    for (t, label) in [
                        (Tab::All, "ALL"),
                        (Tab::Apps, "APPS"),
                        (Tab::Outputs, "OUTPUTS"),
                        (Tab::Mics, "MICS"),
                    ] {
                        let active = self.tab == t;
                        let btn = egui::Button::new(
                            egui::RichText::new(label)
                                .size(11.0)
                                .strong()
                                .color(if active { BG } else { MUTED }),
                        )
                        .fill(if active { ACCENT } else { SURFACE })
                        .stroke(egui::Stroke::new(1.0, if active { ACCENT } else { BORDER }))
                        .rounding(egui::Rounding::same(6.0))
                        .min_size(egui::vec2(68.0, 24.0));
                        if ui.add(btn).clicked() {
                            self.tab = t;
                        }
                    }
                });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                let mut need_refresh = false;
                let sinks_snapshot = self.sinks.clone();

                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if self.tab == Tab::All || self.tab == Tab::Apps {
                        ui.label(egui::RichText::new("APPS  •  VOLUME & ROUTING").size(11.0).strong().color(CYAN));
                        ui.add_space(4.0);
                        if self.apps.is_empty() {
                            Self::draw_card(ui, BORDER, |ui| {
                                ui.label(egui::RichText::new("Нет активных приложений со звуком").size(12.0).color(MUTED));
                            });
                            ui.add_space(6.0);
                        }
                        for app in &mut self.apps {
                            let border = if app.muted { RED_BG } else { BORDER };
                            Self::draw_card(ui, border, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(short_name(&app.name, 26)).size(13.0).strong().color(TEXT));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if Self::mute_button(ui, app.muted) {
                                            let id_s = app.id.to_string();
                                            pactl_run(&["set-sink-input-mute", &id_s, "toggle"]);
                                            need_refresh = true;
                                        }
                                        ui.label(egui::RichText::new(format!("{:>3}%", app.volume)).size(12.0).monospace().color(CYAN));
                                    });
                                });
                                ui.add_space(4.0);
                                let old_v = app.volume;
                                ui.spacing_mut().slider_width = (ui.available_width() - 8.0).max(120.0);
                                if ui.add(egui::Slider::new(&mut app.volume, 0..=150).show_value(false)).changed() && app.volume != old_v {
                                    let id_s = app.id.to_string();
                                    let vol_s = format!("{}%", app.volume);
                                    pactl_run(&["set-sink-input-volume", &id_s, &vol_s]);
                                }
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("→ Вывод:").size(11.0).color(MUTED));
                                    let cur_sink_name = sinks_snapshot
                                        .iter()
                                        .find(|s| s.id == app.sink_id)
                                        .map(|s| short_name(&s.desc, 34))
                                        .unwrap_or_else(|| format!("Sink #{}", app.sink_id));
                                    egui::ComboBox::from_id_salt(("route", app.id))
                                        .width((ui.available_width() - 8.0).max(160.0))
                                        .selected_text(egui::RichText::new(cur_sink_name).size(11.5).color(ACCENT))
                                        .show_ui(ui, |ui| {
                                            for s in &sinks_snapshot {
                                                let sel = s.id == app.sink_id;
                                                if ui.selectable_label(sel, short_name(&s.desc, 42)).clicked() && !sel {
                                                    let app_id = app.id.to_string();
                                                    let sink_id = s.id.to_string();
                                                    pactl_run(&["move-sink-input", &app_id, &sink_id]);
                                                    app.sink_id = s.id;
                                                    need_refresh = true;
                                                }
                                            }
                                        });
                                });
                            });
                            ui.add_space(6.0);
                        }
                        ui.add_space(6.0);
                    }

                    if self.tab == Tab::All || self.tab == Tab::Outputs {
                        ui.label(egui::RichText::new("OUTPUTS  •  HEADPHONES / SPEAKERS").size(11.0).strong().color(ACCENT));
                        ui.add_space(4.0);
                        for sink in &mut self.sinks {
                            let border = if sink.is_default { ACCENT } else { BORDER };
                            Self::draw_card(ui, border, |ui| {
                                ui.horizontal(|ui| {
                                    let star_btn = egui::Button::new(
                                        egui::RichText::new("★")
                                            .size(13.0)
                                            .color(if sink.is_default { AMBER } else { MUTED }),
                                    )
                                    .fill(if sink.is_default { AMBER_BG } else { SURFACE })
                                    .stroke(egui::Stroke::new(1.0, if sink.is_default { AMBER } else { BORDER }))
                                    .rounding(egui::Rounding::same(5.0))
                                    .min_size(egui::vec2(24.0, 22.0));
                                    if ui.add(star_btn).on_hover_text("Сделать выводом по умолчанию").clicked() {
                                        pactl_run(&["set-default-sink", &sink.name]);
                                        need_refresh = true;
                                    }
                                    ui.label(egui::RichText::new(short_name(&sink.desc, 26)).size(12.5).strong().color(TEXT));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if Self::mute_button(ui, sink.muted) {
                                            pactl_run(&["set-sink-mute", &sink.name, "toggle"]);
                                            need_refresh = true;
                                        }
                                        ui.label(egui::RichText::new(format!("{:>3}%", sink.volume)).size(12.0).monospace().color(ACCENT));
                                    });
                                });
                                ui.add_space(4.0);
                                let old_v = sink.volume;
                                ui.spacing_mut().slider_width = (ui.available_width() - 8.0).max(120.0);
                                if ui.add(egui::Slider::new(&mut sink.volume, 0..=150).show_value(false)).changed() && sink.volume != old_v {
                                    let vol_s = format!("{}%", sink.volume);
                                    pactl_run(&["set-sink-volume", &sink.name, &vol_s]);
                                }
                            });
                            ui.add_space(6.0);
                        }
                        ui.add_space(6.0);
                    }

                    if self.tab == Tab::All || self.tab == Tab::Mics {
                        ui.label(egui::RichText::new("INPUTS  •  MICROPHONES").size(11.0).strong().color(GREEN));
                        ui.add_space(4.0);
                        for src in &mut self.sources {
                            let border = if src.is_default { GREEN } else { BORDER };
                            Self::draw_card(ui, border, |ui| {
                                ui.horizontal(|ui| {
                                    let star_btn = egui::Button::new(
                                        egui::RichText::new("★")
                                            .size(13.0)
                                            .color(if src.is_default { AMBER } else { MUTED }),
                                    )
                                    .fill(if src.is_default { AMBER_BG } else { SURFACE })
                                    .stroke(egui::Stroke::new(1.0, if src.is_default { AMBER } else { BORDER }))
                                    .rounding(egui::Rounding::same(5.0))
                                    .min_size(egui::vec2(24.0, 22.0));
                                    if ui.add(star_btn).on_hover_text("Сделать микрофоном по умолчанию").clicked() {
                                        pactl_run(&["set-default-source", &src.name]);
                                        need_refresh = true;
                                    }
                                    ui.label(egui::RichText::new(short_name(&src.desc, 26)).size(12.5).strong().color(TEXT));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if Self::mute_button(ui, src.muted) {
                                            pactl_run(&["set-source-mute", &src.name, "toggle"]);
                                            need_refresh = true;
                                        }
                                        ui.label(egui::RichText::new(format!("{:>3}%", src.volume)).size(12.0).monospace().color(GREEN));
                                    });
                                });
                                ui.add_space(4.0);
                                let old_v = src.volume;
                                ui.spacing_mut().slider_width = (ui.available_width() - 8.0).max(120.0);
                                if ui.add(egui::Slider::new(&mut src.volume, 0..=150).show_value(false)).changed() && src.volume != old_v {
                                    let vol_s = format!("{}%", src.volume);
                                    pactl_run(&["set-source-volume", &src.name, &vol_s]);
                                }
                            });
                            ui.add_space(6.0);
                        }
                    }
                });

                if need_refresh {
                    self.refresh();
                }
            });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("am8-mixer")
            .with_inner_size([520.0, 620.0])
            .with_min_inner_size([420.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "am8-mixer",
        options,
        Box::new(|cc| Ok(Box::new(MixerApp::new(cc)))),
    )
}
