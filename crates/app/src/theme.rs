//! Design tokens: colour, type, spacing and corner sizes. Everything on screen is built from these.
//! `docs/DESIGN.md` explains when to use which.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, RichText, Shadow,
    Stroke, TextStyle, Theme, Ui, vec2,
};
use egui_phosphor::regular as ph;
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

pub const SIDEBAR: f32 = 208.0;
pub const RAIL: f32 = 60.0;
pub const TOOLBAR: f32 = 56.0;
pub const ROW: f32 = 56.0;
pub const DETAILS: f32 = 344.0;
/// Below this width the sidebar shrinks to icons and details take the whole page.
pub const NARROW: f32 = 900.0;
/// Lists stop growing here, and the toolbar with them.
pub const WIDEST: f32 = 1200.0;

pub const CONTROL_RADIUS: u8 = 8;
pub const PANEL_RADIUS: u8 = 12;
pub const MOTION: f32 = 0.14;

pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn title() -> TextStyle {
    TextStyle::Name("title".into())
}
/// Profile names: the most important words in the app.
pub fn identity() -> TextStyle {
    TextStyle::Name("identity".into())
}
/// A control-sized label with weight.
pub fn strong() -> TextStyle {
    TextStyle::Name("strong".into())
}

#[derive(Clone, Copy)]
pub struct Palette {
    /// Behind the sidebar.
    pub canvas: Color32,
    /// Working surface.
    pub panel: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub focus: Color32,
    /// Edges that are needed to see a control.
    pub control: Color32,
    /// Decorative lines only.
    pub divider: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
}

const fn rgb(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}

pub const LIGHT: Palette = Palette {
    canvas: rgb(0xf5f7fb),
    panel: rgb(0xffffff),
    hover: rgb(0xf0f4fa),
    selected: rgb(0xe4edff),
    ink: rgb(0x162237),
    muted: rgb(0x4b5c74),
    accent: rgb(0x2454ce),
    on_accent: rgb(0xffffff),
    focus: rgb(0x1849c6),
    control: rgb(0x697b93),
    divider: rgb(0xdfe5ee),
    success: rgb(0x086346),
    warning: rgb(0x865000),
    danger: rgb(0xaf2437),
};

pub const DARK: Palette = Palette {
    canvas: rgb(0x10151e),
    panel: rgb(0x181f2b),
    hover: rgb(0x202b3c),
    selected: rgb(0x233a5c),
    ink: rgb(0xf1f5fd),
    muted: rgb(0xb3c1d8),
    accent: rgb(0x93baff),
    on_accent: rgb(0x0e203e),
    focus: rgb(0xa3c8ff),
    control: rgb(0x879ab8),
    divider: rgb(0x303d50),
    success: rgb(0x76e3bb),
    warning: rgb(0xffc572),
    danger: rgb(0xffa4b0),
};

pub fn palette(ui: &Ui) -> Palette {
    if ui.visuals().dark_mode { DARK } else { LIGHT }
}

pub fn palette_of(ctx: &Context) -> Palette {
    if ctx.theme() == Theme::Dark { DARK } else { LIGHT }
}

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    };
    add("figtree", include_bytes!("../assets/fonts/Figtree-Regular.ttf"));
    add("figtree-semibold", include_bytes!("../assets/fonts/Figtree-SemiBold.ttf"));
    // Urdu, Arabic and Persian names need one font for the whole word; the system's own choice can
    // split a word between two fonts and put its letters in the wrong order.
    add("arabic", include_bytes!("../assets/fonts/NotoSansArabic-Regular.ttf"));
    add("arabic-semibold", include_bytes!("../assets/fonts/NotoSansArabic-SemiBold.ttf"));
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let named = |name: &str| FontFamily::Name(name.into());
    for (family, faces) in [
        (FontFamily::Proportional, ["figtree", "arabic"]),
        (semibold(), ["figtree-semibold", "arabic-semibold"]),
        (named("rtl"), ["arabic", "figtree"]),
        (named("rtl-semibold"), ["arabic-semibold", "figtree-semibold"]),
    ] {
        let mut list = faces.map(str::to_owned).to_vec();
        list.extend(fallback.iter().cloned());
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);

    for theme in [Theme::Light, Theme::Dark] {
        let p = if theme == Theme::Dark { DARK } else { LIGHT };
        ctx.style_mut_of(theme, |style| {
            style.text_styles = [
                (TextStyle::Small, FontId::new(13.0, FontFamily::Proportional)),
                (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
                (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
                (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
                (TextStyle::Heading, FontId::new(16.0, semibold())),
                (strong(), FontId::new(14.0, semibold())),
                (identity(), FontId::new(15.0, semibold())),
                (title(), FontId::new(22.0, semibold())),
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
            v.panel_fill = p.panel;
            v.window_fill = p.panel;
            v.window_stroke = Stroke::new(1.0, p.divider);
            v.window_corner_radius = CornerRadius::same(PANEL_RADIUS);
            v.menu_corner_radius = CornerRadius::same(10);
            let depth = if theme == Theme::Dark { 110 } else { 38 };
            v.popup_shadow = Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(depth) };
            v.window_shadow =
                Shadow { offset: [0, 16], blur: 48, spread: 0, color: Color32::from_black_alpha(depth + 20) };
            v.extreme_bg_color = p.panel;
            v.text_edit_bg_color = Some(p.panel);
            v.faint_bg_color = p.hover;
            v.hyperlink_color = p.accent;
            v.warn_fg_color = p.warning;
            v.error_fg_color = p.danger;
            v.weak_text_color = Some(p.muted);
            v.selection.bg_fill = p.focus.gamma_multiply(0.28);
            v.selection.stroke = Stroke::new(2.0, p.focus);
            for (w, fill, line) in [
                (&mut v.widgets.noninteractive, p.panel, p.divider),
                (&mut v.widgets.inactive, p.panel, p.control),
                (&mut v.widgets.hovered, p.hover, p.control),
                (&mut v.widgets.active, p.selected, p.focus),
                (&mut v.widgets.open, p.hover, p.control),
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

/// Fill of a profile's mark. White symbols stay readable on every one, in both themes.
pub fn color(c: ProfileColor) -> Color32 {
    match c {
        ProfileColor::Blue => rgb(0x2b63d9),
        ProfileColor::Green => rgb(0x1c7d4d),
        ProfileColor::Amber => rgb(0xa65f00),
        ProfileColor::Red => rgb(0xc4342f),
        ProfileColor::Violet => rgb(0x7447c8),
        ProfileColor::Teal => rgb(0x0a7880),
        ProfileColor::Pink => rgb(0xb93778),
        ProfileColor::Slate => rgb(0x56657a),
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

pub fn no_edge() -> egui::Stroke {
    Stroke::NONE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f64 {
        let f = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }
    fn check(front: Color32, back: Color32, least: f64) {
        let (a, b) = (luminance(front), luminance(back));
        let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
        assert!(ratio >= least, "{front:?} on {back:?} is {ratio:.2}, below {least}");
    }

    #[test]
    fn text_and_states_are_readable_on_every_surface() {
        for p in [LIGHT, DARK] {
            for back in [p.canvas, p.panel, p.hover, p.selected] {
                for front in [p.ink, p.muted, p.accent, p.success, p.warning, p.danger] {
                    check(front, back, 4.5);
                }
                check(p.focus, back, 3.0);
                check(p.control, back, 3.0);
            }
            check(p.on_accent, p.accent, 4.5);
        }
    }

    #[test]
    fn symbols_are_readable_on_every_profile_colour() {
        for c in ProfileColor::ALL {
            check(Color32::WHITE, color(*c), 4.5);
        }
    }
}
