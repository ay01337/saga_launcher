//! The launcher draws its own title bar (no native frame), so this module provides the
//! title bar, edge resizing, and hiding to the system tray.

use crate::theme::{self, *};
use egui::emath::GuiRounding as _;
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, ViewportCommand, pos2, vec2};

#[derive(PartialEq)]
pub enum TitleAction {
    None,
    Close,
    /// The "Update available" button was clicked.
    Update,
}

/// Height of the custom title bar.
pub fn title_height() -> f32 {
    dense(32.0, 28.0)
}

/// Width of the sidebar, including the groove on its right edge.
pub const SIDEBAR_W: f32 = 221.0;

const GLYPH: Color32 = Color32::from_rgb(0xa2, 0x93, 0x78);

/// Draws the title bar: drag to move, double-click to maximize, and the window controls.
/// `update` is the label of an "Update available" button shown in the middle.
pub fn title_bar(ui: &mut Ui, update: Option<&str>) -> TitleAction {
    let ctx = ui.ctx().clone();
    let rect = ui.max_rect();
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

    // Drag area first, so the buttons drawn later take the clicks.
    let drag = ui.interact(rect, egui::Id::unique("titlebar-drag"), Sense::click_and_drag());
    if drag.drag_started_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if drag.double_clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }

    let p = ui.painter();
    // A whisper of light from above, a dark edge below, and the sidebar's groove running up.
    let top_light = Rect::from_min_max(rect.min, pos2(rect.right(), rect.center().y));
    crate::widgets::gradient_rect(p, top_light, Color32::from_rgba_premultiplied(8, 7, 5, 8), Color32::TRANSPARENT);
    p.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, GROOVE_DARK));
    crate::widgets::groove_v(p, rect.left() + SIDEBAR_W - 2.0, rect.y_range());

    let cy = rect.center().y;
    let brand = theme::brand(&ctx);
    let icon_s = 16.0;
    let ir = Rect::from_min_size(pos2(rect.left() + 10.0, cy - icon_s / 2.0), vec2(icon_s, icon_s));
    egui::Image::from_texture(egui::load::SizedTexture::from_handle(&brand.icon)).paint_at(ui, ir);
    crate::widgets::pressed_text(p, pos2(ir.right() + 8.0, cy), Align2::LEFT_CENTER, "Saga Launcher", semibold(13.5), Color32::from_rgb(0xcd, 0xbf, 0xa2));

    // Window controls: three small raised plates.
    let (bw, bh, gap) = (dense(28.0, 26.0), dense(22.0, 20.0), 4.0);
    let mut action = TitleAction::None;

    // A newer release: a green plate centred over the content area.
    if let Some(label) = update {
        let font = semibold(12.5);
        let g = ui.painter().layout_no_wrap(label.to_string(), font, TEXT);
        let w = g.size().x + 42.0;
        let mid = (rect.left() + SIDEBAR_W + rect.right()) / 2.0;
        let r = Rect::from_center_size(pos2(mid, cy), vec2(w.round(), bh)).round_to_pixels(ctx.pixels_per_point());
        let resp = ui.interact(r, egui::Id::unique("launcher-update"), Sense::click());
        let t = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
        let (top, bot) = theme::accent_fill();
        let lit = Color32::from_rgb(0xff, 0xf0, 0xc8);
        let p = ui.painter();
        crate::widgets::raised(p, r, mix(top, lit, 0.1 * t), mix(bot, lit, 0.1 * t), 0.0, 1.0);
        p.text(pos2(r.left() + 13.0, cy), Align2::CENTER_CENTER, icon::DOWNLOAD, icons(11.0), TEXT);
        crate::widgets::pressed_galley(p, pos2(r.left() + 26.0, cy - g.size().y / 2.0), g, TEXT);
        if resp.on_hover_text_at_pointer("Open the download page").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            action = TitleAction::Update;
        }
    }
    for i in 0..3 {
        let x = rect.right() - 6.0 - bw - (2 - i) as f32 * (bw + gap);
        let seg = Rect::from_min_size(pos2(x, cy - bh / 2.0), vec2(bw, bh));
        let resp = ui.interact(seg, egui::Id::unique(("winctl", i)), Sense::click());
        let t = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
        let (top, bot) = if i == 2 {
            (
                mix(Color32::from_rgb(0x2c, 0x22, 0x19), Color32::from_rgb(0x8a, 0x36, 0x22), t),
                mix(Color32::from_rgb(0x25, 0x1c, 0x14), Color32::from_rgb(0x6e, 0x2a, 0x1a), t),
            )
        } else {
            (
                mix(Color32::from_rgb(0x2c, 0x22, 0x19), Color32::from_rgb(0x37, 0x2b, 0x20), t),
                mix(Color32::from_rgb(0x25, 0x1c, 0x14), Color32::from_rgb(0x2e, 0x23, 0x19), t),
            )
        };
        let p = ui.painter();
        crate::widgets::raised(p, seg, top, bot, 0.0, 1.0);
        let col = if i == 2 { mix(GLYPH, TEXT, t) } else { mix(GLYPH, Color32::from_rgb(0xcd, 0xbf, 0xa2), t) };
        let c = seg.center();
        let s = Stroke::new(1.3, col);
        match i {
            0 => {
                p.hline(c.x - 3.5..=c.x + 3.5, c.y + 0.5, s);
            }
            1 if maximized => {
                // Restore: two overlapping squares.
                p.rect_stroke(Rect::from_center_size(c + vec2(-1.0, 1.0), vec2(6.0, 6.0)), 0, s, egui::StrokeKind::Middle);
                p.line_segment([c + vec2(-2.0, -3.0), c + vec2(3.0, -3.0)], s);
                p.line_segment([c + vec2(3.0, -3.0), c + vec2(3.0, 2.0)], s);
            }
            1 => {
                p.rect_stroke(Rect::from_center_size(c, vec2(7.0, 7.0)), 0, s, egui::StrokeKind::Middle);
            }
            _ => {
                p.line_segment([c + vec2(-3.5, -3.5), c + vec2(3.5, 3.5)], s);
                p.line_segment([c + vec2(3.5, -3.5), c + vec2(-3.5, 3.5)], s);
            }
        }
        let tip = ["Minimize", if maximized { "Restore" } else { "Maximize" }, "Close"][i];
        if resp.on_hover_text_at_pointer(tip).clicked() {
            match i {
                0 => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                1 => ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized)),
                _ => action = TitleAction::Close,
            }
        }
    }
    action
}

/// Lets the borderless window be resized from its edges. Call after drawing everything,
/// so the resize cursor wins over widget cursors.
pub fn resize_edges(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let Some(dir) = edge_at(ctx.content_rect(), pos, 5.0) else { return };
    use egui::{CursorIcon as C, ResizeDirection as D};
    ctx.set_cursor_icon(match dir {
        D::North | D::South => C::ResizeVertical,
        D::East | D::West => C::ResizeHorizontal,
        D::NorthWest | D::SouthEast => C::ResizeNwSe,
        D::NorthEast | D::SouthWest => C::ResizeNeSw,
    });
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}

fn edge_at(r: Rect, p: Pos2, m: f32) -> Option<egui::ResizeDirection> {
    use egui::ResizeDirection as D;
    let corner = m * 2.5;
    let (l, rt, t, b) = (p.x < r.left() + m, p.x > r.right() - m, p.y < r.top() + m, p.y > r.bottom() - m);
    let (lc, rc, tc, bc) = (p.x < r.left() + corner, p.x > r.right() - corner, p.y < r.top() + corner, p.y > r.bottom() - corner);
    Some(match () {
        _ if (t && lc) || (l && tc) => D::NorthWest,
        _ if (t && rc) || (rt && tc) => D::NorthEast,
        _ if (b && lc) || (l && bc) => D::SouthWest,
        _ if (b && rc) || (rt && bc) => D::SouthEast,
        _ if t => D::North,
        _ if b => D::South,
        _ if l => D::West,
        _ if rt => D::East,
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------
// Native window handle, rounded corners and the tray

#[cfg(windows)]
mod native {
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_HIDE, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow, WM_CLOSE};

    static HWND: AtomicIsize = AtomicIsize::new(0);
    static QUIT: AtomicBool = AtomicBool::new(false);

    fn hwnd() -> Option<windows_sys::Win32::Foundation::HWND> {
        let h = HWND.load(Ordering::Relaxed);
        (h != 0).then_some(h as _)
    }

    pub fn init(frame: &eframe::Frame) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
        let Ok(handle) = frame.window_handle() else { return };
        let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
        HWND.store(h.hwnd.get(), Ordering::Relaxed);
        let hwnd = h.hwnd.get() as windows_sys::Win32::Foundation::HWND;
        let round: i32 = 1; // DWMWCP_DONOTROUND: square window corners
        let dark: i32 = 1;
        let border = {
            let c = crate::theme::BORDER;
            (c.r() as u32) | ((c.g() as u32) << 8) | ((c.b() as u32) << 16)
        };
        unsafe {
            // DWMWA_USE_IMMERSIVE_DARK_MODE = 20, DWMWA_WINDOW_CORNER_PREFERENCE = 33,
            // DWMWA_BORDER_COLOR = 34
            DwmSetWindowAttribute(hwnd, 20, &dark as *const _ as *const _, 4);
            DwmSetWindowAttribute(hwnd, 33, &round as *const _ as *const _, 4);
            DwmSetWindowAttribute(hwnd, 34, &border as *const _ as *const _, 4);
        }
    }

    pub fn hide() {
        if let Some(h) = hwnd() {
            unsafe { ShowWindow(h, SW_HIDE) };
        }
    }

    pub fn show() {
        if let Some(h) = hwnd() {
            unsafe {
                ShowWindow(h, SW_SHOW);
                ShowWindow(h, SW_RESTORE);
                SetForegroundWindow(h);
            }
        }
    }

    pub fn quit_requested() -> bool {
        QUIT.load(Ordering::Relaxed)
    }

    /// Quits from the tray: shows the window again (so the app processes the close) and
    /// asks it to close.
    pub fn request_quit() {
        QUIT.store(true, Ordering::Relaxed);
        show();
        if let Some(h) = hwnd() {
            unsafe { PostMessageW(h, WM_CLOSE, 0, 0) };
        }
    }

    pub struct Tray {
        _icon: tray_icon::TrayIcon,
    }

    pub fn create_tray(ctx: &egui::Context) -> Option<Tray> {
        use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
        use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
        let data = crate::theme::app_icon();
        let icon = tray_icon::Icon::from_rgba(data.rgba, data.width, data.height).ok()?;
        let menu = Menu::new();
        let open = MenuItem::new("Open Saga Launcher", true, None);
        let quit = MenuItem::new("Quit", true, None);
        menu.append(&open).ok()?;
        menu.append(&PredefinedMenuItem::separator()).ok()?;
        menu.append(&quit).ok()?;
        let (open_id, quit_id) = (open.id().clone(), quit.id().clone());
        let c = ctx.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if e.id == open_id {
                show();
                c.request_repaint();
            } else if e.id == quit_id {
                request_quit();
                c.request_repaint();
            }
        })));
        let c = ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            let open = matches!(
                e,
                TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }
                    | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. }
            );
            if open {
                show();
                c.request_repaint();
            }
        }));
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("Saga Launcher")
            .with_icon(icon)
            .build()
            .ok()?;
        Some(Tray { _icon: icon })
    }
}

#[cfg(not(windows))]
mod native {
    pub fn init(_frame: &eframe::Frame) {}
    pub fn hide() {}
    pub fn show() {}
    pub fn quit_requested() -> bool {
        false
    }
    pub struct Tray;
    pub fn create_tray(_ctx: &egui::Context) -> Option<Tray> {
        None
    }
}

pub use native::{Tray, create_tray, hide, init, quit_requested};
#[allow(unused_imports)]
pub use native::show;
