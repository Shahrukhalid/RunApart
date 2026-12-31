//! Glass. The blur and the colours behind it come from the system, which draws them itself and
//! costs the app nothing. This file asks for them, and paints what lies on top: thin veils, a
//! bright upper edge and a trace of light.

use eframe::egui::{Color32, CornerRadius, Mesh, Painter, Rect, Response, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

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

/// The ground of the whole window.
pub fn ground(painter: &Painter, rect: Rect, ground: Ground) {
    let p = colors();
    if ground == Ground::Solid {
        painter.rect_filled(rect, 0, p.base);
    }
    painter.rect_filled(rect, 0, p.window);
}

/// A sheet of glass: a veil, light that falls on its upper part, and an edge that catches it.
pub fn sheet(painter: &Painter, rect: Rect, radius: u8, fill: Color32) {
    let p = colors();
    painter.rect_filled(rect, radius, fill);
    painter.add(Shape::mesh(light(rect, f32::from(radius), if p.dark { 0.055 } else { 0.22 })));
    edge(painter, rect, radius);
}

/// The thin line around a piece of glass, bright at the top and hardly there at the bottom.
pub fn edge(painter: &Painter, rect: Rect, radius: u8) {
    let p = colors();
    painter.rect_stroke(rect, radius, Stroke::new(1.0, p.rim), StrokeKind::Inside);
    let line = Stroke::new(1.0, p.shine);
    // In steps, because a line has one colour.
    let steps = 6;
    let height = (rect.height() * 0.5).min(56.0);
    for step in 0..steps {
        let part = |n: usize| rect.top() + height * n as f32 / steps as f32;
        let clip = Rect::from_min_max(pos2(rect.left() - 1.0, part(step)), pos2(rect.right() + 1.0, part(step + 1)));
        let fade = 1.0 - (step as f32 + 0.5) / steps as f32;
        let line = Stroke::new(line.width, line.color.gamma_multiply(fade * fade));
        painter.with_clip_rect(clip.intersect(painter.clip_rect())).rect_stroke(rect, radius, line, StrokeKind::Inside);
    }
}

/// Light that gets weaker downwards. Starts below the round corners, where a mesh would stick out.
fn light(rect: Rect, radius: f32, strength: f32) -> Mesh {
    let inner = Rect::from_min_max(
        rect.min + vec2(1.0, 1.0),
        pos2(rect.right() - 1.0, rect.top() + (rect.height() * 0.45).min(180.0)),
    );
    let mut mesh = Mesh::default();
    if inner.height() < 4.0 {
        return mesh;
    }
    let color = |t: f32| Color32::WHITE.gamma_multiply(strength * (1.0 - t).powi(2));
    // Rows of points that follow the round corners.
    let rows = 14;
    for n in 0..=rows {
        // Closer together at the top, where the corner bends.
        let t = (n as f32 / rows as f32).powf(1.7);
        let y = inner.top() + inner.height() * t;
        let deep = (radius - (y - rect.top())).max(0.0);
        let side = radius - (radius * radius - deep * deep).max(0.0).sqrt();
        mesh.colored_vertex(pos2(inner.left() + side, y), color(t));
        mesh.colored_vertex(pos2(inner.right() - side, y), color(t));
        if n > 0 {
            let at = 2 * n as u32;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at, at + 1);
        }
    }
    mesh
}

/// How far a pointer has settled on a control, from 0 to 1, moving softly.
pub fn warmth(ui: &Ui, response: &Response) -> f32 {
    let on = response.enabled() && (response.hovered() || response.has_focus());
    ui.ctx().animate_bool_with_time(response.id.with("warm"), on, ui.style().animation_time)
}

/// A button's ground. Glass gets brighter under the pointer, a full colour stays as it is, so the
/// words on it stay readable. It gives way a little when pressed.
pub fn pill(ui: &Ui, rect: Rect, response: &Response, fill: Color32, radius: u8) -> Rect {
    let p = colors();
    let warm = warmth(ui, response);
    let rect = if response.is_pointer_button_down_on() { rect.shrink(1.0) } else { rect };
    if !p.dark && response.enabled() {
        // A soft shadow lifts it off the glass in the light theme.
        let shadow = eframe::egui::Shadow { offset: [0, 2], blur: 8, spread: 0, color: Color32::from_black_alpha(18) };
        ui.painter().add(shadow.as_shape(rect, CornerRadius::same(radius)));
    }
    ui.painter().rect_filled(rect, radius, fill);
    if warm > 0.0 && ![p.accent, p.danger].contains(&fill) {
        ui.painter().rect_filled(rect, radius, p.hover.gamma_multiply(warm));
    }
    edge(ui.painter(), rect, radius);
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The light has to stay inside the round corners at every size.
    #[test]
    fn nothing_sticks_out_of_the_corners() {
        for (w, h, radius) in [(300.0, 500.0, 20.0), (60.0, 60.0, 14.0), (200.0, 36.0, 18.0), (42.0, 42.0, 11.0)] {
            let rect = Rect::from_min_size(pos2(5.0, 5.0), vec2(w, h));
            for v in &light(rect, radius, 0.2).vertices {
                let core = rect.shrink(radius);
                let away = v.pos - core.clamp(v.pos);
                assert!(away.length() <= radius + 0.01, "{w}x{h}: {:?}", v.pos);
            }
        }
    }
}
