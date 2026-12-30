//! Shared building blocks. A screen should not style a control by itself.

use eframe::egui::{
    self, Align2, Button, Color32, Context, CornerRadius, Frame, Id, Margin, Modal, Rect, Response, RichText, Role,
    Sense, Stroke, StrokeKind, TextStyle, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use egui_phosphor::regular as ph;
use runapart_core::engine::Draft;
use runapart_core::model::{ProfileColor, ProfileIcon, initial};

use crate::theme::{self, Palette, palette, space};

// ---- Text ---------------------------------------------------------------------------------------

pub fn muted(ui: &mut Ui, t: impl Into<String>) -> Response {
    let color = palette(ui).muted;
    ui.add(egui::Label::new(RichText::new(t).color(color)).wrap())
}

pub fn small(ui: &mut Ui, t: impl Into<String>) -> Response {
    let color = palette(ui).muted;
    ui.add(egui::Label::new(RichText::new(t).small().color(color)).wrap())
}

pub fn heading(ui: &mut Ui, t: &str) -> Response {
    ui.label(theme::text(t, TextStyle::Heading))
}

/// Gives a control its spoken name, complete enough to tell it from its neighbours.
pub fn name(response: &Response, role: Role, label: &str) {
    let enabled = response.enabled();
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_role(role);
        node.set_label(label);
        if !enabled {
            node.set_disabled();
        }
    });
}

/// Draws into a space that was already allocated, without moving what comes after it.
pub fn inside<R>(ui: &mut Ui, rect: Rect, layout: egui::Layout, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
    child.style_mut().interaction.selectable_labels = false;
    add(&mut child)
}

/// Symbols in a label are for the eye; the spoken name has only its words.
fn spoken(response: &Response, label: &str) {
    let words: String = label.chars().filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c)).collect();
    if words.len() != label.len() && !words.trim().is_empty() {
        name(response, Role::Button, words.trim());
    }
}

// ---- Buttons ------------------------------------------------------------------------------------

/// The one main action of a screen.
pub fn primary(ui: &mut Ui, enabled: bool, label: &str) -> Response {
    filled(ui, enabled, label, vec2(0.0, 36.0))
}

pub fn filled(ui: &mut Ui, enabled: bool, label: &str, size: Vec2) -> Response {
    let p = palette(ui);
    coloured(ui, enabled, label, size, p.accent, p.on_accent)
}

/// For what cannot be undone.
pub fn danger(ui: &mut Ui, enabled: bool, label: &str) -> Response {
    let p = palette(ui);
    coloured(ui, enabled, label, vec2(0.0, 36.0), p.danger, p.panel)
}

/// The main action of one row. Softer than `filled`, because there is one in every row.
pub fn tonal(ui: &mut Ui, enabled: bool, label: &str, size: Vec2) -> Response {
    let p = palette(ui);
    coloured(ui, enabled, label, size, p.selected, p.accent)
}

fn coloured(ui: &mut Ui, enabled: bool, label: &str, size: Vec2, fill: Color32, ink: Color32) -> Response {
    let p = palette(ui);
    let response = ui
        .scope(|ui| {
            let widgets = &mut ui.visuals_mut().widgets;
            for w in [&mut widgets.inactive, &mut widgets.noninteractive, &mut widgets.hovered, &mut widgets.active] {
                w.fg_stroke.color = ink;
                w.bg_stroke = Stroke::NONE;
            }
            ui.add_enabled(enabled, Button::new(label).wrap_mode(egui::TextWrapMode::Extend).fill(fill).min_size(size))
        })
        .inner;
    spoken(&response, label);
    if enabled && response.hovered() {
        // A slight lift that keeps the label's contrast.
        ui.painter().rect_stroke(
            response.rect,
            CornerRadius::same(theme::CONTROL_RADIUS),
            Stroke::new(1.0, p.focus),
            StrokeKind::Outside,
        );
    }
    ring(ui, &response, theme::CONTROL_RADIUS);
    response
}

pub fn secondary(ui: &mut Ui, enabled: bool, label: &str) -> Response {
    sized(ui, enabled, label, vec2(0.0, 32.0))
}

pub fn sized(ui: &mut Ui, enabled: bool, label: &str, size: Vec2) -> Response {
    let p = palette(ui);
    let response = ui
        .scope(|ui| {
            // Quieter than the main action and than fields: a soft fill and a thin edge.
            let w = &mut ui.visuals_mut().widgets;
            w.inactive.weak_bg_fill = p.hover;
            for w in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.noninteractive] {
                w.bg_stroke = Stroke::new(1.0, p.divider);
            }
            ui.add_enabled(enabled, Button::new(label).wrap_mode(egui::TextWrapMode::Extend).min_size(size))
        })
        .inner;
    spoken(&response, label);
    ring(ui, &response, theme::CONTROL_RADIUS);
    response
}

/// Text only, for actions that should not compete.
pub fn quiet(ui: &mut Ui, label: impl Into<RichText>) -> Response {
    let label = label.into();
    let words = label.text().to_owned();
    let response = ui
        .scope(|ui| {
            let w = &mut ui.visuals_mut().widgets;
            for w in [&mut w.inactive, &mut w.hovered, &mut w.active] {
                w.bg_stroke = Stroke::NONE;
            }
            w.inactive.weak_bg_fill = Color32::TRANSPARENT;
            ui.add(Button::new(label).wrap_mode(egui::TextWrapMode::Extend).min_size(vec2(0.0, 32.0)))
        })
        .inner;
    spoken(&response, &words);
    ring(ui, &response, theme::CONTROL_RADIUS);
    response
}

/// Icon-only buttons always carry a spoken name and the same words as a tooltip.
pub fn icon_button(ui: &mut Ui, glyph: &str, label: &str) -> Response {
    let color = palette(ui).muted;
    let response = quiet_icon(ui, RichText::new(glyph).size(18.0).color(color)).on_hover_text(label);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    response
}

fn quiet_icon(ui: &mut Ui, glyph: RichText) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = vec2(6.0, 6.0);
        quiet(ui, glyph)
    })
    .inner
}

/// The keyboard focus outline: two points, outside the control, with a gap so it shows on any fill.
pub fn ring(ui: &Ui, response: &Response, radius: u8) {
    if response.has_focus() {
        let p = palette(ui);
        let rect = response.rect.expand(2.0);
        ui.painter().rect_stroke(rect, CornerRadius::same(radius + 2), Stroke::new(2.0, p.focus), StrokeKind::Outside);
    }
}

/// A full-width choice inside a menu or list.
pub fn menu_item(ui: &mut Ui, enabled: bool, glyph: &str, label: &str, danger: bool) -> Response {
    let p = palette(ui);
    let tint = if danger { p.danger } else { p.ink };
    let response = ui
        .scope(|ui| {
            let w = &mut ui.visuals_mut().widgets;
            for w in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.noninteractive] {
                w.bg_stroke = Stroke::NONE;
            }
            w.inactive.weak_bg_fill = Color32::TRANSPARENT;
            let atoms = (
                RichText::new(glyph).size(17.0).color(if danger { p.danger } else { p.muted }),
                RichText::new(label).color(tint).text_style(TextStyle::Body),
                egui::Atom::grow(),
            );
            ui.add_enabled(enabled, Button::new(atoms).min_size(vec2(ui.available_width().max(200.0), 32.0)))
        })
        .inner;
    ring(ui, &response, 6);
    name(&response, Role::Button, label);
    response
}

// ---- Choices ------------------------------------------------------------------------------------

/// A row of choices where exactly one is on.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, group: &str, value: &mut T, choices: &[(T, &str)]) -> bool {
    let p = palette(ui);
    let mut changed = false;
    // Measured first, so the order is the same whichever side the row is filled from.
    let font = TextStyle::Button.resolve(ui.style());
    let padding = 2.0 * ui.spacing().button_padding.x;
    let text: f32 = choices
        .iter()
        .map(|(_, label)| {
            ui.painter().layout_no_wrap((*label).to_owned(), font.clone(), p.ink).size().x.ceil() + padding
        })
        .sum();
    let size = vec2(text + 2.0 * (choices.len() - 1) as f32 + 6.0, 34.0);
    let width = size.x.min(ui.available_width());
    let rows = if size.x > width { 2.0 } else { 1.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(width, size.y + (rows - 1.0) * 30.0), Sense::hover());
    ui.painter().rect_filled(rect, theme::CONTROL_RADIUS + 2, p.hover);
    let mut at = rect.min + vec2(3.0, 3.0);
    for (i, (choice, label)) in choices.iter().enumerate() {
        let on = value == choice;
        let text = ui.painter().layout_no_wrap((*label).to_owned(), font.clone(), if on { p.ink } else { p.muted });
        let size = vec2(text.size().x.ceil() + padding, 28.0);
        if at.x + size.x > rect.right() - 2.0 && at.x > rect.left() + 3.0 {
            at = pos2(rect.left() + 3.0, at.y + 30.0);
        }
        let pill = Rect::from_min_size(at, size);
        at.x += size.x + 2.0;
        let response = ui.interact(pill, ui.scope_id().with((group, i)), Sense::click());
        if on {
            let edge = Stroke::new(1.0, p.control);
            ui.painter().rect(pill, theme::CONTROL_RADIUS, p.panel, edge, StrokeKind::Inside);
        } else if response.hovered() {
            ui.painter().rect_filled(pill, theme::CONTROL_RADIUS, p.selected);
        }
        ui.painter().galley(pill.center() - text.size() / 2.0, text, p.ink);
        ring(ui, &response, theme::CONTROL_RADIUS);
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, format!("{group}: {label}")));
        if response.clicked() && !on {
            *value = *choice;
            changed = true;
        }
    }
    changed
}

/// An on/off switch. The words next to it say what it does.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(40.0, 24.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(Role::Switch, ui.is_enabled(), *on, label));
    let p = palette(ui);
    let t = ui.ctx().animate_bool_with_time(response.id, *on, ui.style().animation_time);
    let radius = rect.height() / 2.0;
    let (fill, edge) = if *on { (p.accent, p.accent) } else { (p.panel, p.control) };
    ui.painter().rect(rect, radius, fill, Stroke::new(1.5, edge), StrokeKind::Inside);
    let x = egui::lerp(rect.left() + radius..=rect.right() - radius, t);
    ui.painter().circle_filled(pos2(x, rect.center().y), radius - 5.0, if *on { p.on_accent } else { p.control });
    ring(ui, &response, 12);
    response
}

/// A number that can be typed, with buttons for one less and one more. Returns whether Enter was
/// pressed in it. An empty or unusable text counts as one.
pub fn number_box(ui: &mut Ui, text: &mut String, most: usize, label: &str) -> bool {
    let p = palette(ui);
    let (button, height) = (38.0, 36.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let radius = CornerRadius::same(theme::CONTROL_RADIUS);
    ui.painter().rect(rect, radius, p.panel, Stroke::new(1.0, p.control), StrokeKind::Inside);
    let place = |from_right: f32| {
        Rect::from_min_size(pos2(rect.right() - button * from_right, rect.top()), vec2(button, height))
    };
    let mut value = number_in(text, most);
    for (area, glyph, words, next, possible) in [
        (place(2.0), ph::MINUS, "One less", value.saturating_sub(1), value > 1),
        (place(1.0), ph::PLUS, "One more", value + 1, value < most),
    ] {
        let sense = if possible { Sense::click() } else { Sense::hover() };
        let response = ui.interact(area, ui.scope_id().with((label, words)), sense);
        if possible && response.hovered() {
            ui.painter().rect_filled(area.shrink(1.0), radius, p.hover);
        }
        ui.painter().vline(area.left(), area.y_range(), Stroke::new(1.0, p.control));
        let ink = if possible { p.ink } else { p.muted.gamma_multiply(0.5) };
        let font = theme::font(16.0, egui::FontFamily::Proportional);
        ui.painter().text(area.center(), Align2::CENTER_CENTER, glyph, font, ink);
        name(&response, Role::Button, &format!("{words}: {label}"));
        if !possible {
            response.ctx.accesskit_node_builder(response.id, |node| node.set_disabled());
        }
        ring(ui, &response, theme::CONTROL_RADIUS);
        if response.clicked() {
            value = next;
            *text = value.to_string();
        }
    }
    let area = Rect::from_min_max(rect.min, pos2(place(2.0).left(), rect.bottom()));
    let edit = egui::TextEdit::singleline(text)
        .id(ui.scope_id().with(label))
        .char_limit(2)
        .frame(Frame::NONE.inner_margin(Margin::symmetric(14, 0)))
        .align(egui::Align2::LEFT_CENTER)
        .font(theme::font(16.0, theme::semibold()));
    let field = ui.put(area, edit);
    name(&field, Role::TextInput, label);
    text.retain(|c| c.is_ascii_digit());
    if field.gained_focus() {
        select_all(ui.ctx(), field.id, text);
    }
    ring(ui, &field, theme::CONTROL_RADIUS);
    if field.lost_focus() {
        *text = number_in(text, most).to_string();
    }
    field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

/// A field to search in, with a button to empty it.
pub fn search_box(ui: &mut Ui, id: Id, text: &mut String, label: &str) {
    let p = palette(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let radius = CornerRadius::same(theme::CONTROL_RADIUS);
    ui.painter().rect(rect, radius, p.panel, Stroke::new(1.0, p.control), StrokeKind::Inside);
    let font = theme::font(16.0, egui::FontFamily::Proportional);
    let at = pos2(rect.left() + 18.0, rect.center().y);
    ui.painter().text(at, Align2::CENTER_CENTER, ph::MAGNIFYING_GLASS, font, p.muted);
    let clear = Rect::from_min_max(pos2(rect.right() - 34.0, rect.top()), rect.max);
    let font = theme::field_font(text);
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .hint_text(label)
        .frame(Frame::NONE.inner_margin(Margin::ZERO))
        .align(Align2::LEFT_CENTER)
        .font(font);
    let field =
        ui.put(Rect::from_min_max(pos2(rect.left() + 34.0, rect.top()), pos2(clear.left(), rect.bottom())), edit);
    name(&field, Role::TextInput, label);
    if field.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        text.clear();
    }
    if !text.is_empty() {
        let response = ui.interact(clear, id.with("clear"), Sense::click());
        let font = theme::font(14.0, egui::FontFamily::Proportional);
        ui.painter().text(clear.center(), Align2::CENTER_CENTER, ph::X, font, p.muted);
        name(&response, Role::Button, "Empty the search");
        ring(ui, &response, theme::CONTROL_RADIUS);
        if response.clicked() {
            text.clear();
        }
    }
    ring(ui, &Response { rect, ..field }, theme::CONTROL_RADIUS);
}

/// What a number box stands for: at least one, and not more than makes sense.
pub fn number_in(text: &str, most: usize) -> usize {
    text.parse().unwrap_or(1).clamp(1, most)
}

/// Typing then replaces what is there.
fn select_all(ctx: &Context, id: Id, text: &str) {
    use egui::text::{CCursor, CCursorRange};
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()))));
    state.store(ctx, id);
}

// ---- Identity -----------------------------------------------------------------------------------

/// An account's mark: a symbol or letter on its colour. The same mark appears everywhere the
/// account does.
pub fn mark(ui: &mut Ui, draft: &Draft, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_mark(ui, rect, draft);
    response
}

pub fn paint_mark(ui: &Ui, rect: Rect, draft: &Draft) {
    let size = rect.width();
    ui.painter().rect_filled(rect, CornerRadius::same((size * 0.28).round() as u8), theme::color(draft.color));
    if draft.icon == ProfileIcon::Letter {
        let font = theme::font(size * 0.5, theme::semibold());
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, initial(&draft.label), font, Color32::WHITE);
    } else {
        let font = theme::font(size * 0.56, egui::FontFamily::Proportional);
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, theme::icon(draft.icon), font, Color32::WHITE);
    }
}

/// The mark as a button that opens the colour and symbol choices.
pub fn mark_picker(ui: &mut Ui, draft: &mut Draft, size: f32) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    paint_mark(ui, rect, draft);
    let p = palette(ui);
    // A small pencil corner shows that the mark can be changed.
    let badge = Rect::from_center_size(rect.right_bottom() - vec2(1.0, 1.0), Vec2::splat(14.0));
    ui.painter().circle(badge.center(), 8.0, p.panel, Stroke::new(1.0, p.control));
    ui.painter().text(
        badge.center(),
        Align2::CENTER_CENTER,
        ph::PENCIL_SIMPLE,
        theme::font(10.0, egui::FontFamily::Proportional),
        p.ink,
    );
    ring(ui, &response, 10);
    let words = format!("Change mark of {}. Now {}, {}", draft.label, draft.color.label(), draft.icon.label());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &words));
    let response = response.on_hover_text("Change colour and symbol");
    egui::Popup::from_toggle_button_response(&response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .accessible_name(format!("Mark of {}", draft.label))
        .gap(6.0)
        .show(|ui| {
            Frame::new().inner_margin(6).show(ui, |ui| {
                ui.set_width(292.0);
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                small(ui, "Colour");
                ui.horizontal(|ui| {
                    for c in ProfileColor::ALL {
                        let sample = Draft { color: *c, ..draft.clone() };
                        if tile(ui, &sample, *c == draft.color, c.label()).clicked() {
                            draft.color = *c;
                        }
                    }
                });
                ui.add_space(space::XS);
                small(ui, "Symbol");
                ui.horizontal_wrapped(|ui| {
                    for i in ProfileIcon::ALL {
                        let sample = Draft { icon: *i, ..draft.clone() };
                        if tile(ui, &sample, *i == draft.icon, i.label()).clicked() {
                            draft.icon = *i;
                        }
                    }
                });
            });
        });
}

fn tile(ui: &mut Ui, sample: &Draft, on: bool, label: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
    let p = palette(ui);
    if response.hovered() {
        ui.painter().rect_filled(rect, 8, p.hover);
    }
    paint_mark(ui, rect.shrink(4.0), sample);
    if on {
        ui.painter().rect_stroke(rect.shrink(1.0), 8, Stroke::new(2.0, p.ink), StrokeKind::Inside);
    }
    ring(ui, &response, 8);
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, label));
    response.on_hover_text(label)
}

/// The app's own icon from this computer, or a neutral first letter. Never someone else's logo.
pub fn app_icon(ui: &mut Ui, picture: Option<egui::TextureId>, app: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if let Some(id) = picture {
        ui.painter().image(id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        return;
    }
    let p = palette(ui);
    ui.painter().rect(
        rect.shrink(0.5),
        CornerRadius::same((size * 0.25) as u8),
        p.hover,
        Stroke::new(1.0, p.divider),
        StrokeKind::Inside,
    );
    let font = theme::font(size * 0.52, theme::semibold());
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, initial(app), font, p.muted);
}

// ---- Messages -----------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Info,
    Good,
    Warn,
    Bad,
}

impl Tone {
    pub fn look(self, p: Palette) -> (&'static str, Color32) {
        match self {
            Self::Info => (ph::INFO, p.muted),
            Self::Good => (ph::CHECK_CIRCLE, p.success),
            Self::Warn => (ph::WARNING, p.warning),
            Self::Bad => (ph::WARNING_OCTAGON, p.danger),
        }
    }
}

/// A message that stays in place, with an icon and words.
pub fn note(ui: &mut Ui, tone: Tone, message: &str) {
    notice(ui, tone, message, None::<fn(&mut Ui)>);
}

pub fn note_with(ui: &mut Ui, tone: Tone, message: &str, actions: impl FnOnce(&mut Ui)) {
    notice(ui, tone, message, Some(actions));
}

fn notice(ui: &mut Ui, tone: Tone, message: &str, actions: Option<impl FnOnce(&mut Ui)>) {
    let p = palette(ui);
    let (glyph, tint) = tone.look(p);
    Frame::new().fill(p.hover).corner_radius(10).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            ui.label(RichText::new(glyph).size(18.0).color(tint));
            ui.vertical(|ui| {
                ui.add(egui::Label::new(RichText::new(message).color(p.ink)).wrap());
                if let Some(actions) = actions {
                    ui.add_space(space::XS);
                    ui.horizontal_wrapped(actions);
                }
            });
        });
    });
}

pub fn dialog(ctx: &Context, id: &'static str) -> Modal {
    let p = theme::palette_of(ctx);
    let dark = ctx.theme() == egui::Theme::Dark;
    let shadow = ctx.global_style().visuals.window_shadow;
    let frame = Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.divider))
        .corner_radius(16)
        .inner_margin(space::XL as i8)
        .shadow(shadow);
    Modal::new(Id::unique(id)).frame(frame).backdrop_color(Color32::from_black_alpha(if dark { 130 } else { 70 }))
}

/// Buttons at the end of a dialog, main action last, as on both systems.
pub fn dialog_buttons(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(space::L);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
}

pub fn divider(ui: &mut Ui) {
    let p = palette(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, p.divider));
}

/// A bordered group of rows, used for settings and facts.
pub fn group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = palette(ui);
    Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.divider))
        .corner_radius(theme::PANEL_RADIUS)
        .inner_margin(Margin::symmetric(16, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn count(n: usize, what: &str) -> String {
    if n == 1 { format!("1 {what}") } else { format!("{n} {what}s") }
}

pub fn count_copies(n: usize) -> String {
    if n == 1 { "1 copy was".into() } else { format!("{n} copies were") }
}
