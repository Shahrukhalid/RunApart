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
    let fonts =
        Fonts::load([(Wide, &app.join("Strong.ttf")), (Bold, &app.join("Strong.ttf")), (Text, &app.join("Text.ttf"))])?;
    let out = Path::new("docs/readme");
    for (narrow, end) in [(false, ""), (true, "-phone")] {
        hero(&fonts, narrow, &DAY).save(out, &format!("hero{end}"))?;
        hero(&fonts, narrow, &NIGHTFALL).save(out, &format!("hero-dark{end}"))?;
        steps(&fonts, narrow).save(out, &format!("how-it-works{end}"))?;
        shortcut(&fonts, narrow).save(out, &format!("shortcut{end}"))?;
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
    let words = art.text((x + size / 2.0, y + size * 0.68), number, size * 0.5, WHITE, Bold, Middle);
    // Round, as profiles are in the app.
    format!(
        r#"<circle cx="{0}" cy="{1}" r="{2}" fill="{color}"/>"#,
        G(x + size / 2.0),
        G(y + size / 2.0),
        G(size / 2.0)
    ) + &words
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

// ---- 1. Everything opens, RunApart closes, and what it opened stays -----------------------------------

/// The colours of the app in one theme, and what is around its window.
struct Look {
    sky: [&'static str; 2],
    lights: [&'static str; 5],
    page: &'static str,
    card: &'static str,
    chosen: &'static str,
    button: &'static str,
    rim: &'static str,
    ink: &'static str,
    soft: &'static str,
    main: (&'static str, &'static str),
    live: &'static str,
    shut: &'static str,
    window: (&'static str, &'static str, &'static str),
}

const DAY: Look = Look {
    sky: ["#F1EFF0", "#E3E0E6"],
    lights: ["#FFFFFF", "#FBE0D3", "#D3D6F8", "#EDEBEC", "#E3D6F3"],
    page: "#FCFCFB",
    card: "#FFFFFF",
    chosen: "#EDECEA",
    button: "#F3F3F1",
    rim: "#E6E5E2",
    ink: "#1D1C1A",
    soft: "#5E5C57",
    main: ("#23221F", "#FFFFFF"),
    live: "#0B7A45",
    shut: "#8A91A0",
    window: ("#FFFFFF", "#E6E9EF", "#545C6B"),
};
const NIGHTFALL: Look = Look {
    sky: ["#262429", "#0F0E12"],
    lights: ["#33334A", "#5A3A32", "#35408E", "#1B1A20", "#4A3A78"],
    page: "#181817",
    card: "#1F1F1E",
    chosen: "#2C2C2A",
    button: "#292927",
    rim: "#31302E",
    ink: "#EEEDEA",
    soft: "#AAA8A2",
    main: ("#EEEDEA", "#1A1918"),
    live: "#43D695",
    shut: "#8B929F",
    window: ("#1F1F1E", "#363634", "#AAA8A2"),
};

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

/// The window of RunApart as it is. Answers where to close it and where Open all is.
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
    let mut all = format!(r##"<g filter="url(#drop)">{}</g>"##, rect(x, y, w, h, 24.0, look.page, rim));
    // The three buttons of a Mac window. The first one closes it.
    for (n, color) in ["#FF5F57", "#FEBC2E", "#28C840"].into_iter().enumerate() {
        all +=
            &format!(r#"<circle cx="{}" cy="{}" r="6.5" fill="{color}"/>"#, G(x + 26.0 + n as f64 * 21.0), G(y + 25.0));
    }
    let closer = (x + 26.0, y + 25.0);

    // The bar at the side.
    let bw = if narrow { 70.0 } else { 204.0 };
    all += &mark((x + 19.0, y + 47.0), 32.0);
    if !narrow {
        all += &art.text((x + 60.0, y + 70.0), "RunApart", 17.0, look.ink, Bold, Start);
    }
    let lines = [(ph::SQUARES_FOUR, "Profiles", ""), (ph::STACK, "All copies", "4"), (ph::ARCHIVE, "Put away", "")];
    for (n, (symbol, words, count)) in lines.into_iter().enumerate() {
        let cy = y + 112.0 + n as f64 * 38.0;
        if n == 1 {
            all += &rect(x + 12.0, cy - 17.0, bw - 24.0, 34.0, 10.0, look.chosen, None);
        }
        all += &art.icon((x + 34.0, cy), symbol, 19.0, look.ink);
        if !narrow {
            all += &art.text((x + 56.0, cy + 5.0), words, 15.0, look.ink, if n == 1 { Bold } else { Text }, Start);
            all += &art.text((x + bw - 28.0, cy + 5.0), count, 14.0, look.soft, Bold, Middle);
        }
    }
    if !narrow {
        all += &art.text((x + 26.0, y + 248.0), "Apps", 13.5, look.soft, Text, Start);
    }
    let apps = [("Claude", "2"), ("ChatGPT", "2"), ("Cursor", ""), ("DeepSeek", ""), ("Kimi", "")];
    for (n, (name, count)) in apps.into_iter().enumerate() {
        let cy = y + if narrow { 236.0 } else { 276.0 } + n as f64 * 36.0;
        all += &rect(x + 22.0, cy - 12.0, 24.0, 24.0, 7.0, look.card, rim);
        all += &art.text((x + 34.0, cy + 5.0), &name[..1], 13.0, look.ink, Bold, Middle);
        if !narrow {
            all += &art.text((x + 56.0, cy + 5.0), name, 15.0, look.ink, Text, Start);
            all += &art.text((x + bw - 28.0, cy + 5.0), count, 14.0, look.soft, Bold, Middle);
        }
    }

    // The head.
    let (left, right) = (x + bw + 14.0, x + w - 24.0);
    all += &art.text((left, y + 58.0), "All copies", 25.0, look.ink, Bold, Start);
    let theme = if look.page == NIGHTFALL.page { ph::MOON } else { ph::SUN };
    for (from_end, symbol) in [(46.0, theme), (10.0, ph::GEAR_SIX)] {
        all += &art.icon((right - from_end, y + 50.0), symbol, 19.0, look.ink);
    }
    let nw = 132.0;
    let nx = right - 72.0 - nw;
    all += &rect(nx, y + 32.0, nw, 36.0, 10.0, look.main.0, None);
    all += &art.icon((nx + 20.0, y + 50.0), ph::PLUS, 16.0, look.main.1);
    all += &art.text((nx + 34.0, y + 55.0), "New profile", 15.0, look.main.1, Bold, Start);

    // How many there are, and all of them at once.
    for n in 0..=4 {
        let begin = if n == 0 { 0.0 } else { opens(n - 1) + 0.2 };
        let end = if n == 4 { art.end() } else { opens(n) + 0.2 };
        let part = art.text((left, y + 107.0), &format!("4 profiles, {n} running"), 15.0, look.soft, Text, Start);
        all += &art.blink(part, begin, end, n == 0);
    }
    let (ow, oy) = (108.0, y + 84.0);
    let ox = right - ow;
    let steps = scale(&[(0.0, 1.0), (press - 0.06, 1.0), (press, 0.94), (press + 0.18, 1.0), (art.seconds, 1.0)]);
    let inside = rect(ox, oy, ow, 34.0, 10.0, look.card, rim)
        + &art.icon((ox + 20.0, oy + 17.0), ph::PLAY, 15.0, look.ink)
        + &art.text((ox + 34.0, oy + 22.0), "Open all", 15.0, look.ink, Text, Start);
    all += &art.moving(inside, steps, EASE, Some((ox + ow / 2.0, oy + 17.0)));

    // A card for each profile.
    let (gap, top) = (16.0, y + 136.0);
    let (columns, tall) = if narrow { (1, 100.0) } else { (2, 148.0) };
    let cw = (right - left - gap * (columns as f64 - 1.0)) / columns as f64;
    for (i, (name, app, _, color)) in PROFILES.into_iter().enumerate() {
        let (cx, cy) = (
            left + (i % columns) as f64 * (cw + gap),
            top + (i / columns) as f64 * (tall + if narrow { 12.0 } else { gap }),
        );
        all += &rect(cx, cy, cw, tall, 16.0, look.card, rim);
        all += &tile(art, cx + 18.0, cy + 18.0, 44.0, &name[..1], color);
        // Which app it is, in the corner of its mark.
        all += &rect(cx + 44.0, cy + 44.0, 22.0, 22.0, 7.0, look.card, rim);
        all += &art.text((cx + 55.0, cy + 60.0), &app[..1], 12.5, look.ink, Bold, Middle);
        all += &art.text((cx + 78.0, cy + 38.0), name, 18.0, look.ink, Bold, Start);
        all += &art.text((cx + 78.0, cy + 58.0), app, 14.5, look.soft, Text, Start);
        let (bx, by) = (cx + cw - 90.0, cy + tall - if narrow { 66.0 } else { 50.0 });
        let dot = if narrow { (cx + 184.0, cy + 50.0) } else { (cx + 24.0, by + 17.0) };
        // Closed first, then running.
        for (state, color, does, from, until, first) in [
            ("Ready", look.shut, "Open", 0.0, opens(i) + 0.2, true),
            ("Running", look.live, "Show", opens(i) + 0.2, art.end(), false),
        ] {
            let part = format!(r#"<circle cx="{}" cy="{}" r="5" fill="{color}"/>"#, G(dot.0), G(dot.1))
                + &art.text((dot.0 + 13.0, dot.1 + 5.0), state, 15.0, look.ink, Text, Start)
                + &rect(bx, by, 74.0, 34.0, 10.0, look.button, None)
                + &art.text((bx + 37.0, by + 22.0), does, 15.0, look.ink, Bold, Middle);
            all += &art.blink(part, from, until, first);
        }
    }
    (all, closer, (ox + ow * 0.6, oy + 20.0))
}

/// The mark of RunApart, as it is drawn in packaging/icon.svg.
const ICON: &str = include_str!("../../../packaging/icon.svg");

/// It once more inside another picture, with names of its own for its colours.
fn mark((x, y): Point, size: f64) -> String {
    let (_, inside) = ICON.split_once('>').expect("an svg");
    let inside = inside.trim_end().trim_end_matches("</svg>");
    let inside = inside.replace("id=\"", "id=\"mk-").replace("url(#", "url(#mk-");
    format!(r#"<svg x="{}" y="{}" width="{size}" height="{size}" viewBox="0 0 1024 1024">{inside}</svg>"#, G(x), G(y))
}

/// The mark alone, for the head of the README.
fn logo(folder: &Path) -> Result<()> {
    Ok(std::fs::write(folder.join("logo.svg"), ICON.trim_end().to_owned() + "\n")?)
}

/// A number with its words. The ring around it fills when the story gets there.
fn numbered(art: &mut Art, narrow: bool, n: usize, (x, y): Point, begin: f64, (head, line): (&str, &str)) {
    let (cx, cy, all) = (x + 24.0, y + 24.0, art.seconds);
    let circle = |r: &str| format!(r#"<circle cx="{}" cy="{}" {r}/>"#, G(cx), G(cy));
    art.add(circle(r##"r="22" fill="none" stroke="#4A4F5C" stroke-width="4""##));
    let shown = |soon| [(0.0, 0.0), (begin, 0.0), (begin + soon, 1.0), (all - 0.7, 1.0), (all - 0.4, 0.0), (all, 0.0)];
    let part = art.moving(circle(&format!(r#"r="24" fill="{WHITE}""#)), scale(&shown(0.35)), SPRING, Some((cx, cy)));
    art.add(part);
    let number = art.text((cx, y + 33.0), &n.to_string(), 26.0, NIGHT, Wide, Middle);
    let part = art.moving(number, opacity(&shown(0.2)), EASE, None);
    art.add(part);
    let (big, small, under) = if narrow { (27.0, 23.0, 53.0) } else { (20.5, 18.5, 48.0) };
    art.say(x + 62.0, y + 22.0, head, big, WHITE, Wide);
    art.say(x + 62.0, y + under, line, small, "#D5D8E6", Text);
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
    sky(&mut art, &NIGHTFALL, if narrow { (640.0, 1368.0) } else { (1200.0, 492.0) });
    let heads = [
        ("Choose how many", "Click + or type the number."),
        ("Sign in, one by one", "RunApart opens the next copy."),
        ("Open all", "Then close RunApart. They stay."),
    ];
    let (w, tall) = if narrow { (552.0, 288.0) } else { (344.0, 304.0) };
    let places = [0.0, 1.0, 2.0].map(|i| if narrow { (44.0, 44.0 + i * 452.0) } else { (48.0 + i * 380.0, 52.0) });
    for (i, ((x, y), (head, line))) in places.into_iter().zip(heads).enumerate() {
        let begin = [0.3, 3.0, 8.2][i];
        numbered(&mut art, narrow, i + 1, (x, y), begin, (head, line));
        art.add(rect(x, y + 84.0, w, tall, 24.0, WHITE, None));
    }

    // Choose how many.
    let (x, y) = (places[0].0, places[0].1 + 84.0);
    let (clicks, go) = ([1.0, 1.5], 2.3);
    let top = y + (tall - 176.0) / 2.0;
    art.say(x + 28.0, top + 26.0, "ChatGPT", 24.0, INK, Wide);
    let plus = number_box(&mut art, (x + 28.0, top + 48.0), (w - 56.0, 58.0), &clicks, 12.5);
    art.add(rect(x + 28.0, top + 122.0, w - 56.0, 54.0, 14.0, NIGHT, None));
    changing(&mut art, &clicks, 12.5, |art, n| {
        art.text((x + w / 2.0, top + 157.0), &open_words(n), 21.0, WHITE, Bold, Middle)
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
    let part = art.moving(rect(x + 28.0, top, w - 56.0, 50.0, 14.0, NIGHT, None), pressed, EASE, None);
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

// ---- 3. A copy from the desktop, without RunApart -----------------------------------------------------------

fn shortcut(fonts: &Fonts, narrow: bool) -> Art<'_> {
    use egui_phosphor::regular as ph;
    let size = if narrow { (640.0, 1040.0) } else { (1200.0, 492.0) };
    let mut art = Art::new(
        fonts,
        size,
        "none",
        "A shortcut for a copy. Choose Create shortcut in its menu with the three dots. Then double-click the new icon on the desktop: the copy opens, and RunApart does not have to be open.",
        12.0,
        9.0,
    );
    sky(&mut art, &NIGHTFALL, size);
    let (dots, choose, made, twice, opens) = (1.3, 3.0, 3.5, [5.5, 5.75], 6.0);
    let back = art.end();
    let (one, two, w, wide, tall) = if narrow {
        ((44.0, 44.0), (44.0, 520.0), 552.0, 552.0, 348.0)
    } else {
        ((48.0, 52.0), (428.0, 52.0), 344.0, 724.0, 304.0)
    };
    numbered(&mut art, narrow, 1, one, 0.3, ("Create shortcut", "In the menu of a copy."));
    numbered(&mut art, narrow, 2, two, made, ("Double-click it", "RunApart does not have to be open."));
    let (name, app, _, color) = PROFILES[0];

    // The copy in RunApart, and its menu.
    let (x, y) = (one.0, one.1 + 84.0);
    art.add(rect(x, y, w, 304.0, 24.0, WHITE, None));
    let (cx, cy, cw) = (x + 24.0, y + 24.0, w - 48.0);
    art.add(rect(cx, cy, cw, 84.0, 16.0, DAY.card, Some((DAY.rim, 2.0))));
    let part = tile(&mut art, cx + 18.0, cy + 19.0, 46.0, &name[..1], color);
    art.add(part);
    art.say(cx + 80.0, cy + 39.0, name, 21.0, INK, Bold);
    art.say(cx + 80.0, cy + 62.0, app, 17.0, MUTED, Text);
    let more = (cx + cw - 36.0, cy + 42.0);
    art.add(rect(more.0 - 20.0, more.1 - 18.0, 40.0, 36.0, 10.0, DAY.button, None));
    let part = art.icon(more, ph::DOTS_THREE, 26.0, INK);
    art.add(part);
    let (mw, row) = (226.0, 42.0);
    let (mx, my) = (cx + cw - mw, cy + 70.0);
    let mut menu = format!(r#"<g filter="url(#drop)">{}</g>"#, rect(mx, my, mw, row * 4.0 + 16.0, 14.0, WHITE, None));
    let lines = [
        (ph::PENCIL_SIMPLE, "Name and colour"),
        (ph::ARROW_SQUARE_OUT, "Create shortcut"),
        (ph::FOLDER_OPEN, "Show folder"),
        (ph::ARCHIVE, "Put away"),
    ];
    for (i, (symbol, words)) in lines.into_iter().enumerate() {
        let ry = my + 8.0 + i as f64 * row;
        if i == 1 {
            let under = rect(mx + 8.0, ry, mw - 16.0, row, 9.0, DAY.chosen, None);
            menu += &art.blink(under, choose - 0.5, back, false);
        }
        menu += &art.icon((mx + 30.0, ry + row / 2.0), symbol, 21.0, INK);
        menu += &art.text((mx + 52.0, ry + row / 2.0 + 6.5), words, 18.5, INK, Text, Start);
    }
    let item = (mx + 150.0, my + 8.0 + row * 1.6);
    let part = art.seen(menu, dots + 0.05, choose + 0.15, 0.15, -6.0);
    art.add(part);
    let done = tick(cx + 14.0, cy + 130.0, 26.0, GREEN)
        + &art.text((cx + 38.0, cy + 136.5), "It is on your desktop.", 18.5, GREEN, Bold, Start);
    let part = art.seen(done, made, back, 0.25, 8.0);
    art.add(part);

    // The desktop: the icon, and the window that it opens.
    let (x, y) = (two.0, two.1 + 84.0);
    art.defs.push(
        concat!(
            r##"<linearGradient id="desk" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#C9D6F5"/>"##,
            r##"<stop offset="1" stop-color="#E9CFC6"/></linearGradient>"##
        )
        .into(),
    );
    art.add(rect(x, y, wide, tall, 24.0, "url(#desk)", None));
    let (ix, iy, side) = (x + if narrow { 24.0 } else { 40.0 }, y + 32.0, 72.0);
    let middle = (ix + side / 2.0, iy + side / 2.0);
    let chosen = rect(ix - 10.0, iy - 10.0, side + 20.0, side + 46.0, 14.0, "#FFFFFF8C", None);
    let part = art.blink(chosen, twice[0], back, false);
    art.add(part);
    let icon = rect(ix, iy, side, side, 18.0, WHITE, Some((DAY.rim, 2.0)))
        + &art.text((middle.0, middle.1 + 13.0), &app[..1], 37.0, INK, Bold, Middle)
        + &art.text((middle.0, iy + side + 25.0), name, 18.5, INK, Bold, Middle);
    let grows = |from: f64, small: &str, all: f64| {
        let small = format!("opacity:0;transform:scale({small})");
        let full = "opacity:1;transform:scale(1)";
        vec![
            at(0.0, small.clone()),
            at(from, small.clone()),
            at(from + 0.4, full),
            at(back, full),
            at(back + 0.25, small.clone()),
            at(all, small),
        ]
    };
    let steps = grows(made + 0.2, ".5", art.seconds);
    let part = art.moving(icon, steps, SPRING, Some(middle));
    art.add(part);
    let left = ix + side + if narrow { 24.0 } else { 44.0 };
    let window = app_window(&mut art, &DAY, 0, (left, y + 28.0), (x + wide - 28.0 - left, tall - 56.0));
    let steps = grows(opens, ".2", art.seconds);
    let part = art.moving(window, steps, EASE, Some(middle));
    art.add(part);

    let rest = (one.0 + w * 0.5, one.1 + 84.0 + 250.0);
    let press = (middle.0 + 8.0, middle.1 + 10.0);
    let away = (ix + 30.0, y + tall - 66.0);
    let more = (more.0 + 2.0, more.1 + 2.0);
    let path = [
        (0.0, rest),
        (0.4, rest),
        (dots - 0.2, more),
        (dots + 0.4, more),
        (choose - 0.4, item),
        (choose + 0.5, item),
        (twice[0] - 0.4, press),
        (opens + 0.4, press),
        (opens + 1.2, away),
        (back, away),
        (art.seconds, rest),
    ];
    arrow(&mut art, &path, &[dots, choose, twice[0], twice[1]]);
    art
}
