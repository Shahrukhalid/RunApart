//! The moving pictures of the README in docs/readme, each for wide and narrow screens and once
//! standing still. In the colours of the app and of its icon.

use std::path::Path;

use crate::Result;
use crate::art::At::{Middle, Start};
use crate::art::Face::{Black, Bold, Text};
use crate::art::*;

const COPIES: [&str; 4] = ["#2B63D9", GREEN, "#A65F00", "#7447C8"];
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
        (Black, Path::new("scripts/readme-fonts/Figtree-Black.ttf")),
        (Bold, &app.join("Figtree-SemiBold.ttf")),
        (Text, &app.join("Figtree-Regular.ttf")),
    ])?;
    let out = Path::new("docs/readme");
    for (narrow, end) in [(false, ""), (true, "-phone")] {
        hero(&fonts, narrow).save(out, &format!("hero{end}"))?;
        steps(&fonts, narrow).save(out, &format!("how-it-works{end}"))?;
        folders(&fonts, narrow).save(out, &format!("own-folders{end}"))?;
    }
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
    art.add(rect(x, y, w, h, 10.0, WHITE, Some((EDGE, 2.0))));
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

// ---- 1. The number goes up, and as many windows come apart --------------------------------------------

fn hero(fonts: &Fonts, narrow: bool) -> Art<'_> {
    let mut art = Art::new(
        fonts,
        if narrow { (640.0, 1120.0) } else { (1200.0, 640.0) },
        BLUE,
        "RunApart. The number box goes from 1 to 4, and four separate Claude windows come apart, each with its own data.",
        12.0,
        8.0,
    );
    let (clicks, go, reset) = ([1.3, 1.9, 2.5], 3.5, 11.5);
    let lines = ["As many copies of one app as you like,", "each with its own window and data."];
    // The name stands like the two halves of the icon: the far one paler, lower and to the side.
    let (card, grid, size): ([f64; 4], [Point; 4], Point);
    if narrow {
        art.say(44.0, 172.0, "Run", 164.0, WHITE, Black);
        art.say(92.0, 312.0, "Apart", 164.0, PALE, Black);
        art.say(48.0, 384.0, lines[0], 29.0, WHITE, Text);
        art.say(48.0, 424.0, lines[1], 29.0, WHITE, Text);
        card = [44.0, 468.0, 552.0, 186.0];
        grid = [(44.0, 684.0), (330.0, 704.0), (44.0, 888.0), (330.0, 908.0)];
        size = (266.0, 184.0);
    } else {
        art.say(60.0, 200.0, "Run", 160.0, WHITE, Black);
        art.say(104.0, 338.0, "Apart", 160.0, PALE, Black);
        art.say(66.0, 452.0, lines[0], 25.0, WHITE, Text);
        art.say(66.0, 487.0, lines[1], 25.0, WHITE, Text);
        art.say(66.0, 560.0, "For Mac and Windows. No tracking.", 22.0, WHITE, Bold);
        card = [606.0, 44.0, 530.0, 168.0];
        grid = [(606.0, 236.0), (882.0, 256.0), (606.0, 424.0), (882.0, 444.0)];
        size = (254.0, 172.0);
    }

    // The windows come from one place, one after another.
    for (i, (x, y)) in grid.into_iter().enumerate().rev() {
        let (w, h) = size;
        let start = go + 0.12 + i as f64 * 0.16;
        let signed = 5.0 + i as f64 * 0.4;
        let (color, (name, mail), number) = (COPIES[i], PEOPLE[i], i + 2);
        let mut parts = rect(x + 5.0, y + 7.0, w, h, 14.0, "#1B42A8", None);
        parts += &rect(x, y, w, h, 14.0, WHITE, None);
        parts += &hline(x, y + 46.0, w);
        parts += &tile(&mut art, x + 12.0, y + 9.0, 28.0, &number.to_string(), color);
        parts += &art.text((x + 50.0, y + 30.0), &format!("Claude {number}"), 19.0, INK, Bold, Start);
        // New and signed out first, then its own account and its own chat.
        let pill = rect(x + w / 2.0 - 56.0, y + 86.0, 112.0, 42.0, 10.0, INK, None)
            + &art.text((x + w / 2.0, y + 113.0), "Sign in", 18.0, WHITE, Bold, Middle);
        parts += &art.seen(pill, 0.0, signed - 0.2, 0.15, 0.0);
        let mut chat = format!(r#"<circle cx="{}" cy="{}" r="16" fill="{color}"/>"#, G(x + 32.0), G(y + 78.0));
        chat += &art.text((x + 32.0, y + 84.5), &name[..1], 18.0, WHITE, Bold, Middle);
        chat += &art.text((x + 58.0, y + 75.0), name, if narrow { 19.0 } else { 17.0 }, INK, Bold, Start);
        chat += &art.text((x + 58.0, y + 96.0), mail, if narrow { 17.0 } else { 15.0 }, MUTED, Text, Start);
        let (long, short) = [(150.0, 96.0), (120.0, 128.0), (164.0, 84.0), (136.0, 110.0)][i];
        chat += &rect(x + w - 16.0 - short, y + h - 60.0, short, 16.0, 8.0, color, None);
        chat += &rect(x + 16.0, y + h - 34.0, long, 16.0, 8.0, LINE, None);
        parts += &art.seen(chat, signed, art.seconds - 0.7, 0.25, 6.0);
        // Folded, a window fits behind the card, which is drawn on top of it.
        let (dx, dy) = (card[0] + card[2] / 2.0 - x - w / 2.0, card[1] + card[3] / 2.0 - y - h / 2.0);
        let folded = format!("transform:translate({}px,{}px) scale(.5)", G(dx), G(dy));
        let flat = "transform:translate(0px,0px) scale(1)";
        let steps = vec![
            at(0.0, &*folded),
            at(start, &*folded),
            at(start + 0.75, flat),
            at(reset - 0.7, flat),
            at(reset - 0.2, &*folded),
            at(12.0, &*folded),
        ];
        let part = art.moving(parts, steps, SPRING, Some((x + w / 2.0, y + h / 2.0)));
        art.add(part);
    }

    // The card stands in front, so the windows seem to come out from under it.
    let [x, y, w, h] = card;
    let pad = 22.0;
    art.add(rect(x + 5.0, y + 7.0, w, h, 16.0, "#1B42A8", None));
    art.add(rect(x, y, w, h, 16.0, WHITE, None));
    art.say(x + pad, y + 58.0, "Claude", 32.0, INK, Black);
    let plus = number_box(&mut art, (x + w - pad - 230.0, y + 22.0), (230.0, 54.0), &clicks, reset);
    let (by, bh) = (y + h - pad - 52.0, 52.0);
    let pressed = opacity(&[(0.0, 1.0), (go - 0.05, 1.0), (go, 0.72), (go + 0.2, 1.0), (12.0, 1.0)]);
    let button = rect(x + pad, by, w - 2.0 * pad, bh, 10.0, BLUE, None);
    let part = art.moving(button, pressed, EASE, None);
    art.add(part);
    changing(&mut art, &clicks, reset, |art, n| {
        art.text((x + w / 2.0, by + 34.0), &open_words(n), 22.0, WHITE, Bold, Middle)
    });
    let rest = (x + w - 40.0, y + h - 4.0);
    let button = (x + w / 2.0 + 120.0, by + 30.0);
    let path =
        [(0.0, rest), (0.5, rest), (1.15, plus), (2.65, plus), (3.3, button), (4.2, button), (5.0, rest), (12.0, rest)];
    arrow(&mut art, &path, &[clicks[0], clicks[1], clicks[2], go]);
    art
}

// ---- 2. Choose, sign in once, open again ----------------------------------------------------------------

fn steps(fonts: &Fonts, narrow: bool) -> Art<'_> {
    let mut art = Art::new(
        fonts,
        if narrow { (640.0, 1368.0) } else { (1200.0, 492.0) },
        NIGHT,
        "How it works. Choose how many copies you want. Sign in, one after another. Next time, open everything with one click.",
        13.0,
        11.3,
    );
    let heads = [
        ("Choose how many", "Click + or type the number."),
        ("Sign in, one by one", "RunApart opens the next copy."),
        ("Open everything", "Your copies stay in the list."),
    ];
    let (w, tall) = if narrow { (552.0, 288.0) } else { (344.0, 304.0) };
    let places = [0.0, 1.0, 2.0].map(|i| if narrow { (44.0, 44.0 + i * 452.0) } else { (48.0 + i * 380.0, 52.0) });
    for (i, ((x, y), (head, line))) in places.into_iter().zip(heads).enumerate() {
        let begin = [0.3, 3.0, 8.2][i];
        // A ring around the number shows where the story is.
        let (cx, cy) = (x + 24.0, y + 24.0);
        let circle = |r: &str| format!(r#"<circle cx="{}" cy="{}" {r}/>"#, G(cx), G(cy));
        art.add(circle(r##"r="22" fill="none" stroke="#33466E" stroke-width="4""##));
        let grows = scale(&[(0.0, 0.0), (begin, 0.0), (begin + 0.35, 1.0), (12.3, 1.0), (12.6, 0.0), (13.0, 0.0)]);
        let part = art.moving(circle(&format!(r#"r="24" fill="{PALE}""#)), grows, SPRING, Some((cx, cy)));
        art.add(part);
        let number = art.text((cx, y + 33.0), &(i + 1).to_string(), 26.0, NIGHT, Black, Middle);
        let shows = opacity(&[(0.0, 0.0), (begin, 0.0), (begin + 0.2, 1.0), (12.3, 1.0), (12.6, 0.0), (13.0, 0.0)]);
        let part = art.moving(number, shows, EASE, None);
        art.add(part);
        let (big, small, under) = if narrow { (33.0, 23.0, 53.0) } else { (27.0, 18.5, 48.0) };
        art.say(x + 62.0, y + 22.0, head, big, WHITE, Black);
        art.say(x + 62.0, y + under, line, small, "#B3C1D8", Text);
        art.add(rect(x, y + 84.0, w, tall, 18.0, WHITE, None));
    }

    // Choose how many.
    let (x, y) = (places[0].0, places[0].1 + 84.0);
    let (clicks, go) = ([1.0, 1.5], 2.3);
    let top = y + (tall - 176.0) / 2.0;
    art.say(x + 28.0, top + 26.0, "ChatGPT", 28.0, INK, Black);
    let plus = number_box(&mut art, (x + 28.0, top + 48.0), (w - 56.0, 58.0), &clicks, 12.5);
    art.add(rect(x + 28.0, top + 122.0, w - 56.0, 54.0, 10.0, TINT, None));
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
    art.add(rect(x + 28.0, top + 54.0, w - 56.0, 54.0, 10.0, WHITE, Some((EDGE, 2.0))));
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
        art.add(rect(cx, top + 124.0, cell, 46.0, 8.0, MIST, None));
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
    let part = art.moving(rect(x + 28.0, top, w - 56.0, 50.0, 10.0, BLUE, None), pressed, EASE, None);
    art.add(part);
    let words = art.text((x + w / 2.0, top + 33.0), "Open everything", 21.0, WHITE, Bold, Middle);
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
            + &art.text(at, "Not open", 16.5, MUTED, Text, Start);
        let part = art.blink(shut, 0.0, opens, true);
        art.add(part);
        let live = dot(&format!(r#"r="5.5" fill="{GREEN}""#)) + &art.text(at, "Open", 16.5, INK, Text, Start);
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
        TINT,
        "Every copy has its own folder for its login, chats and settings. Removing one copy leaves the others as they are.",
        13.0,
        6.4,
    );
    let (places, w): ([Point; 4], f64);
    if narrow {
        art.say(44.0, 92.0, "Every copy has", 56.0, INK, Black);
        art.say(44.0, 150.0, "its own folder.", 56.0, INK, Black);
        (places, w) = ([(44.0, 196.0), (336.0, 196.0), (44.0, 664.0), (336.0, 664.0)], 260.0);
    } else {
        art.say(56.0, 100.0, "Every copy has its own folder.", 58.0, INK, Black);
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
        let mut parts = rect(x, y, w, 118.0, 14.0, WHITE, None) + &hline(x, y + 46.0, w);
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
