//! The RunApart mark: two windows with a clear gap between them.

use eframe::egui::{self, Color32, CornerRadius, Rect, Sense, Ui, Vec2, pos2, vec2};

const BACK: Color32 = Color32::from_rgb(0x15, 0x22, 0x2E);
const LEFT: Color32 = Color32::from_rgb(0x5B, 0x9B, 0xF3);
const RIGHT: Color32 = Color32::from_rgb(0xF2, 0xB1, 0x4C);

pub fn draw(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(rect.min + vec2(x, y) * size, vec2(w, h) * size);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same((size * 0.23) as u8), BACK);
    let radius = CornerRadius::same((size * 0.07).max(1.0) as u8);
    painter.rect_filled(at(0.17, 0.21, 0.29, 0.46), radius, LEFT);
    painter.rect_filled(at(0.54, 0.33, 0.29, 0.46), radius, RIGHT);
}

/// The same mark as pixels, for the window, the tray and the packaged app icon.
pub fn pixels(size: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    let s = size as f32;
    let inside = |x: f32, y: f32, r: Rect, radius: f32| -> f32 {
        // Signed distance to a rounded rectangle, turned into a soft edge one pixel wide.
        let half = r.size() / 2.0 - Vec2::splat(radius);
        let d = (pos2(x, y) - r.center()).abs() - half;
        let outside = vec2(d.x.max(0.0), d.y.max(0.0)).length() + d.x.max(d.y).min(0.0) - radius;
        (0.5 - outside * s).clamp(0.0, 1.0)
    };
    let shape = |x, y, w, h| Rect::from_min_size(pos2(x, y), vec2(w, h));
    // Room around the tile, as both systems expect.
    let layers = [
        (shape(0.06, 0.06, 0.88, 0.88), 0.20, BACK),
        (shape(0.21, 0.245, 0.255, 0.405), 0.055, LEFT),
        (shape(0.535, 0.35, 0.255, 0.405), 0.055, RIGHT),
    ];
    for py in 0..size {
        for px in 0..size {
            let (x, y) = ((px as f32 + 0.5) / s, (py as f32 + 0.5) / s);
            let mut pixel = [0.0f32; 4];
            for (rect, radius, color) in layers {
                let a = inside(x, y, rect, radius);
                for (value, c) in pixel.iter_mut().zip([color.r(), color.g(), color.b()]) {
                    *value = *value * (1.0 - a) + f32::from(c) * a;
                }
                pixel[3] = pixel[3].max(a * 255.0);
            }
            // Edge pixels carry straight colour, not colour darkened by transparency.
            if pixel[3] > 0.0 && pixel[3] < 255.0 {
                pixel[..3].copy_from_slice(&[f32::from(BACK.r()), f32::from(BACK.g()), f32::from(BACK.b())]);
            }
            out.extend(pixel.map(|v| v.round() as u8));
        }
    }
    out
}

pub fn window_icon() -> egui::IconData {
    egui::IconData { rgba: pixels(256), width: 256, height: 256 }
}
