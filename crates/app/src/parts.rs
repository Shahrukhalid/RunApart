//! Shared building blocks. A screen should not style a control by itself.

use crate::symbols as ph;
use eframe::egui::{
    self, Align2, Color32, Context, CornerRadius, Frame, Id, Margin, Modal, Rect, Response, RichText, Role, Sense,
    Stroke, StrokeKind, TextStyle, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use runapart_core::engine::Draft;
use runapart_core::model::{ProfileColor, ProfileIcon, initial};

use crate::theme::{self, Palette, colors, space};

// ---- Text ---------------------------------------------------------------------------------------

pub fn muted(ui: &mut Ui, t: impl Into<String>) -> Response {
    let color = colors().muted;
    ui.add(egui::Label::new(RichText::new(t).color(color)).wrap())
}

pub fn small(ui: &mut Ui, t: impl Into<String>) -> Response {
    let color = colors().muted;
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

/// A name for a control that never changes with its words. Tests and assistive tools find it by
/// this, so the words can be improved without breaking anything.
pub fn tag(response: &Response, id: impl Into<String>) {
    let id = id.into();
    response.ctx.accesskit_node_builder(response.id, |node| node.set_author_id(id));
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

/// Starts a new line when a button does not fit any more. egui does this for plain buttons only.
fn make_room(ui: &mut Ui, label: &str, least: f32) {
    if !ui.layout().main_wrap || !ui.layout().is_horizontal() {
        return;
    }
    let font = TextStyle::Button.resolve(ui.style());
    let text = ui.painter().layout_no_wrap(label.to_owned(), font, Color32::WHITE).size().x;
    let width = (text + 2.0 * ui.spacing().button_padding.x).max(least);
    if ui.available_size_before_wrap().x < width && ui.cursor().left() > ui.max_rect().left() + 1.0 {
        ui.end_row();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The one main action.
    Main,
    Danger,
    Glass,
    /// Text only until the pointer is on it.
    Quiet,
}

/// Every button with words. A pill of glass that gets brighter under the pointer.
fn button(ui: &mut Ui, enabled: bool, label: RichText, least: Vec2, kind: Kind) -> Response {
    let p = colors();
    let words = label.text().to_owned();
    make_room(ui, &words, least.x);
    let padding = ui.spacing().button_padding.x;
    let galley = egui::WidgetText::from(label).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Button,
    );
    let height = if least.y > 0.0 { least.y } else { 26.0 };
    let size = vec2((galley.size().x + 2.0 * padding).max(least.x), height);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let radius = theme::CONTROL_RADIUS;
    let (fill, ink) = match kind {
        Kind::Main => (p.accent, p.on_accent),
        Kind::Danger => (p.danger, p.on_danger),
        Kind::Glass | Kind::Quiet => (p.button, p.ink),
    };
    let warm = crate::glass::warmth(ui, &response);
    let pressed = response.is_pointer_button_down_on();
    if kind == Kind::Quiet {
        ui.painter().rect_filled(rect, radius, p.hover.gamma_multiply(warm));
    } else {
        let fill = if enabled { fill } else { fill.gamma_multiply(0.45) };
        crate::glass::raised(ui, rect, &response, fill, radius);
        if warm > 0.0 && kind != Kind::Glass {
            // The main action has no glass to brighten, so it gives way a little.
            let shade = if p.dark { Color32::from_black_alpha(22) } else { Color32::from_white_alpha(28) };
            ui.painter().rect_filled(rect, radius, shade.gamma_multiply(warm));
        }
    }
    let ink = if enabled { ink } else { ink.gamma_multiply(0.62) };
    let at = rect.center() - galley.size() / 2.0 + vec2(0.0, if pressed { 0.5 } else { 0.0 });
    ui.painter().galley(at, galley, ink);
    ring(ui, &response, radius);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &words));
    spoken(&response, &words);
    if !enabled {
        response.ctx.accesskit_node_builder(response.id, |node| node.set_disabled());
    }
    response
}

/// The main step of a card. Quiet until the pointer is on the card (`lit` is 1), so a page with many
/// cards still has one clear action.
pub fn stepping(ui: &mut Ui, enabled: bool, label: &str, size: Vec2, lit: f32) -> Response {
    let p = colors();
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let font = theme::font(12.0, theme::semibold());
    let words = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), p.ink).size().x;
    let size = vec2(size.x.max(words + 20.0).min(ui.available_width().max(24.0)), size.y);
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let lit = if enabled { lit } else { 0.0 };
    let warm = crate::glass::warmth(ui, &response);
    let fill = p.well.lerp_to_gamma(p.rim, 0.8 * warm).lerp_to_gamma(p.accent, lit);
    let edge = Stroke::NONE;
    let place = if response.is_pointer_button_down_on() { rect.shrink(0.75) } else { rect };
    ui.painter().rect(place, theme::CONTROL_RADIUS, fill, edge, StrokeKind::Inside);
    let ink = if lit > 0.5 { p.on_accent } else { p.ink };
    let ink = if enabled { ink } else { ink.gamma_multiply(0.55) };
    ui.painter().text(place.center(), Align2::CENTER_CENTER, label, font, ink);
    ring(ui, &response, theme::CONTROL_RADIUS);
    if !enabled {
        response.ctx.accesskit_node_builder(response.id, |node| node.set_disabled());
    }
    response
}

/// The one main action of a screen.
pub fn primary(ui: &mut Ui, enabled: bool, label: &str) -> Response {
    filled(ui, enabled, label, vec2(0.0, 26.0))
}

pub fn filled(ui: &mut Ui, enabled: bool, label: &str, size: Vec2) -> Response {
    button(ui, enabled, theme::text(label, theme::strong()), size, Kind::Main)
}

/// For what cannot be undone.
pub fn danger(ui: &mut Ui, enabled: bool, label: &str) -> Response {
    button(ui, enabled, theme::text(label, theme::strong()), vec2(0.0, 26.0), Kind::Danger)
}

pub fn secondary(ui: &mut Ui, enabled: bool, label: &str) -> Response {
    button(ui, enabled, label.into(), vec2(0.0, 24.0), Kind::Glass)
}

pub fn sized(ui: &mut Ui, enabled: bool, label: &str, size: Vec2) -> Response {
    button(ui, enabled, label.into(), size, Kind::Glass)
}

/// The same with more weight, for the main step of one part.
pub fn tonal(ui: &mut Ui, enabled: bool, label: &str, size: Vec2) -> Response {
    button(ui, enabled, theme::text(label, theme::strong()), size, Kind::Glass)
}

/// Text only, for actions that should not compete.
pub fn quiet(ui: &mut Ui, label: impl Into<RichText>) -> Response {
    button(ui, true, label.into(), vec2(0.0, 24.0), Kind::Quiet)
}

/// The same place, a little smaller. For an outline that has to stay inside a line.
pub fn smaller(response: &Response, by: f32) -> Response {
    Response { rect: response.rect.shrink(by), ..response.clone() }
}

/// Icon-only buttons always carry a spoken name and the same words as a tooltip.
pub fn icon_button(ui: &mut Ui, glyph: &str, label: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    let warm = crate::glass::warmth(ui, &response);
    ui.painter().rect_filled(rect, theme::CONTROL_RADIUS, colors().hover.gamma_multiply(warm));
    let font = theme::font(15.0, egui::FontFamily::Proportional);
    let ink = colors().muted.lerp_to_gamma(colors().ink, warm);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, font, ink);
    ring(ui, &response, theme::CONTROL_RADIUS);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    response.on_hover_text(label)
}

/// A symbol for the few controls that are always in reach.
pub fn round_button(ui: &mut Ui, glyph: &str, label: &str, on: bool) -> Response {
    let p = colors();
    let (rect, response) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let warm = crate::glass::warmth(ui, &response);
    let ground = if on { p.selected } else { p.hover.gamma_multiply(warm) };
    ui.painter().rect_filled(rect, theme::CONTROL_RADIUS, ground);
    let ink = if on { p.ink } else { p.muted.lerp_to_gamma(p.ink, warm) };
    let font = theme::font(15.0, egui::FontFamily::Proportional);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, font, ink);
    ring(ui, &response, theme::CONTROL_RADIUS);
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, label));
    response.on_hover_text(label)
}

/// The keyboard focus outline: two points, outside the control, with a gap so it shows on any fill.
pub fn ring(ui: &Ui, response: &Response, radius: u8) {
    if response.has_focus() {
        let p = colors();
        let rect = response.rect.expand(2.0);
        ui.painter().rect_stroke(rect, CornerRadius::same(radius + 2), Stroke::new(2.0, p.focus), StrokeKind::Outside);
    }
}

/// A full-width choice inside a menu or list.
pub fn menu_item(ui: &mut Ui, enabled: bool, glyph: &str, label: &str, danger: bool) -> Response {
    menu_line_of(ui, enabled, glyph, label, danger, None)
}

/// One of several in a menu. The one that is on has a tick at its end.
pub fn menu_choice(ui: &mut Ui, on: bool, glyph: &str, label: &str) -> Response {
    let response = menu_line_of(ui, true, glyph, label, false, Some(on));
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, label));
    response
}

fn menu_line_of(ui: &mut Ui, enabled: bool, glyph: &str, label: &str, danger: bool, on: Option<bool>) -> Response {
    let p = colors();
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width().max(150.0), 25.0), sense);
    let warm = crate::glass::warmth(ui, &response);
    let veil = if p.dark { Color32::from_white_alpha(26) } else { Color32::from_black_alpha(16) };
    ui.painter().rect_filled(rect, 5, veil.gamma_multiply(warm));
    let ink = if danger { p.danger } else { p.ink };
    let ink = if enabled { ink } else { ink.gamma_multiply(0.5) };
    let font = |size| theme::font(size, egui::FontFamily::Proportional);
    ui.painter().text(rect.left_center() + vec2(14.0, 0.0), Align2::CENTER_CENTER, glyph, font(14.0), ink);
    ui.painter().text(rect.left_center() + vec2(28.0, 0.0), Align2::LEFT_CENTER, label, font(12.0), ink);
    if on == Some(true) {
        ui.painter().text(
            rect.right_center() - vec2(16.0, 0.0),
            Align2::CENTER_CENTER,
            ph::CHECK,
            font(13.0),
            p.accent_ink,
        );
    }
    ring(ui, &smaller(&response, 2.0), 8);
    name(&response, Role::Button, label);
    if !enabled {
        response.ctx.accesskit_node_builder(response.id, |node| node.set_disabled());
    }
    response
}

/// A line between two parts of a menu.
pub fn menu_line(ui: &mut Ui) {
    ui.add_space(3.0);
    divider(ui);
    ui.add_space(3.0);
}

// ---- Choices ------------------------------------------------------------------------------------

/// A row of choices where exactly one is on.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, group: &str, value: &mut T, choices: &[(T, &str)]) -> bool {
    let p = colors();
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
    let size = vec2(text + 2.0 * (choices.len() - 1) as f32 + 6.0, 26.0);
    let width = size.x.min(ui.available_width());
    let rows = if size.x > width { 2.0 } else { 1.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(width, size.y + (rows - 1.0) * 22.0), Sense::hover());
    ui.painter().rect_filled(rect, theme::PILL, p.selected);
    let mut at = rect.min + vec2(3.0, 3.0);
    for (i, (choice, label)) in choices.iter().enumerate() {
        let on = value == choice;
        let text = ui.painter().layout_no_wrap((*label).to_owned(), font.clone(), if on { p.ink } else { p.muted });
        let size = vec2(text.size().x.ceil() + padding, 20.0);
        if at.x + size.x > rect.right() - 2.0 && at.x > rect.left() + 3.0 {
            at = pos2(rect.left() + 3.0, at.y + 22.0);
        }
        let pill = Rect::from_min_size(at, size);
        at.x += size.x + 2.0;
        let response = ui.interact(pill, ui.scope_id().with((group, i)), Sense::click());
        if on {
            ui.painter().rect(pill, 4, p.button, Stroke::new(1.0, p.rim), StrokeKind::Inside);
        } else if response.hovered() {
            ui.painter().rect_filled(pill, 4, p.hover);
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
    let (rect, mut response) = ui.allocate_exact_size(vec2(28.0, 16.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(Role::Switch, ui.is_enabled(), *on, label));
    let p = colors();
    let t = ui.ctx().animate_bool_with_time(response.id, *on, ui.style().animation_time);
    let radius = rect.height() / 2.0;
    let (fill, edge) = if *on { (p.accent, p.accent) } else { (p.button, p.control) };
    ui.painter().rect(rect, radius, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
    let x = egui::lerp(rect.left() + radius..=rect.right() - radius, t);
    ui.painter().circle_filled(pos2(x, rect.center().y), radius - 3.0, if *on { p.on_accent } else { p.control });
    ring(ui, &response, 10);
    response
}

/// A number that can be typed, with an arrow for one more above one for one less. The arrow keys do
/// the same. Returns whether Enter was pressed in it. An empty or unusable text counts as one.
pub fn number_box(ui: &mut Ui, text: &mut String, most: usize, label: &str, width: f32) -> bool {
    let p = colors();
    let (arrow, height) = (17.0, 24.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    ui.painter().rect_filled(rect, theme::PILL, p.well);
    let side = Rect::from_min_max(pos2(rect.right() - arrow, rect.top()), rect.max);
    let mut value = number_in(text, most);
    let id = ui.scope_id().with(label);
    if ui.memory(|m| m.has_focus(id)) {
        let (up, down) = ui.input_mut(|i| {
            let mut key = |key| i.consume_key(egui::Modifiers::NONE, key);
            (key(egui::Key::ArrowUp), key(egui::Key::ArrowDown))
        });
        let next = if up { value + 1 } else { value.saturating_sub(usize::from(down)) }.clamp(1, most);
        if next != value {
            value = next;
            *text = value.to_string();
        }
    }
    for (area, up, words, next, possible) in [
        (side.split_top_bottom_at_fraction(0.5).0, true, "One more", value + 1, value < most),
        (side.split_top_bottom_at_fraction(0.5).1, false, "One less", value.saturating_sub(1), value > 1),
    ] {
        let sense = if possible { Sense::click() } else { Sense::hover() };
        let response = ui.interact(area, ui.scope_id().with((label, words)), sense);
        let pressed = response.is_pointer_button_down_on();
        if possible && response.hovered() {
            ui.painter().rect_filled(area.shrink(1.0), 4, if pressed { p.selected } else { p.hover });
        }
        // The two arrows of the drawing, filled, a little apart.
        let (w, h) = (2.7, 3.2);
        let tip = if up { -1.0 } else { 1.0 };
        let at = area.center() + vec2(0.0, if up { 1.4 } else { -1.4 });
        let points = vec![at + vec2(0.0, tip * h * 0.6), at + vec2(w, -tip * h * 0.5), at + vec2(-w, -tip * h * 0.5)];
        let ink = if possible { p.ink } else { p.muted.gamma_multiply(0.4) };
        ui.painter().add(egui::Shape::convex_polygon(points, ink, Stroke::NONE));
        name(&response, Role::Button, &format!("{words}: {label}"));
        if !possible {
            response.ctx.accesskit_node_builder(response.id, |node| node.set_disabled());
        }
        ring(ui, &smaller(&response, 2.0), 4);
        if response.clicked() {
            value = next;
            *text = value.to_string();
        }
    }
    let area = Rect::from_min_max(rect.min, pos2(side.left(), rect.bottom()));
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .char_limit(2)
        .frame(Frame::NONE.inner_margin(Margin::symmetric(2, 0)))
        .align(egui::Align2::CENTER_CENTER)
        .font(theme::font(12.5, theme::semibold()));
    let field = put(ui, area, edit);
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

/// Puts a field into a place that was already allocated. What comes after it stays where it is.
fn put(ui: &mut Ui, place: Rect, edit: egui::TextEdit<'_>) -> Response {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(place));
    child.put(place, edit)
}

/// A field to search in, with a button to empty it.
pub fn search_box(ui: &mut Ui, id: Id, text: &mut String, label: &str, keys: &str) {
    let p = colors();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    ui.painter().rect(rect, theme::PILL, p.button, Stroke::new(1.0, p.rim), StrokeKind::Inside);
    let font = theme::font(14.0, egui::FontFamily::Proportional);
    let at = pos2(rect.left() + 15.0, rect.center().y);
    ui.painter().text(at, Align2::CENTER_CENTER, ph::MAGNIFYING_GLASS, font, p.muted);
    let clear = Rect::from_min_max(pos2(rect.right() - 28.0, rect.top()), rect.max);
    let font = theme::font(12.5, egui::FontFamily::Proportional);
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .hint_text(label)
        .frame(Frame::NONE.inner_margin(Margin::ZERO))
        .align(Align2::LEFT_CENTER)
        .font(font);
    let field =
        put(ui, Rect::from_min_max(pos2(rect.left() + 26.0, rect.top()), pos2(clear.left(), rect.bottom())), edit);
    name(&field, Role::TextInput, label);
    if field.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        text.clear();
    }
    if !text.is_empty() {
        let response = ui.interact(clear, id.with("clear"), Sense::click());
        let font = theme::font(12.5, egui::FontFamily::Proportional);
        ui.painter().text(clear.center(), Align2::CENTER_CENTER, ph::X, font, p.muted);
        name(&response, Role::Button, "Empty the search");
        ring(ui, &response, theme::CONTROL_RADIUS);
        if response.clicked() {
            text.clear();
        }
    } else if !field.has_focus() && rect.width() > 160.0 {
        let at = pos2(rect.right() - 9.0, rect.center().y);
        ui.painter().text(at, Align2::RIGHT_CENTER, keys, theme::font(11.0, egui::FontFamily::Proportional), p.muted);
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
    // Round, as people are shown. Apps are square.
    ui.painter().circle_filled(rect.center(), size / 2.0, theme::color(draft.color));
    let (words, font) = if draft.icon == ProfileIcon::Letter {
        (initial(&draft.label), theme::font(size * 0.48, theme::semibold()))
    } else {
        (theme::icon(draft.icon).to_owned(), theme::font(size * 0.54, egui::FontFamily::Proportional))
    };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, words, font, Color32::WHITE);
}

/// The mark as a button that opens the colour and symbol choices.
pub fn mark_picker(ui: &mut Ui, draft: &mut Draft, size: f32) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    paint_mark(ui, rect, draft);
    let p = colors();
    // A small pencil corner shows that the mark can be changed.
    let badge = Rect::from_center_size(rect.right_bottom() - vec2(1.0, 1.0), Vec2::splat(14.0));
    ui.painter().circle(badge.center(), 8.0, p.popup, Stroke::new(1.0, p.control));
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
                ui.set_width(268.0);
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
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let p = colors();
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

/// An icon is kept in two sizes, in dots. Making a large one much smaller while drawing leaves out
/// parts of it.
const ICON_SIZES: [usize; 2] = [36, 84];

/// The two sizes of an icon, for as long as it is shown.
pub struct Icon([egui::TextureHandle; 2]);

impl Icon {
    pub fn new(ctx: &Context, name: &str, picture: &runapart_core::icon_file::Picture) -> Self {
        Self(ICON_SIZES.map(|edge| {
            let rgba = picture.sized(edge).rgba;
            let image = egui::ColorImage::from_rgba_unmultiplied([edge, edge], &rgba);
            ctx.load_texture(format!("{name} {edge}"), image, egui::TextureOptions::LINEAR)
        }))
    }
    pub fn art(&self) -> Art {
        Art::Picture([self.0[0].id(), self.0[1].id()])
    }
}

/// The app's own icon from this computer, or a neutral first letter. Never someone else's logo.
/// How an app is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Art {
    /// Its own icon, for a line and for a card.
    Picture([egui::TextureId; 2]),
    /// A service that a browser shows has none on this computer.
    Tile(&'static str, Color32),
    /// Not here, or not read yet: its first letter.
    Letter,
}

pub fn app_icon(ui: &mut Ui, art: Art, app: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_app_icon(ui, rect, art, app);
}

pub fn paint_app_icon(ui: &Ui, rect: Rect, art: Art, app: &str) {
    let size = rect.width();
    match art {
        Art::Picture([small, large]) => {
            let dots = size * ui.ctx().pixels_per_point();
            let id = if dots <= 1.1 * ICON_SIZES[0] as f32 { small } else { large };
            ui.painter().image(id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            return;
        }
        Art::Tile(letters, colour) => {
            // As much free edge as the icons of apps have.
            let tile = rect.shrink(size * 0.08);
            ui.painter().rect_filled(tile, CornerRadius::same((size * 0.21) as u8), colour);
            let font = theme::font(size * 0.38, theme::semibold());
            ui.painter().text(tile.center(), Align2::CENTER_CENTER, letters, font, Color32::WHITE);
            return;
        }
        Art::Letter => {}
    }
    let p = colors();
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

/// One app among several to choose from. The chosen one has an edge and a tick, not only a colour.
/// One that is not `here` can be chosen too, to learn how to get it.
pub fn choice(ui: &mut Ui, on: bool, art: Art, label: &str, width: f32, here: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    let (fill, edge) = match (on, response.hovered()) {
        (true, _) => (colors().card, Stroke::new(2.0, colors().accent)),
        (_, true) => (colors().selected, Stroke::NONE),
        _ => (colors().well, Stroke::NONE),
    };
    ui.painter().rect(rect, theme::CONTROL_RADIUS, fill, edge, StrokeKind::Inside);
    paint_app_icon(ui, Rect::from_center_size(rect.left_center() + vec2(17.0, 0.0), Vec2::splat(18.0)), art, label);
    let at = rect.left_center() + vec2(32.0, 0.0);
    let ink = if here { colors().ink } else { colors().muted };
    let place = Rect::from_min_max(pos2(at.x, rect.top()), pos2(rect.right() - 28.0, rect.bottom()));
    inside(ui, place, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.add(egui::Label::new(RichText::new(label).color(ink)).truncate().selectable(false));
    });
    if !here && !on {
        let font = theme::font(14.0, egui::FontFamily::Proportional);
        let at = rect.right_center() - vec2(16.0, 0.0);
        ui.painter().text(at, Align2::CENTER_CENTER, ph::DOWNLOAD_SIMPLE, font, colors().muted);
    }
    if on {
        let font = theme::font(15.0, egui::FontFamily::Proportional);
        ui.painter().text(
            rect.right_center() - vec2(16.0, 0.0),
            Align2::CENTER_CENTER,
            ph::CHECK_CIRCLE,
            font,
            colors().accent_ink,
        );
    }
    ring(ui, &response, theme::CONTROL_RADIUS);
    let spoken = if here { label.to_owned() } else { format!("{label}, not installed") };
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, &spoken));
    response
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
    notice(ui, tone, message, None::<fn(&mut Ui)>, None);
}

pub fn note_with(ui: &mut Ui, tone: Tone, message: &str, actions: impl FnOnce(&mut Ui)) {
    notice(ui, tone, message, Some(actions), None);
}

/// The same with a small X in its corner. Answers whether somebody clicked that.
pub fn note_closable(ui: &mut Ui, tone: Tone, message: &str, tag: &str, actions: impl FnOnce(&mut Ui)) -> bool {
    notice(ui, tone, message, Some(actions), Some(tag))
}

fn notice(ui: &mut Ui, tone: Tone, message: &str, actions: Option<impl FnOnce(&mut Ui)>, close: Option<&str>) -> bool {
    let p = colors();
    let (glyph, tint) = tone.look(p);
    Frame::new()
        .fill(p.note)
        .stroke(Stroke::new(1.0, p.rim))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let corner = ui.max_rect().right_top() + vec2(3.0, -3.0);
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(glyph).size(14.0).color(tint));
                ui.vertical(|ui| {
                    if close.is_some() {
                        ui.set_max_width(ui.available_width() - 26.0);
                    }
                    ui.add(egui::Label::new(RichText::new(message).color(p.ink)).wrap());
                    if let Some(actions) = actions {
                        ui.add_space(space::XS);
                        ui.horizontal_wrapped(actions);
                    }
                });
            });
            let Some(tag_name) = close else { return false };
            let place = Rect::from_min_size(corner - vec2(24.0, 0.0), vec2(24.0, 24.0));
            let mut clicked = false;
            inside(ui, place, egui::Layout::top_down(egui::Align::Min), |ui| {
                let button = icon_button(ui, ph::X, "Dismiss");
                tag(&button, tag_name);
                clicked = button.clicked();
            });
            clicked
        })
        .inner
}

pub fn dialog(ctx: &Context, id: &'static str) -> Modal {
    let p = colors();
    let shadow = ctx.global_style().visuals.window_shadow;
    let frame =
        Frame::new().fill(p.popup).stroke(Stroke::new(1.0, p.rim)).corner_radius(12).inner_margin(18).shadow(shadow);
    Modal::new(Id::unique(id)).frame(frame).backdrop_color(p.veil)
}

/// Buttons at the end of a dialog, main action last, as on both systems.
pub fn dialog_buttons(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(space::L);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
}

pub fn divider(ui: &mut Ui) {
    let p = colors();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, p.divider));
}

/// A bordered group of rows, used for settings and facts.
pub fn group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = colors();
    Frame::new()
        .fill(p.note)
        .stroke(Stroke::new(1.0, p.rim))
        .corner_radius(theme::PANEL_RADIUS)
        .inner_margin(Margin::symmetric(12, 5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn count(n: usize, what: &str) -> String {
    if n == 1 { format!("1 {what}") } else { format!("{n} {what}s") }
}

/// "1 copy", "3 copies".
pub fn count_copies_short(n: usize) -> String {
    if n == 1 { "1 copy".to_owned() } else { format!("{n} copies") }
}

pub fn count_copies(n: usize) -> String {
    if n == 1 { "1 copy was".into() } else { format!("{n} copies were") }
}
