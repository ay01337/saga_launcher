//! Colors, fonts, icons and the global egui style.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke, Vec2};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

// ---- palette ------------------------------------------------------------------------

// Smooth, warm browns. Depth comes from light and edges (bevels, grooves, shadows), never
// from texture or noise.
pub const BG: Color32 = Color32::from_rgb(0x2a, 0x20, 0x18);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x21, 0x19, 0x12);
pub const TITLEBAR: Color32 = Color32::from_rgb(0x19, 0x13, 0x0e);
/// Flat panels and cards (the bottom of a card's gradient).
pub const SURFACE: Color32 = Color32::from_rgb(0x34, 0x29, 0x1e);
/// The top of a card's gradient, and hovered surfaces.
pub const SURFACE_HI: Color32 = Color32::from_rgb(0x3d, 0x30, 0x23);
pub const RAISED: Color32 = Color32::from_rgb(0x3a, 0x2e, 0x22);
pub const RAISED_HI: Color32 = Color32::from_rgb(0x46, 0x38, 0x2a);
/// Wells cut into the surface: text fields, tracks, empty slots.
pub const SUNKEN: Color32 = Color32::from_rgb(0x1e, 0x17, 0x10);
/// The dark outline around raised things, and dividers.
pub const BORDER: Color32 = Color32::from_rgb(0x13, 0x0d, 0x09);
pub const BORDER_HI: Color32 = Color32::from_rgb(0x4e, 0x3e, 0x2e);
/// The two halves of a line cut into the surface.
pub const GROOVE_DARK: Color32 = Color32::from_rgb(0x11, 0x0c, 0x08);
pub const GROOVE_LIGHT: Color32 = Color32::from_rgba_premultiplied(13, 12, 10, 13);
pub const TEXT: Color32 = Color32::from_rgb(0xe9, 0xdd, 0xc2);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0xa8, 0x9a, 0x84);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(0x7f, 0x72, 0x5e);
/// Body text that is a little quieter than TEXT (nav labels, card stats).
pub const TEXT_SOFT: Color32 = Color32::from_rgb(0xd3, 0xc6, 0xa9);
/// Line icons.
pub const INK: Color32 = Color32::from_rgb(0xb6, 0xa7, 0x89);
pub const DANGER: Color32 = Color32::from_rgb(0xd2, 0x6a, 0x4c);
pub const SUCCESS: Color32 = Color32::from_rgb(0x9d, 0xb3, 0x63);
pub const WARN: Color32 = Color32::from_rgb(0xd9, 0xa8, 0x4e);
/// Gradient of a filled "stop" / destructive surface.
pub const DANGER_FILL: (Color32, Color32) = (Color32::from_rgb(0x8a, 0x36, 0x22), Color32::from_rgb(0x6e, 0x2a, 0x1a));

pub struct Accent {
    pub name: &'static str,
    /// Gradient of a filled accent surface (buttons, the selected nav item).
    pub top: Color32,
    pub bot: Color32,
    /// A lighter tone of the same color for text, icons and lines.
    pub fg: Color32,
}

pub const ACCENTS: [Accent; 5] = [
    Accent { name: "Olive", top: Color32::from_rgb(0x5d, 0x5b, 0x35), bot: Color32::from_rgb(0x4c, 0x4a, 0x2b), fg: Color32::from_rgb(0xbd, 0xb8, 0x7c) },
    Accent { name: "Copper", top: Color32::from_rgb(0xa0, 0x5c, 0x37), bot: Color32::from_rgb(0x84, 0x45, 0x25), fg: Color32::from_rgb(0xdc, 0x9b, 0x6c) },
    Accent { name: "Slate", top: Color32::from_rgb(0x5a, 0x6a, 0x71), bot: Color32::from_rgb(0x45, 0x52, 0x59), fg: Color32::from_rgb(0xa2, 0xb6, 0xbe) },
    Accent { name: "Ochre", top: Color32::from_rgb(0x9c, 0x7c, 0x3d), bot: Color32::from_rgb(0x7f, 0x62, 0x2c), fg: Color32::from_rgb(0xdb, 0xb7, 0x6c) },
    Accent { name: "Heather", top: Color32::from_rgb(0x74, 0x5a, 0x6e), bot: Color32::from_rgb(0x5a, 0x44, 0x55), fg: Color32::from_rgb(0xc8, 0xa2, 0xbd) },
];

static ACCENT: AtomicUsize = AtomicUsize::new(0);
static COMPACT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_compact(on: bool) {
    COMPACT.store(on, Ordering::Relaxed);
}
pub fn compact() -> bool {
    COMPACT.load(Ordering::Relaxed)
}
/// Picks a size for the current density.
pub fn dense(normal: f32, compact_size: f32) -> f32 {
    if compact() { compact_size } else { normal }
}

pub fn set_accent(i: usize) {
    ACCENT.store(i.min(ACCENTS.len() - 1), Ordering::Relaxed);
}
fn current_accent() -> &'static Accent {
    &ACCENTS[ACCENT.load(Ordering::Relaxed)]
}
/// The accent for text, icons and lines.
pub fn accent() -> Color32 {
    current_accent().fg
}
/// Top and bottom of a filled accent surface.
pub fn accent_fill() -> (Color32, Color32) {
    let a = current_accent();
    (a.top, a.bot)
}
/// Text on a filled accent surface.
pub fn on_accent() -> Color32 {
    Color32::from_rgb(0xf1, 0xe8, 0xcc)
}
pub fn accent_soft() -> Color32 {
    alpha(accent(), 0.13)
}

/// Instance colors (top, bottom of the badge gradient): earthy tones that sit on brown.
pub const AVATARS: [(Color32, Color32); 8] = [
    (Color32::from_rgb(0xa8, 0x60, 0x3a), Color32::from_rgb(0x8a, 0x48, 0x26)), // copper
    (Color32::from_rgb(0x6c, 0x74, 0x44), Color32::from_rgb(0x54, 0x5b, 0x31)), // moss
    (Color32::from_rgb(0x5f, 0x6f, 0x76), Color32::from_rgb(0x48, 0x56, 0x5d)), // slate
    (Color32::from_rgb(0x9a, 0x4b, 0x3c), Color32::from_rgb(0x7a, 0x36, 0x29)), // brick
    (Color32::from_rgb(0x7a, 0x5f, 0x74), Color32::from_rgb(0x5e, 0x46, 0x59)), // heather
    (Color32::from_rgb(0x4e, 0x75, 0x6c), Color32::from_rgb(0x3a, 0x59, 0x52)), // teal
    (Color32::from_rgb(0xad, 0x8a, 0x44), Color32::from_rgb(0x8c, 0x6c, 0x30)), // ochre
    (Color32::from_rgb(0x8a, 0x7d, 0x68), Color32::from_rgb(0x6c, 0x60, 0x4e)), // stone
];

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    // Premultiplied channels, so mixing with TRANSPARENT simply fades the other color.
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

pub fn alpha(c: Color32, a: f32) -> Color32 {
    let [r, g, b, ca] = c.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, ((ca as f32) * a.clamp(0.0, 1.0)) as u8)
}

// ---- fonts ------------------------------------------------------------------------------

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub fn icons(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Nunito, variable weight (200–1000). SIL Open Font License, see assets/fonts/OFL.txt.
static NUNITO: &[u8] = include_bytes!("../assets/fonts/Nunito-Variable.ttf");
/// Nunito's capitals sit a hair above the row's center; nudge them down to meet icons.
const NUNITO_Y_OFFSET: f32 = 0.03;

fn fonts_dir() -> std::path::PathBuf {
    std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into()).join("Fonts")
}

fn system_font(names: &[&str]) -> Option<Vec<u8>> {
    names.iter().find_map(|n| std::fs::read(fonts_dir().join(n)).ok())
}

/// Text uses the bundled Nunito; icons, symbols, emoji and code use Windows system fonts
/// (Segoe Fluent Icons, Segoe UI Symbol/Emoji, Cascadia Mono) when available.
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let fallback_prop = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let fallback_mono = defs.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();

    let add = |defs: &mut FontDefinitions, name: &str, files: &[&str], tweak: Option<egui::FontTweak>| -> bool {
        match system_font(files) {
            Some(bytes) => {
                let mut fd = FontData::from_owned(bytes);
                if let Some(t) = tweak {
                    fd = fd.tweak(t);
                }
                defs.font_data.insert(name.to_string(), Arc::new(fd));
                true
            }
            None => false,
        }
    };

    // Nunito (OFL, bundled in assets/fonts) for all text: one variable font, three weights.
    // Its rows have no line gap, so glyphs already sit close to the row's center.
    let weight = |w: f32| egui::FontTweak {
        y_offset_factor: NUNITO_Y_OFFSET,
        coords: egui::epaint::text::VariationCoords::new([(b"wght", w)]),
        ..Default::default()
    };
    for (name, w) in [("ui-regular", 400.0), ("ui-semibold", 600.0), ("ui-bold", 700.0), ("ui-extrabold", 800.0)] {
        defs.font_data.insert(name.into(), Arc::new(FontData::from_static(NUNITO).tweak(weight(w))));
    }
    let (has_regular, has_semibold, has_bold) = (true, true, true);
    let icon_tweak = egui::FontTweak { y_offset_factor: 0.06, ..Default::default() };
    let has_icons = add(&mut defs, "ui-icons", &["SegoeIcons.ttf", "segmdl2.ttf"], Some(icon_tweak));
    let has_mono = add(&mut defs, "ui-mono", &["CascadiaMono.ttf", "consola.ttf"], None);
    let has_symbols = add(&mut defs, "ui-symbols", &["seguisym.ttf"], None);
    // Mod names and descriptions on the ModDB use emoji; without this they'd show as boxes.
    let has_emoji = add(&mut defs, "ui-emoji", &["seguiemj.ttf"], None);

    let chain = |primary: Option<&str>| -> Vec<String> {
        let mut v: Vec<String> = primary.into_iter().map(String::from).collect();
        if has_symbols {
            v.push("ui-symbols".into());
        }
        if has_emoji {
            v.push("ui-emoji".into());
        }
        v.extend(fallback_prop.iter().cloned());
        v
    };
    let reg = has_regular.then_some("ui-regular");
    defs.families.insert(FontFamily::Proportional, chain(reg));
    defs.families.insert(
        FontFamily::Name("semibold".into()),
        chain(if has_semibold { Some("ui-semibold") } else { reg }),
    );
    defs.families.insert(FontFamily::Name("bold".into()), chain(if has_bold { Some("ui-bold") } else { reg }));
    defs.families.insert(FontFamily::Name("extrabold".into()), chain(Some("ui-extrabold")));
    let mut icon_chain: Vec<String> = if has_icons { vec!["ui-icons".into()] } else { vec![] };
    icon_chain.extend(fallback_prop.iter().cloned());
    defs.families.insert(FontFamily::Name("icons".into()), icon_chain);
    let mut mono_chain: Vec<String> = if has_mono { vec!["ui-mono".into()] } else { vec![] };
    mono_chain.extend(fallback_mono);
    // Code blocks in descriptions and the game log can contain anything: fall back to the
    // UI fonts (symbols, emoji) rather than drawing boxes.
    for f in chain(None) {
        if !mono_chain.contains(&f) {
            mono_chain.push(f);
        }
    }
    defs.families.insert(FontFamily::Monospace, mono_chain);

    ctx.set_fonts(defs);
    HAS_ICON_FONT.store(has_icons as usize, Ordering::Relaxed);
}

static HAS_ICON_FONT: AtomicUsize = AtomicUsize::new(0);

// ---- icons (Segoe Fluent Icons / MDL2 code points) ----------------------------------

#[allow(dead_code)]
pub mod icon {
    pub const HOME: char = '\u{E80F}';
    pub const LIBRARY: char = '\u{E8F1}';
    pub const SEARCH: char = '\u{E721}';
    pub const PUZZLE: char = '\u{EA86}';
    pub const SETTINGS: char = '\u{E713}';
    pub const ADD: char = '\u{E710}';
    pub const PLAY: char = '\u{F5B0}';
    pub const STOP: char = '\u{E73B}';
    pub const FOLDER: char = '\u{E838}';
    pub const MORE: char = '\u{E712}';
    pub const DELETE: char = '\u{E74D}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const REFRESH: char = '\u{E72C}';
    pub const CLOSE: char = '\u{E711}';
    pub const CHECK: char = '\u{E73E}';
    pub const EDIT: char = '\u{E70F}';
    pub const BACK: char = '\u{E72B}';
    pub const COPY: char = '\u{E8C8}';
    pub const INFO: char = '\u{E946}';
    pub const WARNING: char = '\u{E7BA}';
    pub const ERROR: char = '\u{E783}';
    pub const CHEVRON_DOWN: char = '\u{E70D}';
    pub const CHEVRON_UP: char = '\u{E70E}';
    pub const IMAGE: char = '\u{EB9F}';
    pub const CHEVRON_RIGHT: char = '\u{E76C}';
    pub const HEART: char = '\u{EB51}';
    pub const GLOBE: char = '\u{E774}';
    pub const CLOCK: char = '\u{E823}';
    pub const WORLD: char = '\u{E909}';
    pub const LINK: char = '\u{E71B}';
    pub const FILTER: char = '\u{E71C}';
    pub const GAME: char = '\u{E7FC}';
    pub const PACKAGE: char = '\u{E7B8}';
    pub const TAG: char = '\u{E8EC}';
    pub const CODE: char = '\u{E943}';
    pub const DOC: char = '\u{E8A5}';
    pub const IMPORT: char = '\u{E8E5}';
    pub const PERSON: char = '\u{E77B}';
    pub const SERVER: char = '\u{E968}';
    pub const BUG: char = '\u{EBE8}';
    pub const OPEN_EXT: char = '\u{E8A7}';
    pub const CALENDAR: char = '\u{E787}';
    pub const DRIVE: char = '\u{EDA2}';
    pub const COLOR: char = '\u{E790}';
    pub const SIGNOUT: char = '\u{F3B1}';
    pub const UPDATE: char = '\u{E777}';
    pub const DEVICES: char = '\u{E772}';
    pub const SPARKLE: char = '\u{ED54}';
    pub const FIRE: char = '\u{ECAD}';
}

// ---- global style -------------------------------------------------------------------

pub fn apply_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        use egui::{FontFamily::Proportional, TextStyle};
        style.text_styles = [
            (TextStyle::Small, FontId::new(12.5, Proportional)),
            (TextStyle::Body, FontId::new(14.5, Proportional)),
            (TextStyle::Button, FontId::new(14.5, Proportional)),
            (TextStyle::Heading, bold(22.0)),
            (TextStyle::Monospace, FontId::new(12.5, egui::FontFamily::Monospace)),
        ]
        .into();

        let s = &mut style.spacing;
        s.item_spacing = Vec2::new(8.0, 8.0);
        s.button_padding = Vec2::new(12.0, 6.0);
        s.interact_size = Vec2::new(32.0, 30.0);
        s.menu_margin = Margin::same(6);
        s.window_margin = Margin::same(20);
        s.combo_height = 320.0;
        s.scroll.bar_width = 8.0;
        s.scroll.floating = true;
        s.scroll.floating_width = 3.0;
        s.scroll.floating_allocated_width = 0.0;
        s.scroll.bar_inner_margin = 2.0;
        s.scroll.bar_outer_margin = 2.0;
        s.scroll.dormant_handle_opacity = 0.35;
        s.scroll.active_handle_opacity = 0.6;
        s.scroll.interact_handle_opacity = 0.8;
        s.scroll.dormant_background_opacity = 0.0;
        s.scroll.active_background_opacity = 0.0;
        s.scroll.interact_background_opacity = 0.15;

        style.animation_time = 0.14;
        style.interaction.tooltip_delay = 0.35;
        style.interaction.selectable_labels = false;
        style.url_in_tooltip = false;

        let v = &mut style.visuals;
        v.dark_mode = true;
        v.override_text_color = None;
        v.panel_fill = BG;
        v.window_fill = SURFACE;
        v.window_stroke = Stroke::new(1.0, BORDER);
        v.window_corner_radius = CornerRadius::ZERO;
        v.menu_corner_radius = CornerRadius::ZERO;
        v.window_shadow = Shadow { offset: [0, 10], blur: 36, spread: 0, color: Color32::from_black_alpha(140) };
        v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(120) };
        v.faint_bg_color = SURFACE;
        v.extreme_bg_color = SUNKEN;
        v.text_edit_bg_color = Some(SUNKEN);
        v.hyperlink_color = accent();
        v.warn_fg_color = WARN;
        v.error_fg_color = DANGER;
        v.selection.bg_fill = alpha(accent(), 0.30);
        v.selection.stroke = Stroke::new(1.0, accent());
        v.text_cursor.stroke = Stroke::new(2.0, accent());
        v.resize_corner_size = 0.0;
        v.image_loading_spinners = false;
        v.indent_has_left_vline = false;

        let r = CornerRadius::ZERO;
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = SURFACE;
        w.noninteractive.weak_bg_fill = SURFACE;
        w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
        w.noninteractive.corner_radius = r;

        w.inactive.bg_fill = RAISED;
        w.inactive.weak_bg_fill = RAISED;
        w.inactive.bg_stroke = Stroke::new(1.0, BORDER);
        w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        w.inactive.corner_radius = r;

        w.hovered.bg_fill = RAISED_HI;
        w.hovered.weak_bg_fill = RAISED_HI;
        w.hovered.bg_stroke = Stroke::new(1.0, BORDER_HI);
        w.hovered.fg_stroke = Stroke::new(1.5, TEXT);
        w.hovered.corner_radius = r;
        w.hovered.expansion = 0.0;

        w.active.bg_fill = mix(RAISED_HI, accent_fill().0, 0.35);
        w.active.weak_bg_fill = mix(RAISED_HI, accent_fill().0, 0.35);
        w.active.bg_stroke = Stroke::new(1.0, alpha(accent(), 0.7));
        w.active.fg_stroke = Stroke::new(1.5, TEXT);
        w.active.corner_radius = r;
        w.active.expansion = 0.0;

        w.open.bg_fill = RAISED_HI;
        w.open.weak_bg_fill = RAISED_HI;
        w.open.bg_stroke = Stroke::new(1.0, BORDER_HI);
        w.open.fg_stroke = Stroke::new(1.0, TEXT);
        w.open.corner_radius = r;
    });
}

/// Design rule: nothing in the launcher has rounded corners. This runs at the end of every
/// frame and squares off whatever was painted (egui's own widgets, popups, tooltips and
/// scroll bars included), so the rule holds even for code that forgets it.
pub fn install_square_corners(ctx: &egui::Context) {
    ctx.on_end_pass(
        "square-corners",
        Arc::new(|ui: &mut egui::Ui| {
            let ctx = ui.ctx();
            let mut layers: Vec<egui::LayerId> = ctx.memory(|m| m.layer_ids().collect());
            layers.push(egui::LayerId::background());
            ctx.graphics_mut(|g| {
                for layer in layers {
                    let Some(list) = g.get_mut(layer) else { continue };
                    for i in 0..list.next_idx().0 {
                        list.mutate_shape(egui::layers::ShapeIdx(i), |c| square_shape(&mut c.shape));
                    }
                }
            });
        }),
    );
}

fn square_shape(shape: &mut egui::Shape) {
    match shape {
        egui::Shape::Rect(r) => r.corner_radius = CornerRadius::ZERO,
        egui::Shape::Circle(c) => {
            let rect = egui::Rect::from_center_size(c.center, Vec2::splat(c.radius * 2.0));
            *shape = egui::Shape::Rect(egui::epaint::RectShape::new(rect, 0, c.fill, c.stroke, egui::StrokeKind::Middle));
        }
        egui::Shape::Vec(v) => v.iter_mut().for_each(square_shape),
        _ => {}
    }
}

// ---- brand --------------------------------------------------------------------------

/// The launcher's logo ("Saga / LAUNCHER") and its square "S" icon, as textures.
#[derive(Clone)]
pub struct Brand {
    pub logo: egui::TextureHandle,
    pub icon: egui::TextureHandle,
}

const LOGO_PNG: &[u8] = include_bytes!("../assets/saga-logo.png");
const ICON_PNG: &[u8] = include_bytes!("../assets/saga-icon.png");

/// Loaded once per context, then cached.
pub fn brand(ctx: &egui::Context) -> Brand {
    let id = egui::Id::unique("saga-brand-textures");
    if let Some(b) = ctx.data(|d| d.get_temp::<Brand>(id)) {
        return b;
    }
    let load = |name: &str, img: image::RgbaImage| {
        let size = [img.width() as usize, img.height() as usize];
        let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
        let opts = egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
        ctx.load_texture(name, color, opts)
    };
    let logo = image::load_from_memory(LOGO_PNG).expect("embedded logo").to_rgba8();
    let b = Brand { logo: load("saga-logo", logo), icon: load("saga-icon", rounded_icon()) };
    ctx.data_mut(|d| d.insert_temp(id, b.clone()));
    b
}

/// The "S" icon with its corners rounded (12 px on the 70 px design), the one exception to
/// the square corners everywhere else: it is the app's icon on the taskbar and title bar.
fn rounded_icon() -> image::RgbaImage {
    let mut img = image::load_from_memory(ICON_PNG).expect("embedded icon").to_rgba8();
    let (w, h) = (img.width() as f32, img.height() as f32);
    let r = 12.0 / 70.0 * w.min(h);
    for (x, y, px) in img.enumerate_pixels_mut() {
        // Distance outside the rounded rectangle, sampled at the pixel center: 1 px of
        // anti-aliasing along the curve.
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        let qx = (cx - w / 2.0).abs() - (w / 2.0 - r);
        let qy = (cy - h / 2.0).abs() - (h / 2.0 - r);
        let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() - r;
        let cover = (0.5 - d).clamp(0.0, 1.0);
        px.0[3] = (px.0[3] as f32 * cover).round() as u8;
    }
    img
}

/// The window and tray icon: the "S" logo with rounded corners.
pub fn app_icon() -> egui::IconData {
    let img = image::imageops::resize(&rounded_icon(), 64, 64, image::imageops::FilterType::Lanczos3);
    egui::IconData { rgba: img.into_raw(), width: 64, height: 64 }
}
