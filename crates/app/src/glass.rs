//! What things are made of. The bar at the side is glass, which the system draws itself and which
//! costs the app nothing. Everything else is solid: a page, and cards that lie on it.

use eframe::egui::{Color32, CornerRadius, Painter, Rect, Response, Shadow, Stroke, StrokeKind, Ui};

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

/// The ground of the whole window: glass for the bar at the side, and a solid page beside it. Both
/// have one tone, so only the cards stand out.
pub fn ground(painter: &Painter, rect: Rect, page: Rect, ground: Ground) {
    let p = colors();
    painter.rect_filled(rect, 0, if ground == Ground::Solid { p.base } else { p.window });
    painter.rect_filled(page, 0, p.page);
    if ground == Ground::Glass {
        painter.vline(page.left(), page.y_range(), Stroke::new(1.0, p.rim));
    }
}

/// Something that lies on the page: a fill and a thin edge.
pub fn sheet(painter: &Painter, rect: Rect, radius: u8, fill: Color32) {
    painter.rect(rect, radius, fill, Stroke::new(1.0, colors().rim), StrokeKind::Inside);
}

fn shade(painter: &Painter, rect: Rect, radius: u8, down: f32, blur: f32, alpha: f32) {
    let color = Color32::from_black_alpha(alpha as u8);
    let shadow = Shadow { offset: [0, down.round() as i8], blur: blur.round() as u8, spread: 0, color };
    painter.add(shadow.as_shape(rect, CornerRadius::same(radius)));
}

/// How far a card comes up towards the pointer.
pub fn lift(rect: Rect, warm: f32) -> Rect {
    rect.translate(eframe::egui::vec2(0.0, -2.0 * warm))
}

/// A card. Two shadows, as in daylight: a sharp one where it touches the page, and a wide soft one
/// that grows when the card comes up.
pub fn card(painter: &Painter, rect: Rect, warm: f32) {
    let p = colors();
    let radius = crate::theme::PANEL_RADIUS;
    let (touch, air) = if p.dark { (90.0, 50.0 + 80.0 * warm) } else { (18.0, 9.0 + 20.0 * warm) };
    shade(painter, rect, radius, 1.0, 3.0, touch);
    shade(painter, rect, radius, 4.0 + 8.0 * warm, 16.0 + 18.0 * warm, air);
    let edge = if p.dark { p.rim.lerp_to_gamma(p.control, 0.35 * warm) } else { Color32::from_black_alpha(14) };
    painter.rect(rect, radius, p.card, Stroke::new(1.0, edge), StrokeKind::Inside);
}

/// What an icon throws on the card below it, in its own colour.
pub fn under_icon(painter: &Painter, icon: Rect, tone: Color32, warm: f32) {
    let strength = if colors().dark { 0.38 } else { 0.30 } + 0.12 * warm;
    let shadow = Shadow {
        offset: [0, (4.0 + 2.0 * warm).round() as i8],
        blur: (12.0 + 4.0 * warm).round() as u8,
        spread: 0,
        color: tone.gamma_multiply(strength),
    };
    let radius = (icon.width() * 0.24) as u8;
    painter.add(shadow.as_shape(icon.shrink(icon.width() * 0.09), CornerRadius::same(radius)));
}

/// The colour of a picture: its strong parts count more than white, black and grey ones.
pub fn tone(rgba: &[u8]) -> Color32 {
    let mut sum = [0.0_f32; 4];
    for pixel in rgba.as_chunks::<4>().0 {
        let part = [0, 1, 2].map(|n| f32::from(pixel[n]));
        let (most, least) = (part[0].max(part[1]).max(part[2]), part[0].min(part[1]).min(part[2]));
        let weight = f32::from(pixel[3]) / 255.0 * (0.04 + (most - least) / 255.0);
        (0..3).for_each(|n| sum[n] += part[n] * weight);
        sum[3] += weight;
    }
    let [r, g, b, all] = sum;
    if all <= 0.0 { Color32::BLACK } else { Color32::from_rgb((r / all) as u8, (g / all) as u8, (b / all) as u8) }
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
    if !p.dark {
        shade(ui.painter(), rect, radius, 1.0, 2.0, 12.0);
    }
    ui.painter().rect(rect, radius, fill, edge, StrokeKind::Inside);
    if warm > 0.0 && !full {
        ui.painter().rect_filled(rect, radius, p.hover.gamma_multiply(warm));
    }
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tone_of_an_icon_is_that_of_its_strong_parts() {
        let white = [255, 255, 255, 255].repeat(90);
        let orange = [230, 110, 60, 255].repeat(10);
        let [r, g, b, _] = tone(&[white, orange].concat()).to_array();
        assert!(r > 220 && g < 180 && b < 160, "{r} {g} {b}");
        assert_eq!(tone(&[0; 16]), Color32::BLACK, "nothing to see");
    }
}
