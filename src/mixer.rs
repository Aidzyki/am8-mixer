use super::{
    audio_worker,
    icons::{draw, Icon},
    AppStream, AudioDevice, AudioTx, Snapshot, Tab,
};
use eframe::egui::{self as egui, *};
use std::{collections::HashMap, path::PathBuf, sync::mpsc};

type C = Color32;
const BG: C = C::from_rgb(17, 18, 24);
const PANEL: C = C::from_rgb(29, 30, 39);
const HOVER: C = C::from_rgb(46, 47, 60);
const TRACK: C = C::from_rgb(64, 65, 81);
const INK: C = C::from_rgb(243, 243, 250);
const SUB: C = C::from_rgb(169, 170, 190);
const LILAC: C = C::from_rgb(192, 179, 255);
const PEACH: C = C::from_rgb(255, 190, 165);
const MUTED: C = C::from_rgb(255, 123, 141);
const QUIET: C = C::from_rgb(69, 37, 49);

fn fonts(ctx: &Context) {
    let mut defs = FontDefinitions::default();
    for (key, weight) in [("body", "Regular"), ("bold", "Bold")] {
        let font = [
            "/usr/share/fonts/TTF/OpenSans-",
            "/usr/share/fonts/liberation/LiberationSans-",
        ]
        .iter()
        .find_map(|path| std::fs::read(format!("{path}{weight}.ttf")).ok());
        let mut fallback = defs.families[&FontFamily::Proportional].clone();
        if let Some(data) = font {
            defs.font_data
                .insert(key.into(), FontData::from_owned(data));
            fallback.insert(0, key.into());
        }
        let family = if key == "body" {
            FontFamily::Proportional
        } else {
            FontFamily::Name("bold".into())
        };
        defs.families.insert(family, fallback);
    }
    ctx.set_fonts(defs);
}
fn font(size: f32, bold: bool) -> FontId {
    if bold {
        FontId::new(size, FontFamily::Name("bold".into()))
    } else {
        FontId::proportional(size)
    }
}
fn label(p: &Painter, xy: Pos2, text: &str, size: f32, bold: bool, c: C) {
    p.text(xy, Align2::LEFT_CENTER, text, font(size, bold), c);
}
fn clipped(p: &Painter, xy: Pos2, width: f32, text: &str, size: f32, bold: bool, c: C) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font(size, bold), c);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(1.));
    let g = p.layout_job(job);
    p.galley(xy - vec2(0., g.size().y / 2.), g, c);
}
fn strip(ui: &mut Ui, height: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover())
        .0
}
fn area(ui: &Ui, rect: Rect, id: impl std::hash::Hash, sense: Sense) -> Response {
    let r = ui
        .interact(rect, ui.make_persistent_id(id), sense)
        .on_hover_cursor(CursorIcon::PointingHand);
    if r.has_focus() {
        ui.painter()
            .rect_stroke(rect.expand(1.), 7., Stroke::new(1.0_f32, SUB));
    }
    r
}
fn command(tx: &AudioTx, args: &[&str]) {
    let _ = tx.send(args.iter().map(|s| s.to_string()).collect());
}
fn device_label(s: &str) -> String {
    let s = s.trim();
    for suffix in [
        " Аналоговый стерео",
        " Аналоговое стерео",
        " Analog Stereo",
        " Аналоговый моно",
        " Analog Mono",
    ] {
        if let Some(name) = s.strip_suffix(suffix) {
            return name.to_string();
        }
    }
    s.to_string()
}
fn volume_at(t: f32) -> u32 {
    (t.clamp(0., 1.) * 150.).round() as u32
}

// Entire rail is draggable. A thin mark and a double click both indicate unity gain.
fn slider(ui: &Ui, rect: Rect, volume: &mut u32, fill: C, track: C, thumb: C) -> bool {
    let r = area(ui, rect, "volume", Sense::click_and_drag());
    let old = *volume;
    let rail = rect.shrink2(vec2(6., 0.));
    if r.double_clicked() {
        *volume = 100;
    } else if let Some(pos) = r.interact_pointer_pos() {
        if r.dragged_by(PointerButton::Primary) || r.clicked() {
            *volume = volume_at((pos.x - rail.left()) / rail.width());
        }
    } else if r.has_focus() {
        ui.input(|i| {
            if i.key_pressed(Key::ArrowRight) {
                *volume = (*volume + 1).min(150);
            }
            if i.key_pressed(Key::ArrowLeft) {
                *volume = volume.saturating_sub(1);
            }
        });
    }
    let p = ui.painter();
    let y = rail.center().y;
    let filled = rail.left() + rail.width() * (*volume as f32 / 150.);
    let unity = rail.left() + rail.width() * 2. / 3.;
    p.rect_filled(
        Rect::from_min_max(pos2(rail.left(), y - 3.), pos2(rail.right(), y + 3.)),
        3.,
        track,
    );
    if *volume > 0 {
        p.rect_filled(
            Rect::from_min_max(pos2(rail.left(), y - 3.), pos2(filled, y + 3.)),
            3.,
            fill,
        );
    }
    p.line_segment(
        [pos2(unity, y - 4.), pos2(unity, y + 4.)],
        Stroke::new(1.5_f32, if *volume > 100 { track } else { fill }),
    );
    let center = pos2(filled, y);
    let radius = if r.dragged() || r.hovered() { 7. } else { 6. };
    p.circle_filled(center, radius + 1., track);
    p.circle_filled(center, radius, thumb);
    r.on_hover_text("0–150%  ·  Двойной щелчок — 100%");
    old != *volume
}

fn chooser(
    ui: &Ui,
    rect: Rect,
    items: &[AudioDevice],
    current: Option<u32>,
    color: C,
) -> Option<u32> {
    let text = items
        .iter()
        .find(|d| Some(d.id) == current)
        .map(|s| s.desc.as_str())
        .unwrap_or("Выбрать устройство");
    let p = ui.painter();
    if items.is_empty() {
        label(p, rect.left_center(), "Нет устройств", 13., false, color);
        return None;
    }
    let r = area(ui, rect, "choose", Sense::click());
    let popup = r.id.with("menu");
    if r.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    if r.hovered() || ui.memory(|m| m.is_popup_open(popup)) {
        p.rect_filled(rect.expand(1.), 5., C::from_white_alpha(24));
    }
    clipped(
        p,
        rect.left_center(),
        rect.width() - 20.,
        &device_label(text),
        13.,
        false,
        color,
    );
    draw(
        p,
        rect.right_center() - vec2(9., 0.),
        Icon::Down,
        16.,
        color,
        false,
    );
    let r = r.on_hover_text(text);
    let side = if rect.center().y > ui.ctx().screen_rect().center().y {
        AboveOrBelow::Above
    } else {
        AboveOrBelow::Below
    };
    let mut target = None;
    egui::popup::popup_above_or_below_widget(
        ui,
        popup,
        &r,
        side,
        egui::popup::PopupCloseBehavior::CloseOnClick,
        |ui| {
            ui.set_width(266.);
            ScrollArea::vertical().max_height(160.).show(ui, |ui| {
                for item in items {
                    let sel = Some(item.id) == current;
                    let r = ui.selectable_label(sel, &item.desc);
                    if r.clicked() && !sel {
                        target = Some(item.id);
                    }
                }
            });
        },
    );
    target
}

#[derive(Clone, Copy, Hash)]
enum Device {
    Mic,
    Output,
}
impl Device {
    fn icon(self) -> Icon {
        match self {
            Self::Mic => Icon::Mic,
            Self::Output => Icon::Speaker,
        }
    }
    fn title(self) -> &'static str {
        match self {
            Self::Mic => "Микрофон",
            Self::Output => "Выход",
        }
    }
    fn tint(self) -> C {
        match self {
            Self::Mic => PEACH,
            Self::Output => LILAC,
        }
    }
    fn base(self) -> &'static str {
        match self {
            Self::Mic => "source",
            Self::Output => "sink",
        }
    }
    fn set_default(self, tx: &AudioTx, name: &str) {
        command(tx, &[&format!("set-default-{}", self.base()), name]);
    }
}
fn mute(tx: &AudioTx, channel: &str, id: &str, muted: &mut bool) {
    *muted = !*muted;
    command(
        tx,
        &[
            &format!("set-{channel}-mute"),
            id,
            if *muted { "1" } else { "0" },
        ],
    );
}
fn level(tx: &AudioTx, channel: &str, id: &str, value: u32) {
    command(
        tx,
        &[&format!("set-{channel}-volume"), id, &format!("{value}%")],
    );
}

fn master(ui: &Ui, rect: Rect, kind: Device, items: &mut [AudioDevice], tx: &AudioTx) {
    let p = ui.painter();
    let active = items.iter_mut().find(|d| d.is_default);
    let off = active.as_ref().is_some_and(|d| d.muted);
    let tint = if active.is_none() {
        PANEL
    } else if off {
        QUIET
    } else {
        kind.tint()
    };
    let fg = if active.is_none() {
        SUB
    } else if off {
        MUTED
    } else {
        BG
    };
    let track = if off {
        C::from_white_alpha(40)
    } else {
        C::from_black_alpha(45)
    };
    p.rect_filled(rect, 17., tint);
    let origin = rect.min;
    let left = rect.left() + 15.;
    let right = rect.right() - 15.;
    let top = rect.top();
    label(p, origin + vec2(15., 21.), kind.title(), 14., true, fg);
    let current = active.as_ref().map(|d| d.id);
    if let Some(d) = active {
        let center = pos2(right - 17., top + 34.);
        let button = area(
            ui,
            Rect::from_center_size(center, Vec2::splat(40.)),
            "mute",
            Sense::click(),
        );
        p.circle_filled(
            center,
            19.,
            if button.hovered() {
                C::from_white_alpha(128)
            } else {
                C::from_white_alpha(63)
            },
        );
        draw(p, center, kind.icon(), 23., fg, d.muted);
        if button
            .on_hover_text(if d.muted {
                "Включить"
            } else {
                "Заглушить"
            })
            .clicked()
        {
            mute(tx, kind.base(), &d.name, &mut d.muted);
        }
        let rail = Rect::from_min_max(pos2(left - 5., top + 60.), pos2(right + 5., top + 84.));
        if slider(ui, rail, &mut d.volume, fg, track, fg) {
            level(tx, kind.base(), &d.name, d.volume);
        }
        if d.muted {
            label(p, pos2(left, top + 46.), "Выкл.", 22., true, fg);
        } else {
            let number = p.text(
                pos2(left - 1., top + 44.),
                Align2::LEFT_CENTER,
                d.volume.to_string(),
                font(31., true),
                fg,
            );
            label(p, pos2(number.right() + 3., top + 48.), "%", 17., true, fg);
        }
    } else {
        label(p, origin + vec2(15., 51.), "Не выбран", 17., true, fg);
    }
    let selector = Rect::from_min_max(pos2(left, top + 85.), pos2(right, top + 109.));
    if let Some(target) = chooser(ui, selector, items, current, fg) {
        if let Some(next) = items.iter().find(|d| d.id == target) {
            kind.set_default(tx, &next.name);
        }
    }
}

fn header(ui: &mut Ui, tx: &AudioTx, apps: &mut [AppStream]) {
    let rect = strip(ui, 54.);
    let p = ui.painter();
    let start = rect.left_center();
    draw(p, start + vec2(13., 0.), Icon::Wave, 25., LILAC, false);
    label(p, start + vec2(36., -1.), "AM8 Mixer", 21., true, INK);
    let end = rect.right_center();
    for (x, icon, tip) in [
        (12., Icon::Close, "Закрыть"),
        (48., Icon::Refresh, "Обновить устройства"),
    ] {
        let center = end - vec2(x, 0.);
        let b = area(
            ui,
            Rect::from_center_size(center, Vec2::splat(30.)),
            tip,
            Sense::click(),
        );
        if b.hovered() {
            p.circle_filled(center, 15., HOVER);
        }
        draw(
            p,
            center,
            icon,
            19.,
            if b.hovered() { INK } else { SUB },
            false,
        );
        if b.on_hover_text(tip).clicked() {
            if matches!(icon, Icon::Close) {
                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            } else {
                command(tx, &[]);
            }
        }
    }
    let all_muted = !apps.is_empty() && apps.iter().all(|a| a.muted);
    let r = Rect::from_center_size(end - vec2(142., 0.), vec2(144., 30.));
    let b = if apps.is_empty() {
        ui.interact(r, ui.id().with("mute-all"), Sense::hover())
    } else {
        area(ui, r, "mute-all", Sense::click())
    };
    let fg = if apps.is_empty() {
        SUB
    } else if all_muted {
        MUTED
    } else {
        INK
    };
    p.rect_filled(
        r,
        10.,
        if all_muted {
            QUIET
        } else if b.hovered() {
            HOVER
        } else {
            PANEL
        },
    );
    draw(
        p,
        r.left_center() + vec2(17., 0.),
        Icon::Speaker,
        17.,
        fg,
        !all_muted,
    );
    label(
        p,
        r.left_center() + vec2(33., 0.),
        if all_muted {
            "Включить все"
        } else {
            "Заглушить все"
        },
        13.,
        false,
        fg,
    );
    if b.on_hover_text("Все приложения, кроме микрофона").clicked() {
        for app in apps.iter_mut().filter(|a| a.muted == all_muted) {
            mute(tx, "sink-input", &app.id.to_string(), &mut app.muted);
        }
    }
}

fn tabs(ui: &mut Ui, tab: &mut Tab) {
    ui.add_space(14.);
    let r = strip(ui, 36.);
    let p = ui.painter();
    p.rect_filled(r, 11., PANEL);
    let mut left = r.left() + 3.;
    for (item, title, w) in [
        (Tab::All, "Все", 0.16),
        (Tab::Apps, "Приложения", 0.34),
        (Tab::Outputs, "Выходы", 0.26),
        (Tab::Mics, "Входы", 0.24),
    ] {
        let rect = Rect::from_min_size(pos2(left, r.top() + 3.), vec2((r.width() - 6.) * w, 30.));
        left = rect.right();
        let b = area(ui, rect, item, Sense::click());
        if b.clicked() {
            *tab = item;
        }
        let selected = *tab == item;
        if selected || b.hovered() {
            p.rect_filled(
                rect,
                8.,
                if selected {
                    C::from_rgb(64, 59, 89)
                } else {
                    HOVER
                },
            );
        }
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            title,
            font(13.5, selected),
            if selected {
                C::from_rgb(225, 218, 255)
            } else {
                SUB
            },
        );
    }
    ui.add_space(6.);
}
fn section(ui: &mut Ui, name: &str, count: usize, empty: &str) {
    let r = strip(ui, 32.);
    let p = ui.painter();
    let caption = p.text(
        r.left_center() + vec2(2., 0.),
        Align2::LEFT_CENTER,
        name,
        font(15., true),
        INK,
    );
    label(
        p,
        caption.right_center() + vec2(9., 0.),
        &count.to_string(),
        13.,
        true,
        SUB,
    );
    if count == 0 {
        let r = strip(ui, 48.);
        ui.painter().rect_filled(r, 12., PANEL);
        label(
            ui.painter(),
            r.left_center() + vec2(13., 0.),
            empty,
            13.,
            false,
            SUB,
        );
    }
}

type Icons = HashMap<String, Option<TextureHandle>>;
fn app_icon(ctx: &Context, icons: &mut Icons, app: &AppStream) -> Option<TextureId> {
    let key = if app.icon.is_empty() {
        app.name.to_lowercase().replace(' ', "-")
    } else {
        app.icon.clone()
    };
    icons
        .entry(key.clone())
        .or_insert_with(|| {
            if !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
            {
                return None;
            }
            for size in [64, 48, 128, 32] {
                let path = format!("/usr/share/icons/hicolor/{size}x{size}/apps/{key}.png");
                if let Ok(img) = image::open(path) {
                    return Some(texture(ctx, img));
                }
            }
            None
        })
        .as_ref()
        .map(|t| t.id())
}
fn texture(ctx: &Context, img: image::DynamicImage) -> TextureHandle {
    let img = img.to_rgba8();
    let data = ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    );
    ctx.load_texture("am8", data, TextureOptions::LINEAR)
}
fn picture(p: &Painter, rect: Rect, id: TextureId, tint: C) {
    p.image(id, rect, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), tint);
}
struct Channel<'a> {
    name: &'a str,
    key: &'a str,
    channel: &'a str,
    volume: &'a mut u32,
    muted: &'a mut bool,
    color: C,
    icon: Icon,
}
fn channel_row(
    ui: &mut Ui,
    ch: Channel<'_>,
    tx: &AudioTx,
    app_image: Option<TextureId>,
    detail: impl FnOnce(&Ui, Rect),
) {
    let r = strip(ui, 62.);
    let p = ui.painter();
    p.rect_filled(r, 13., PANEL);
    let badge = r.left_center() + vec2(29., 0.);
    if let Some(id) = app_image {
        picture(
            p,
            Rect::from_center_size(badge, Vec2::splat(32.)),
            id,
            C::WHITE,
        );
    } else {
        p.circle_filled(badge, 18., ch.color.gamma_multiply(0.13));
        draw(p, badge, ch.icon, 20., ch.color, false);
    }
    let button = r.right_center() - vec2(25., 0.);
    let b = area(
        ui,
        Rect::from_center_size(button, Vec2::splat(34.)),
        "mute",
        Sense::click(),
    );
    if *ch.muted || b.hovered() {
        p.circle_filled(button, 17., if *ch.muted { QUIET } else { HOVER });
    }
    let symbol = if matches!(ch.icon, Icon::Mic) {
        Icon::Mic
    } else {
        Icon::Speaker
    };
    draw(
        p,
        button,
        symbol,
        20.,
        if *ch.muted { MUTED } else { INK },
        *ch.muted,
    );
    if b.on_hover_text(if *ch.muted {
        "Включить"
    } else {
        "Заглушить"
    })
    .clicked()
    {
        mute(tx, ch.channel, ch.key, ch.muted);
    }
    let left = r.left() + 56.;
    let right = r.right() - 53.;
    let center = r.center().y;
    let title = Rect::from_min_max(pos2(left, center - 25.), pos2(right - 53., center));
    clipped(
        p,
        title.left_center(),
        title.width(),
        &if ch.channel == "sink-input" {
            ch.name.to_owned()
        } else {
            device_label(ch.name)
        },
        15.,
        true,
        INK,
    );
    ui.interact(title, ui.make_persistent_id("name"), Sense::hover())
        .on_hover_text(ch.name);
    let mid = left + ((right - left) * 0.49).max(138.);
    let detail_rect = Rect::from_min_max(pos2(left, center + 1.), pos2(mid - 7., center + 25.));
    detail(ui, detail_rect);
    let rail = Rect::from_min_max(pos2(mid, center + 1.), pos2(right + 5., center + 25.));
    let tint = if *ch.muted { SUB } else { ch.color };
    if slider(ui, rail, ch.volume, tint, TRACK, tint) {
        level(tx, ch.channel, ch.key, *ch.volume);
    }
    p.text(
        pos2(right, center - 12.),
        Align2::RIGHT_CENTER,
        format!("{}%", ch.volume),
        font(14., true),
        tint,
    );
    ui.add_space(4.);
}
fn device_rows(ui: &mut Ui, kind: Device, items: &mut [AudioDevice], tx: &AudioTx) {
    section(
        ui,
        match kind {
            Device::Mic => "Микрофоны",
            Device::Output => "Выходы",
        },
        items.len(),
        "Нет доступных устройств",
    );
    for dev in items {
        ui.push_id((kind, dev.id), |ui| {
            let button_title = if dev.is_default {
                "По умолчанию"
            } else {
                "Сделать основным"
            };
            let icon = match kind {
                Device::Mic => Icon::Mic,
                Device::Output if dev.desc.contains("Serpantinum") => Icon::Wave,
                Device::Output => Icon::Headphones,
            };
            let ch = Channel {
                name: &dev.desc,
                key: &dev.name,
                channel: kind.base(),
                volume: &mut dev.volume,
                muted: &mut dev.muted,
                color: kind.tint(),
                icon,
            };
            channel_row(ui, ch, tx, None, |ui, r| {
                let p = ui.painter();
                if dev.is_default {
                    draw(
                        p,
                        r.left_center() + vec2(7., 0.),
                        Icon::Check,
                        15.,
                        kind.tint(),
                        false,
                    );
                    label(
                        p,
                        r.left_center() + vec2(20., 0.),
                        button_title,
                        12.5,
                        false,
                        kind.tint(),
                    );
                } else {
                    let b = area(ui, r, "default", Sense::click());
                    label(
                        p,
                        r.left_center(),
                        button_title,
                        12.5,
                        false,
                        if b.hovered() { INK } else { SUB },
                    );
                    if b.clicked() {
                        kind.set_default(tx, &dev.name);
                    }
                }
            });
        });
    }
}
fn app_rows(
    ui: &mut Ui,
    apps: &mut [AppStream],
    sinks: &[AudioDevice],
    icons: &mut Icons,
    tx: &AudioTx,
) {
    section(
        ui,
        "Приложения",
        apps.len(),
        "Здесь появятся приложения со звуком",
    );
    for app in apps {
        ui.push_id(("app", app.id), |ui| {
            let image = app_icon(ui.ctx(), icons, app);
            let key = app.id.to_string();
            let ch = Channel {
                name: &app.name,
                key: &key,
                channel: "sink-input",
                volume: &mut app.volume,
                muted: &mut app.muted,
                color: LILAC,
                icon: if app.name.contains("Spotify") {
                    Icon::Music
                } else {
                    Icon::Apps
                },
            };
            channel_row(ui, ch, tx, image, |ui, r| {
                if let Some(next) = chooser(ui, r, sinks, Some(app.sink_id), SUB) {
                    command(tx, &["move-sink-input", &key, &next.to_string()]);
                    app.sink_id = next;
                }
            });
        });
    }
}
pub struct MixerApp {
    tab: Tab,
    data: Snapshot,
    tx: AudioTx,
    updates: mpsc::Receiver<Snapshot>,
    bg: Option<TextureHandle>,
    icons: Icons,
    loaded: bool,
}
impl MixerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        fonts(ctx);
        let mut style = (*ctx.style()).clone();
        style.visuals = Visuals::dark();
        style.visuals.window_fill = PANEL;
        style.visuals.window_stroke = Stroke::new(1.0_f32, TRACK);
        style.visuals.window_rounding = Rounding::same(11.);
        style.visuals.override_text_color = Some(INK);
        style.visuals.selection.bg_fill = C::from_rgb(64, 59, 89);
        style.visuals.selection.stroke = Stroke::new(1.0_f32, LILAC);
        style.spacing.scroll = style::ScrollStyle::thin();
        style.spacing.interact_size.y = 30.;
        ctx.set_style(style);
        let bg = std::env::var_os("HOME")
            .and_then(|s| image::open(PathBuf::from(s).join(".local/share/am8-mixer/bg.png")).ok())
            .map(|img| texture(ctx, img));
        let (tx, updates) = audio_worker(ctx.clone());
        Self {
            tab: Tab::All,
            data: Snapshot::default(),
            tx,
            updates,
            bg,
            icons: Icons::new(),
            loaded: false,
        }
    }
    fn panel(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 0.;
        if let Some(tex) = &self.bg {
            picture(
                ui.painter(),
                ui.max_rect(),
                tex.id(),
                C::from_white_alpha(28),
            );
        }
        let (sinks, sources, apps) = &mut self.data;
        let tx = &self.tx;
        header(ui, tx, apps);
        let rect = strip(ui, 116.);
        let width = (rect.width() - 10.) / 2.;
        for (idx, (kind, items)) in [(Device::Mic, &mut *sources), (Device::Output, &mut *sinks)]
            .into_iter()
            .enumerate()
        {
            let card = Rect::from_min_size(
                rect.min + vec2(idx as f32 * (width + 10.), 0.),
                vec2(width, rect.height()),
            );
            ui.push_id(kind, |ui| master(ui, card, kind, items, tx));
        }
        tabs(ui, &mut self.tab);
        let tab = self.tab;
        ScrollArea::vertical()
            .id_salt(tab)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if !self.loaded {
                    ui.add_space(26.);
                    ui.vertical_centered(|ui| {
                        ui.spinner();
                    });
                } else {
                    if matches!(tab, Tab::Apps | Tab::All) {
                        app_rows(ui, apps, sinks, &mut self.icons, tx);
                    }
                    if matches!(tab, Tab::Outputs | Tab::All) {
                        device_rows(ui, Device::Output, sinks, tx);
                    }
                    if matches!(tab, Tab::Mics | Tab::All) {
                        device_rows(ui, Device::Mic, sources, tx);
                    }
                }
            });
    }
}
impl eframe::App for MixerApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if !ctx.input(|i| i.pointer.any_down()) {
            if let Some(data) = self.updates.try_iter().last() {
                self.data = data;
                self.loaded = true;
            }
        }
        if !ctx.memory(|m| m.any_popup_open()) && ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        CentralPanel::default()
            .frame(Frame::none().fill(BG).inner_margin(Margin {
                left: 16.,
                right: 16.,
                top: 0.,
                bottom: 10.,
            }))
            .show(ctx, |ui| self.panel(ui));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_and_device_names() {
        assert_eq!(volume_at(-0.1), 0);
        assert_eq!(volume_at(2. / 3.), 100);
        assert_eq!(volume_at(1.1), 150);
        assert_eq!(
            device_label("Встроенное аудио Аналоговый стерео"),
            "Встроенное аудио"
        );
        assert_eq!(device_label("Fifine Analog Stereo"), "Fifine");
        assert_eq!(device_label("Serpantinum"), "Serpantinum");
    }

    #[test]
    fn audio_targets_are_distinct() {
        let (tx, rx) = mpsc::channel();
        let mut muted = false;
        mute(&tx, Device::Mic.base(), "mic", &mut muted);
        assert!(muted);
        assert_eq!(rx.recv().unwrap(), ["set-source-mute", "mic", "1"]);
        mute(&tx, "sink-input", "52", &mut muted);
        assert!(!muted);
        assert_eq!(rx.recv().unwrap(), ["set-sink-input-mute", "52", "0"]);
        Device::Output.set_default(&tx, "speakers");
        assert_eq!(rx.recv().unwrap(), ["set-default-sink", "speakers"]);
        level(&tx, Device::Output.base(), "speakers", 100);
        assert_eq!(rx.recv().unwrap(), ["set-sink-volume", "speakers", "100%"]);
    }

    fn device(name: &str, id: u32) -> AudioDevice {
        AudioDevice {
            id,
            name: name.into(),
            desc: name.into(),
            volume: 84,
            muted: false,
            is_default: true,
        }
    }
    #[test]
    fn click_controls_without_audio_server() {
        let (tx, rx) = mpsc::channel();
        let mut app = MixerApp {
            tab: Tab::All,
            data: (
                vec![device("Speakers", 1)],
                vec![device("Mic", 2)],
                vec![AppStream {
                    id: 3,
                    sink_id: 1,
                    name: "Test".into(),
                    icon: String::new(),
                    volume: 50,
                    muted: false,
                }],
            ),
            tx,
            updates: mpsc::channel().1,
            bg: None,
            icons: Icons::new(),
            loaded: true,
        };
        let ctx = Context::default();
        fonts(&ctx);
        let frame = |app: &mut MixerApp, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(460., 500.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default()
                    .frame(Frame::none().inner_margin(Margin::symmetric(16., 0.)))
                    .show(ctx, |ui| app.panel(ui));
            });
        };
        let click = |app: &mut MixerApp, pos| {
            for pressed in [true, false] {
                frame(
                    app,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
        };
        frame(&mut app, vec![]);
        assert!(rx.try_recv().is_err());
        click(&mut app, pos2(194., 88.));
        assert_eq!(rx.try_recv().unwrap(), ["set-source-mute", "Mic", "1"]);
        click(&mut app, pos2(410., 88.));
        assert_eq!(rx.try_recv().unwrap(), ["set-sink-mute", "Speakers", "1"]);
        click(&mut app, pos2(300., 28.));
        assert_eq!(rx.try_recv().unwrap(), ["set-sink-input-mute", "3", "1"]);
        click(&mut app, pos2(120., 126.));
        assert_eq!(rx.try_recv().unwrap(), ["set-source-volume", "Mic", "75%"]);
        click(&mut app, pos2(385., 202.));
        assert!(matches!(app.tab, Tab::Mics));
        assert!(rx.try_recv().is_err());
    }
}
