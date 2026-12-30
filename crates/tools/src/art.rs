//! One moving picture as SVG. Letters are drawn as shapes, so it looks the same everywhere.

use std::collections::HashMap;
use std::fmt::Write;
use std::path::Path;

use harfrust::font::Blob;
use harfrust::{Buffer, Font, ShapeOptions, ShaperFont};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};

use crate::Result;

pub const BLUE: &str = "#0A5CFF";
pub const PALE: &str = "#A9C3FF";
pub const WHITE: &str = "#FFFFFF";
pub const INK: &str = "#162237";
pub const NIGHT: &str = "#0E1830";
pub const MIST: &str = "#EEF3FC";
pub const LINE: &str = "#CFD9EA";
pub const MUTED: &str = "#4B5C74";
pub const TINT: &str = "#E4EDFF";
pub const GREEN: &str = "#1C7D4D";
/// The edge of a control in the app.
pub const EDGE: &str = "#697B93";

pub const SPRING: &str = "cubic-bezier(.2,1.25,.35,1)";
pub const EASE: &str = "cubic-bezier(.2,.8,.3,1)";
pub const LINEAR: &str = "linear";

/// A number with up to six digits and no zeros at the end.
pub struct G(pub f64);

impl std::fmt::Display for G {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0 == 0.0 {
            return f.write_str("0");
        }
        let whole = self.0.abs().log10().floor() as i32;
        let text = format!("{:.*}", (5 - whole).max(0) as usize, self.0);
        f.write_str(if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Wide,
    Bold,
    Text,
    Icon,
}

#[derive(Clone, Copy)]
pub enum At {
    Start,
    Middle,
}

pub struct Fonts(Vec<(Face, Vec<u8>, Font)>);

impl Fonts {
    pub fn load(files: [(Face, &Path); 3]) -> Result<Self> {
        let mut all = Vec::new();
        for (face, path) in files {
            let data = std::fs::read(path)?;
            let font = Font::new(Blob::from(data.clone()), 0).ok_or("a font cannot be read")?;
            all.push((face, data, font));
        }
        // The symbols of the app, from the same place.
        let data = egui_phosphor::Variant::Regular.font_bytes().to_vec();
        let font = Font::new(Blob::from(data.clone()), 0).ok_or("the symbols cannot be read")?;
        all.push((Face::Icon, data, font));
        Ok(Self(all))
    }

    fn get(&self, face: Face) -> &(Face, Vec<u8>, Font) {
        self.0.iter().find(|(f, ..)| *f == face).expect("every face is loaded")
    }

    /// The glyphs of some words with their places, and the width of all, in font units.
    fn shape(&self, face: Face, words: &str) -> (Vec<(u32, i32)>, i32) {
        let mut buffer = Buffer::new();
        buffer.push_str(words);
        buffer.guess_segment_properties();
        harfrust::shape(&ShaperFont::new(&self.get(face).2), &mut buffer, ShapeOptions::new())
            .expect("plain words can be shaped");
        let (mut at, mut glyphs) = (0, Vec::new());
        for (info, place) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
            glyphs.push((info.glyph_id, at + place.x_offset));
            at += place.x_advance;
        }
        (glyphs, at)
    }

    pub fn width(&self, words: &str, size: f64, face: Face) -> f64 {
        f64::from(self.shape(face, words).1) * size / self.units(face)
    }

    /// How many units a letter is high in the drawing of the font.
    fn units(&self, face: Face) -> f64 {
        let font = FontRef::new(&self.get(face).1).expect("it was read before");
        f64::from(font.metrics(Size::unscaled(), LocationRef::default()).units_per_em)
    }

    fn outline(&self, face: Face, glyph: u32) -> String {
        let font = FontRef::new(&self.get(face).1).expect("it was read before");
        let mut path = Outline::default();
        if let Some(glyph) = font.outline_glyphs().get(GlyphId::new(glyph)) {
            let settings = DrawSettings::unhinted(Size::unscaled(), LocationRef::default());
            glyph.draw(settings, &mut path).expect("the outline can be drawn");
        }
        path.0
    }
}

/// Fonts count upwards, pictures downwards.
#[derive(Default)]
struct Outline(String);

impl Outline {
    fn put(&mut self, letter: char, points: &[(f32, f32)]) {
        self.0.push(letter);
        for (n, (x, y)) in points.iter().enumerate() {
            let gap = if n == 0 { "" } else { " " };
            let _ = write!(self.0, "{gap}{:.0} {:.0}", x, 0.0 - y);
        }
    }
}

impl OutlinePen for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.put('M', &[(x, y)]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.put('L', &[(x, y)]);
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.put('Q', &[(cx, cy), (x, y)]);
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.put('C', &[(ax, ay), (bx, by), (x, y)]);
    }
    fn close(&mut self) {
        self.0.push('Z');
    }
}

/// When, and how it looks then. Between two steps with the same look nothing moves.
pub type Step = (f64, String);

/// Written short: `at(1.5, "opacity:0")`.
pub fn at(second: f64, css: impl Into<String>) -> Step {
    (second, css.into())
}

struct Move {
    steps: Vec<Step>,
    ease: String,
    origin: Option<(f64, f64)>,
}

/// One picture. `hold` is the moment that shows everything: moving versions begin there, so the
/// first look is never an empty one, and the still version stays there.
pub struct Art<'a> {
    fonts: &'a Fonts,
    size: (f64, f64),
    field: &'static str,
    title: &'static str,
    pub seconds: f64,
    hold: f64,
    pub body: Vec<String>,
    pub defs: Vec<String>,
    shapes: Vec<String>,
    known: HashMap<(Face, u32), usize>,
    moves: Vec<Move>,
}

impl<'a> Art<'a> {
    pub fn new(
        fonts: &'a Fonts,
        size: (f64, f64),
        field: &'static str,
        title: &'static str,
        seconds: f64,
        hold: f64,
    ) -> Self {
        Self {
            fonts,
            size,
            field,
            title,
            seconds,
            hold,
            body: Vec::new(),
            defs: Vec::new(),
            shapes: Vec::new(),
            known: HashMap::new(),
            moves: Vec::new(),
        }
    }

    pub fn add(&mut self, part: impl Into<String>) {
        self.body.push(part.into());
    }

    pub fn width(&self, words: &str, size: f64, face: Face) -> f64 {
        self.fonts.width(words, size, face)
    }

    // ---- Drawing ------------------------------------------------------------------------------

    pub fn text(&mut self, place: (f64, f64), words: &str, size: f64, ink: &str, face: Face, anchor: At) -> String {
        let (glyphs, width) = self.fonts.shape(face, words);
        let scale = size / self.fonts.units(face);
        let width = f64::from(width) * scale;
        let x = place.0
            - match anchor {
                At::Start => 0.0,
                At::Middle => width / 2.0,
            };
        let mut uses = String::new();
        for (glyph, at) in glyphs {
            let number = *self.known.entry((face, glyph)).or_insert_with(|| {
                self.shapes.push(self.fonts.outline(face, glyph));
                self.shapes.len() - 1
            });
            if !self.shapes[number].is_empty() {
                let _ = write!(uses, r##"<use href="#g{number}" x="{at}"/>"##);
            }
        }
        format!(r#"<g fill="{ink}" transform="translate({x:.1} {:.1}) scale({scale:.4})">{uses}</g>"#, place.1)
    }

    /// A symbol of the app around a middle point.
    pub fn icon(&mut self, (x, y): (f64, f64), symbol: &str, size: f64, ink: &str) -> String {
        self.text((x, y + size * 0.4375), symbol, size, ink, Face::Icon, At::Middle)
    }

    /// Adds words that start at a place and stay there.
    pub fn say(&mut self, x: f64, y: f64, words: &str, size: f64, ink: &str, face: Face) {
        let part = self.text((x, y), words, size, ink, face, At::Start);
        self.add(part);
    }

    pub fn moving(
        &mut self,
        inside: impl AsRef<str>,
        steps: Vec<Step>,
        ease: &str,
        origin: Option<(f64, f64)>,
    ) -> String {
        self.moves.push(Move { steps, ease: ease.to_owned(), origin });
        format!(r#"<g class="m{}">{}</g>"#, self.moves.len() - 1, inside.as_ref())
    }

    /// Appears at `begin` and leaves at `end`.
    pub fn seen(&mut self, inside: impl AsRef<str>, begin: f64, end: f64, fade: f64, rise: f64) -> String {
        let away = format!("opacity:0;transform:translateY({}px)", G(rise));
        let here = "opacity:1;transform:translateY(0px)";
        let steps = vec![
            at(0.0, &*away),
            at(begin, &*away),
            at(begin + fade, here),
            at(end, here),
            at(end + fade, &*away),
            at(self.seconds, &*away),
        ];
        self.moving(inside, steps, EASE, None)
    }

    /// When the first of a row of changing things returns, before the loop starts over.
    pub fn end(&self) -> f64 {
        self.seconds - 0.5
    }

    /// Visible from `begin` to `end` without a fade. The first of a row also returns at the end.
    pub fn blink(&mut self, inside: impl AsRef<str>, begin: f64, end: f64, first: bool) -> String {
        const TICK: f64 = 0.01;
        let (on, off) = ("opacity:1", "opacity:0");
        let steps = if first {
            let back = self.end().max(end);
            vec![
                at(0.0, on),
                at(end - TICK, on),
                at(end, off),
                at(back - TICK, off),
                at(back, on),
                at(self.seconds, on),
            ]
        } else {
            vec![
                at(0.0, off),
                at(begin - TICK, off),
                at(begin, on),
                at(end - TICK, on),
                at(end, off),
                at(self.seconds, off),
            ]
        };
        self.moving(inside, steps, LINEAR, None)
    }

    // ---- Writing ------------------------------------------------------------------------------

    fn css(&self, still: bool) -> String {
        let mut rules = String::new();
        for (n, Move { steps, ease, origin }) in self.moves.iter().enumerate() {
            let place = origin.map(|(x, y)| format!("transform-origin:{}px {}px;", G(x), G(y))).unwrap_or_default();
            if still {
                let now = steps.iter().rfind(|(second, _)| *second <= self.hold).map_or("", |(_, css)| css);
                let _ = write!(rules, ".m{n}{{{now};{place}}}");
                continue;
            }
            let _ = write!(rules, "@keyframes m{n}{{");
            for (second, css) in steps {
                let _ = write!(rules, "{:.2}%{{{css}}}", 100.0 * second / self.seconds);
            }
            let (seconds, hold) = (G(self.seconds), G(self.hold));
            let _ = write!(rules, "}}.m{n}{{animation:m{n} {seconds}s {ease} -{hold}s infinite;{place}}}");
        }
        if !still {
            rules.push_str("@media (prefers-reduced-motion:reduce){*{animation-play-state:paused!important}}");
        }
        rules
    }

    fn picture(&self, still: bool) -> String {
        let (w, h) = self.size;
        let mut shapes = String::new();
        for (n, path) in self.shapes.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
            let _ = write!(shapes, r#"<path id="g{n}" d="{path}"/>"#);
        }
        format!(
            concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" "#,
                r#"role="img" aria-label="{title}"><title>{title}</title><style>{css}</style>"#,
                "<defs>{shapes}{defs}</defs>{field}{body}</svg>\n"
            ),
            w = G(w),
            h = G(h),
            title = self.title,
            css = self.css(still),
            shapes = shapes,
            defs = self.defs.concat(),
            field = rect(0.0, 0.0, w, h, 28.0, self.field, None),
            body = self.body.concat(),
        )
    }

    /// A moving version and a still one, for people who turned motion off.
    pub fn save(&self, folder: &Path, name: &str) -> Result<()> {
        for (still, folder) in [(false, folder.to_owned()), (true, folder.join("still"))] {
            std::fs::create_dir_all(&folder)?;
            std::fs::write(folder.join(format!("{name}.svg")), self.picture(still))?;
        }
        Ok(())
    }
}

/// `edge`: colour and width of the outline.
pub fn rect(x: f64, y: f64, w: f64, h: f64, r: f64, fill: &str, edge: Option<(&str, f64)>) -> String {
    let edge = edge.map(|(c, w)| format!(r#" stroke="{c}" stroke-width="{}""#, G(w))).unwrap_or_default();
    let [x, y, w, h, r] = [x, y, w, h, r].map(G);
    format!(r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{fill}"{edge}/>"#)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_short() {
        let show = |v: f64| G(v).to_string();
        assert_eq!([show(12.0), show(0.5), show(1234.5678), show(-3.25)], ["12", "0.5", "1234.57", "-3.25"]);
        assert_eq!([show(0.0), show(100.0), show(1.0 / 3.0), show(1200.0)], ["0", "100", "0.333333", "1200"]);
    }
}
