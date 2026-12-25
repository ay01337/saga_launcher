//! Custom-painted widgets that give the launcher its look: smooth warm surfaces whose depth
//! comes from light and edges (bevels, grooves, soft shadows), with square corners.

use crate::theme::{self, icon, *};
use egui::{
    Align2, Color32, CursorIcon, Painter, Rangef, Rect, Response, Sense, Shadow, Stroke, StrokeKind, TextureHandle, Ui,
    Vec2, pos2, vec2,
};

pub fn hover_t(ui: &Ui, resp: &Response, extra: bool) -> f32 {
    ui.ctx().animate_bool_with_time(resp.id.with("hover"), (resp.hovered() || extra) && resp.enabled(), 0.12)
}

fn text_width(ui: &Ui, text: &str, font: egui::FontId) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    ui.painter().layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER).size().x
}

// ---- surfaces -----------------------------------------------------------------------

/// Soft light on a hovered dark surface.
pub const HOVER_WASH: Color32 = Color32::from_rgba_premultiplied(11, 11, 9, 11);
const BEVEL_LIGHT: Color32 = Color32::from_rgba_premultiplied(22, 20, 17, 22);
const BEVEL_DARK: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 72);

/// One physical pixel, in points.
fn px(p: &Painter) -> f32 {
    1.0 / p.pixels_per_point()
}

/// Snaps a coordinate to the physical pixel grid, so one-pixel lines stay crisp.
fn snap(p: &Painter, v: f32) -> f32 {
    let ppp = p.pixels_per_point();
    (v * ppp).round() / ppp
}

/// A horizontal line cut into the surface: a dark line with a faint light edge under it.
pub fn groove_h(p: &Painter, x: Rangef, y: f32) {
    let (y, d) = (snap(p, y), px(p));
    p.rect_filled(Rect::from_min_max(pos2(x.min, y), pos2(x.max, y + d)), 0, GROOVE_DARK);
    p.rect_filled(Rect::from_min_max(pos2(x.min, y + d), pos2(x.max, y + 2.0 * d)), 0, GROOVE_LIGHT);
}

/// A vertical line cut into the surface (dark on the left, light edge on the right).
pub fn groove_v(p: &Painter, x: f32, y: Rangef) {
    let (x, d) = (snap(p, x), px(p));
    p.rect_filled(Rect::from_min_max(pos2(x, y.min), pos2(x + d, y.max)), 0, GROOVE_DARK);
    p.rect_filled(Rect::from_min_max(pos2(x + d, y.min), pos2(x + 2.0 * d, y.max)), 0, GROOVE_LIGHT);
}

/// Fills `rect` with a vertical gradient.
pub fn gradient_rect(p: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    p.add(gradient_shape(rect, top, bottom));
}

fn gradient_shape(rect: Rect, top: Color32, bottom: Color32) -> egui::Shape {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    egui::Shape::mesh(mesh)
}

/// A raised plate: a soft shadow (`lift` 0..1), a vertical gradient, a light top edge, a
/// dark bottom edge and a dark outline. `opacity` fades the whole plate.
pub fn raised(p: &Painter, rect: Rect, top: Color32, bot: Color32, lift: f32, opacity: f32) {
    p.extend(raised_shapes(p.pixels_per_point(), rect, top, bot, lift, opacity));
}

/// The shapes of [`raised`], for painting under content that is laid out first.
pub fn raised_shapes(ppp: f32, rect: Rect, top: Color32, bot: Color32, lift: f32, opacity: f32) -> Vec<egui::Shape> {
    use egui::Shape;
    let mut out = Vec::new();
    if opacity <= 0.0 {
        return out;
    }
    if lift > 0.0 {
        let a = |v: f32| (v * opacity) as u8;
        out.push(Shape::Rect(Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(a(80.0 * lift)) }.as_shape(rect, 0)));
        let off = (2.0 + 3.0 * lift).round() as i8;
        let blur = (6.0 + 6.0 * lift).round() as u8;
        out.push(Shape::Rect(Shadow { offset: [0, off], blur, spread: 0, color: Color32::from_black_alpha(a(70.0 * lift)) }.as_shape(rect, 0)));
    }
    out.push(gradient_shape(rect, alpha(top, opacity), alpha(bot, opacity)));
    let d = 1.0 / ppp;
    out.push(Shape::rect_filled(Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + d)), 0, alpha(BEVEL_LIGHT, opacity)));
    out.push(Shape::rect_filled(Rect::from_min_max(pos2(rect.left(), rect.bottom() - d), rect.max), 0, alpha(BEVEL_DARK, opacity)));
    out.push(Shape::rect_stroke(rect, 0, Stroke::new(d, alpha(BORDER, opacity)), StrokeKind::Outside));
    out
}

/// A well cut into the surface: darker fill, shadow along the top, faint light bottom edge.
pub fn sunken(p: &Painter, rect: Rect, fill: Color32) {
    p.rect_filled(rect, 0, fill);
    let d = px(p);
    let shade = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 4.0));
    gradient_rect(p, shade, Color32::from_black_alpha(60), Color32::TRANSPARENT);
    p.rect_filled(Rect::from_min_max(pos2(rect.left(), rect.bottom() - d), rect.max), 0, GROOVE_LIGHT);
    p.rect_stroke(rect, 0, Stroke::new(d, BORDER), StrokeKind::Inside);
}

/// Text with a one-pixel dark shadow under it, as if pressed into the surface.
pub fn pressed_text(p: &Painter, pos: egui::Pos2, align: Align2, text: impl ToString, font: egui::FontId, color: Color32) -> Rect {
    let g = p.layout_no_wrap(text.to_string(), font, color);
    let rect = align.anchor_size(pos, g.size());
    pressed_galley(p, rect.min, g, color);
    rect
}

/// Paints a laid-out galley with the pressed-in shadow.
pub fn pressed_galley(p: &Painter, pos: egui::Pos2, g: std::sync::Arc<egui::Galley>, color: Color32) {
    let shadow = Color32::from_black_alpha((128.0 * (color.a() as f32 / 255.0)) as u8);
    p.galley_with_override_text_color(pos + vec2(0.0, 1.0), g.clone(), shadow);
    p.galley(pos, g, color);
}

/// Paints a galley with a soft drop shadow two pixels below it (card titles).
pub fn shadow_galley(p: &Painter, pos: egui::Pos2, g: std::sync::Arc<egui::Galley>, color: Color32) {
    let shadow = Color32::from_black_alpha((64.0 * (color.a() as f32 / 255.0)) as u8);
    p.galley_with_override_text_color(pos + vec2(0.0, 2.0), g.clone(), shadow);
    p.galley(pos, g, color);
}

/// Text with the soft two-pixel drop shadow, anchored like `Painter::text`.
pub fn shadow_text(p: &Painter, pos: egui::Pos2, align: Align2, text: impl ToString, font: egui::FontId, color: Color32) -> Rect {
    let g = p.layout_no_wrap(text.to_string(), font, color);
    let rect = align.anchor_size(pos, g.size());
    shadow_galley(p, rect.min, g, color);
    rect
}

// ---- buttons ------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Secondary,
    Ghost,
    Danger,
    Success,
}

pub struct Btn<'a> {
    text: &'a str,
    icon: Option<char>,
    kind: Kind,
    height: f32,
    min_width: f32,
    enabled: bool,
    font_size: f32,
}

impl<'a> Btn<'a> {
    pub fn new(text: &'a str) -> Self {
        Btn { text, icon: None, kind: Kind::Secondary, height: CONTROL_H, min_width: 0.0, enabled: true, font_size: 14.5 }
    }
    pub fn primary(text: &'a str) -> Self {
        Self::new(text).kind(Kind::Primary)
    }
    pub fn ghost(text: &'a str) -> Self {
        Self::new(text).kind(Kind::Ghost)
    }
    pub fn danger(text: &'a str) -> Self {
        Self::new(text).kind(Kind::Danger)
    }
    pub fn kind(mut self, k: Kind) -> Self {
        self.kind = k;
        self
    }
    pub fn icon(mut self, c: char) -> Self {
        self.icon = Some(c);
        self
    }
    pub fn height(mut self, h: f32) -> Self {
        self.height = h;
        self.font_size = if h >= 42.0 { 16.0 } else if h <= 28.0 { 13.5 } else { 14.5 };
        self
    }
    pub fn min_width(mut self, w: f32) -> Self {
        self.min_width = w;
        self
    }
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }

    pub fn show(mut self, ui: &mut Ui) -> Response {
        if compact() {
            self.height = (self.height * 0.88).round();
        }
        let font = semibold(self.font_size);
        let icon_font = icons(self.font_size - 0.5);
        let pad = if self.text.is_empty() { (self.height - self.font_size) / 2.0 } else { self.height * 0.38 };
        let tw = text_width(ui, self.text, font.clone());
        let iw = self.icon.map(|c| text_width(ui, &c.to_string(), icon_font.clone())).unwrap_or(0.0);
        let gap = if self.icon.is_some() && !self.text.is_empty() { 7.0 } else { 0.0 };
        let content_w = tw + iw + gap;
        let w = if self.text.is_empty() { self.height } else { (content_w + pad * 2.0).max(self.min_width) };
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(vec2(w, self.height), sense);
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let t = hover_t(ui, &resp, false);
        let pressed = self.enabled && resp.is_pointer_button_down_on();
        let fade = if self.enabled { 1.0 } else { 0.45 };
        let p = ui.painter();
        let (accent_top, accent_bot) = accent_fill();
        let plate = match self.kind {
            Kind::Primary => Some((accent_top, accent_bot, on_accent())),
            Kind::Secondary => Some((RAISED_HI, RAISED, TEXT)),
            Kind::Danger => Some((Color32::from_rgb(0x6a, 0x30, 0x20), Color32::from_rgb(0x55, 0x25, 0x18), Color32::from_rgb(0xf2, 0xc9, 0xb6))),
            Kind::Success => Some((Color32::from_rgb(0x6c, 0x74, 0x44), Color32::from_rgb(0x54, 0x5b, 0x31), on_accent())),
            Kind::Ghost => None,
        };
        let fg = match plate {
            Some((top, bot, fg)) => {
                let lit = Color32::from_rgb(0xff, 0xf0, 0xc8);
                let (mut top, mut bot) = (mix(top, lit, 0.07 * t), mix(bot, lit, 0.07 * t));
                if pressed {
                    (top, bot) = (mix(bot, Color32::BLACK, 0.08), mix(top, Color32::BLACK, 0.04));
                }
                raised(p, rect, top, bot, if pressed { 0.0 } else { 0.35 }, fade);
                if pressed {
                    let shade = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 3.0));
                    gradient_rect(p, shade, Color32::from_black_alpha(70), Color32::TRANSPARENT);
                }
                fg
            }
            None => {
                p.rect_filled(rect, 0, alpha(HOVER_WASH, t * fade));
                mix(TEXT_DIM, TEXT, t)
            }
        };
        let fg = alpha(fg, fade);
        let dy = if pressed { 1.0 } else { 0.0 };
        let cy = rect.center().y + dy;
        let mut x = rect.center().x - content_w / 2.0;
        if let Some(c) = self.icon {
            pressed_text(p, pos2(x, cy), Align2::LEFT_CENTER, c, icon_font, fg);
            x += iw + gap;
        }
        if !self.text.is_empty() {
            pressed_text(p, pos2(x, cy), Align2::LEFT_CENTER, self.text, font, fg);
        }
        if self.enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
    }
}

/// A fixed-height row with content on the left and on the right, both centred vertically.
/// Fill the right side first: the left side then gets exactly the width that is left, so
/// the two can never overlap and nothing drifts off the shared centre line.
pub struct Strip<'u> {
    ui: &'u mut Ui,
    rect: Rect,
    right_w: f32,
}

impl<'u> Strip<'u> {
    pub fn new(ui: &'u mut Ui, height: f32) -> Self {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        Strip { ui, rect, right_w: 0.0 }
    }

    pub fn right<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        let r = self.ui.scope_builder(
            egui::UiBuilder::new().max_rect(self.rect).layout(egui::Layout::right_to_left(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                add(ui)
            },
        );
        self.right_w = r.response.rect.width() + 12.0;
        r.inner
    }

    pub fn left<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        let rect = Rect::from_min_max(self.rect.min, pos2((self.rect.right() - self.right_w).max(self.rect.left()), self.rect.bottom()));
        self.ui
            .scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                ui.set_clip_rect(rect.intersect(ui.clip_rect()));
                add(ui)
            })
            .inner
    }

    /// Width the left side gets once the right side is filled.
    pub fn left_width(&self) -> f32 {
        (self.rect.width() - self.right_w).max(0.0)
    }
}

/// Height of a page header (title + subtitle) and of a section header.
pub const PAGE_HEADER_H: f32 = 56.0;
/// Height of buttons, search boxes and dropdowns, so a row of them lines up
/// (compact mode scales all of them to 30).
pub const CONTROL_H: f32 = 34.0;
pub const SECTION_HEADER_H: f32 = 32.0;

/// The button row at the bottom of a dialog: a fixed-height strip, buttons right-aligned
/// and vertically centred (the first one added is the rightmost).
pub fn dialog_buttons<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        add(ui)
    })
    .inner
}

/// Square icon-only button.
pub fn icon_button(ui: &mut Ui, c: char, tooltip: &str) -> Response {
    let r = Btn::ghost("").icon(c).height(30.0).show(ui);
    if tooltip.is_empty() { r } else { r.on_hover_text(tooltip) }
}

// ---- navigation ---------------------------------------------------------------------

/// A sidebar row. The selected one is a raised plate in the accent color.
pub fn nav_item(ui: &mut Ui, ic: char, label: &str, selected: bool, badge: Option<&str>) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), dense(32.0, 28.0)), Sense::click());
    let t = hover_t(ui, &resp, false);
    let s = ui.ctx().animate_bool_with_time(resp.id.with("sel"), selected, 0.16);
    let p = ui.painter();
    if t > 0.0 && s < 1.0 {
        p.rect_filled(rect, 0, alpha(HOVER_WASH, t * (1.0 - s)));
    }
    if s > 0.0 {
        let (top, bot) = accent_fill();
        raised(p, rect, top, bot, 0.25, s);
    }
    let fg = mix(mix(TEXT_SOFT, TEXT, t), TEXT, s);
    let ic_col = mix(INK, Color32::from_rgb(0xe4, 0xda, 0xb9), s);
    pressed_text(p, pos2(rect.left() + 17.0, rect.center().y), Align2::CENTER_CENTER, ic, icons(15.5), ic_col);
    pressed_text(p, pos2(rect.left() + 36.0, rect.center().y), Align2::LEFT_CENTER, label, semibold(dense(15.0, 14.0)), fg);
    if let Some(b) = badge {
        let g = p.layout_no_wrap(b.to_string(), bold(11.5), on_accent());
        let br = Rect::from_center_size(pos2(rect.right() - 10.0 - (g.size().x + 10.0) / 2.0, rect.center().y), vec2(g.size().x + 10.0, 18.0));
        let (top, bot) = accent_fill();
        raised(p, br, top, bot, 0.0, 1.0);
        pressed_galley(p, br.center() - g.size() / 2.0, g, on_accent());
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// A small sidebar heading ("General") followed by a groove that runs to `right`.
pub fn section_heading(ui: &mut Ui, text: &str, right: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    let p = ui.painter();
    let r = heading_label(p, pos2(rect.left() + 8.0, rect.center().y), text);
    if right > r.right() + 20.0 {
        groove_h(p, Rangef::new(r.right() + 10.0, right), rect.center().y + 1.0);
    }
}

/// A sidebar section label: small, spaced-out capitals, anchored at its left-center.
pub fn heading_label(p: &Painter, left_center: egui::Pos2, text: &str) -> Rect {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &text.to_uppercase(),
        0.0,
        egui::TextFormat { font_id: bold(11.5), color: TEXT_FAINT, extra_letter_spacing: 1.1, ..Default::default() },
    );
    let g = p.layout_job(job);
    let r = Align2::LEFT_CENTER.anchor_size(left_center, g.size());
    pressed_galley(p, r.min, g, TEXT_FAINT);
    r
}

/// Underlined tab strip. Returns the clicked index, if any.
pub fn tabs(ui: &mut Ui, id: &str, labels: &[String], current: usize) -> Option<usize> {
    let mut clicked = None;
    let mut rects = Vec::new();
    let font = semibold(15.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (i, l) in labels.iter().enumerate() {
            let w = text_width(ui, l, font.clone()) + 24.0;
            let (rect, resp) = ui.allocate_exact_size(vec2(w, dense(34.0, 30.0)), Sense::click());
            let t = hover_t(ui, &resp, false);
            let sel = i == current;
            let fg = if sel { TEXT } else { mix(TEXT_DIM, TEXT_SOFT, t) };
            if t > 0.0 && !sel {
                ui.painter().rect_filled(rect.shrink2(vec2(0.0, 3.0)), 0, alpha(HOVER_WASH, t));
            }
            pressed_text(ui.painter(), rect.center(), Align2::CENTER_CENTER, l, font.clone(), fg);
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                clicked = Some(i);
            }
            rects.push(rect);
        }
    });
    // Groove first, so the accent underline sits on top of it.
    let full = ui.available_rect_before_wrap();
    let y = rects.first().map(|r| r.bottom()).unwrap_or(full.top());
    groove_h(ui.painter(), full.x_range(), y);
    // Animated underline that slides between tabs.
    if let Some(r) = rects.get(current) {
        let ctx = ui.ctx();
        let id = egui::Id::unique(("tabs-underline", id));
        let x0 = ctx.animate_value_with_time(id.with(0), r.left() + 8.0, 0.18);
        let x1 = ctx.animate_value_with_time(id.with(1), r.right() - 8.0, 0.18);
        ui.painter().rect_filled(Rect::from_min_max(pos2(x0, y - 2.0), pos2(x1, y + 1.0)), 0, accent());
    }
    ui.add_space(10.0);
    clicked
}

// ---- inputs -------------------------------------------------------------------------

/// Square checkbox: a well when off, a raised accent plate with a check mark when on.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.12);
    let h = hover_t(ui, &resp, false);
    let p = ui.painter();
    sunken(p, rect, mix(SUNKEN, RAISED, h * 0.35));
    if t > 0.0 {
        let (top, bot) = accent_fill();
        let lit = Color32::from_rgb(0xff, 0xf0, 0xc8);
        raised(p, rect, mix(top, lit, h * 0.07), mix(bot, lit, h * 0.07), 0.0, t);
        let c = rect.center();
        let pts = vec![c + vec2(-4.6, 0.3), c + vec2(-1.4, 3.5), c + vec2(4.8, -3.3)];
        p.add(egui::Shape::line(pts.iter().map(|q| *q + vec2(0.0, 1.0)).collect(), Stroke::new(2.2, alpha(Color32::from_black_alpha(110), t))));
        p.add(egui::Shape::line(pts, Stroke::new(2.2, alpha(on_accent(), t))));
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Search field with a leading icon: a well cut into the surface. Painted by hand so the
/// icon, hint and text share one vertical center and nothing draws outside its own rect.
pub fn search_box(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let id = ui.make_persistent_id(("search", hint));
    let height = dense(34.0, 30.0);
    let (rect, bg) = ui.allocate_exact_size(vec2(width.min(ui.available_width()), height), Sense::click());
    let focused = ui.memory(|m| m.has_focus(id));
    let h = hover_t(ui, &bg, false);
    let f = ui.ctx().animate_bool_with_time(id.with("focus"), focused, 0.12);
    sunken(ui.painter(), rect, mix(SUNKEN, Color32::from_rgb(0x24, 0x1c, 0x14), h.max(f)));
    if f > 0.0 {
        ui.painter().rect_stroke(rect, 0, Stroke::new(1.0, alpha(accent(), 0.55 * f)), StrokeKind::Inside);
    }
    let icon_x = rect.left() + 15.0;
    ui.painter().text(pos2(icon_x, rect.center().y), Align2::CENTER_CENTER, icon::SEARCH, icons(14.0), mix(TEXT_FAINT, INK, f));

    let clear_w = if text.is_empty() { 0.0 } else { 30.0 };
    let font = regular(14.5);
    let row_h = ui.fonts_mut(|fo| fo.row_height(&font));
    let text_rect = Rect::from_min_max(
        pos2(icon_x + 15.0, rect.center().y - row_h / 2.0),
        pos2(rect.right() - 10.0 - clear_w, rect.center().y + row_h / 2.0),
    );
    let te = egui::TextEdit::singleline(text)
        .id(id)
        .hint_text(egui::RichText::new(hint).color(TEXT_FAINT).font(font.clone()))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .text_color(TEXT)
        .font(font)
        .desired_width(text_rect.width());
    // own child ui, so the layout keeps going from the box edge and not from the text edge
    let r = ui.new_child(egui::UiBuilder::new().max_rect(text_rect)).add_sized(text_rect.size(), te);
    if bg.clicked() {
        r.request_focus();
    }
    if !text.is_empty() {
        let cr = Rect::from_center_size(pos2(rect.right() - 19.0, rect.center().y), vec2(24.0, 24.0));
        let cresp = ui.interact(cr, id.with("clear"), Sense::click());
        let ct = hover_t(ui, &cresp, false);
        ui.painter().rect_filled(cr, 0, alpha(HOVER_WASH, ct * 1.5));
        ui.painter().text(cr.center(), Align2::CENTER_CENTER, icon::CLOSE, icons(10.0), mix(TEXT_FAINT, TEXT, ct));
        if cresp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            text.clear();
            r.request_focus();
        }
    }
    r
}

/// Segmented switch: a well holding the options, the selected one a raised accent plate.
/// Returns the clicked index, if any.
pub fn segmented(ui: &mut Ui, labels: &[&str], selected: usize) -> Option<usize> {
    segmented_w(ui, labels, selected, None)
}

/// [`segmented`], stretched to `width` when given (so it lines up with fields above it).
pub fn segmented_w(ui: &mut Ui, labels: &[&str], selected: usize, width: Option<f32>) -> Option<usize> {
    let font = semibold(14.0);
    let h = dense(30.0, 26.0);
    let natural = labels.iter().map(|l| text_width(ui, l, font.clone())).fold(0.0, f32::max) + 26.0;
    let seg_w = width.map(|w| (w - 4.0) / labels.len().max(1) as f32).unwrap_or(natural);
    let (rect, _) = ui.allocate_exact_size(vec2(seg_w * labels.len() as f32 + 4.0, h), Sense::hover());
    sunken(ui.painter(), rect, SUNKEN);
    let mut clicked = None;
    for (i, l) in labels.iter().enumerate() {
        let seg = Rect::from_min_size(pos2(rect.left() + 2.0 + seg_w * i as f32, rect.top() + 2.0), vec2(seg_w, h - 4.0));
        let resp = ui.interact(seg, ui.make_persistent_id(("segmented", labels, i)), Sense::click());
        let t = hover_t(ui, &resp, false);
        let s = ui.ctx().animate_bool_with_time(resp.id.with("sel"), i == selected, 0.12);
        let p = ui.painter();
        if t > 0.0 && s < 1.0 {
            p.rect_filled(seg, 0, alpha(HOVER_WASH, t * (1.0 - s)));
        }
        if s > 0.0 {
            let (top, bot) = accent_fill();
            raised(p, seg, top, bot, 0.0, s);
        }
        pressed_text(p, seg.center(), Align2::CENTER_CENTER, *l, font.clone(), mix(mix(TEXT_DIM, TEXT, t), on_accent(), s));
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// Filter chip.
pub fn chip(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let font = semibold(13.5);
    let w = text_width(ui, text, font.clone()) + 22.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
    let t = hover_t(ui, &resp, false);
    let s = ui.ctx().animate_bool_with_time(resp.id.with("s"), selected, 0.12);
    let fill = mix(mix(alpha(SUNKEN, 0.6), RAISED, t), alpha(accent(), 0.16), s);
    let stroke = Stroke::new(1.0, mix(mix(BORDER, BORDER_HI, t), alpha(accent(), 0.7), s));
    ui.painter().rect(rect, 0, fill, stroke, StrokeKind::Inside);
    pressed_text(ui.painter(), rect.center(), Align2::CENTER_CENTER, text, font, mix(mix(TEXT_DIM, TEXT, t), accent(), s));
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Small non-interactive label.
pub fn badge(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> Response {
    let font = semibold(12.5);
    let g = ui.painter().layout_no_wrap(text.to_string(), font, fg);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 14.0, 20.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, bg);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, fg);
    resp
}

pub fn tag(ui: &mut Ui, text: &str) -> Response {
    badge(ui, text, TEXT_DIM, RAISED)
}

/// Icon + text inline stat (e.g. downloads).
pub fn stat(ui: &mut Ui, ic: char, text: &str, color: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(egui::RichText::new(ic.to_string()).font(icons(12.5)).color(color));
        ui.label(egui::RichText::new(text).font(regular(13.5)).color(color));
    });
}

// ---- layout helpers -----------------------------------------------------------------

/// A flat panel for grouped content.
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(0)
        .inner_margin(16)
        .shadow(Shadow { offset: [0, 2], blur: 6, spread: 0, color: Color32::from_black_alpha(55) })
}

pub fn section_title(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(bold(17.0)).color(TEXT));
}

pub fn page_title(ui: &mut Ui, title: &str, subtitle: &str) {
    // Nunito's line boxes are tall (1.36 em), so the two lines are pulled together; the
    // header is sized to fit them without clipping the subtitle's descenders.
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.label(egui::RichText::new(title).font(bold(dense(25.0, 22.0))).color(TEXT));
    if !subtitle.is_empty() {
        ui.add_space(-6.0);
        ui.label(egui::RichText::new(subtitle).font(regular(14.0)).color(TEXT_DIM));
    }
}

pub fn dim(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text.into()).color(TEXT_DIM)
}

pub fn faint(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text.into()).color(TEXT_FAINT).font(regular(13.0))
}

pub fn strong(text: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(text.into()).font(semibold(size)).color(TEXT)
}

/// Thin progress bar. `None` = indeterminate (animated).
pub fn progress(ui: &mut Ui, frac: Option<f32>, width: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    progress_at(ui, rect, frac);
}

/// Paints a progress bar into `rect` without allocating space: a well with an accent fill.
pub fn progress_at(ui: &Ui, rect: Rect, frac: Option<f32>) {
    let p = ui.painter();
    p.rect_filled(rect, 0, SUNKEN);
    p.rect_stroke(rect, 0, Stroke::new(1.0, BORDER), StrokeKind::Inside);
    let (top, bot) = accent_fill();
    let (top, bot) = (mix(top, accent(), 0.35), mix(bot, accent(), 0.2));
    match frac {
        Some(f) => {
            let f = ui.ctx().animate_value_with_time(ui.scope_id().with(("prog", rect.min.x as i32, rect.min.y as i32)), f.clamp(0.0, 1.0), 0.25);
            let fill = Rect::from_min_size(rect.min, vec2(rect.width() * f, rect.height()));
            if fill.width() > 0.0 {
                gradient_rect(p, fill, top, bot);
            }
        }
        None => {
            let t = ui.input(|i| i.time) as f32;
            let seg = rect.width() * 0.3;
            let x = rect.left() - seg + ((t * 0.9).fract()) * (rect.width() + seg);
            let fill = Rect::from_min_max(pos2(x.max(rect.left()), rect.top()), pos2((x + seg).min(rect.right()), rect.bottom()));
            if fill.width() > 0.0 {
                gradient_rect(p, fill, top, bot);
            }
            ui.ctx().request_repaint();
        }
    }
}

// ---- images & avatars -------------------------------------------------------------

/// Draws a texture covering `rect` (center-cropped), with a thin dark frame.
pub fn paint_cover(ui: &Ui, rect: Rect, tex: &TextureHandle) {
    paint_image_cover(ui, rect, tex);
    ui.painter().rect_stroke(rect, 0, Stroke::new(1.0, BORDER), StrokeKind::Outside);
}

/// Draws a texture covering `rect` (center-cropped), without a frame.
pub fn paint_image_cover(ui: &Ui, rect: Rect, tex: &TextureHandle) {
    let [w, h] = tex.resolution();
    let (w, h) = (w as f32, h as f32);
    let target = rect.width() / rect.height();
    let src = w / h.max(1.0);
    let uv = if src > target {
        let frac = target / src;
        Rect::from_min_max(pos2(0.5 - frac / 2.0, 0.0), pos2(0.5 + frac / 2.0, 1.0))
    } else {
        let frac = src / target;
        Rect::from_min_max(pos2(0.0, 0.5 - frac / 2.0), pos2(1.0, 0.5 + frac / 2.0))
    };
    egui::Image::from_texture(egui::load::SizedTexture::from_handle(tex)).uv(uv).paint_at(ui, rect);
}

/// Placeholder for an image that hasn't loaded (or doesn't exist).
pub fn paint_placeholder(ui: &Ui, rect: Rect, ic: char) {
    sunken(ui.painter(), rect, SUNKEN);
    let size = (rect.height() * 0.38).clamp(12.0, 30.0);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, ic, icons(size), TEXT_FAINT);
}

pub fn paint_avatar(ui: &Ui, rect: Rect, color: usize, initials: &str) {
    paint_avatar_faded(ui, rect, color, initials, 1.0);
}

/// An instance badge: its custom picture when it has one, else the colored initials.
/// `initials_a` below 1 dims the picture (or fades the initials) for a play symbol on top.
pub fn paint_badge(ui: &Ui, rect: Rect, color: usize, initials: &str, picture: Option<&TextureHandle>, initials_a: f32) {
    let Some(tex) = picture else {
        paint_avatar_faded(ui, rect, color, initials, initials_a);
        return;
    };
    let p = ui.painter();
    egui::Image::from_texture(egui::load::SizedTexture::from_handle(tex)).paint_at(ui, rect);
    p.rect_filled(Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + px(p))), 0, Color32::from_rgba_premultiplied(40, 36, 30, 40));
    if initials_a < 0.99 {
        let (top, _) = theme::AVATARS[color % theme::AVATARS.len()];
        p.rect_filled(rect, 0, alpha(mix(top, Color32::BLACK, 0.35), 0.85 * (1.0 - initials_a)));
    }
    p.rect_stroke(rect, 0, Stroke::new(1.0, BORDER), StrokeKind::Outside);
}

/// The instance badge: a raised square in the instance's color with its initials, at
/// `initials_a` opacity (so a play symbol can cross-fade in on top of it).
pub fn paint_avatar_faded(ui: &Ui, rect: Rect, color: usize, initials: &str, initials_a: f32) {
    let (top, bot) = theme::AVATARS[color % theme::AVATARS.len()];
    let p = ui.painter();
    raised(p, rect, top, bot, 0.0, 1.0);
    // A slightly stronger light edge than plain plates: the badge reads as a little tile.
    p.rect_filled(Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + px(p))), 0, Color32::from_rgba_premultiplied(51, 44, 36, 51));
    if initials_a > 0.01 {
        let size = (rect.height() * 0.43).round();
        let g = p.layout_no_wrap(initials.to_string(), bold(size), Color32::PLACEHOLDER);
        let pos = rect.center() - g.size() / 2.0 + vec2(0.0, 0.5);
        p.galley_with_override_text_color(pos + vec2(0.0, 1.0), g.clone(), alpha(Color32::from_rgba_premultiplied(16, 6, 2, 204), initials_a));
        p.galley_with_override_text_color(pos, g, alpha(Color32::from_rgb(0xf6, 0xe6, 0xc8), initials_a));
    }
}

/// A centered empty-state block.
pub fn empty_state(ui: &mut Ui, ic: char, title: &str, body: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(36.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(60.0), Sense::hover());
        sunken(ui.painter(), rect, SUNKEN);
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, ic, icons(26.0), accent());
        ui.add_space(10.0);
        ui.label(egui::RichText::new(title).font(bold(17.0)).color(TEXT));
        ui.label(dim(body));
        ui.add_space(8.0);
    });
}

/// Lays out text limited to `rows` lines of `max_w`, ending in "…" if it doesn't fit.
pub fn layout_trunc(ui: &Ui, text: &str, font: egui::FontId, color: Color32, max_w: f32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), font, color, max_w);
    job.wrap = egui::text::TextWrapping { max_width: max_w, max_rows: rows, break_anywhere: rows == 1, overflow_character: Some('…') };
    ui.painter().layout_job(job)
}

// ---- dropdowns ----------------------------------------------------------------------

/// A dropdown's closed state: a raised field with the current value and a chevron.
/// Open its popup with [`dropdown_popup`].
pub fn dropdown_field(ui: &mut Ui, id_salt: &str, text: &str, width: f32) -> Response {
    let h = dense(CONTROL_H, 30.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width.min(ui.available_width()), h), Sense::hover());
    let resp = ui.interact(rect, ui.make_persistent_id(("dropdown", id_salt)), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let t = hover_t(ui, &resp, open);
    let lit = Color32::from_rgb(0xff, 0xf0, 0xc8);
    let p = ui.painter();
    raised(p, rect, mix(RAISED_HI, lit, 0.06 * t), mix(RAISED, lit, 0.06 * t), 0.3, 1.0);
    let chev = if open { icon::CHEVRON_UP } else { icon::CHEVRON_DOWN };
    let cr = pressed_text(p, pos2(rect.right() - 13.0, rect.center().y), Align2::RIGHT_CENTER, chev, icons(11.0), mix(INK, TEXT, t));
    let g = {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), semibold(14.0), TEXT);
        job.wrap = egui::text::TextWrapping { max_width: cr.left() - rect.left() - 22.0, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
        p.layout_job(job)
    };
    pressed_galley(p, pos2(rect.left() + 12.0, rect.center().y - g.size().y / 2.0), g, TEXT);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// The popup under a [`dropdown_field`]. `stay_open` keeps it open while clicking inside
/// (multi-select lists); otherwise any click closes it.
pub fn dropdown_popup<R>(field: &Response, stay_open: bool, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let behavior = if stay_open { egui::PopupCloseBehavior::CloseOnClickOutside } else { egui::PopupCloseBehavior::CloseOnClick };
    egui::Popup::from_toggle_button_response(field)
        .close_behavior(behavior)
        .gap(4.0)
        .width(field.rect.width())
        .frame(
            egui::Frame::new()
                .fill(SURFACE_HI)
                .stroke(Stroke::new(1.0, BORDER))
                .inner_margin(4)
                .shadow(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(110) }),
        )
        .show(|ui| {
            ui.set_width(field.rect.width() - 8.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui)
        })
        .map(|r| r.inner)
}

/// A row in a dropdown with a single choice; the chosen one gets a check mark.
pub fn dropdown_option(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let t = hover_t(ui, &resp, false);
    let p = ui.painter();
    p.rect_filled(rect, 0, alpha(HOVER_WASH, t * 1.6));
    let fg = if selected { TEXT } else { mix(TEXT_DIM, TEXT, t) };
    pressed_text(p, pos2(rect.left() + 10.0, rect.center().y), Align2::LEFT_CENTER, label, semibold(14.0), fg);
    if selected {
        p.text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, icon::CHECK, icons(12.0), accent());
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// A row in a multi-select dropdown: a check box, the label and a faint count.
pub fn check_option(ui: &mut Ui, label: &str, count: Option<usize>, checked: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let t = hover_t(ui, &resp, false);
    let p = ui.painter();
    p.rect_filled(rect, 0, alpha(HOVER_WASH, t * 1.6));
    let bx = Rect::from_center_size(pos2(rect.left() + 17.0, rect.center().y), vec2(15.0, 15.0));
    if checked {
        let (top, bot) = accent_fill();
        raised(p, bx, top, bot, 0.0, 1.0);
        let c = bx.center();
        let pts = vec![c + vec2(-3.6, 0.2), c + vec2(-1.0, 2.8), c + vec2(3.8, -2.4)];
        p.add(egui::Shape::line(pts, Stroke::new(1.6, on_accent())));
    } else {
        sunken(p, bx, SUNKEN);
    }
    let fg = if checked { TEXT } else { mix(TEXT_DIM, TEXT, t) };
    let mut right = rect.right() - 8.0;
    if let Some(n) = count {
        let r = p.text(pos2(right, rect.center().y), Align2::RIGHT_CENTER, n.to_string(), regular(12.5), TEXT_FAINT);
        right = r.left() - 8.0;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_string(), semibold(14.0), fg);
    job.wrap = egui::text::TextWrapping { max_width: right - bx.right() - 10.0, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let g = p.layout_job(job);
    pressed_galley(p, pos2(bx.right() + 10.0, rect.center().y - g.size().y / 2.0), g, fg);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}
