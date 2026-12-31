//! The RunApart mark: windows of one app standing side by side, in parallel. The one in front has the
//! three dots of a window. One drawing for the window, the tray and the packaged app icon.

use eframe::egui::{self, Color32, Rect, Sense, Ui, Vec2, pos2, vec2};
use runapart_core::icon_file::Picture;

type Colour = [f32; 3];

/// The ground, from the top to the bottom, and how much light falls on its upper edge.
const GROUND: [Colour; 2] = [[43.0, 48.0, 60.0], [10.0, 11.0, 16.0]];
const LIGHT: f32 = 0.12;
/// The windows from the front to the back, each from its top to its bottom.
const WINDOWS: [[Colour; 2]; 3] = [
    [[255.0, 255.0, 255.0], [211.0, 221.0, 242.0]],
    [[127.0, 178.0, 255.0], [47.0, 108.0, 246.0]],
    [[63.0, 107.0, 224.0], [31.0, 59.0, 156.0]],
];
const DOTS: Colour = [154.0, 166.0, 192.0];

/// Everything is measured in hundredths of the tile.
const TILE_RADIUS: f32 = 23.0;
/// The middle of the first window, how far it is to the next, and what each of them measures.
const FIRST: f32 = 31.0;
const STEP: f32 = 19.0;
const WIDE: f32 = 30.0;
const HIGH: f32 = 60.0;
const ROUND: f32 = 8.5;
/// How much they lean: this much down for each step to the left.
const LEAN: f32 = 0.46;
/// The free edge around a window that stands before another one.
const GAP: f32 = 2.4;

fn outside_box(x: f32, y: f32, [x0, y0, x1, y1]: [f32; 4], radius: f32) -> f32 {
    let dx = (x - (x0 + x1) / 2.0).abs() - (x1 - x0) / 2.0 + radius;
    let dy = (y - (y0 + y1) / 2.0).abs() - (y1 - y0) / 2.0 + radius;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

/// How far a point is outside window `n`, and how far down it is on it, from 0 to 1.
fn window(n: usize, x: f32, y: f32) -> (f32, f32) {
    let middle = FIRST + STEP * n as f32;
    let y = y + LEAN * (x - middle);
    let shape = [middle - WIDE / 2.0, 50.0 - HIGH / 2.0, middle + WIDE / 2.0, 50.0 + HIGH / 2.0];
    // Leaning brings the edges closer to each other than they are measured.
    let away = outside_box(x, y, shape, ROUND) / (1.0 + 0.55 * LEAN * LEAN).sqrt();
    (away, ((y - 50.0) / HIGH + 0.5).clamp(0.0, 1.0))
}

fn edge(away: f32, dot: f32) -> f32 {
    (0.5 - away / dot).clamp(0.0, 1.0)
}

/// How much of a dot window `n` covers, with the gap to the one before it.
fn cover(n: usize, x: f32, y: f32, dot: f32) -> f32 {
    let before = if n == 0 { 0.0 } else { edge(window(n - 1, x, y).0 - GAP, dot) };
    edge(window(n, x, y).0, dot) * (1.0 - before)
}

fn mix(a: Colour, b: Colour, t: f32) -> Colour {
    std::array::from_fn(|n| a[n] + (b[n] - a[n]) * t)
}

const WHITE: Colour = [255.0; 3];

/// The colour of the tile at a point. `dot` is the size of a dot in hundredths.
fn colour(x: f32, y: f32, dot: f32) -> Colour {
    let glow = (-((x - 50.0).powi(2) / 2600.0 + (y + 4.0).powi(2) / 700.0)).exp();
    let mut now = mix(GROUND[0], GROUND[1], (x * 0.35 + y * 0.65) / 100.0);
    now = now.map(|v| (v + 255.0 * LIGHT * glow).min(255.0));
    // A thin light edge, as on glass.
    let rim = outside_box(x, y, [0.0, 0.0, 100.0, 100.0], TILE_RADIUS);
    let line = (1.0 - (rim + 0.4).abs() / (0.4 + dot)).clamp(0.0, 1.0);
    now = mix(now, WHITE, 0.25 * line * ((55.0 - y) / 60.0 + 0.35).clamp(0.0, 1.0));
    for n in (0..WINDOWS.len()).rev() {
        let part = cover(n, x, y, dot);
        if part <= 0.0 {
            continue;
        }
        let (away, down) = window(n, x, y);
        let mut own = mix(WINDOWS[n][0], WINDOWS[n][1], down);
        if n > 0 {
            // The window before it keeps the light away.
            let shade = (1.0 - (window(n - 1, x, y).0 - GAP) / 11.0).clamp(0.0, 1.0).powf(1.6);
            own = own.map(|v| v * (1.0 - 0.45 * shade));
        }
        let top = (1.0 - (away + 0.75).abs() / (0.75 + dot)).clamp(0.0, 1.0) * (1.0 - down * 1.5).clamp(0.0, 1.0);
        now = mix(now, mix(own, WHITE, 0.75 * top), part);
    }
    // In the smallest icons they would only be dust.
    if dot < 2.6 {
        for n in 0..3 {
            let from = -WIDE / 2.0 + 6.6 + 5.0 * n as f32;
            let (cx, cy) = (FIRST + from, 50.0 - HIGH / 2.0 + 7.6 - LEAN * from);
            now = mix(now, DOTS, edge((x - cx).hypot(y - cy) - 1.45, dot));
        }
    }
    now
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
    let dot = 100.0 / (size as f32 * (1.0 - inset / 50.0));
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let at = |p: u32| (p as f32 + 0.5) * dot - inset / (1.0 - inset / 50.0);
            let (x, y) = (at(px), at(py));
            let tile = edge(outside_box(x, y, [0.0, 0.0, 100.0, 100.0], TILE_RADIUS), dot);
            out.extend(colour(x, y, dot).map(|v| v.round() as u8));
            out.push((tile * 255.0).round() as u8);
        }
    }
    out
}

/// A single-colour version for the macOS menu bar, which tints it for light and dark. Without the
/// tile the windows fill the place, and those further back are fainter.
pub fn template_pixels(size: u32) -> Vec<u8> {
    let dot = 100.0 / (size as f32 * 1.32);
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let at = |p: u32| (p as f32 + 0.5 - size as f32 / 2.0) * dot + 50.0;
            let ink: f32 =
                [1.0, 0.7, 0.42].iter().enumerate().map(|(n, ink)| ink * cover(n, at(px), at(py), dot)).sum();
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

    /// The windows never touch, also in the smallest icon: that is what the mark says.
    #[test]
    fn the_windows_stand_apart() {
        for size in [16, 24, 32, 256] {
            let rgba = pixels(size);
            let light = |x: u32| {
                let at = ((size / 2 * size + x) * 4) as usize;
                rgba[at..at + 3].iter().map(|v| u32::from(*v)).sum::<u32>()
            };
            let row: Vec<u32> = (size / 6..size * 5 / 6).map(light).collect();
            // Darker between two windows than on either of them, twice.
            let mut turns = 0;
            let mut last = (row[0], true);
            for now in row {
                if (now > last.0 + 24) != last.1 && now.abs_diff(last.0) > 24 {
                    turns += usize::from(last.1);
                    last.1 = !last.1;
                }
                last.0 = now;
            }
            assert!(turns >= 2, "{size}: {turns}");
        }
        assert_eq!(pixels(64)[3], 0, "round corners");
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
        bare.rgba[(24 * 48 + 10) * 4..][..80].copy_from_slice(&[20, 60, 250, 255].repeat(20));
        let made = as_icon(bare);
        assert_eq!(made.rgba[(60 * 256 + 128) * 4..][..4], [255; 4], "on a white tile");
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
