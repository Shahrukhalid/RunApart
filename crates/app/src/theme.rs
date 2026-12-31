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
    pub const L: f32 = 14.0;
    pub const XL: f32 = 20.0;
    pub const XXL: f32 = 28.0;
}

/// The free edge of a page.
pub const INSET: f32 = 8.0;
pub const PAGE: f32 = 24.0;
/// The bar at the side, with words or with symbols only.
pub const BAR: f32 = 208.0;
pub const BAR_SMALL: f32 = 54.0;
/// The menus at the top of the window.
pub const MENU: f32 = 30.0;
pub const HEAD: f32 = 60.0;
pub const SIDE: f32 = 272.0;
/// A line in the bar, and one in a list.
pub const LINE: f32 = 32.0;
pub const ROW: f32 = 48.0;
/// Cards: the least width, how high they are, and the room above for the sheets behind them.
pub const CARD: f32 = 204.0;
pub const APP_CARD: f32 = 180.0;
pub const PROFILE_CARD: f32 = 128.0;
pub const SHEETS: f32 = 21.0;
pub const GAP: f32 = 16.0;

/// Buttons and fields, and what holds them.
pub const PILL: u8 = 9;
pub const CONTROL_RADIUS: u8 = 9;
pub const PANEL_RADIUS: u8 = 16;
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

/// Colours of one theme. The app itself has none: ink on paper, so the icons of the apps are what one
/// sees. Only the bar at the side is glass, as in the system's own apps. Everything with words on it
/// is solid, so it looks the same on every wallpaper.
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    /// Under the bar when the system has no glass to offer, or the person wants none.
    pub base: Color32,
    /// Over the glass of the bar, so words stay readable on any wallpaper.
    pub window: Color32,
    /// The page, and the cards that lie on it.
    pub page: Color32,
    pub card: Color32,
    pub button: Color32,
    /// Sunk into a card: the number and the step beside it.
    pub well: Color32,
    /// Thin veils over whatever is under the pointer or chosen.
    pub hover: Color32,
    pub selected: Color32,
    /// The edge of cards, buttons and fields.
    pub rim: Color32,
    /// Menus and dialogs.
    pub popup: Color32,
    pub note: Color32,
    pub ink: Color32,
    pub muted: Color32,
    /// The one main action, and what is written on it.
    pub accent: Color32,
    pub on_accent: Color32,
    /// The accent as text or symbol.
    pub accent_ink: Color32,
    pub focus: Color32,
    /// Edges that have to be seen, such as those of a switch.
    pub control: Color32,
    /// Only decoration.
    pub divider: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub on_danger: Color32,
    /// Under a dialog.
    pub veil: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// A colour with this many parts of a hundred.
const fn veil(hex: u32, percent: u32) -> Color32 {
    Color32::from_rgba_premultiplied(
        (((hex >> 16) & 0xff) * percent / 100) as u8,
        (((hex >> 8) & 0xff) * percent / 100) as u8,
        ((hex & 0xff) * percent / 100) as u8,
        (255 * percent / 100) as u8,
    )
}

pub const LIGHT: Palette = Palette {
    dark: false,
    base: rgb(0xf3f4f6),
    window: veil(0xf3f4f6, 66),
    page: rgb(0xf3f4f6),
    card: rgb(0xffffff),
    button: rgb(0xffffff),
    well: rgb(0xf1f2f5),
    hover: veil(0x0b1020, 5),
    selected: veil(0x0b1020, 8),
    rim: rgb(0xe2e4e9),
    popup: rgb(0xffffff),
    note: rgb(0xffffff),
    ink: rgb(0x16181d),
    muted: rgb(0x545c6b),
    accent: rgb(0x16181d),
    on_accent: rgb(0xffffff),
    accent_ink: rgb(0x0747c4),
    focus: rgb(0x0a5cff),
    control: rgb(0x7b8494),
    divider: rgb(0xe6e8ec),
    success: rgb(0x0b7a45),
    warning: rgb(0x8a4b00),
    danger: rgb(0xb3192f),
    on_danger: rgb(0xffffff),
    veil: veil(0x0d1220, 34),
};

pub const DARK: Palette = Palette {
    dark: true,
    base: rgb(0x111215),
    window: veil(0x111215, 62),
    page: rgb(0x111215),
    card: rgb(0x1c1d21),
    button: rgb(0x26282d),
    well: rgb(0x27292e),
    hover: veil(0xffffff, 6),
    selected: veil(0xffffff, 11),
    rim: rgb(0x303238),
    popup: rgb(0x212328),
    note: rgb(0x1c1d21),
    ink: rgb(0xf3f4f7),
    muted: rgb(0xaeb4c0),
    accent: rgb(0xf3f4f7),
    on_accent: rgb(0x14161b),
    accent_ink: rgb(0x9cc0ff),
    focus: rgb(0x7fb0ff),
    control: rgb(0x8b929f),
    divider: rgb(0x2c2e34),
    success: rgb(0x43d695),
    warning: rgb(0xf5bf62),
    danger: rgb(0xff8f98),
    on_danger: rgb(0x33060c),
    veil: veil(0x000000, 55),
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
        let mut font = FontData::from_static(bytes);
        if name == "symbols" {
            // Its drawings stand higher than capitals do. This puts both on one middle line.
            font.tweak.y_offset_factor = 0.12;
        }
        fonts.font_data.insert(name.to_owned(), Arc::new(font));
    };
    add("text", include_bytes!("../assets/fonts/Text.ttf"));
    add("strong", include_bytes!("../assets/fonts/Strong.ttf"));
    add("symbols", include_bytes!("../assets/fonts/Symbols.ttf"));
    for (family, letters) in [
        (FontFamily::Proportional, "text"),
        // Nothing here is written in letters of equal width, but egui wants to have the family.
        (FontFamily::Monospace, "text"),
        (semibold(), "strong"),
    ] {
        fonts.families.insert(family, vec![letters.to_owned(), "symbols".to_owned()]);
    }
    ctx.set_fonts(fonts);

    for p in [LIGHT, DARK] {
        ctx.style_mut_of(if p.dark { Theme::Dark } else { Theme::Light }, |style| {
            style.text_styles = [
                (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
                (TextStyle::Body, FontId::new(13.5, FontFamily::Proportional)),
                (TextStyle::Button, FontId::new(13.0, FontFamily::Proportional)),
                (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
                (TextStyle::Heading, FontId::new(13.5, semibold())),
                (strong(), FontId::new(13.5, semibold())),
                (identity(), FontId::new(14.5, semibold())),
                (title(), FontId::new(23.0, semibold())),
                (section(), FontId::new(16.0, semibold())),
            ]
            .into();
            style.spacing.item_spacing = vec2(space::S, space::S);
            style.spacing.button_padding = vec2(11.0, 5.0);
            style.spacing.interact_size.y = 28.0;
            style.spacing.menu_margin = Margin::same(5);
            style.spacing.icon_width = 18.0;
            style.spacing.icon_width_inner = 10.0;
            style.interaction.tooltip_delay = 0.4;
            style.animation_time = MOTION;
            let v = &mut style.visuals;
            v.panel_fill = Color32::TRANSPARENT;
            v.window_fill = p.popup;
            v.window_stroke = Stroke::new(1.0, p.rim);
            v.window_corner_radius = CornerRadius::same(PANEL_RADIUS);
            v.menu_corner_radius = CornerRadius::same(10);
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
                (&mut v.widgets.noninteractive, p.card, p.divider),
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
    RichText::new(t).text_style(style)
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
    fn words_are_readable_everywhere_and_on_the_glass_of_any_wallpaper() {
        for (p, behind) in [(LIGHT, BEHIND_LIGHT), (DARK, BEHIND_DARK)] {
            let glass = behind.map(|b| over(p.window, rgb(b)));
            for (place, solid) in [p.page, p.card, p.note, p.popup, p.button, p.well]
                .map(|c| (c, true))
                .into_iter()
                .chain(glass.into_iter().chain([p.base]).map(|c| (c, false)))
            {
                for veil in [Color32::TRANSPARENT, p.hover, p.selected] {
                    let place = over(veil, place);
                    let fronts: &[Color32] = if solid {
                        &[p.ink, p.muted, p.accent_ink, p.warning, p.danger, p.success]
                    } else {
                        &[p.ink, p.muted]
                    };
                    fronts.iter().for_each(|front| check(*front, place, 4.5));
                }
                if solid {
                    check(p.focus, place, 3.0);
                    check(p.control, place, 3.0);
                    check(p.accent, place, 3.0);
                }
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
            for family in [FontFamily::Proportional, super::semibold()] {
                let font = FontId::new(16.0, family);
                for symbol in ph::ALL {
                    assert!(ui.ctx().fonts_mut(|f| f.has_glyphs(&font, symbol)), "{symbol:?} in {font:?}");
                }
            }
        });
        output.textures_delta.clear();
    }
}
