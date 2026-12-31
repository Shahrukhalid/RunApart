//! The RunApart mark: an R whose two parts stand apart, like two copies of one app. The hole in it
//! is the sign for "run". One drawing for the window, the tray and the packaged app icon.

use eframe::egui::{self, Color32, Rect, Sense, Ui, Vec2, pos2, vec2};
use runapart_core::icon_file::Picture;

/// The ground, from the upper left to the lower right.
const GROUND: [[f32; 3]; 2] = [[47.0, 124.0, 255.0], [10.0, 84.0, 240.0]];
/// The part that stands apart, and the part with the sign.
const FAR: [f32; 3] = [176.0, 208.0, 255.0];
const NEAR: [f32; 3] = [255.0; 3];

/// Everything is measured in hundredths of the tile.
const TILE_RADIUS: f32 = 23.0;
const STEM: ([f32; 4], f32) = ([21.0, 18.5, 35.0, 81.5], 5.0);
const PLAY: ([[f32; 2]; 3], f32) = ([[52.0, 33.0], [52.0, 48.0], [64.0, 40.5]], 1.8);
/// The edge of the second part is this much further out than its outline, which rounds its corners.
const BOWL_ROUND: f32 = 1.5;

fn bowl() -> Vec<[f32; 2]> {
    let mut points = vec![[44.0, 20.0]];
    let arc = |points: &mut Vec<[f32; 2]>, [x, y]: [f32; 2], r: f32, from: f32, to: f32| {
        for n in 0..=24 {
            let a = (from + (to - from) * n as f32 / 24.0).to_radians();
            points.push([x + r * a.cos(), y + r * a.sin()]);
        }
    };
    arc(&mut points, [57.0, 40.5], 20.5, -90.0, 62.0);
    arc(&mut points, [72.0, 75.8], 4.2, -34.0, 90.0);
    arc(&mut points, [63.0, 74.0], 6.0, 90.0, 147.0);
    points.extend([[47.5, 61.0], [44.0, 61.0]]);
    points
}

/// How far a point is outside a shape. Inside it is negative.
fn outside(points: &[[f32; 2]], x: f32, y: f32) -> f32 {
    let (mut near, mut inside) = (f32::MAX, false);
    let mut last = points[points.len() - 1];
    for &now in points {
        let ([ax, ay], [bx, by]) = (last, now);
        let (dx, dy) = (bx - ax, by - ay);
        let along = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
        near = near.min((x - ax - along * dx).hypot(y - ay - along * dy));
        if (ay > y) != (by > y) && x < dx * (y - ay) / dy + ax {
            inside = !inside;
        }
        last = now;
    }
    if inside { -near } else { near }
}

fn outside_box(x: f32, y: f32, [x0, y0, x1, y1]: [f32; 4], radius: f32) -> f32 {
    let dx = (x - (x0 + x1) / 2.0).abs() - (x1 - x0) / 2.0 + radius;
    let dy = (y - (y0 + y1) / 2.0).abs() - (y1 - y0) / 2.0 + radius;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

/// How much of a dot each part covers: the one that stands apart, and the one with the sign.
/// `dot` is the size of a dot in hundredths.
fn cover(bowl: &[[f32; 2]], x: f32, y: f32, dot: f32) -> [f32; 2] {
    let edge = |distance: f32| (0.5 - distance / dot).clamp(0.0, 1.0);
    let hole = edge(outside(&PLAY.0, x, y) - PLAY.1);
    [edge(outside_box(x, y, STEM.0, STEM.1)), edge(outside(bowl, x, y) - BOWL_ROUND) * (1.0 - hole)]
}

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

/// The picture for the window, made once.
fn texture(ui: &Ui) -> egui::TextureId {
    const EDGE: u32 = 256;
    let id = egui::Id::unique("mark");
    if let Some(kept) = ui.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return kept.id();
    }
    let image = egui::ColorImage::from_rgba_unmultiplied([EDGE as usize; 2], &picture(EDGE, 0.0));
    let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..Default::default() };
    let made = ui.ctx().load_texture("mark", image, options);
    let texture = made.id();
    ui.data_mut(|d| d.insert_temp(id, made));
    texture
}

const WHOLE: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1.0, 1.0) };

pub fn draw(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    ui.painter().image(texture(ui), rect, WHOLE, Color32::WHITE);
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
    // Small icons fill their square; large ones keep the usual room around the tile.
    picture(size, if size <= 32 { 2.0 } else { 8.5 })
}

/// The tile with the mark. `inset` is the free edge around it, in hundredths of the picture.
fn picture(size: u32, inset: f32) -> Vec<u8> {
    let (bowl, dot) = (bowl(), 100.0 / (size as f32 * (1.0 - inset / 50.0)));
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let at = |p: u32| (p as f32 + 0.5) * dot - inset / (1.0 - inset / 50.0);
            let (x, y) = (at(px), at(py));
            let along = ((x + y) / 200.0).clamp(0.0, 1.0);
            let mut color: [f32; 3] = std::array::from_fn(|n| GROUND[0][n] + (GROUND[1][n] - GROUND[0][n]) * along);
            for (part, tint) in cover(&bowl, x, y, dot).into_iter().zip([FAR, NEAR]) {
                color.iter_mut().zip(tint).for_each(|(value, c)| *value += (c - *value) * part);
            }
            let tile = (0.5 - outside_box(x, y, [0.0, 0.0, 100.0, 100.0], TILE_RADIUS) / dot).clamp(0.0, 1.0);
            out.extend(color.map(|v| v.round() as u8));
            out.push((tile * 255.0).round() as u8);
        }
    }
    out
}

/// A single-colour version for the macOS menu bar, which tints it for light and dark. Without the
/// tile the two parts fill the place.
pub fn template_pixels(size: u32) -> Vec<u8> {
    let (bowl, dot) = (bowl(), 100.0 / (size as f32 * 1.45));
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let at = |p: u32| (p as f32 + 0.5 - size as f32 / 2.0) * dot + 50.0;
            let [stem, rest] = cover(&bowl, at(px), at(py), dot);
            out.extend([0, 0, 0, (stem.max(rest) * 255.0).round() as u8]);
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

pub fn window_icon() -> egui::IconData {
    egui::IconData { rgba: pixels(256), width: 256, height: 256 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts never touch, also in the smallest icon: that is what the mark says.
    #[test]
    fn the_two_parts_stand_apart() {
        for size in [16, 24, 32, 256] {
            let rgba = pixels(size);
            let white = |x: u32| {
                let at = ((size * 3 / 10 * size + x) * 4) as usize;
                u32::from(rgba[at]) + u32::from(rgba[at + 1])
            };
            let row: Vec<u32> = (size / 5..size * 3 / 5).map(white).collect();
            let gap = (size as usize / 8..size as usize / 4).map(|n| row[n.min(row.len() - 1)]).min().unwrap();
            assert!(row.iter().max().unwrap() > &380 && gap < 330, "{size}: {row:?}");
        }
        assert_eq!(pixels(64)[3], 0, "round corners");
    }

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
