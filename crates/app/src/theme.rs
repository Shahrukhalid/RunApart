//! Colours, type and the few shared controls. Profile colours are the only strong colours in the
//! app, so the eye goes to the thing that matters: which account a window belongs to.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Button, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin,
    Response, RichText, Role, Stroke, TextStyle, Theme, Ui, Vec2, WidgetInfo, vec2,
};
use egui_phosphor::regular as ph;
use runapart_core::model::{ProfileColor, ProfileIcon};

pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}
pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn title() -> TextStyle {
    TextStyle::Name("title".into())
}
pub fn strong() -> TextStyle {
    TextStyle::Name("strong".into())
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub page: Color32,
    pub surface: Color32,
    pub raised: Color32,
    pub line: Color32,
    /// Outline of controls. Strong enough to be seen on its own.
    pub edge: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub focus: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub bad: Color32,
}

const LIGHT: Palette = Palette {
    page: Color32::from_rgb(0xEE, 0xF1, 0xF4),
    surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    raised: Color32::from_rgb(0xE3, 0xE8, 0xED),
    line: Color32::from_rgb(0xCF, 0xD7, 0xDE),
    edge: Color32::from_rgb(0x7C, 0x8C, 0x9A),
    ink: Color32::from_rgb(0x15, 0x22, 0x2E),
    muted: Color32::from_rgb(0x52, 0x61, 0x6E),
    focus: Color32::from_rgb(0x1F, 0x6F, 0xD0),
    good: Color32::from_rgb(0x17, 0x6B, 0x43),
    warn: Color32::from_rgb(0x8A, 0x4F, 0x00),
    bad: Color32::from_rgb(0xB0, 0x2A, 0x25),
};

const DARK: Palette = Palette {
    page: Color32::from_rgb(0x16, 0x1D, 0x24),
    surface: Color32::from_rgb(0x1F, 0x28, 0x31),
    raised: Color32::from_rgb(0x2C, 0x37, 0x42),
    line: Color32::from_rgb(0x3A, 0x47, 0x54),
    edge: Color32::from_rgb(0x76, 0x88, 0x98),
    ink: Color32::from_rgb(0xEC, 0xF1, 0xF5),
    muted: Color32::from_rgb(0xA9, 0xB7, 0xC3),
    focus: Color32::from_rgb(0x7D, 0xB5, 0xF5),
    good: Color32::from_rgb(0x7F, 0xD3, 0xA6),
    warn: Color32::from_rgb(0xF0, 0xBE, 0x6E),
    bad: Color32::from_rgb(0xF5, 0x9A, 0x94),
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
    add("figtree-bold", include_bytes!("../assets/fonts/Figtree-Bold.ttf"));
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (family, face) in
        [(FontFamily::Proportional, "figtree"), (semibold(), "figtree-semibold"), (bold(), "figtree-bold")]
    {
        let mut list = vec![face.to_owned()];
        list.extend(fallback.iter().cloned());
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);

    for theme in [Theme::Light, Theme::Dark] {
        let p = if theme == Theme::Dark { DARK } else { LIGHT };
        ctx.style_mut_of(theme, |style| {
            style.text_styles = [
                (TextStyle::Small, FontId::new(12.5, FontFamily::Proportional)),
                (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
                (TextStyle::Button, FontId::new(14.0, semibold())),
                (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
                (TextStyle::Heading, FontId::new(17.0, bold())),
                (strong(), FontId::new(15.0, semibold())),
                (title(), FontId::new(22.0, bold())),
            ]
            .into();
            style.spacing.item_spacing = vec2(8.0, 8.0);
            style.spacing.button_padding = vec2(12.0, 6.0);
            style.spacing.interact_size.y = 32.0;
            style.spacing.menu_margin = Margin::same(6);
            let v = &mut style.visuals;
            v.panel_fill = p.page;
            v.window_fill = p.surface;
            v.window_stroke = Stroke::new(1.0, p.line);
            v.window_corner_radius = CornerRadius::same(10);
            v.menu_corner_radius = CornerRadius::same(8);
            v.extreme_bg_color = p.surface;
            v.text_edit_bg_color = Some(p.surface);
            v.faint_bg_color = p.raised;
            v.hyperlink_color = p.focus;
            v.warn_fg_color = p.warn;
            v.error_fg_color = p.bad;
            v.weak_text_color = Some(p.muted);
            v.selection.bg_fill = p.focus.gamma_multiply(0.30);
            v.selection.stroke = Stroke::new(2.0, p.focus);
            for (w, fill, line) in [
                (&mut v.widgets.noninteractive, p.surface, p.line),
                (&mut v.widgets.inactive, p.surface, p.edge),
                (&mut v.widgets.hovered, p.raised, p.muted),
                (&mut v.widgets.active, p.line, p.focus),
                (&mut v.widgets.open, p.raised, p.muted),
            ] {
                w.bg_fill = fill;
                w.weak_bg_fill = fill;
                w.bg_stroke = Stroke::new(1.0, line);
                w.fg_stroke = Stroke::new(1.0, p.ink);
                w.corner_radius = CornerRadius::same(7);
                w.expansion = 0.0;
            }
            // Keyboard focus is drawn with the "active" outline.
            v.widgets.active.bg_stroke = Stroke::new(2.0, p.focus);
        });
    }
}

pub fn color(c: ProfileColor) -> Color32 {
    match c {
        ProfileColor::Blue => Color32::from_rgb(0x25, 0x63, 0xC9),
        ProfileColor::Green => Color32::from_rgb(0x1E, 0x7F, 0x4F),
        ProfileColor::Amber => Color32::from_rgb(0xA8, 0x61, 0x00),
        ProfileColor::Red => Color32::from_rgb(0xC2, 0x36, 0x2F),
        ProfileColor::Violet => Color32::from_rgb(0x72, 0x47, 0xC4),
        ProfileColor::Teal => Color32::from_rgb(0x0B, 0x7A, 0x7A),
        ProfileColor::Pink => Color32::from_rgb(0xB8, 0x3A, 0x7A),
        ProfileColor::Slate => Color32::from_rgb(0x5B, 0x68, 0x74),
    }
}

pub fn icon(i: ProfileIcon) -> &'static str {
    match i {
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

/// The profile's mark: solid while its window is open, an outline while it is closed. The row
/// always says the same in words.
pub fn mark(ui: &mut Ui, c: ProfileColor, i: ProfileIcon, open: bool, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = palette(ui);
    let base = color(c);
    let radius = CornerRadius::same((size * 0.24) as u8);
    let line = if ui.visuals().dark_mode { base.lerp_to_gamma(Color32::WHITE, 0.45) } else { base };
    let glyph = if open {
        ui.painter().rect_filled(rect, radius, base);
        Color32::WHITE
    } else {
        ui.painter().rect(rect.shrink(0.75), radius, p.surface, Stroke::new(1.5, line), egui::StrokeKind::Inside);
        line
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon(i),
        FontId::new(size * 0.55, FontFamily::Proportional),
        glyph,
    );
}

pub fn text(t: impl Into<String>, style: TextStyle) -> RichText {
    RichText::new(t).text_style(style)
}

pub fn muted(ui: &mut Ui, t: impl Into<String>) -> Response {
    let color = palette(ui).muted;
    ui.label(RichText::new(t).color(color))
}

pub fn small(ui: &mut Ui, t: impl Into<String>) -> Response {
    let color = palette(ui).muted;
    ui.label(RichText::new(t).small().color(color))
}

/// The one main action on a screen.
pub fn primary(ui: &mut Ui, enabled: bool, label: &str) -> Response {
    let p = palette(ui);
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for w in [&mut widgets.inactive, &mut widgets.noninteractive, &mut widgets.hovered, &mut widgets.active] {
            w.fg_stroke.color = p.surface;
        }
        widgets.inactive.bg_stroke = Stroke::NONE;
        widgets.noninteractive.bg_stroke = Stroke::NONE;
        widgets.hovered.bg_stroke = Stroke::new(2.0, p.focus);
        ui.add_enabled(enabled, Button::new(label).fill(p.ink).min_size(vec2(0.0, 34.0)))
    })
    .inner
}

pub fn secondary(ui: &mut Ui, enabled: bool, label: &str) -> Response {
    ui.add_enabled(enabled, Button::new(label).min_size(vec2(0.0, 32.0)))
}

/// A borderless text button for quiet actions.
pub fn quiet(ui: &mut Ui, label: &str) -> Response {
    ui.add(Button::new(label).fill(Color32::TRANSPARENT).stroke(Stroke::NONE))
}

/// A full-width row that reads from the left, with an optional quiet detail at the right.
pub fn row_button(label: impl Into<RichText>, detail: &str, height: f32, width: f32) -> Button<'static> {
    let atoms = (label.into(), egui::Atom::grow(), RichText::new(detail.to_owned()).small());
    Button::new(atoms).stroke(Stroke::NONE).min_size(vec2(width, height))
}

/// Icon-only buttons always carry a spoken name and a tooltip.
pub fn icon_button(ui: &mut Ui, glyph: &str, name: &str) -> Response {
    let button = Button::new(RichText::new(glyph).size(17.0)).fill(Color32::TRANSPARENT).stroke(Stroke::NONE);
    let response = ui.add(button.min_size(Vec2::splat(32.0))).on_hover_text(name);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    response
}

pub fn sheet(ui: &Ui) -> Frame {
    let p = palette(ui);
    Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.line)).corner_radius(10).inner_margin(Margin::same(16))
}

/// A tinted note with an icon and words; colour is never the only signal.
pub fn note(ui: &mut Ui, kind: Note, message: &str) {
    let p = palette(ui);
    let (glyph, tint) = match kind {
        Note::Info => (ph::INFO, p.muted),
        Note::Good => (ph::CHECK_CIRCLE, p.good),
        Note::Warn => (ph::WARNING, p.warn),
        Note::Bad => (ph::PROHIBIT, p.bad),
    };
    Frame::new().fill(tint.gamma_multiply(0.10)).corner_radius(8).inner_margin(Margin::symmetric(12, 10)).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(glyph).size(17.0).color(tint));
                ui.vertical(|ui| ui.label(RichText::new(message).color(p.ink)));
            });
        },
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    Info,
    Good,
    Warn,
    Bad,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f32 {
        let f = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }
    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_is_readable_in_both_themes() {
        for p in [LIGHT, DARK] {
            for back in [p.page, p.surface, p.raised] {
                for front in [p.ink, p.muted, p.good, p.warn, p.bad] {
                    assert!(contrast(front, back) >= 4.5, "{front:?} on {back:?}: {}", contrast(front, back));
                }
                assert!(contrast(p.edge, back) >= 2.8, "edge on {back:?}: {}", contrast(p.edge, back));
                assert!(contrast(p.focus, back) >= 3.0, "focus on {back:?}");
            }
            assert!(contrast(p.edge, p.surface) >= 3.0);
            assert!(contrast(p.surface, p.ink) >= 4.5);
        }
    }

    #[test]
    fn icons_are_visible_on_every_profile_colour() {
        for c in ProfileColor::ALL {
            assert!(contrast(Color32::WHITE, color(*c)) >= 4.5, "{c:?}");
        }
    }
}
