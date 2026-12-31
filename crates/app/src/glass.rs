//! What things are made of. The bar at the side is glass, which the system draws itself and which
//! costs the app nothing. Everything else is solid: a page, and cards that lie on it.

use eframe::egui::{Color32, Painter, Rect, Response, Stroke, StrokeKind, Ui};

use crate::theme::colors;

/// What the system gives for the ground of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ground {
    /// Nothing, so the window paints a plain ground itself.
    #[default]
    Solid,
    /// Its own glass, with the desktop shining through.
    Glass,
}

/// Asks the system for glass behind the window. Newer systems have better glass, so the best comes
/// first. The window stays solid when there is none, or when the person asked the system for less
/// transparency.
#[cfg(any(target_os = "macos", windows))]
pub fn lay(window: &impl raw_window_handle::HasWindowHandle) -> Ground {
    if runapart_core::platform::reduce_transparency() {
        return Ground::Solid;
    }
    #[cfg(target_os = "macos")]
    let laid = {
        use window_vibrancy as v;
        let Some(window) = &Behind::of(window) else { return Ground::Solid };
        v::apply_liquid_glass(window, v::LiquidGlassOptions::default()).or_else(|_| {
            let state = v::NSVisualEffectState::Active;
            v::apply_vibrancy(window, v::NSVisualEffectMaterial::UnderWindowBackground, Some(state), None)
        })
    };
    // Acrylic of Windows 11. The older one of Windows 10 makes the window lag, so it stays solid.
    #[cfg(windows)]
    let laid = {
        use raw_window_handle::RawWindowHandle;
        let handle = match window.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get(),
            _ => return Ground::Solid,
        };
        if !runapart_core::platform::has_backdrop() || !runapart_core::platform::clear_ground(handle) {
            return Ground::Solid;
        }
        window_vibrancy::apply_acrylic(window, None)
    };
    if laid.is_ok() { Ground::Glass } else { Ground::Solid }
}

/// The title bar of Windows in the tone of the window below it, so both are one piece as on a Mac.
#[derive(Default)]
pub struct Title {
    #[cfg(windows)]
    window: Option<isize>,
    #[cfg(windows)]
    dark: Option<bool>,
}

impl Title {
    #[cfg(windows)]
    pub fn of(window: &impl raw_window_handle::HasWindowHandle) -> Self {
        let window = match window.window_handle().map(|h| h.as_raw()) {
            Ok(raw_window_handle::RawWindowHandle::Win32(handle)) => Some(handle.hwnd.get()),
            _ => None,
        };
        Self { window, dark: None }
    }

    #[cfg(not(windows))]
    pub fn of<T>(_: &T) -> Self {
        Self::default()
    }

    /// Goes with the theme.
    pub fn follow(&mut self) {
        #[cfg(windows)]
        if let Some(window) = self.window
            && self.dark != Some(colors().dark)
        {
            let (p, part) = (colors(), |c: Color32| [c.r(), c.g(), c.b()]);
            runapart_core::platform::colour_title(window, part(p.base), part(p.ink));
            self.dark = Some(p.dark);
        }
    }
}

/// Stands for the place behind the content of a window, because glass is laid into what it is given.
#[cfg(target_os = "macos")]
struct Behind(raw_window_handle::AppKitWindowHandle);

#[cfg(target_os = "macos")]
impl Behind {
    fn of(window: &impl raw_window_handle::HasWindowHandle) -> Option<Self> {
        let raw_window_handle::RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        let outer = runapart_core::platform::behind_content(handle.ns_view)?;
        Some(Self(raw_window_handle::AppKitWindowHandle::new(outer)))
    }
}

#[cfg(target_os = "macos")]
impl raw_window_handle::HasWindowHandle for Behind {
    fn window_handle(&self) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        // SAFETY: the view belongs to the window that is being set up, which outlives this.
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(self.0.into()) })
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn lay<T>(_: &T) -> Ground {
    Ground::Solid
}

/// The ground of the whole window: glass for the bar at the side, and a solid page beside it that is
/// one step lighter.
pub fn ground(painter: &Painter, rect: Rect, page: Rect, ground: Ground) {
    let p = colors();
    painter.rect_filled(rect, 0, if ground == Ground::Solid { p.base } else { p.window });
    painter.rect_filled(page, 0, p.page);
    painter.vline(page.left(), page.y_range(), Stroke::new(1.0, p.divider));
}

/// Something that lies on the page: a fill and a thin edge.
pub fn sheet(painter: &Painter, rect: Rect, radius: u8, fill: Color32) {
    painter.rect(rect, radius, fill, Stroke::new(1.0, colors().rim), StrokeKind::Inside);
}

/// A card: one step lighter than the page, with a hairline around it. It does not float, so it has no
/// shadow. Under the pointer only the hairline gets stronger.
pub fn card(painter: &Painter, rect: Rect, warm: f32) {
    let p = colors();
    let edge = p.rim.lerp_to_gamma(p.control, 0.5 * warm);
    painter.rect(rect, crate::theme::PANEL_RADIUS, p.card, Stroke::new(1.0, edge), StrokeKind::Inside);
}

/// How far a pointer has settled on a control, from 0 to 1, moving softly.
pub fn warmth(ui: &Ui, response: &Response) -> f32 {
    let on = response.enabled() && (response.hovered() || response.has_focus());
    ui.ctx().animate_bool_with_time(response.id.with("warm"), on, ui.style().animation_time)
}

/// A button's ground. A plain one gets a little darker under the pointer, a full colour stays as it
/// is, so the words on it stay readable. It gives way when pressed.
pub fn raised(ui: &Ui, rect: Rect, response: &Response, fill: Color32, radius: u8) -> Rect {
    let p = colors();
    let warm = warmth(ui, response);
    let rect = if response.is_pointer_button_down_on() { rect.shrink(0.75) } else { rect };
    let full = [p.accent, p.danger].contains(&fill);
    let edge = if full { Stroke::NONE } else { Stroke::new(1.0, p.rim) };
    ui.painter().rect(rect, radius, fill, edge, StrokeKind::Inside);
    if warm > 0.0 && !full {
        ui.painter().rect_filled(rect, radius, p.hover.gamma_multiply(warm));
    }
    rect
}
