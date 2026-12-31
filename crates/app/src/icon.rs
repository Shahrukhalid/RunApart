//! The RunApart mark: windows of three apps, one behind the other, with nothing around them. It is
//! drawn in `packaging/icon.svg`; the program has a picture of it for its window.

use eframe::egui::{self, Color32, Rect, Sense, Ui, Vec2, pos2, vec2};
use runapart_core::icon_file::{self, Picture};

const MARK: &[u8] = include_bytes!("../assets/mark.png");

fn outside_box(x: f32, y: f32, [x0, y0, x1, y1]: [f32; 4], radius: f32) -> f32 {
    let dx = (x - (x0 + x1) / 2.0).abs() - (x1 - x0) / 2.0 + radius;
    let dy = (y - (y0 + y1) / 2.0).abs() - (y1 - y0) / 2.0 + radius;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

/// How much of a dot is inside something whose edge is this far away.
fn edge(away: f32, dot: f32) -> f32 {
    (0.5 - away / dot).clamp(0.0, 1.0)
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

/// The picture for the window, made once for each size it is shown in, so every dot is right.
fn texture(ui: &Ui, dots: u32) -> egui::TextureId {
    let id = egui::Id::unique("mark").with(dots);
    if let Some(kept) = ui.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return kept.id();
    }
    let image = egui::ColorImage::from_rgba_unmultiplied([dots as usize; 2], &pixels(dots));
    let made = ui.ctx().load_texture(format!("mark {dots}"), image, egui::TextureOptions::LINEAR);
    let texture = made.id();
    ui.data_mut(|d| d.insert_temp(id, made));
    texture
}

const WHOLE: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1.0, 1.0) };

pub fn draw(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let dots = (size * ui.ctx().pixels_per_point()).round() as u32;
    ui.painter().image(texture(ui, dots), rect, WHOLE, Color32::WHITE);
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

/// The same mark as pixels, for the window and the tray.
pub fn pixels(size: u32) -> Vec<u8> {
    icon_file::read(MARK).map(|mark| mark.sized(size as usize).rgba).unwrap_or_default()
}

/// A single-colour version for the macOS menu bar, which tints it for light and dark. The windows keep
/// apart there, and those further back are fainter.
pub fn template_pixels(size: u32) -> Vec<u8> {
    const WIDE: f32 = 58.0;
    const STEP: f32 = 15.0;
    let dot = 100.0 / size as f32;
    let window = |n: usize, x: f32, y: f32| {
        let (left, top) = (6.0 + STEP * n as f32, 36.0 - STEP * n as f32);
        outside_box(x, y, [left, top, left + WIDE, top + WIDE], 16.0)
    };
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let (x, y) = ((px as f32 + 0.5) * dot, (py as f32 + 0.5) * dot);
            let part = |n: usize| {
                let before = if n == 0 { 0.0 } else { edge(window(n - 1, x, y) - 5.0, dot) };
                edge(window(n, x, y), dot) * (1.0 - before)
            };
            let ink = part(0) + 0.7 * part(1) + 0.45 * part(2);
            out.extend([0, 0, 0, (ink.min(1.0) * 255.0).round() as u8]);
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

/// A picture from the web as an icon like those of apps: round corners when it fills its whole square,
/// a white tile when it is a bare symbol, and the free edge that icons have.
pub fn as_icon(picture: Picture) -> Picture {
    const EDGE: usize = 256;
    const ART: usize = 220;
    let corner = |p: &Picture, x: usize, y: usize| p.rgba[(y * p.width + x) * 4 + 3] > 200;
    let square = picture.width == picture.height && {
        let last = picture.width - 1;
        [(0, 0), (last, 0), (0, last), (last, last)].into_iter().all(|(x, y)| corner(&picture, x, y))
    };
    let mut art = if square { picture.sized(ART) } else { on_tile(picture).sized(ART) };
    if square {
        let whole = [0.0, 0.0, ART as f32, ART as f32];
        for (n, dot) in art.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let away = outside_box((n % ART) as f32 + 0.5, (n / ART) as f32 + 0.5, whole, ART as f32 * 0.235);
            dot[3] = (f32::from(dot[3]) * edge(away, 1.0)).round() as u8;
        }
    }
    // A trace of an edge, so a white one does not get lost on a white card.
    let whole = [0.0, 0.0, ART as f32, ART as f32];
    for (n, dot) in art.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let away = outside_box((n % ART) as f32 + 0.5, (n / ART) as f32 + 0.5, whole, ART as f32 * 0.235);
        let line = if away > -5.0 { 0.10 } else { 0.0 };
        dot[..3].iter_mut().for_each(|v| *v = (f32::from(*v) * (1.0 - line)) as u8);
    }
    let free = (EDGE - ART) / 2;
    let mut rgba = vec![0; EDGE * EDGE * 4];
    for (y, row) in art.rgba.chunks(ART * 4).enumerate() {
        rgba[((y + free) * EDGE + free) * 4..][..ART * 4].copy_from_slice(row);
    }
    Picture { width: EDGE, height: EDGE, rgba }
}

pub fn window_icon() -> egui::IconData {
    egui::IconData { rgba: pixels(256), width: 256, height: 256 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_has_nothing_around_it() {
        for size in [16, 32, 256] {
            let rgba = pixels(size);
            assert_eq!(rgba.len(), (size * size * 4) as usize);
            let at = |x: u32, y: u32| rgba[((y * size + x) * 4 + 3) as usize];
            assert_eq!((at(0, 0), at(size - 1, size - 1)), (0, 0), "no ground");
            assert_eq!(at(size / 3, size * 2 / 3), 255, "the window in front is solid");
        }
        let bar = template_pixels(36);
        assert!(bar.chunks(4).any(|p| p[3] > 240) && bar.chunks(4).any(|p| p[3] == 0));
    }

    #[test]
    fn pictures_from_the_web_become_icons() {
        let full = |edge: usize, dot: [u8; 4]| Picture { width: edge, height: edge, rgba: dot.repeat(edge * edge) };
        let made = as_icon(full(180, [250, 80, 10, 255]));
        let at = |x: usize, y: usize| &made.rgba[(y * 256 + x) * 4..][..4];
        assert_eq!((made.width, at(128, 128)), (256, &[250, 80, 10, 255][..]));
        assert_eq!((at(4, 128)[3], at(20, 20)[3], at(20, 128)[3]), (0, 0, 255), "a free edge and round corners");
        // A bare symbol.
        let mut bare = full(48, [0; 4]);
        for n in 8..40 {
            bare.rgba[(n * 48 + n) * 4..][..12].copy_from_slice(&[20, 60, 250, 255].repeat(3));
        }
        let made = as_icon(bare);
        assert_eq!(made.rgba[(60 * 256 + 160) * 4..][..4], [255; 4], "on a white tile");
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
