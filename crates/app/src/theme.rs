//! Design tokens: colour, type, spacing and corner sizes. Everything on screen is built from these.
//! `docs/DESIGN.md` explains when to use which.

use std::sync::Arc;

use crate::symbols as ph;
use eframe::egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, RichText, Shadow, Stroke,
    TextStyle, Theme, vec2,
};
use runapart_core::model::{ProfileColor, ProfileIcon};

/// The only distances used between things.
pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
}

/// Free space between the edge of the window and what floats on it, and between the panels.
pub const INSET: f32 = 10.0;
pub const RAIL: f32 = 68.0;
pub const HEAD: f32 = 62.0;
/// The panel of apps, with words or with icons only.
pub const APPS: f32 = 252.0;
pub const APPS_SMALL: f32 = 68.0;
pub const SIDE: f32 = 300.0;
/// Height of a profile, and of an app.
pub const ROW: f32 = 60.0;
pub const APP_ROW: f32 = 50.0;

/// Buttons and fields are pills. Lines and tiles in a panel are less round than the panel.
pub const PILL: u8 = 18;
pub const CONTROL_RADIUS: u8 = 12;
pub const PANEL_RADIUS: u8 = 20;
pub const MOTION: f32 = 0.14;

pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn title() -> TextStyle {
    TextStyle::Name("title".into())
}
pub fn section() -> TextStyle {
    TextStyle::Name("section".into())
}
/// Profile names: the most important words in the app.
pub fn identity() -> TextStyle {
    TextStyle::Name("identity".into())
}
/// A control-sized label with weight.
pub fn strong() -> TextStyle {
    TextStyle::Name("strong".into())
}

/// Colours of one theme. Those of the glass are thin veils: what lies behind the window shines
/// through them. Text and symbols are solid.
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    /// Under everything when the system has no glass to offer, or the person wants none.
    pub base: Color32,
    /// Over the whole window, so words stay readable whatever the wallpaper is.
    pub window: Color32,
    /// The rail and the two panels on it.
    pub rail: Color32,
    pub panel: Color32,
    /// Buttons, fields and the chosen line, a little brighter than what they lie on.
    pub button: Color32,
    pub hover: Color32,
    pub selected: Color32,
    /// Light on an upper edge, and the thin line around the rest.
    pub shine: Color32,
    pub rim: Color32,
    /// Menus and dialogs lie over words, so they let hardly anything through.
    pub popup: Color32,
    pub note: Color32,
    pub ink: Color32,
    pub muted: Color32,
    /// Fill of the main action.
    pub accent: Color32,
    pub on_accent: Color32,
    /// The accent as text or as a symbol.
    pub accent_ink: Color32,
    pub focus: Color32,
    /// Edges that are needed to see a control.
    pub control: Color32,
    /// Decorative lines only.
    pub divider: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub on_danger: Color32,
    /// Over the window while a dialog is open.
    pub veil: Color32,
}

const fn rgb(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}

/// A colour that covers so much of what is behind it, in hundredths.
const fn veil(x: u32, hundredths: u32) -> Color32 {
    let (r, g, b) = (x >> 16 & 255, x >> 8 & 255, x & 255);
    let of = hundredths;
    Color32::from_rgba_premultiplied(
        (r * of / 100) as u8,
        (g * of / 100) as u8,
        (b * of / 100) as u8,
        (255 * of / 100) as u8,
    )
}

pub const LIGHT: Palette = Palette {
    dark: false,
    base: rgb(0xd9dfe9),
    window: veil(0xf4f7fc, 30),
    rail: veil(0xffffff, 26),
    panel: veil(0xffffff, 30),
    button: veil(0xffffff, 62),
    hover: veil(0xffffff, 40),
    selected: veil(0xffffff, 70),
    shine: veil(0xffffff, 92),
    rim: veil(0x5a6580, 20),
    popup: veil(0xf7f9fd, 97),
    note: veil(0xffffff, 52),
    ink: rgb(0x10131f),
    muted: rgb(0x3c4357),
    accent: rgb(0x0a5cff),
    on_accent: rgb(0xffffff),
    accent_ink: rgb(0x003db0),
    focus: rgb(0x004ad6),
    control: rgb(0x616a80),
    divider: veil(0x3a4460, 20),
    success: rgb(0x046b3a),
    warning: rgb(0x6d3b00),
    danger: rgb(0x921028),
    on_danger: rgb(0xffffff),
    veil: veil(0x1a2033, 26),
};

pub const DARK: Palette = Palette {
    dark: true,
    base: rgb(0x20222e),
    window: veil(0x12131f, 45),
    rail: veil(0x06070f, 30),
    panel: veil(0xffffff, 5),
    button: veil(0xffffff, 11),
    hover: veil(0xffffff, 7),
    selected: veil(0xffffff, 17),
    shine: veil(0xffffff, 40),
    rim: veil(0xffffff, 16),
    popup: veil(0x2b2d3c, 97),
    note: veil(0xffffff, 9),
    ink: rgb(0xffffff),
    muted: rgb(0xe8eaf4),
    accent: rgb(0xffffff),
    on_accent: rgb(0x0d0f18),
    accent_ink: rgb(0xe2ebff),
    focus: rgb(0xffffff),
    control: rgb(0xc3c7d6),
    divider: veil(0xffffff, 16),
    success: rgb(0x58e6ae),
    warning: rgb(0xffe9bc),
    danger: rgb(0xffe2e5),
    on_danger: rgb(0x3b0510),
    veil: veil(0x000000, 42),
};

thread_local! {
    static NOW: std::cell::Cell<Palette> = const { std::cell::Cell::new(LIGHT) };
}

/// The colours of the theme that is on. Set once per frame by `follow`.
pub fn colors() -> Palette {
    NOW.get()
}

pub fn follow(ctx: &Context) {
    NOW.set(if ctx.theme() == Theme::Dark { DARK } else { LIGHT });
}

pub fn install(ctx: &Context) {
    // Nothing of the fonts that come with egui: its own are not used, and what is missing here, such
    // as other scripts and emoji, comes from the system.
    let mut fonts = FontDefinitions { font_data: Default::default(), families: Default::default() };
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    };
    add("figtree", include_bytes!("../assets/fonts/Figtree-Regular.ttf"));
    add("figtree-semibold", include_bytes!("../assets/fonts/Figtree-SemiBold.ttf"));
    // Urdu, Arabic and Persian names need one font for the whole word; the system's own choice can
    // split a word between two fonts and put its letters in the wrong order.
    add("arabic", include_bytes!("../assets/fonts/NotoSansArabic-Regular.ttf"));
    add("arabic-semibold", include_bytes!("../assets/fonts/NotoSansArabic-SemiBold.ttf"));
    add("symbols", include_bytes!("../assets/fonts/Symbols.ttf"));
    let named = |name: &str| FontFamily::Name(name.into());
    for (family, faces) in [
        (FontFamily::Proportional, ["figtree", "arabic"]),
        // Nothing here is written in letters of equal width, but egui wants to have the family.
        (FontFamily::Monospace, ["figtree", "arabic"]),
        (semibold(), ["figtree-semibold", "arabic-semibold"]),
        (named("rtl"), ["arabic", "figtree"]),
        (named("rtl-semibold"), ["arabic-semibold", "figtree-semibold"]),
    ] {
        let mut list = faces.map(str::to_owned).to_vec();
        list.insert(1, "symbols".to_owned());
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);

    for p in [LIGHT, DARK] {
        ctx.style_mut_of(if p.dark { Theme::Dark } else { Theme::Light }, |style| {
            style.text_styles = [
                (TextStyle::Small, FontId::new(13.0, FontFamily::Proportional)),
                (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
                (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
                (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
                (TextStyle::Heading, FontId::new(16.0, semibold())),
                (strong(), FontId::new(14.0, semibold())),
                (identity(), FontId::new(15.0, semibold())),
                (title(), FontId::new(27.0, semibold())),
                (section(), FontId::new(19.0, semibold())),
            ]
            .into();
            style.spacing.item_spacing = vec2(space::S, space::S);
            style.spacing.button_padding = vec2(12.0, 6.0);
            style.spacing.interact_size.y = 32.0;
            style.spacing.menu_margin = Margin::same(6);
            style.spacing.icon_width = 18.0;
            style.spacing.icon_width_inner = 10.0;
            style.interaction.tooltip_delay = 0.4;
            style.animation_time = MOTION;
            let v = &mut style.visuals;
            v.panel_fill = Color32::TRANSPARENT;
            v.window_fill = p.popup;
            v.window_stroke = Stroke::new(1.0, p.rim);
            v.window_corner_radius = CornerRadius::same(PANEL_RADIUS);
            v.menu_corner_radius = CornerRadius::same(14);
            let depth = if p.dark { 90 } else { 40 };
            v.popup_shadow = Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(depth) };
            v.window_shadow =
                Shadow { offset: [0, 16], blur: 48, spread: 0, color: Color32::from_black_alpha(depth + 20) };
            v.extreme_bg_color = p.button;
            v.text_edit_bg_color = Some(p.button);
            v.faint_bg_color = p.hover;
            v.hyperlink_color = p.accent_ink;
            v.warn_fg_color = p.warning;
            v.error_fg_color = p.danger;
            v.weak_text_color = Some(p.muted);
            v.selection.bg_fill = p.focus.gamma_multiply(0.28);
            v.selection.stroke = Stroke::new(2.0, p.focus);
            for (w, fill, line) in [
                (&mut v.widgets.noninteractive, p.panel, p.divider),
                (&mut v.widgets.inactive, p.button, p.rim),
                (&mut v.widgets.hovered, p.selected, p.rim),
                (&mut v.widgets.active, p.selected, p.focus),
                (&mut v.widgets.open, p.selected, p.rim),
            ] {
                w.bg_fill = fill;
                w.weak_bg_fill = fill;
                w.bg_stroke = Stroke::new(1.0, line);
                w.fg_stroke = Stroke::new(1.0, p.ink);
                w.corner_radius = CornerRadius::same(CONTROL_RADIUS);
                w.expansion = 0.0;
            }
            // egui draws a focused control with the "active" look.
            v.widgets.active.bg_stroke = Stroke::new(2.0, p.focus);
        });
    }
}

/// Fill of a profile's mark. The white letters and symbols on it are large, and stay readable on
/// every one.
pub fn color(c: ProfileColor) -> Color32 {
    match c {
        ProfileColor::Blue => rgb(0x3d7fd6),
        ProfileColor::Green => rgb(0x2b9a68),
        ProfileColor::Amber => rgb(0xd07a2c),
        ProfileColor::Red => rgb(0xd9534f),
        ProfileColor::Violet => rgb(0x9a68cf),
        ProfileColor::Teal => rgb(0x1f9488),
        ProfileColor::Pink => rgb(0xdb5a86),
        ProfileColor::Slate => rgb(0x5f87a8),
    }
}

pub fn icon(i: ProfileIcon) -> &'static str {
    match i {
        ProfileIcon::Letter => ph::TEXT_AA,
        ProfileIcon::Person => ph::USER,
        ProfileIcon::Briefcase => ph::BRIEFCASE,
        ProfileIcon::Handshake => ph::HANDSHAKE,
        ProfileIcon::House => ph::HOUSE,
        ProfileIcon::Star => ph::STAR,
        ProfileIcon::Flask => ph::FLASK,
        ProfileIcon::Student => ph::STUDENT,
        ProfileIcon::Storefront => ph::STOREFRONT,
        ProfileIcon::Code => ph::CODE,
        ProfileIcon::Camera => ph::CAMERA,
        ProfileIcon::Globe => ph::GLOBE,
        ProfileIcon::Heart => ph::HEART,
    }
}

pub fn text(t: impl Into<String>, style: TextStyle) -> RichText {
    let t = t.into();
    let special = right_to_left(&t);
    // This font asks for tall lines. The names around it set the height instead.
    let line = if style == identity() { 18.0 } else { 23.0 };
    let text = RichText::new(t).text_style(style);
    // The family wins over the one of the style; the size stays.
    if special { text.family(FontFamily::Name("rtl-semibold".into())).line_height(Some(line)) } else { text }
}

/// The font for a field with a name in it.
pub fn field_font(content: &str) -> FontId {
    let family = if right_to_left(content) { FontFamily::Name("rtl".into()) } else { FontFamily::Proportional };
    FontId::new(14.0, family)
}

/// Whether a text starts in a right-to-left script. Its spaces must then come from the same font,
/// or its words are drawn in the wrong order.
fn right_to_left(t: &str) -> bool {
    let first = t.chars().find(|c| c.is_alphabetic());
    first.is_some_and(|c| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fefc}'))
}

/// Text with an exact weight and size, where a style does not fit.
pub fn font(size: f32, family: FontFamily) -> FontId {
    FontId::new(size, family)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn luminance(c: Color32) -> f64 {
        let f = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }
    pub(crate) fn check(front: Color32, back: Color32, least: f64) {
        let (a, b) = (luminance(front), luminance(back));
        let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
        assert!(ratio >= least, "{front:?} on {back:?} is {ratio:.2}, below {least}");
    }

    /// What the system's glass can look like, from the darkest to the brightest wallpaper. Its
    /// material always tones what is behind the window to the theme. Measured on macOS 15 and 26 over
    /// a black and a white wallpaper: never darker than 178 in light, never brighter than 96 in dark.
    const BEHIND_DARK: [u32; 4] = [0x000000, 0x3a2f5a, 0x7a4a22, 0x666668];
    const BEHIND_LIGHT: [u32; 4] = [0xffffff, 0xb9d3f5, 0xf0c9a0, 0xaeaeb0];

    fn over(veil: Color32, back: Color32) -> Color32 {
        let part = |v: u8, b: u8| (f32::from(v) + f32::from(b) * (1.0 - f32::from(veil.a()) / 255.0)).round() as u8;
        Color32::from_rgb(part(veil.r(), back.r()), part(veil.g(), back.g()), part(veil.b(), back.b()))
    }

    #[test]
    fn words_are_readable_on_the_glass_whatever_the_wallpaper() {
        for (p, behind) in [(LIGHT, BEHIND_LIGHT), (DARK, BEHIND_DARK)] {
            for back in behind.map(rgb).into_iter().chain([p.base]) {
                let window = over(p.window, back);
                let (rail, panel) = (over(p.rail, window), over(p.panel, window));
                let mut places = vec![window, rail, panel, over(p.popup, window)];
                for veil in [p.button, p.hover, p.selected, p.note] {
                    places.extend([over(veil, window), over(veil, rail), over(veil, panel)]);
                }
                for place in places {
                    for front in [p.ink, p.muted, p.accent_ink, p.warning, p.danger] {
                        check(front, place, 4.5);
                    }
                    for front in [p.focus, p.control, p.success] {
                        check(front, place, 3.0);
                    }
                }
                // The main action stands out as a shape too.
                check(p.accent, window, 3.0);
            }
            check(p.on_accent, p.accent, 4.5);
            check(p.on_danger, p.danger, 4.5);
        }
    }

    /// They are never smaller than large text, so three to one is enough.
    #[test]
    fn symbols_are_readable_on_every_profile_colour() {
        for c in ProfileColor::ALL {
            check(Color32::WHITE, color(*c), 3.0);
        }
    }

    /// A symbol without a drawing would be an empty box, on every system alike: this asks our own
    /// fonts only.
    #[test]
    fn every_symbol_can_be_drawn() {
        let ctx = eframe::egui::Context::default();
        super::install(&ctx);
        let mut output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
            for family in [FontFamily::Proportional, super::semibold(), FontFamily::Name("rtl".into())] {
                let font = FontId::new(16.0, family);
                for symbol in ph::ALL {
                    assert!(ui.ctx().fonts_mut(|f| f.has_glyphs(&font, symbol)), "{symbol:?} in {font:?}");
                }
            }
        });
        output.textures_delta.clear();
    }
}
