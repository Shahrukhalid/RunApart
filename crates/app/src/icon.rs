//! The RunApart mark: one window, cut in two, with both halves standing apart.

use eframe::egui::{self, Color32, CornerRadius, Rect, Sense, Ui, Vec2, pos2, vec2};
use runapart_core::icon_file::Picture;

const TILE: Color32 = Color32::from_rgb(0x65, 0x43, 0xD8);
const NEAR: Color32 = Color32::WHITE;
const FAR: Color32 = Color32::from_rgb(0xC9, 0xBC, 0xFF);

/// Halves as parts of the tile: position, size, and corner radii (outer corners round, cut
/// corners sharp, so the two read as pieces of one shape).
const HALVES: [(Rect, [f32; 4], Color32); 2] = [
    (Rect { min: pos2(0.215, 0.20), max: pos2(0.470, 0.70) }, [0.13, 0.025, 0.025, 0.13], NEAR),
    (Rect { min: pos2(0.530, 0.30), max: pos2(0.785, 0.80) }, [0.025, 0.13, 0.13, 0.025], FAR),
];

/// The mark of Nexonic Technologies: a hexagon with an N, in the measures of the original.
pub fn company(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let at = |x: f32, y: f32| rect.min + vec2(x - 5.0, y - 5.0) * (size / 260.0);
    // Darker at the upper left, lighter at the lower right.
    let shade = |x: f32, y: f32| {
        let t = ((x + y) / 540.0).clamp(0.0, 1.0);
        let mix = |a: f32, b: f32| (a + (b - a) * t).round() as u8;
        Color32::from_rgb(mix(80.0, 138.0), mix(70.0, 94.0), mix(228.0, 247.0))
    };
    let corners = [(135.0, 9.0), (243.0, 72.0), (243.0, 198.0), (135.0, 260.0), (27.0, 198.0), (27.0, 72.0)];
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(at(135.0, 135.0), shade(135.0, 135.0));
    for (x, y) in corners {
        mesh.colored_vertex(at(x, y), shade(x, y));
    }
    (0..6).for_each(|n| mesh.add_triangle(0, 1 + n, 1 + (n + 1) % 6));
    ui.painter().add(mesh);
    // A thin line of the same colours makes the edge smooth.
    for n in 0..6 {
        let ((ax, ay), (bx, by)) = (corners[n], corners[(n + 1) % 6]);
        let colour = shade((ax + bx) / 2.0, (ay + by) / 2.0);
        ui.painter().line_segment([at(ax, ay), at(bx, by)], egui::Stroke::new(1.0, colour));
    }
    let bar = |points: Vec<(f32, f32)>| {
        let points = points.into_iter().map(|(x, y)| at(x, y)).collect();
        egui::Shape::convex_polygon(points, Color32::WHITE, egui::Stroke::NONE)
    };
    ui.painter().add(bar(vec![(90.0, 74.0), (111.0, 74.0), (111.0, 188.0), (90.0, 188.0)]));
    ui.painter().add(bar(vec![(158.0, 74.0), (179.0, 74.0), (179.0, 188.0), (158.0, 188.0)]));
    ui.painter().add(bar(vec![(90.0, 74.0), (112.0, 74.0), (179.0, 188.0), (157.0, 188.0)]));
}

pub fn draw(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same((size * 0.24) as u8), TILE);
    for (part, [nw, ne, se, sw], color) in HALVES {
        let place = Rect::from_min_max(rect.min + part.min.to_vec2() * size, rect.min + part.max.to_vec2() * size);
        let r = |v: f32| (v * size).round() as u8;
        ui.painter().rect_filled(place, CornerRadius { nw: r(nw), ne: r(ne), se: r(se), sw: r(sw) }, color);
    }
}

/// The mark in the window: a tile of glass, with both halves in the colour of the words.
pub fn draw_on_glass(ui: &mut Ui, size: f32) {
    let p = crate::theme::colors();
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    crate::glass::sheet(ui.painter(), rect, (size * 0.32) as u8, p.button);
    for (n, (part, [nw, ne, se, sw], _)) in HALVES.into_iter().enumerate() {
        let place = Rect::from_min_max(rect.min + part.min.to_vec2() * size, rect.min + part.max.to_vec2() * size);
        let r = |v: f32| (v * size).round() as u8;
        let ink = if n == 0 { p.ink } else { p.ink.gamma_multiply(0.72) };
        ui.painter().rect_filled(place, CornerRadius { nw: r(nw), ne: r(ne), se: r(se), sw: r(sw) }, ink);
    }
}

/// Saves what the window showed.
pub fn save_png(path: &std::path::Path, size: [usize; 2], pixels: &[Color32]) -> std::io::Result<()> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, size[0] as u32, size[1] as u32);
    encoder.set_color(png::ColorType::Rgba);
    let bytes: Vec<u8> = pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    encoder.write_header()?.write_image_data(&bytes)?;
    Ok(())
}

/// The same mark as pixels, for the window, the tray and the packaged app icon.
pub fn pixels(size: u32) -> Vec<u8> {
    let s = size as f32;
    // Small icons fill their square; large ones keep the usual room around the tile.
    let inset = if size <= 32 { 0.02 } else { 0.085 };
    let side = 1.0 - 2.0 * inset;
    let place = |r: Rect| {
        Rect::from_min_max(pos2(inset, inset) + r.min.to_vec2() * side, pos2(inset, inset) + r.max.to_vec2() * side)
    };
    let mut layers = vec![(place(Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))), [0.235 * side; 4], TILE)];
    layers.extend(HALVES.map(|(r, radii, color)| (place(r), radii.map(|v| v * side), color)));

    let cover = |x: f32, y: f32, r: Rect, [nw, ne, se, sw]: [f32; 4]| -> f32 {
        let c = r.center();
        let radius = match (x < c.x, y < c.y) {
            (true, true) => nw,
            (false, true) => ne,
            (false, false) => se,
            (true, false) => sw,
        };
        // Signed distance to the rounded rectangle, turned into an edge one pixel wide.
        let d = (pos2(x, y) - c).abs() - r.size() / 2.0 + Vec2::splat(radius);
        let distance = vec2(d.x.max(0.0), d.y.max(0.0)).length() + d.x.max(d.y).min(0.0) - radius;
        (0.5 - distance * s).clamp(0.0, 1.0)
    };
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let (x, y) = ((px as f32 + 0.5) / s, (py as f32 + 0.5) / s);
            let mut color = [TILE.r(), TILE.g(), TILE.b()].map(f32::from);
            for (rect, radii, tint) in &layers[1..] {
                let a = cover(x, y, *rect, *radii);
                for (value, c) in color.iter_mut().zip([tint.r(), tint.g(), tint.b()]) {
                    *value = *value * (1.0 - a) + f32::from(c) * a;
                }
            }
            let alpha = cover(x, y, layers[0].0, layers[0].1);
            out.extend(color.map(|v| v.round() as u8));
            out.push((alpha * 255.0).round() as u8);
        }
    }
    out
}

/// Many icons on Windows are a bare symbol, some of them nearly black or white, and get lost on
/// glass. Those are put on a white tile, as they are on a Mac. Icons that are a tile already stay,
/// also with the free edge that Macs leave around them.
pub fn on_tile(icon: Picture) -> Picture {
    let Picture { width, height, rgba } = &icon;
    let solid = |x: usize, y: usize| rgba[(y * width + x) * 4 + 3] > 200;
    let dots = || (0..*height).flat_map(|y| (0..*width).map(move |x| (x, y))).filter(|(x, y)| solid(*x, *y));
    let (left, right) = dots().fold((*width, 0), |(low, high), (x, _)| (low.min(x), high.max(x + 1)));
    let (top, bottom) = dots().fold((*height, 0), |(low, high), (_, y)| (low.min(y), high.max(y + 1)));
    let around = right.saturating_sub(left) * bottom.saturating_sub(top);
    if width != height || around == 0 || dots().count() * 100 > around * 86 {
        return icon;
    }
    let side = width * 4 / 3;
    let (edge, half, radius) = ((side - width) / 2, side as f32 / 2.0, side as f32 * 0.235);
    let mut out = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            let from = |v: usize| (v as f32 + 0.5 - half).abs() - half + radius;
            let away = vec2(from(x).max(0.0), from(y).max(0.0)).length() - radius;
            let tile = (0.5 - away).clamp(0.0, 1.0);
            let inside = (edge..edge + width).contains(&x) && (edge..edge + width).contains(&y);
            let dot = if inside { &rgba[((y - edge) * width + x - edge) * 4..][..4] } else { &[0; 4] };
            let cover = f32::from(dot[3]) / 255.0;
            out.extend(dot[..3].iter().map(|c| (f32::from(*c) * cover + 255.0 * (1.0 - cover)).round() as u8));
            out.push((tile * 255.0).round() as u8);
        }
    }
    Picture { width: side, height: side, rgba: out }
}

/// A single-colour version for the macOS menu bar, which tints it for light and dark.
pub fn template_pixels(size: u32) -> Vec<u8> {
    let mut out = pixels(size * 2);
    let wide = (size * 2) as usize;
    let mut small = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size as usize {
        for x in 0..size as usize {
            let mut sum = 0u32;
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let at = ((y * 2 + dy) * wide + x * 2 + dx) * 4;
                // How far this pixel is from the tile's blue towards the halves.
                let strength = (i32::from(out[at]) - i32::from(TILE.r())).max(0) as u32 * 255 / 219;
                sum += strength.min(255) * u32::from(out[at + 3]) / 255;
            }
            small.extend([0, 0, 0, (sum / 4) as u8]);
        }
    }
    out.clear();
    small
}

pub fn window_icon() -> egui::IconData {
    egui::IconData { rgba: pixels(256), width: 256, height: 256 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_bare_symbols_get_a_tile() {
        let icon = |solid: fn(usize, usize) -> bool| Picture {
            width: 48,
            height: 48,
            rgba: (0..48 * 48).flat_map(|n| [9, 9, 9, if solid(n % 48, n / 48) { 255 } else { 0 }]).collect(),
        };
        assert_eq!(on_tile(icon(|_, _| true)).width, 48);
        assert_eq!(on_tile(icon(|x, y| (5..43).contains(&x) && (5..43).contains(&y))).width, 48, "as on a Mac");
        assert_eq!(on_tile(icon(|_, _| false)).width, 48, "nothing there");
        let tiled = on_tile(icon(|x, y| x < 20 || y > 45));
        assert_eq!((tiled.width, tiled.rgba.len()), (64, 64 * 64 * 4));
        let dot = |x: usize, y: usize| &tiled.rgba[(y * 64 + x) * 4..][..4];
        assert_eq!(dot(0, 0)[3], 0, "round corners");
        assert_eq!(dot(50, 32), [255; 4]);
        assert_eq!(dot(12, 32), [9, 9, 9, 255]);
    }
}
