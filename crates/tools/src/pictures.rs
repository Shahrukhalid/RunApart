//! The moving pictures of the README in docs/readme, each for wide and narrow screens and once
//! standing still. In the colours of the app and of its icon.

use std::path::Path;

use crate::Result;
use crate::art::At::{Middle, Start};
use crate::art::Face::{Bold, Text, Wide};
use crate::art::*;

const COPIES: [&str; 4] = ["#2468D0", "#14785F", "#A85A12", "#7447C8"];
const PEOPLE: [(&str, &str); 4] = [
    ("Personal", "sara@home.example"),
    ("Work", "sara@studio.example"),
    ("Client", "hello@bakery.example"),
    ("Podcast", "hi@podcast.example"),
];
type Point = (f64, f64);

pub fn draw() -> Result<()> {
    let app = Path::new("crates/app/assets/fonts");
    let fonts = Fonts::load([
        (Wide, &app.join("Display.ttf")),
        (Bold, &app.join("Strong.ttf")),
        (Text, &app.join("Text.ttf")),
    ])?;
    let out = Path::new("docs/readme");
    for (narrow, end) in [(false, ""), (true, "-phone")] {
        hero(&fonts, narrow, &DAY).save(out, &format!("hero{end}"))?;
        hero(&fonts, narrow, &NIGHTFALL).save(out, &format!("hero-dark{end}"))?;
        steps(&fonts, narrow).save(out, &format!("how-it-works{end}"))?;
        folders(&fonts, narrow).save(out, &format!("own-folders{end}"))?;
    }
    logo(out)?;
    println!("Drawn into {}.", out.display());
    Ok(())
}

// ---- Parts that several pictures share --------------------------------------------------------------

fn opacity(steps: &[(f64, f64)]) -> Vec<Step> {
    steps.iter().map(|(second, value)| at(*second, format!("opacity:{}", G(*value)))).collect()
}

fn scale(steps: &[(f64, f64)]) -> Vec<Step> {
    steps.iter().map(|(second, value)| at(*second, format!("transform:scale({})", G(*value)))).collect()
}

/// A pointer that glides along `path`, (second, x, y), and dips when it presses.
fn arrow(art: &mut Art, path: &[(f64, Point)], pressed: &[f64]) {
    const SHAPE: &str = concat!(
        r##"<path d="M0 0 L0 34 L8.6 26.4 L14.2 39 L20.6 36.2 L15 24 L26 23.4 Z" fill="#162237" "##,
        r##"stroke="#FFFFFF" stroke-width="3" stroke-linejoin="round"/>"##
    );
    let mut dips = vec![(0.0, 1.0)];
    for second in pressed {
        dips.extend([(second - 0.09, 1.0), (*second, 0.8), (second + 0.12, 1.0)]);
    }
    dips.push((art.seconds, 1.0));
    let inner = art.moving(SHAPE, scale(&dips), EASE, Some((0.0, 0.0)));
    let glide =
        path.iter().map(|(second, (x, y))| at(*second, format!("transform:translate({}px,{}px)", G(*x), G(*y))));
    let part = art.moving(inner, glide.collect(), "cubic-bezier(.4,0,.2,1)", None);
    art.add(part);
}

/// The app's number box. The number goes up by one at each click and back to 1 at `reset`. Answers
/// where the plus is.
fn number_box(art: &mut Art, (x, y): Point, (w, h): Point, clicks: &[f64], reset: f64) -> Point {
    let side = h * 1.05;
    art.add(rect(x, y, w, h, 16.0, WHITE, Some((EDGE, 2.0))));
    for (k, plus) in [(2.0, false), (1.0, true)] {
        let left = x + w - side * k;
        let (cx, cy, r) = (left + side / 2.0, y + h / 2.0, h * 0.17);
        art.add(format!(r#"<path d="M{} {}V{}" stroke="{EDGE}" stroke-width="2"/>"#, G(left), G(y), G(y + h)));
        let mut bar = format!("M{} {}H{}", G(cx - r), G(cy), G(cx + r));
        if plus {
            bar += &format!("M{} {}V{}", G(cx), G(cy - r), G(cy + r));
        }
        art.add(format!(r#"<path d="{bar}" stroke="{INK}" stroke-width="3" stroke-linecap="round" fill="none"/>"#));
    }
    changing(art, clicks, reset, |art, n| {
        art.text((x + h * 0.42, y + h * 0.68), &n.to_string(), h * 0.52, INK, Bold, Start)
    });
    (x + w - side / 2.0, y + h / 2.0)
}

/// Something that changes with every click: `part` draws it for each number.
fn changing(art: &mut Art, clicks: &[f64], reset: f64, part: impl Fn(&mut Art, usize) -> String) {
    let begins = [&[0.0], clicks].concat();
    for (i, begin) in begins.iter().enumerate() {
        let inside = part(art, i + 1);
        let end = begins.get(i + 1).copied().unwrap_or(reset);
        let part = art.blink(inside, *begin, end, i == 0);
        art.add(part);
    }
}

fn open_words(n: usize) -> String {
    if n == 1 { "Open new copy".into() } else { format!("Open {n} new copies") }
}

fn tile(art: &mut Art, x: f64, y: f64, size: f64, number: &str, color: &str) -> String {
    let words = art.text((x + size / 2.0, y + size * 0.7), number, size * 0.56, WHITE, Bold, Middle);
    rect(x, y, size, size, size * 0.27, color, None) + &words
}

fn tick(x: f64, y: f64, size: f64, color: &str) -> String {
    let r = size / 2.0;
    let from = [x - r * 0.45, y + r * 0.02, r * 0.32, r * 0.34, r * 0.6, r * 0.66, r * 0.24].map(G);
    let [mx, my, ax, ay, bx, by, line] = from;
    format!(
        concat!(
            r#"<circle cx="{}" cy="{}" r="{}" fill="{}"/><path d="M{} {}l{} {} {} -{}" fill="none" stroke="{}" "#,
            r#"stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/>"#
        ),
        G(x),
        G(y),
        G(r),
        color,
        mx,
        my,
        ax,
        ay,
        bx,
        by,
        WHITE,
        line
    )
}

fn hline(x: f64, y: f64, w: f64) -> String {
    format!(r#"<path d="M{} {}H{}" stroke="{LINE}" stroke-width="2"/>"#, G(x), G(y), G(x + w))
}

// ---- 1. Everything opens, RunApart closes, and what it opened stays -----------------------------------

/// The colours of the app on one kind of day, and a sky to put behind its glass.
struct Look {
    sky: [&'static str; 2],
    lights: [&'static str; 5],
    veil: &'static str,
    sheet: &'static str,
    chosen: &'static str,
    button: &'static str,
    rim: &'static str,
    line: &'static str,
    ink: &'static str,
    soft: &'static str,
    main: (&'static str, &'static str),
    live: &'static str,
    shut: &'static str,
    window: (&'static str, &'static str, &'static str),
}

const DAY: Look = Look {
    sky: ["#8FC3F2", "#F3D9C2"],
    lights: ["#FFFFFF", "#F6B46A", "#4E9BEF", "#7CC79B", "#F2A0B5"],
    veil: "#F4F7FC73",
    sheet: "#FFFFFF52",
    chosen: "#FFFFFFB8",
    button: "#FFFFFFA6",
    rim: "#FFFFFFD9",
    line: "#3A446033",
    ink: "#10131F",
    soft: "#3C4357",
    main: ("#0A5CFF", "#FFFFFF"),
    live: "#067A43",
    shut: "#7A8194",
    window: ("#FFFFFF", "#E3E8F2", "#4B5468"),
};
const NIGHTFALL: Look = Look {
    sky: ["#141A3C", "#3A1F4D"],
    lights: ["#6B5BD6", "#E08A3C", "#2B4FA8", "#8A3F8F", "#F0A860"],
    veil: "#14162673",
    sheet: "#FFFFFF14",
    chosen: "#FFFFFF38",
    button: "#FFFFFF1F",
    rim: "#FFFFFF4D",
    line: "#FFFFFF2B",
    ink: "#FFFFFF",
    soft: "#D5D8E6",
    main: ("#FFFFFF", "#10131F"),
    live: "#4FE3A5",
    shut: "#A9AEC0",
    window: ("#23263A", "#3A3F58", "#B4BAD0"),
};

/// Quieter ones for behind plain words.
const DUSK: Look = Look { lights: ["#2E2C6B", "#5A331F", "#1D3570", "#46264F", "#4E3322"], ..NIGHTFALL };
const MORNING: Look =
    Look { lights: ["#BFD3F2", "#FBDDB8", "#B9D8FA", "#CDEBDA", "#FADCE3"], sky: ["#D3E6FA", "#F8EDE4"], ..DAY };

/// Name, app, account and colour of the profiles in the picture.
const PROFILES: [(&str, &str, &str, &str); 4] = [
    ("Work", "Claude", "sara@studio.example", "#2F7DE1"),
    ("Personal", "Claude", "sara@home.example", "#E08A2E"),
    ("Research", "ChatGPT", "lab@uni.example", "#1FA187"),
    ("Team", "ChatGPT", "team@bakery.example", "#D9557F"),
];

fn sky(art: &mut Art, look: &Look, (w, h): Point) {
    let [a, b] = look.sky;
    // Larger than the picture, so the blur has something to take from at the edges.
    let mut scene = rect(-120.0, -120.0, w + 240.0, h + 240.0, 0.0, "url(#sky)", None);
    let long = w.max(h);
    let spots = [(0.16, 0.2, 0.17), (0.86, 0.16, 0.2), (0.62, 0.62, 0.24), (0.1, 0.88, 0.2), (0.94, 0.9, 0.16)];
    for ((x, y, r), light) in spots.into_iter().zip(look.lights) {
        scene += &format!(r#"<circle cx="{}" cy="{}" r="{}" fill="{light}"/>"#, G(x * w), G(y * h), G(r * long));
    }
    art.defs.push(format!(
        concat!(
            r#"<linearGradient id="sky" x1="0" y1="0" x2="1" y2="1"><stop stop-color="{}"/><stop offset="1" "#,
            r#"stop-color="{}"/></linearGradient><clipPath id="all">{}</clipPath>"#,
            r#"<filter id="soft" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="46"/></filter>"#,
            r#"<filter id="haze"><feGaussianBlur stdDeviation="22"/></filter>"#,
            r#"<filter id="drop" x="-20%" y="-20%" width="140%" height="150%"><feDropShadow dx="0" dy="14" "#,
            r##"stdDeviation="18" flood-color="#0A0F26" flood-opacity=".34"/></filter><g id="scene">{}</g>"##
        ),
        a,
        b,
        rect(0.0, 0.0, w, h, 28.0, WHITE, None),
        scene
    ));
    art.add(r##"<g clip-path="url(#all)"><use href="#scene" filter="url(#haze)"/></g>"##);
}

/// A window of an app, with its account and a few lines of a chat.
fn app_window(art: &mut Art, look: &Look, i: usize, (x, y): Point, (w, h): Point) -> String {
    let (name, app, mail, color) = PROFILES[i];
    let (ground, quiet, words) = look.window;
    let mut parts = format!(r#"<g filter="url(#drop)">{}</g>"#, rect(x, y, w, h, 18.0, ground, None));
    parts += &tile(art, x + 16.0, y + 14.0, 30.0, &name[..1], color);
    parts += &art.text((x + 56.0, y + 36.0), name, 20.0, look.ink, Bold, Start);
    let after = art.width(name, 20.0, Bold);
    parts += &art.text((x + 64.0 + after, y + 36.0), app, 18.0, words, Text, Start);
    parts += &format!(r#"<path d="M{} {}H{}" stroke="{quiet}" stroke-width="1.5"/>"#, G(x), G(y + 58.0), G(x + w));
    parts += &art.text((x + 18.0, y + 88.0), mail, 17.0, words, Text, Start);
    let wide = [0.52, 0.44, 0.58, 0.4][i] * w;
    let mut line = y + 112.0;
    let mut n = 0;
    while line + 40.0 < y + h {
        let (long, right) = [(wide, true), (w * 0.62, false), (w * 0.4, true), (w * 0.7, false)][n % 4];
        let left = if right { x + w - 18.0 - long } else { x + 18.0 };
        parts += &rect(left, line, long, 24.0, 12.0, if right { color } else { quiet }, None);
        line += 38.0;
        n += 1;
    }
    parts
}

fn hero<'a>(fonts: &'a Fonts, narrow: bool, look: &Look) -> Art<'a> {
    let size = if narrow { (640.0, 1000.0) } else { (1200.0, 700.0) };
    let mut art = Art::new(
        fonts,
        size,
        "none",
        "RunApart opens four profiles, two of Claude and two of ChatGPT, each in its own window. Then RunApart is closed, and the four windows stay open.",
        13.0,
        5.6,
    );
    let (press, close, back) = (1.7, 7.0, 12.2);
    sky(&mut art, look, size);

    // The windows of the apps lie behind and look out at the edges.
    let (places, frame): ([Point; 4], Point) = if narrow {
        ([(26.0, 28.0), (330.0, 28.0), (26.0, 540.0), (330.0, 540.0)], (284.0, 432.0))
    } else {
        ([(48.0, 34.0), (628.0, 34.0), (48.0, 384.0), (628.0, 384.0)], (524.0, 282.0))
    };
    let opens = |i: usize| press + 0.55 + i as f64 * 0.55;
    for (i, place) in places.into_iter().enumerate() {
        let parts = app_window(&mut art, look, i, place, frame);
        let small = "opacity:0;transform:scale(.86)";
        let full = "opacity:1;transform:scale(1)";
        let steps = vec![
            at(0.0, small),
            at(opens(i), small),
            at(opens(i) + 0.45, full),
            at(back, full),
            at(back + 0.35, small),
            at(art.seconds, small),
        ];
        let part = art.moving(parts, steps, EASE, Some((place.0 + frame.0 / 2.0, place.1 + frame.1 / 2.0)));
        art.add(part);
    }

    // What the picture is about: RunApart is gone, and they are not.
    let (cx, cy) = (size.0 / 2.0, if narrow { 500.0 } else { 350.0 });
    let words = "RunApart is closed. Your copies stay open.";
    let large = if narrow { 24.0 } else { 27.0 };
    let long = art.width(words, large, Bold) + 60.0;
    let pill = format!(
        r#"<g filter="url(#drop)">{}</g>"#,
        rect(cx - long / 2.0, cy - 29.0, long, 58.0, 29.0, look.main.0, None)
    ) + &art.text((cx, cy + large * 0.35), words, large, look.main.1, Bold, Middle);
    let part = art.seen(pill, close + 0.6, back - 0.1, 0.3, 10.0);
    art.add(part);

    let (x, y, w, h) = if narrow { (68.0, 196.0, 504.0, 608.0) } else { (180.0, 96.0, 840.0, 508.0) };
    let (window, closer, button) = own_window(&mut art, look, (x, y, w, h), narrow, &opens, press);
    let here = "opacity:1;transform:scale(1)";
    let gone = "opacity:0;transform:scale(.94)";
    let steps = vec![
        at(0.0, here),
        at(close, here),
        at(close + 0.35, gone),
        at(back + 0.2, gone),
        at(back + 0.65, here),
        at(art.seconds, here),
    ];
    let part = art.moving(window, steps, EASE, Some((x + w / 2.0, y + h / 2.0)));
    art.add(part);

    let rest = (x + w * 0.62, y + h * 0.72);
    let away = (size.0 - 90.0, size.1 - 60.0);
    let path = [
        (0.0, rest),
        (0.6, rest),
        (1.45, button),
        (2.2, button),
        (3.2, rest),
        (5.9, rest),
        (6.75, closer),
        (7.4, closer),
        (8.4, away),
        (12.0, away),
        (13.0, rest),
    ];
    arrow(&mut art, &path, &[press, close - 0.05]);
    art
}

/// The window of RunApart as it is, on glass. Answers where to close it and where Open all is.
fn own_window(
    art: &mut Art,
    look: &Look,
    (x, y, w, h): (f64, f64, f64, f64),
    narrow: bool,
    opens: &dyn Fn(usize) -> f64,
    press: f64,
) -> (String, Point, Point) {
    use egui_phosphor::regular as ph;
    let rim = Some((look.rim, 1.5));
    art.defs.push(mark_colours());
    art.defs.push(format!(r#"<clipPath id="win">{}</clipPath>"#, rect(x, y, w, h, 26.0, WHITE, None)));
    let mut all = format!(
        r##"<g filter="url(#drop)">{}</g><g clip-path="url(#win)"><use href="#scene" filter="url(#soft)"/></g>"##,
        rect(x + 2.0, y + 2.0, w - 4.0, h - 4.0, 26.0, look.sky[0], None)
    );
    all += &rect(x, y, w, h, 26.0, look.veil, rim);
    // The three buttons of a Mac window. The first one closes it.
    for (n, color) in ["#FF5F57", "#FEBC2E", "#28C840"].into_iter().enumerate() {
        all +=
            &format!(r#"<circle cx="{}" cy="{}" r="6.5" fill="{color}"/>"#, G(x + 25.0 + n as f64 * 21.0), G(y + 23.0));
    }
    let closer = (x + 25.0, y + 23.0);

    // The rail.
    let (rx, ry, rw) = (x + 12.0, y + 42.0, 54.0);
    all += &rect(rx, ry, rw, h - 54.0, 16.0, look.sheet, rim);
    let mid = rx + rw / 2.0;
    all += &mark((mid - 18.0, ry + 9.0), 36.0);
    for (n, symbol) in [ph::SQUARES_FOUR, ph::PLAY_CIRCLE, ph::ARCHIVE].into_iter().enumerate() {
        let cy = ry + 78.0 + n as f64 * 44.0;
        if n == 0 {
            all += &rect(rx + 8.0, cy - 19.0, 38.0, 38.0, 10.0, look.chosen, None);
        }
        all += &art.icon((mid, cy), symbol, 20.0, look.ink);
    }
    all += &art.icon((mid, y + h - 36.0), ph::INFO, 20.0, look.ink);

    // The head.
    let left = rx + rw + 10.0;
    all += &art.text((left + 6.0, y + 63.0), "RunApart", 19.0, look.ink, Wide, Start);
    let theme = if look.ink == WHITE { ph::MOON } else { ph::SUN };
    for (from_end, symbol) in [(70.0, theme), (30.0, ph::GEAR_SIX)] {
        let cx = x + w - from_end;
        all += &rect(cx - 17.0, y + 39.0, 34.0, 34.0, 17.0, look.button, rim);
        all += &art.icon((cx, y + 56.0), symbol, 18.0, look.ink);
    }
    let nw = 130.0;
    let nx = x + w - 94.0 - nw;
    all += &rect(nx, y + 39.0, nw, 34.0, 17.0, look.main.0, None);
    all += &art.icon((nx + 20.0, y + 56.0), ph::PLUS, 16.0, look.main.1);
    all += &art.text((nx + 33.0, y + 61.0), "New profile", 15.0, look.main.1, Bold, Start);
    if !narrow {
        all += &rect(nx - 196.0, y + 39.0, 188.0, 34.0, 17.0, look.button, rim);
        all += &art.icon((nx - 178.0, y + 56.0), ph::MAGNIFYING_GLASS, 17.0, look.ink);
        all += &art.text((nx - 162.0, y + 61.0), "Search profiles", 15.0, look.soft, Text, Start);
    }

    // The apps.
    let (top, low) = (y + 84.0, y + h - 12.0);
    let mut list = left;
    if !narrow {
        let aw = 206.0;
        all += &rect(left, top, aw, low - top, 16.0, look.sheet, rim);
        all += &art.text((left + 14.0, top + 28.0), "Apps", 15.5, look.ink, Wide, Start);
        all += &art.icon((left + aw - 24.0, top + 22.0), ph::STACK, 18.0, look.ink);
        all += &rect(left + 7.0, top + 42.0, aw - 14.0, 38.0, 10.0, look.chosen, None);
        all += &art.icon((left + 28.0, top + 61.0), ph::SQUARES_FOUR, 19.0, look.ink);
        all += &art.text((left + 50.0, top + 66.0), "All apps", 15.5, look.ink, Text, Start);
        let apps = [("Claude", "2"), ("ChatGPT", "2"), ("Antigravity", "0"), ("Cursor", "0"), ("Kimi", "0")];
        for (n, (name, count)) in apps.into_iter().enumerate() {
            let cy = top + 101.0 + n as f64 * 40.0;
            all += &rect(left + 15.0, cy - 13.0, 26.0, 26.0, 7.0, look.button, rim);
            all += &art.text((left + 28.0, cy + 5.0), &name[..1], 14.0, look.ink, Bold, Middle);
            all += &art.text((left + 50.0, cy + 5.0), name, 15.5, look.ink, Text, Start);
            all += &art.text((left + aw - 20.0, cy + 5.0), count, 15.0, look.soft, Text, Middle);
        }
        all += &rect(left + 10.0, low - 44.0, aw - 20.0, 34.0, 17.0, look.button, rim);
        all += &art.icon((left + aw / 2.0 - 38.0, low - 27.0), ph::PLUS, 15.0, look.ink);
        all += &art.text((left + aw / 2.0 - 25.0, low - 22.0), "Add app", 15.0, look.ink, Text, Start);
        list = left + aw + 9.0;
    }

    // The profiles.
    let (pw, tall) = (x + w - 12.0 - list, if narrow { 66.0 } else { 58.0 });
    all += &rect(list, top, pw, low - top, 16.0, look.sheet, rim);
    all += &art.text((list + 16.0, top + 28.0), "Profiles", 15.5, look.ink, Wide, Start);
    all += &rect(list + pw - 90.0, top + 7.0, 80.0, 31.0, 15.5, look.button, rim);
    all += &art.text((list + pw - 72.0, top + 28.0), "All", 15.0, look.ink, Text, Start);
    all += &art.icon((list + pw - 28.0, top + 23.0), ph::CARET_DOWN, 14.0, look.ink);
    for (i, (name, app, _, color)) in PROFILES.into_iter().enumerate() {
        let cy = top + 46.0 + (i as f64 + 0.5) * tall;
        if i > 0 {
            let line = cy - tall / 2.0;
            let (from, to) = (G(list + 16.0), G(list + pw - 16.0));
            all += &format!(r#"<path d="M{from} {}H{to}" stroke="{}" stroke-width="1.5"/>"#, G(line), look.line);
        }
        all += &tile(art, list + 16.0, cy - 18.0, 36.0, &name[..1], color);
        all += &art.text((list + 63.0, cy - 2.0), name, 16.0, look.ink, Bold, Start);
        all += &art.text((list + 63.0, cy + 16.0), app, 14.0, look.soft, Text, Start);
        let (bx, dot) = (list + pw - 118.0, list + pw - if narrow { 210.0 } else { 216.0 });
        all += &rect(bx, cy - 15.5, 74.0, 31.0, 15.5, look.button, rim);
        all += &art.icon((list + pw - 24.0, cy), ph::DOTS_THREE, 20.0, look.ink);
        // Closed first, then running.
        for (state, color, does, from, until, first) in [
            ("Closed", look.shut, "Open", 0.0, opens(i) + 0.2, true),
            ("Running", look.live, "Show", opens(i) + 0.2, art.end(), false),
        ] {
            let part = format!(r#"<circle cx="{}" cy="{}" r="5" fill="{color}"/>"#, G(dot), G(cy))
                + &art.text((dot + 12.0, cy + 5.0), state, 15.0, look.ink, Text, Start)
                + &art.text((bx + 37.0, cy + 5.0), does, 15.0, look.ink, Text, Middle);
            all += &art.blink(part, from, until, first);
        }
    }

    // The foot.
    let line = low - 48.0;
    let (from, to) = (G(list + 16.0), G(list + pw - 16.0));
    all += &format!(r#"<path d="M{from} {}H{to}" stroke="{}" stroke-width="1.5"/>"#, G(line), look.line);
    for n in 0..=4 {
        let begin = if n == 0 { 0.0 } else { opens(n - 1) + 0.2 };
        let end = if n == 4 { art.end() } else { opens(n) + 0.2 };
        let words = if n == 0 { "4 profiles".to_owned() } else { format!("4 profiles · {n} running") };
        let part = art.text((list + 17.0, low - 19.0), &words, 15.0, look.soft, Text, Start);
        all += &art.blink(part, begin, end, n == 0);
    }
    let (ow, ox) = (108.0, list + pw - 118.0);
    let ground = rect(ox, low - 41.0, ow, 34.0, 17.0, look.button, rim);
    let steps = scale(&[(0.0, 1.0), (press - 0.06, 1.0), (press, 0.94), (press + 0.18, 1.0), (art.seconds, 1.0)]);
    let inside = ground
        + &art.icon((ox + 20.0, low - 24.0), ph::PLAY, 15.0, look.ink)
        + &art.text((ox + 34.0, low - 19.0), "Open all", 15.0, look.ink, Text, Start);
    all += &art.moving(inside, steps, EASE, Some((ox + ow / 2.0, low - 24.0)));
    (all, closer, (ox + ow * 0.6, low - 22.0))
}

/// The mark of RunApart, the same drawing as in the app's `icon.rs`.
fn mark((x, y): Point, size: f64) -> String {
    let window = |n: usize, more: &str| {
        format!(
            r#"<rect x="-15" y="-30" width="30" height="60" rx="8.5" transform="translate({} 50) skewY(-24.7)" {more}/>"#,
            31 + 19 * n
        )
    };
    let mut all = format!(
        r##"<g transform="translate({} {}) scale({})"><rect width="100" height="100" rx="23" fill="url(#mark)"/>"##,
        G(x),
        G(y),
        size / 100.0
    );
    for n in [2, 1] {
        all += &format!(
            "<g mask=\"url(#gap{n})\">{}{}</g>",
            window(n, &format!(r##"fill="url(#win{n})""##)),
            window(n, r##"fill="url(#winshade)""##)
        );
    }
    all += &window(0, r##"fill="url(#win0)""##);
    for (cx, cy) in [(22.6, 31.5), (27.6, 29.2), (32.6, 26.9)] {
        all += &format!(r##"<circle cx="{cx}" cy="{cy}" r="1.45" fill="#9AA6C0"/>"##);
    }
    all + "</g>"
}

/// The colours of the mark, and what keeps its windows apart.
fn mark_colours() -> String {
    let down = |id: &str, from: &str, to: &str| {
        format!(
            r#"<linearGradient id="{id}" x1="0" y1="0" x2="0" y2="1"><stop stop-color="{from}"/><stop offset="1" stop-color="{to}"/></linearGradient>"#
        )
    };
    let gap = |n: usize| {
        format!(
            r##"<mask id="gap{n}" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="100"><rect width="100" height="100" fill="#FFF"/><rect x="-15" y="-30" width="30" height="60" rx="8.5" transform="translate({} 50) skewY(-24.7)" fill="#000" stroke="#000" stroke-width="5"/></mask>"##,
            31 + 19 * (n - 1)
        )
    };
    [
        r##"<linearGradient id="mark" x1=".2" y1="0" x2=".7" y2="1"><stop stop-color="#424752"/><stop offset=".45" stop-color="#1E222C"/><stop offset="1" stop-color="#0A0B10"/></linearGradient>"##.to_owned(),
        down("win0", "#FFF", "#D3DDF2"),
        down("win1", "#7FB2FF", "#2F6CF6"),
        down("win2", "#3F6BE0", "#1F3B9C"),
        r##"<linearGradient id="winshade"><stop offset=".3" stop-color="#050812" stop-opacity=".5"/><stop offset=".85" stop-color="#050812" stop-opacity="0"/></linearGradient>"##.to_owned(),
        gap(1),
        gap(2),
    ]
    .concat()
}

/// The mark alone, for the head of the README.
fn logo(folder: &Path) -> Result<()> {
    let drawing = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" role="img" aria-label="RunApart"><defs>{}</defs>{}</svg>"#,
        mark_colours(),
        mark((0.0, 0.0), 100.0)
    );
    Ok(std::fs::write(folder.join("logo.svg"), drawing + "\n")?)
}

// ---- 2. Choose, sign in once, open again ----------------------------------------------------------------

fn steps(fonts: &Fonts, narrow: bool) -> Art<'_> {
    let mut art = Art::new(
        fonts,
        if narrow { (640.0, 1368.0) } else { (1200.0, 492.0) },
        "none",
        "How it works. Choose how many copies you want. Sign in, one after another. Next time, open all of them with one click.",
        13.0,
        11.3,
    );
    sky(&mut art, &DUSK, if narrow { (640.0, 1368.0) } else { (1200.0, 492.0) });
    let heads = [
        ("Choose how many", "Click + or type the number."),
        ("Sign in, one by one", "RunApart opens the next copy."),
        ("Open all", "Then close RunApart. They stay."),
    ];
    let (w, tall) = if narrow { (552.0, 288.0) } else { (344.0, 304.0) };
    let places = [0.0, 1.0, 2.0].map(|i| if narrow { (44.0, 44.0 + i * 452.0) } else { (48.0 + i * 380.0, 52.0) });
    for (i, ((x, y), (head, line))) in places.into_iter().zip(heads).enumerate() {
        let begin = [0.3, 3.0, 8.2][i];
        // A ring around the number shows where the story is.
        let (cx, cy) = (x + 24.0, y + 24.0);
        let circle = |r: &str| format!(r#"<circle cx="{}" cy="{}" {r}/>"#, G(cx), G(cy));
        art.add(circle(r##"r="22" fill="none" stroke="#5A6190" stroke-width="4""##));
        let grows = scale(&[(0.0, 0.0), (begin, 0.0), (begin + 0.35, 1.0), (12.3, 1.0), (12.6, 0.0), (13.0, 0.0)]);
        let part = art.moving(circle(&format!(r#"r="24" fill="{PALE}""#)), grows, SPRING, Some((cx, cy)));
        art.add(part);
        let number = art.text((cx, y + 33.0), &(i + 1).to_string(), 26.0, NIGHT, Wide, Middle);
        let shows = opacity(&[(0.0, 0.0), (begin, 0.0), (begin + 0.2, 1.0), (12.3, 1.0), (12.6, 0.0), (13.0, 0.0)]);
        let part = art.moving(number, shows, EASE, None);
        art.add(part);
        let (big, small, under) = if narrow { (27.0, 23.0, 53.0) } else { (20.5, 18.5, 48.0) };
        art.say(x + 62.0, y + 22.0, head, big, WHITE, Wide);
        art.say(x + 62.0, y + under, line, small, "#D5D8E6", Text);
        art.add(rect(x, y + 84.0, w, tall, 24.0, WHITE, None));
    }

    // Choose how many.
    let (x, y) = (places[0].0, places[0].1 + 84.0);
    let (clicks, go) = ([1.0, 1.5], 2.3);
    let top = y + (tall - 176.0) / 2.0;
    art.say(x + 28.0, top + 26.0, "ChatGPT", 24.0, INK, Wide);
    let plus = number_box(&mut art, (x + 28.0, top + 48.0), (w - 56.0, 58.0), &clicks, 12.5);
    art.add(rect(x + 28.0, top + 122.0, w - 56.0, 54.0, 27.0, TINT, None));
    changing(&mut art, &clicks, 12.5, |art, n| {
        art.text((x + w / 2.0, top + 157.0), &open_words(n), 21.0, BLUE, Bold, Middle)
    });
    let button = (x + w / 2.0 + 70.0, top + 154.0);
    let first = (plus.0 - 30.0, plus.1 + 70.0);

    // Sign in.
    let (x, y) = (places[1].0, places[1].1 + 84.0);
    let top = y + (tall - 222.0) / 2.0;
    let part = tile(&mut art, x + 28.0, top, 34.0, "3", COPIES[1]);
    art.add(part);
    art.say(x + 74.0, top + 25.0, "ChatGPT 3", 22.0, INK, Bold);
    art.add(rect(x + 28.0, top + 54.0, w - 56.0, 54.0, 16.0, WHITE, Some((EDGE, 2.0))));
    let mail = PEOPLE[1].1;
    let long = art.width(mail, 20.0, Text);
    art.defs.push(format!(
        r#"<clipPath id="field"><rect x="{}" y="{}" width="{}" height="50"/></clipPath>"#,
        G(x + 40.0),
        G(top + 56.0),
        G(w - 82.0)
    ));
    let words = art.text((x + 44.0, top + 88.0), mail, 20.0, INK, Text, Start);
    let cover = rect(x + 44.0, top + 60.0, w - 90.0, 42.0, 0.0, WHITE, None)
        + &rect(x + 44.0, top + 68.0, 2.5, 26.0, 0.0, BLUE, None);
    let slide = |second, by: f64| at(second, format!("transform:translateX({}px)", G(by)));
    let typed = long + 6.0;
    let types = vec![
        slide(0.0, 0.0),
        slide(3.4, 0.0),
        slide(4.7, typed),
        slide(12.4, typed),
        slide(12.6, 0.0),
        slide(13.0, 0.0),
    ];
    let cover = art.moving(cover, types, &format!("steps({})", mail.len()), None);
    art.add(format!(r##"<g clip-path="url(#field)">{words}{cover}</g>"##));
    let cell = (w - 56.0 - 5.0 * 8.0) / 6.0;
    for (i, digit) in ["4", "0", "2", "9", "1", "6"].into_iter().enumerate() {
        let cx = x + 28.0 + i as f64 * (cell + 8.0);
        art.add(rect(cx, top + 124.0, cell, 46.0, 12.0, MIST, None));
        let digit = art.text((cx + cell / 2.0, top + 155.0), digit, 23.0, INK, Bold, Middle);
        let part = art.seen(digit, 5.2 + i as f64 * 0.22, 12.4, 0.08, 0.0);
        art.add(part);
    }
    let done = tick(x + 41.0, top + 208.0, 26.0, GREEN)
        + &art.text((x + 64.0, top + 215.0), "Signed in", 18.5, GREEN, Bold, Start);
    let part = art.seen(done, 6.9, 12.4, 0.25, 8.0);
    art.add(part);

    // Open everything.
    let (x, y) = (places[2].0, places[2].1 + 84.0);
    let row = if narrow { 56.0 } else { 66.0 };
    let top = y + (tall - 58.0 - 3.0 * row) / 2.0;
    let press = 8.9;
    let pressed = opacity(&[(0.0, 1.0), (press - 0.05, 1.0), (press, 0.7), (press + 0.2, 1.0), (13.0, 1.0)]);
    let part = art.moving(rect(x + 28.0, top, w - 56.0, 50.0, 25.0, BLUE, None), pressed, EASE, None);
    art.add(part);
    let words = art.text((x + w / 2.0, top + 33.0), "Open all", 21.0, WHITE, Bold, Middle);
    art.add(words);
    for (i, (name, number, color)) in
        [("Claude 2", "2", COPIES[0]), ("ChatGPT 2", "2", COPIES[3]), ("ChatGPT 3", "3", COPIES[1])]
            .into_iter()
            .enumerate()
    {
        let ry = top + 58.0 + i as f64 * row + (row - 40.0) / 2.0 + 4.0;
        let part = tile(&mut art, x + 28.0, ry, 38.0, number, color);
        art.add(part);
        art.say(x + 80.0, ry + 17.0, name, 19.0, INK, Bold);
        let opens = press + 0.35 + i as f64 * 0.4;
        let dot = |look: &str| format!(r#"<circle cx="{}" cy="{}" {look}/>"#, G(x + 86.0), G(ry + 31.0));
        let at = (x + 98.0, ry + 37.0);
        let shut = dot(&format!(r#"r="4.5" fill="none" stroke="{EDGE}" stroke-width="1.6""#))
            + &art.text(at, "Closed", 16.5, MUTED, Text, Start);
        let part = art.blink(shut, 0.0, opens, true);
        art.add(part);
        let live = dot(&format!(r#"r="5.5" fill="{GREEN}""#)) + &art.text(at, "Running", 16.5, INK, Text, Start);
        let part = art.blink(live, opens, art.end(), false);
        art.add(part);
    }
    let target = (x + w / 2.0 + 80.0, top + 28.0);
    let aside = (places[1].0 + w - 60.0, places[1].1 + 84.0 + tall - 30.0);
    let away = (x + w - 50.0, y + tall - 34.0);
    let path = [
        (0.0, first),
        (0.4, first),
        (0.9, plus),
        (1.6, plus),
        (2.15, button),
        (2.8, button),
        (3.2, aside),
        (8.2, aside),
        (8.75, target),
        (9.3, target),
        (10.2, away),
        (12.4, away),
        (13.0, first),
    ];
    arrow(&mut art, &path, &[clicks[0], clicks[1], go, press]);
    art
}

// ---- 3. One folder for each copy --------------------------------------------------------------------------

fn folders(fonts: &Fonts, narrow: bool) -> Art<'_> {
    let mut art = Art::new(
        fonts,
        if narrow { (640.0, 1190.0) } else { (1200.0, 660.0) },
        "none",
        "Every copy has its own folder for its login, chats and settings. Removing one copy leaves the others as they are.",
        13.0,
        6.4,
    );
    sky(&mut art, &MORNING, if narrow { (640.0, 1190.0) } else { (1200.0, 660.0) });
    let (places, w): ([Point; 4], f64);
    if narrow {
        art.say(44.0, 92.0, "Every copy has", 46.0, INK, Wide);
        art.say(44.0, 150.0, "its own folder.", 46.0, INK, Wide);
        (places, w) = ([(44.0, 196.0), (336.0, 196.0), (44.0, 664.0), (336.0, 664.0)], 260.0);
    } else {
        art.say(56.0, 100.0, "Every copy has its own folder.", 46.0, INK, Wide);
        (places, w) = ([0.0, 1.0, 2.0, 3.0].map(|i| (56.0 + i * 278.0, 148.0)), 254.0);
    }
    let looks = [
        ("Your normal Claude", "", "#56657A"),
        ("Claude 2", "2", COPIES[0]),
        ("Claude 3", "3", COPIES[1]),
        ("Claude 4", "4", COPIES[2]),
    ];
    let (gone, back) = (7.6, 11.8);
    const FALL: &str = "cubic-bezier(.5,0,.8,.6)";
    for (i, ((x, y), (name, number, color))) in places.into_iter().zip(looks).enumerate() {
        let mut parts = rect(x, y, w, 118.0, 18.0, WHITE, None) + &hline(x, y + 46.0, w);
        if number.is_empty() {
            parts += &art.text((x + 16.0, y + 30.0), name, 19.0, INK, Bold, Start);
        } else {
            parts += &tile(&mut art, x + 12.0, y + 9.0, 28.0, number, color);
            parts += &art.text((x + 50.0, y + 30.0), name, 19.0, INK, Bold, Start);
        }
        let short = [120.0, 90.0, 140.0, 100.0][i];
        parts += &rect(x + 16.0, y + 62.0, [130.0, 160.0, 110.0, 146.0][i], 14.0, 7.0, LINE, None);
        parts += &rect(x + w - 16.0 - short, y + 88.0, short, 14.0, 7.0, color, None);
        // Its own line down, and its own folder.
        let (cx, down, fy) = (x + w / 2.0, y + 118.0, y + 184.0);
        parts += &format!(
            r#"<path d="M{} {}V{}" stroke="{color}" stroke-width="4" stroke-dasharray="2 9" stroke-linecap="round"/>"#,
            G(cx),
            G(down),
            G(fy + 14.0)
        );
        parts += &format!(
            concat!(
                r#"<path d="M{} {}a12 12 0 0 1 12 -12h70a12 12 0 0 1 9 4l14 16h{}a12 12 0 0 1 12 12v196"#,
                r#"a14 14 0 0 1 -14 14h-{}a14 14 0 0 1 -14 -14Z" fill="{}"/>"#
            ),
            G(x),
            G(fy + 14.0),
            G(w - 117.0),
            G(w - 28.0),
            color
        );
        for (k, what) in ["Login", "Chats", "Settings"].into_iter().enumerate() {
            let ry = fy + 48.0 + k as f64 * 60.0;
            let lands = 0.9 + k as f64 * 1.3 + i as f64 * 0.22;
            parts += &rect(x + 16.0, ry, w - 32.0, 48.0, 10.0, "#FFFFFF2E", None);
            let row = rect(x + 16.0, ry, w - 32.0, 48.0, 10.0, WHITE, None)
                + &art.text((x + 34.0, ry + 31.0), what, 20.0, INK, Bold, Start)
                + &tick(x + w - 42.0, ry + 24.0, 24.0, color);
            parts += &art.seen(row, lands, 12.3, 0.2, 0.0);
            // What falls down the line arrives as that row.
            let fall =
                |second, seen: u8, by: f64| at(second, format!("opacity:{seen};transform:translateY({}px)", G(by)));
            let far = fy - down + 8.0;
            let steps = vec![
                fall(0.0, 0, 0.0),
                fall(lands - 0.62, 0, 0.0),
                fall(lands - 0.55, 1, 0.0),
                fall(lands - 0.05, 1, far),
                fall(lands, 0, far),
                fall(13.0, 0, far),
            ];
            let drop = rect(cx - 11.0, down - 8.0, 22.0, 22.0, 6.0, color, None);
            parts += &art.moving(drop, steps, FALL, None);
        }
        if i == 3 {
            let here = "opacity:1;transform:translateY(0px) rotate(0deg)";
            let away = "opacity:0;transform:translateY(90px) rotate(5deg)";
            let steps = vec![
                at(0.0, here),
                at(gone, here),
                at(gone + 0.7, away),
                at(back, away),
                at(back + 0.4, here),
                at(13.0, here),
            ];
            parts = art.moving(parts, steps, "cubic-bezier(.5,0,.8,.4)", Some((x + w / 2.0, y + 220.0)));
        }
        art.add(parts);
    }
    let (x, y) = places[3];
    let words = art.text((x + w / 2.0, y + 200.0), "Removed.", 24.0, INK, Bold, Middle)
        + &art.text((x + w / 2.0, y + 232.0), "The others stay.", 22.0, MUTED, Text, Middle);
    let part = art.seen(words, gone + 0.7, back - 0.2, 0.25, 0.0);
    art.add(part);
    let line = "Nothing mixes with another copy or with your normal app.";
    if narrow {
        art.say(44.0, 1148.0, line, 20.5, INK, Text)
    } else {
        art.say(56.0, 624.0, line, 24.0, INK, Text)
    }
    art
}
