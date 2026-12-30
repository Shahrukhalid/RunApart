"""Draws the moving pictures of the README into docs/readme, each for wide and narrow screens and
once standing still, for people who turned motion off. Letters are drawn as shapes, so the pictures
look the same everywhere.

    pip install uharfbuzz fonttools
    python3 scripts/make-readme-art.py
"""

import pathlib
from html import escape

import uharfbuzz as hb
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "docs/readme"
APP = ROOT / "crates/app/assets/fonts"
FONTS = {
    "black": ROOT / "scripts/readme-fonts/Figtree-Black.ttf",
    "bold": APP / "Figtree-SemiBold.ttf",
    "text": APP / "Figtree-Regular.ttf",
}

# The colours of the app and of its icon: one window cut in two, the near half white, the far one pale.
BLUE, PALE, WHITE, INK, NIGHT = "#2454CE", "#A9C3FF", "#FFFFFF", "#162237", "#0E1830"
MIST, LINE, MUTED, TINT, GREEN = "#EEF3FC", "#CFD9EA", "#4B5C74", "#E4EDFF", "#1C7D4D"
COPIES = ["#2B63D9", "#1C7D4D", "#A65F00", "#7447C8"]
PEOPLE = [
    ("Personal", "sara@home.example"),
    ("Work", "sara@studio.example"),
    ("Client", "hello@bakery.example"),
    ("Podcast", "hi@podcast.example"),
]
SPRING, OUT_EASE, LINEAR = "cubic-bezier(.2,1.25,.35,1)", "cubic-bezier(.2,.8,.3,1)", "linear"


class Face:
    def __init__(self, path):
        self.font = TTFont(path)
        self.hb = hb.Font(hb.Face(path.read_bytes()))
        self.glyphs, self.order = self.font.getGlyphSet(), self.font.getGlyphOrder()

    def shape(self, words):
        buffer = hb.Buffer()
        buffer.add_str(words)
        buffer.guess_segment_properties()
        hb.shape(self.hb, buffer, {"kern": True})
        at, out = 0, []
        for info, pos in zip(buffer.glyph_infos, buffer.glyph_positions):
            out.append((self.order[info.codepoint], at + pos.x_offset))
            at += pos.x_advance
        return out, at


FACES = {name: Face(path) for name, path in FONTS.items()}


class Art:
    """One picture. `hold` is the moment that shows everything: moving versions begin there, so the
    first look is never an empty one, and the still version stays there."""

    def __init__(self, width, height, field, title, seconds, hold):
        self.w, self.h, self.field, self.title = width, height, field, title
        self.seconds, self.hold = seconds, hold
        self.body, self.defs, self.shapes, self.moves = [], [], {}, []

    def add(self, *parts):
        self.body.extend(parts)

    # ---- drawing
    def text(self, x, y, words, size, fill=INK, face="text", anchor="start"):
        glyphs, width = FACES[face].shape(words)
        scale = size / 1000
        x -= {"start": 0, "middle": width * scale / 2, "end": width * scale}[anchor]
        uses = []
        for glyph, at in glyphs:
            key = (face, glyph)
            if key not in self.shapes:
                pen = SVGPathPen(FACES[face].glyphs, lambda v: f"{v:.0f}")
                FACES[face].glyphs[glyph].draw(TransformPen(pen, (1, 0, 0, -1, 0, 0)))
                self.shapes[key] = (f"{face[0]}{len(self.shapes)}", pen.getCommands())
            if self.shapes[key][1]:
                uses.append(f'<use href="#{self.shapes[key][0]}" x="{at:.0f}"/>')
        return f'<g fill="{fill}" transform="translate({x:.1f} {y:.1f}) scale({scale:.4f})">{"".join(uses)}</g>'

    def width_of(self, words, size, face="text"):
        return FACES[face].shape(words)[1] * size / 1000

    @staticmethod
    def box(x, y, w, h, r, fill, stroke=None, line=2):
        edge = f' stroke="{stroke}" stroke-width="{line}"' if stroke else ""
        return f'<rect x="{x:g}" y="{y:g}" width="{w:g}" height="{h:g}" rx="{r:g}" fill="{fill}"{edge}/>'

    def move(self, inside, steps, ease=OUT_EASE, origin=None):
        """`steps` are (second, css). Between two steps with the same css nothing moves."""
        name = f"m{len(self.moves)}"
        self.moves.append((name, steps, ease, origin))
        return f'<g class="{name}">{"".join(inside) if isinstance(inside, list) else inside}</g>'

    def seen(self, inside, begin, end=None, fade=0.25, rise=0):
        """Appears at `begin` and leaves at `end`, or stays until the loop starts over."""
        end = self.seconds - 0.7 if end is None else end
        away, here = f"opacity:0;transform:translateY({rise}px)", "opacity:1;transform:translateY(0px)"
        return self.move(inside, [(0, away), (begin, away), (begin + fade, here), (end, here), (end + fade, away), (self.seconds, away)])

    # ---- writing
    def css(self, still):
        rules = []
        for name, steps, ease, origin in self.moves:
            place = f"transform-origin:{origin[0]:g}px {origin[1]:g}px;" if origin else ""
            if still:
                now = [css for second, css in steps if second <= self.hold][-1]
                rules.append(f".{name}{{{now};{place}}}")
                continue
            frames = "".join(f"{100 * second / self.seconds:.2f}%{{{css}}}" for second, css in steps)
            rules.append(f"@keyframes {name}{{{frames}}}")
            rules.append(f".{name}{{animation:{name} {self.seconds}s {ease} -{self.hold}s infinite;{place}}}")
        if not still:
            rules.append("@media (prefers-reduced-motion:reduce){*{animation-play-state:paused!important}}")
        return "".join(rules)

    def save(self, name):
        shapes = "".join(f'<path id="{key}" d="{path}"/>' for key, path in self.shapes.values() if path)
        for still in (False, True):
            path = OUT / ("still" if still else "") / f"{name}.svg"
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(
                f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {self.w} {self.h}" width="{self.w}" height="{self.h}" '
                f'role="img" aria-label="{escape(self.title)}"><title>{escape(self.title)}</title><style>{self.css(still)}</style>'
                f'<defs>{shapes}{"".join(self.defs)}</defs>{self.box(0, 0, self.w, self.h, 28, self.field)}{"".join(self.body)}</svg>\n',
                encoding="utf-8",
            )


# ---- parts that several pictures share --------------------------------------------------------------


def arrow(art, path, pressed):
    """A pointer that glides along `path`, (second, x, y), and dips when it presses."""
    shape = (
        '<path d="M0 0 L0 34 L8.6 26.4 L14.2 39 L20.6 36.2 L15 24 L26 23.4 Z" fill="#162237" '
        'stroke="#FFFFFF" stroke-width="3" stroke-linejoin="round"/>'
    )
    dips = [(0, "transform:scale(1)")]
    for second in pressed:
        dips += [(second - 0.09, "transform:scale(1)"), (second, "transform:scale(.8)"), (second + 0.12, "transform:scale(1)")]
    inner = art.move(shape, dips + [(art.seconds, "transform:scale(1)")], origin=(0, 0))
    steps = [(second, f"transform:translate({x:g}px,{y:g}px)") for second, x, y in path]
    return art.move(inner, steps, "cubic-bezier(.4,0,.2,1)")


def number_box(art, x, y, w, h, clicks, reset):
    """The app's number box. The number goes up by one at each click and back to 1 at `reset`."""
    side = h * 1.05
    parts = [art.box(x, y, w, h, 10, WHITE, "#697B93", 2)]
    for k, glyph in ((2, "minus"), (1, "plus")):
        left = x + w - side * k
        cx, cy, r = left + side / 2, y + h / 2, h * 0.17
        parts.append(f'<path d="M{left:g} {y:g}V{y + h:g}" stroke="#697B93" stroke-width="2"/>')
        bar = f"M{cx - r:g} {cy:g}H{cx + r:g}" + (f"M{cx:g} {cy - r:g}V{cy + r:g}" if glyph == "plus" else "")
        parts.append(f'<path d="{bar}" stroke="{INK}" stroke-width="3" stroke-linecap="round" fill="none"/>')
    moments = [0, *clicks, reset]
    for i in range(len(clicks) + 1):
        digit = art.text(x + h * 0.42, y + h * 0.68, str(i + 1), h * 0.52, INK, "bold")
        parts.append(blink(art, digit, moments[i], moments[i + 1], first=i == 0))
    return parts, (x + w - side / 2, y + h / 2)


def blink(art, inside, begin, end, first=False):
    """Visible from `begin` to `end` without a fade. The first of a row also returns at the end."""
    on, off, tick = "opacity:1", "opacity:0", 0.01
    if first:
        back = max(end_of(art), end)
        return art.move(inside, [(0, on), (end - tick, on), (end, off), (back - tick, off), (back, on), (art.seconds, on)], LINEAR)
    return art.move(inside, [(0, off), (begin - tick, off), (begin, on), (end - tick, on), (end, off), (art.seconds, off)], LINEAR)


def end_of(art):
    return art.seconds - 0.5


def tile(art, x, y, size, number, color):
    return art.box(x, y, size, size, size * 0.27, color) + art.text(
        x + size / 2, y + size * 0.7, str(number), size * 0.56, WHITE, "bold", "middle"
    )


def tick(x, y, size, color=GREEN):
    r = size / 2
    return (
        f'<circle cx="{x:g}" cy="{y:g}" r="{r:g}" fill="{color}"/><path d="M{x - r * 0.45:g} {y + r * 0.02:g}l{r * 0.32:g} '
        f'{r * 0.34:g} {r * 0.6:g} -{r * 0.66:g}" fill="none" stroke="#FFFFFF" stroke-width="{r * 0.24:g}" '
        'stroke-linecap="round" stroke-linejoin="round"/>'
    )


# ---- 1. The number goes up, and as many windows come apart -------------------------------------------


def hero(narrow):
    art = Art(
        640 if narrow else 1200,
        1120 if narrow else 640,
        BLUE,
        "RunApart. The number box goes from 1 to 4, and four separate Claude windows come apart, each signed in to its own account.",
        12,
        8,
    )
    clicks, go, reset = [1.3, 1.9, 2.5], 3.5, 11.5
    # The name stands like the two halves of the icon: the far one paler, lower and to the side.
    if narrow:
        art.add(art.text(44, 172, "Run", 164, WHITE, "black"), art.text(92, 312, "Apart", 164, PALE, "black"))
        art.add(art.text(48, 384, "As many copies of one app as you like,", 29, WHITE))
        art.add(art.text(48, 424, "each signed in to its own account.", 29, WHITE))
        card, grid = (44, 468, 552, 186), [(44, 684), (330, 704), (44, 888), (330, 908)]
        size = (266, 184)
    else:
        art.add(art.text(60, 200, "Run", 160, WHITE, "black"), art.text(104, 338, "Apart", 160, PALE, "black"))
        art.add(art.text(66, 452, "As many copies of one app as you like,", 25, WHITE))
        art.add(art.text(66, 487, "each signed in to its own account.", 25, WHITE))
        art.add(art.text(66, 560, "For Mac and Windows. No tracking.", 22, WHITE, "bold"))
        card, grid = (606, 44, 530, 168), [(606, 236), (882, 256), (606, 424), (882, 444)]
        size = (254, 172)

    # The windows come from one place, one after another.
    for i, (x, y) in reversed(list(enumerate(grid))):
        w, h = size
        start = go + 0.12 + i * 0.16
        signed = 5.0 + i * 0.4
        color, (name, mail) = COPIES[i], PEOPLE[i]
        parts = [art.box(x + 5, y + 7, w, h, 14, "#1B42A8"), art.box(x, y, w, h, 14, WHITE)]
        parts.append(f'<path d="M{x:g} {y + 46:g}H{x + w:g}" stroke="{LINE}" stroke-width="2"/>')
        parts += [tile(art, x + 12, y + 9, 28, i + 2, color), art.text(x + 50, y + 30, f"Claude {i + 2}", 19, INK, "bold")]
        # New and signed out first, then its own account and its own chat.
        pill = art.box(x + w / 2 - 56, y + 86, 112, 42, 10, INK) + art.text(x + w / 2, y + 113, "Sign in", 18, WHITE, "bold", "middle")
        parts.append(art.seen(pill, 0, signed - 0.2, 0.15))
        chat = [
            f'<circle cx="{x + 32:g}" cy="{y + 78:g}" r="16" fill="{color}"/>',
            art.text(x + 32, y + 84.5, name[0], 18, WHITE, "bold", "middle"),
            art.text(x + 58, y + 75, name, 19 if narrow else 17, INK, "bold"),
            art.text(x + 58, y + 96, mail, 17 if narrow else 15, MUTED),
        ]
        long, short = [(150, 96), (120, 128), (164, 84), (136, 110)][i]
        chat.append(art.box(x + w - 16 - short, y + h - 60, short, 16, 8, color))
        chat.append(art.box(x + 16, y + h - 34, long, 16, 8, LINE))
        parts.append(art.seen(chat, signed, rise=6))
        # Folded, a window fits behind the card, which is drawn on top of it.
        dx, dy = card[0] + card[2] / 2 - x - w / 2, card[1] + card[3] / 2 - y - h / 2
        folded, flat = f"transform:translate({dx:g}px,{dy:g}px) scale(.5)", "transform:translate(0px,0px) scale(1)"
        steps = [(0, folded), (start, folded), (start + 0.75, flat), (reset - 0.7, flat), (reset - 0.2, folded), (12, folded)]
        art.add(art.move(parts, steps, SPRING, (x + w / 2, y + h / 2)))

    # The card stands in front, so the windows seem to come out from under it.
    x, y, w, h = card
    art.add(art.box(x + 5, y + 7, w, h, 16, "#1B42A8"), art.box(x, y, w, h, 16, WHITE))
    pad = 22
    art.add(art.text(x + pad, y + 58, "Claude", 32, INK, "black"))
    box, plus = number_box(art, x + w - pad - 230, y + 22, 230, 54, clicks, reset)
    art.add(*box)
    by, bh = y + h - pad - 52, 52
    art.add(art.move(art.box(x + pad, by, w - 2 * pad, bh, 10, BLUE), [
        (0, "opacity:1"), (go - 0.05, "opacity:1"), (go, "opacity:.72"), (go + 0.2, "opacity:1"), (12, "opacity:1"),
    ]))
    moments = [0, *clicks, reset]
    for i in range(4):
        words = "Open new copy" if i == 0 else f"Open {i + 1} new copies"
        label = art.text(x + w / 2, by + 34, words, 22, WHITE, "bold", "middle")
        art.add(blink(art, label, moments[i], moments[i + 1], first=i == 0))
    rest = (x + w - 40, y + h - 4)
    button = (x + w / 2 + 120, by + 30)
    art.add(arrow(art, [
        (0, *rest), (0.5, *rest), (1.15, *plus), (2.65, *plus), (3.3, *button), (4.2, *button), (5.0, *rest), (12, *rest),
    ], [*clicks, go]))
    art.save("hero-phone" if narrow else "hero")


# ---- 2. Choose, sign in once, open again --------------------------------------------------------------


def steps(narrow):
    art = Art(
        640 if narrow else 1200,
        1368 if narrow else 492,
        NIGHT,
        "How it works. Choose how many copies you want. Sign in once in each. Next time, open everything with one click.",
        13,
        11.3,
    )
    heads = [
        ("Choose how many", "Click + or type the number."),
        ("Sign in once", "Each copy with its own account."),
        ("Open everything", "Next time you are still signed in."),
    ]
    begins = [0.3, 3.0, 8.2]
    w, h = (552, 288) if narrow else (344, 304)
    places = [(44, 44 + i * 452) for i in range(3)] if narrow else [(48 + i * 380, 52) for i in range(3)]
    for i, ((x, y), (head, line)) in enumerate(zip(places, heads)):
        # A ring around the number shows where the story is.
        art.add(f'<circle cx="{x + 24:g}" cy="{y + 24:g}" r="22" fill="none" stroke="#33466E" stroke-width="4"/>')
        art.add(art.move(f'<circle cx="{x + 24:g}" cy="{y + 24:g}" r="24" fill="{PALE}"/>', [
            (0, "transform:scale(0)"), (begins[i], "transform:scale(0)"), (begins[i] + 0.35, "transform:scale(1)"),
            (12.3, "transform:scale(1)"), (12.6, "transform:scale(0)"), (13, "transform:scale(0)"),
        ], SPRING, (x + 24, y + 24)))
        art.add(art.move(art.text(x + 24, y + 33, str(i + 1), 26, NIGHT, "black", "middle"), [
            (0, "opacity:0"), (begins[i], "opacity:0"), (begins[i] + 0.2, "opacity:1"), (12.3, "opacity:1"), (12.6, "opacity:0"), (13, "opacity:0"),
        ]))
        big, small = (33, 23) if narrow else (27, 18.5)
        art.add(art.text(x + 62, y + 22, head, big, WHITE, "black"), art.text(x + 62, y + (53 if narrow else 48), line, small, "#B3C1D8"))
        art.add(art.box(x, y + 84, w, h if narrow else 304, 18, WHITE))

    tall = h if narrow else 304
    # 1
    x, y = places[0][0], places[0][1] + 84
    clicks, go = [1.0, 1.5], 2.3
    top = y + (tall - 176) / 2
    art.add(art.text(x + 28, top + 26, "ChatGPT", 28, INK, "black"))
    box, plus = number_box(art, x + 28, top + 48, w - 56, 58, clicks, 12.5)
    art.add(*box, art.box(x + 28, top + 122, w - 56, 54, 10, TINT))
    for i, (begin, end) in enumerate(zip([0, *clicks], [*clicks, 12.5])):
        words = "Open new copy" if i == 0 else f"Open {i + 1} new copies"
        art.add(blink(art, art.text(x + w / 2, top + 157, words, 21, BLUE, "bold", "middle"), begin, end, first=i == 0))
    button = (x + w / 2 + 70, top + 154)
    first = [(0, plus[0] - 30, plus[1] + 70), (0.4, plus[0] - 30, plus[1] + 70), (0.9, *plus), (1.6, *plus), (2.15, *button), (2.8, *button)]

    # 2
    x, y = places[1][0], places[1][1] + 84
    top = y + (tall - 222) / 2
    art.add(tile(art, x + 28, top, 34, 3, COPIES[1]), art.text(x + 74, top + 25, "ChatGPT 3", 22, INK, "bold"))
    art.add(art.box(x + 28, top + 54, w - 56, 54, 10, WHITE, "#697B93", 2))
    mail = "sara@studio.example"
    long = art.width_of(mail, 20)
    art.defs.append(f'<clipPath id="field"><rect x="{x + 40}" y="{top + 56}" width="{w - 82}" height="50"/></clipPath>')
    cover = [art.box(x + 44, top + 60, w - 90, 42, 0, WHITE), art.box(x + 44, top + 68, 2.5, 26, 0, BLUE)]
    typed = f"transform:translateX({long + 6:g}px)"
    art.add('<g clip-path="url(#field)">' + art.text(x + 44, top + 88, mail, 20, INK) + art.move(cover, [
        (0, "transform:translateX(0px)"), (3.4, "transform:translateX(0px)"), (4.7, typed), (12.4, typed), (12.6, "transform:translateX(0px)"), (13, "transform:translateX(0px)"),
    ], f"steps({len(mail)})") + "</g>")
    cell = (w - 56 - 5 * 8) / 6
    for i, digit in enumerate("402916"):
        cx = x + 28 + i * (cell + 8)
        art.add(art.box(cx, top + 124, cell, 46, 8, MIST))
        art.add(art.seen(art.text(cx + cell / 2, top + 155, digit, 23, INK, "bold", "middle"), 5.2 + i * 0.22, 12.4, 0.08))
    done = tick(x + 41, top + 208, 26) + art.text(x + 64, top + 215, "Signed in", 18.5, GREEN, "bold")
    art.add(art.seen(done, 6.9, 12.4, rise=8))

    # 3
    x, y = places[2][0], places[2][1] + 84
    row = 56 if narrow else 66
    top = y + (tall - 58 - 3 * row) / 2
    press = 8.9
    art.add(art.move(art.box(x + 28, top, w - 56, 50, 10, BLUE), [
        (0, "opacity:1"), (press - 0.05, "opacity:1"), (press, "opacity:.7"), (press + 0.2, "opacity:1"), (13, "opacity:1"),
    ]), art.text(x + w / 2, top + 33, "Open everything", 21, WHITE, "bold", "middle"))
    for i, (name, state) in enumerate([("Claude 2", 0), ("ChatGPT 2", 1), ("ChatGPT 3", 1)]):
        ry = top + 58 + i * row + (row - 40) / 2 + 4
        number, color = name.split()[1], COPIES[[0, 3, 1][i]]
        art.add(tile(art, x + 28, ry, 38, number, color), art.text(x + 80, ry + 17, name, 19, INK, "bold"))
        opens = press + 0.35 + i * 0.4
        shut = f'<circle cx="{x + 86:g}" cy="{ry + 31:g}" r="4.5" fill="none" stroke="#697B93" stroke-width="1.6"/>' + art.text(x + 98, ry + 37, "Not open", 16.5, MUTED)
        live = f'<circle cx="{x + 86:g}" cy="{ry + 31:g}" r="5.5" fill="{GREEN}"/>' + art.text(x + 98, ry + 37, "Open", 16.5, INK)
        art.add(blink(art, shut, 0, opens, first=True), blink(art, live, opens, end_of(art)))
    target = (x + w / 2 + 80, top + 28)
    art.add(arrow(art, [
        *first, (3.2, places[1][0] + w - 60, places[1][1] + 84 + tall - 30), (8.2, places[1][0] + w - 60, places[1][1] + 84 + tall - 30),
        (8.75, *target), (9.3, *target), (10.2, x + w - 50, places[2][1] + 84 + tall - 34), (12.4, x + w - 50, places[2][1] + 84 + tall - 34),
        (13, first[0][1], first[0][2]),
    ], [*clicks, go, press]))
    art.save("how-it-works-phone" if narrow else "how-it-works")


# ---- 3. One folder for each copy -----------------------------------------------------------------------


def folders(narrow):
    art = Art(
        640 if narrow else 1200,
        1190 if narrow else 660,
        TINT,
        "Every copy has its own folder for its login, chats and settings. Removing one copy leaves the others as they are.",
        13,
        6.4,
    )
    if narrow:
        art.add(art.text(44, 92, "Every copy has", 56, INK, "black"), art.text(44, 150, "its own folder.", 56, INK, "black"))
        places = [(44, 196), (336, 196), (44, 664), (336, 664)]
        w = 260
    else:
        art.add(art.text(56, 100, "Every copy has its own folder.", 58, INK, "black"))
        places = [(56 + i * 278, 148) for i in range(4)]
        w = 254
    looks = [("Your normal Claude", None, "#56657A"), ("Claude 2", 2, COPIES[0]), ("Claude 3", 3, COPIES[1]), ("Claude 4", 4, COPIES[2])]
    gone, back = 7.6, 11.8
    for i, ((x, y), (name, number, color)) in enumerate(zip(places, looks)):
        parts = [art.box(x, y, w, 118, 14, WHITE), f'<path d="M{x:g} {y + 46:g}H{x + w:g}" stroke="{LINE}" stroke-width="2"/>']
        if number:
            parts += [tile(art, x + 12, y + 9, 28, number, color), art.text(x + 50, y + 30, name, 19, INK, "bold")]
        else:
            parts.append(art.text(x + 16, y + 30, name, 19, INK, "bold"))
        parts += [art.box(x + 16, y + 62, [130, 160, 110, 146][i], 14, 7, LINE), art.box(x + w - 16 - [120, 90, 140, 100][i], y + 88, [120, 90, 140, 100][i], 14, 7, color)]
        # Its own line down, and its own folder.
        cx, down, fy = x + w / 2, y + 118, y + 184
        parts.append(f'<path d="M{cx:g} {down:g}V{fy + 14:g}" stroke="{color}" stroke-width="4" stroke-dasharray="2 9" stroke-linecap="round"/>')
        parts.append(f'<path d="M{x:g} {fy + 14:g}a12 12 0 0 1 12 -12h70a12 12 0 0 1 9 4l14 16h{w - 117:g}a12 12 0 0 1 12 12v196a14 14 0 0 1 -14 14h-{w - 28:g}a14 14 0 0 1 -14 -14Z" fill="{color}"/>')
        for k, what in enumerate(["Login", "Chats", "Settings"]):
            ry, lands = fy + 48 + k * 60, 0.9 + k * 1.3 + i * 0.22
            parts.append(art.box(x + 16, ry, w - 32, 48, 10, "#FFFFFF2E"))
            row = art.box(x + 16, ry, w - 32, 48, 10, WHITE) + art.text(x + 34, ry + 31, what, 20, INK, "bold") + tick(x + w - 42, ry + 24, 24, color)
            parts.append(art.seen(row, lands, 12.3, 0.2))
            # What falls down the line arrives as that row.
            drop = art.box(cx - 11, down - 8, 22, 22, 6, color)
            fall = f"transform:translateY({fy - down + 8:g}px)"
            parts.append(art.move(drop, [
                (0, "opacity:0;transform:translateY(0px)"), (lands - 0.62, "opacity:0;transform:translateY(0px)"), (lands - 0.55, "opacity:1;transform:translateY(0px)"),
                (lands - 0.05, f"opacity:1;{fall}"), (lands, f"opacity:0;{fall}"), (13, f"opacity:0;{fall}"),
            ], "cubic-bezier(.5,0,.8,.6)"))
        if i == 3:
            here, away = "opacity:1;transform:translateY(0px) rotate(0deg)", "opacity:0;transform:translateY(90px) rotate(5deg)"
            parts = [art.move(parts, [(0, here), (gone, here), (gone + 0.7, away), (back, away), (back + 0.4, here), (13, here)], "cubic-bezier(.5,0,.8,.4)", (x + w / 2, y + 220))]
        art.add(*parts)
    x, y = places[3]
    art.add(art.seen([art.text(x + w / 2, y + 200, "Removed.", 24, INK, "bold", "middle"), art.text(x + w / 2, y + 232, "The others stay.", 22, MUTED, "text", "middle")], gone + 0.7, back - 0.2))
    line = "Nothing mixes with another copy or with your normal app."
    if narrow:
        art.add(art.text(44, 1148, line, 20.5, INK))
    else:
        art.add(art.text(56, 624, line, 24, INK))
    art.save("own-folders-phone" if narrow else "own-folders")


for narrow in (False, True):
    hero(narrow)
    steps(narrow)
    folders(narrow)
print(*(f"{p.relative_to(ROOT)} {p.stat().st_size // 1024} KB" for p in sorted(OUT.rglob("*.svg"))), sep="\n")
