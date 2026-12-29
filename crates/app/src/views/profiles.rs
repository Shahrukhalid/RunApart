use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Frame, Id, Key, Layout, Margin, Rect, RichText, Role, Sense, Stroke,
    StrokeKind, TextEdit, Ui, WidgetInfo, pos2, vec2,
};
use egui_phosphor::regular as ph;
use runapart_core::engine::Draft;
use runapart_core::model::{Profile, ProfileColor, ProfileIcon, Route, RouteKind};
use uuid::Uuid;

use super::chrome::centered;
use crate::app::{Action, AddFilter, App, route_words, short_route_words};
use crate::parts::{self, Tone, count};
use crate::row::{RowAction, Status};
use crate::theme::{self, palette, space};

pub(crate) fn look(profile: &Profile) -> Draft {
    Draft { label: profile.label.clone(), color: profile.color, icon: profile.icon }
}

pub(crate) fn row_id(id: Uuid) -> Id {
    Id::unique(("profile-row", id))
}

impl App {
    /// Groups in the order apps were added; favourites first inside each group.
    fn groups(&self) -> Vec<(String, String, Vec<Profile>)> {
        let Some(snap) = &self.snap else { return Vec::new() };
        let words: Vec<String> = self.query.to_lowercase().split_whitespace().map(str::to_owned).collect();
        let mut groups: Vec<(String, String, Vec<Profile>)> = Vec::new();
        for profile in snap.metadata.profiles.iter().filter(|p| p.archived_at.is_none()) {
            let app = snap.metadata.app_name(&profile.app);
            let text = format!("{} {}", profile.label, route_words(app, profile)).to_lowercase();
            if !words.iter().all(|w| text.contains(w)) {
                continue;
            }
            match groups.iter_mut().find(|(key, ..)| *key == profile.app) {
                Some((.., list)) => list.push(profile.clone()),
                None => groups.push((profile.app.clone(), app.to_owned(), vec![profile.clone()])),
            }
        }
        for (.., list) in &mut groups {
            list.sort_by_key(|p| !p.favorite);
        }
        groups
    }

    pub(crate) fn visible_profiles(&self) -> Vec<Uuid> {
        self.groups().into_iter().flat_map(|(.., list)| list.into_iter().map(|p| p.id)).collect()
    }

    pub(crate) fn profiles_page(&mut self, ui: &mut Ui) {
        let Some(snap) = &self.snap else { return };
        let archived: Vec<Profile> =
            snap.metadata.profiles.iter().filter(|p| p.archived_at.is_some()).cloned().collect();
        let none_at_all = snap.metadata.profiles.iter().all(|p| p.archived_at.is_some());
        if none_at_all {
            self.first_use(ui);
            self.archived_list(ui, &archived);
            return;
        }
        let groups = self.groups();
        if groups.is_empty() {
            ui.add_space(72.0);
            ui.vertical_centered(|ui| {
                parts::heading(ui, "No matching profiles");
                parts::muted(ui, format!("Nothing here matches “{}”.", self.query.trim()));
                ui.add_space(space::S);
                if parts::secondary(ui, true, "Clear search").clicked() {
                    self.actions.push_back(Action::ClearSearch);
                }
            });
            return;
        }
        self.list_keys(ui, &groups);
        for (i, (key, app, list)) in groups.iter().enumerate() {
            if i > 0 {
                ui.add_space(space::L);
            }
            self.group_heading(ui, key, app);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for profile in list {
                    self.profile_row(ui, app, profile);
                }
                self.original_row(ui, app, list);
            });
        }
        if self.query.is_empty() {
            self.archived_list(ui, &archived);
        }
    }

    /// Arrow keys move, Enter acts, Space shows details. Only while the list itself has focus.
    fn list_keys(&mut self, ui: &mut Ui, groups: &[(String, String, Vec<Profile>)]) {
        if self.covered() || self.rename.is_some() || ui.ctx().text_edit_focused() || ui.ctx().any_popup_open() {
            return;
        }
        let order: Vec<Uuid> = groups.iter().flat_map(|(.., list)| list.iter().map(|p| p.id)).collect();
        let focused = ui.memory(|m| m.focused());
        let at = order.iter().position(|id| Some(row_id(*id)) == focused);
        if focused.is_some() && at.is_none() {
            return;
        }
        let step = ui.input(|i| {
            i32::from(i.key_pressed(Key::ArrowDown)) - i32::from(i.key_pressed(Key::ArrowUp))
                + if i.key_pressed(Key::End) { 1_000_000 } else { 0 }
                - if i.key_pressed(Key::Home) { 1_000_000 } else { 0 }
        });
        if step != 0 {
            let current = at.or_else(|| order.iter().position(|id| Some(*id) == self.selected));
            let next = current.map_or(0, |c| (c as i64 + i64::from(step)).clamp(0, order.len() as i64 - 1) as usize);
            self.selected = Some(order[next]);
            self.focus_row = true;
        }
        let Some(id) = at.map(|i| order[i]) else { return };
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter)) {
            self.actions.push_back(Action::Activate(id));
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Space)) {
            self.selected = Some(id);
            self.actions.push_back(Action::Details(!self.details));
        } else if ui.input(|i| i.key_pressed(Key::F2)) {
            self.actions.push_back(Action::Rename(id));
        }
    }

    fn group_heading(&mut self, ui: &mut Ui, key: &str, app: &str) {
        let p = palette(ui);
        let picture = self.product_icon(key);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
        ui.painter().rect_filled(rect, 10, p.canvas);
        let inside = Rect::from_min_max(rect.min + vec2(12.0, 0.0), rect.max - vec2(8.0, 0.0));
        parts::inside(ui, inside, Layout::right_to_left(Align::Center), |ui| {
            if parts::icon_button(ui, ph::PLUS, &format!("Add another {app} profile")).clicked() {
                self.actions.push_back(Action::AddTo(key.to_owned()));
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                parts::app_icon(ui, picture, app, 22.0);
                ui.add_space(4.0);
                ui.add(egui::Label::new(theme::text(app, egui::TextStyle::Heading)).truncate());
            });
        });
        ui.add_space(-2.0);
    }

    fn profile_row(&mut self, ui: &mut Ui, app: &str, profile: &Profile) {
        if self.rename.as_ref().is_some_and(|r| r.id == profile.id) {
            self.rename_row(ui, app);
            return;
        }
        let p = palette(ui);
        let view = self.row_view(profile);
        let words = route_words(app, profile);
        // The state gets its own column only when names still have room.
        let column = ui.available_width() >= 620.0;
        let tight = ui.available_width() < 500.0;
        let height = theme::ROW + if column { 0.0 } else { 14.0 };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let response = ui.interact(rect, row_id(profile.id), Sense::click());
        // Enter acts on the row with the keyboard, so that row is always the highlighted one.
        if response.has_focus() && !self.focus_row {
            self.selected = Some(profile.id);
        }
        let selected = self.selected == Some(profile.id);

        let fill = if selected {
            p.selected
        } else if response.hovered() || ui.rect_contains_pointer(rect) {
            p.hover
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 10, fill);
        if response.has_focus() {
            // Drawn inside the row, so neighbours and scrolling never clip it.
            let ring = CornerRadius::same(9);
            ui.painter().rect_stroke(rect.shrink(1.0), ring, Stroke::new(2.0, p.focus), StrokeKind::Inside);
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(response.id, egui::EventFilter { vertical_arrows: true, ..Default::default() });
            });
        }
        if selected && self.focus_row && !self.covered() {
            self.focus_row = false;
            // An arrow key would otherwise also move the focus on to the next control.
            ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            response.request_focus();
            ui.scroll_to_rect(rect.expand(8.0), None);
        }
        response.widget_info(|| {
            let extra = view.caution.as_deref().map(|c| format!(", {c}")).unwrap_or_default();
            let label = format!("{app}, {}, {words}, {}{extra}", profile.label, view.status.label());
            WidgetInfo::selected(Role::ListBoxOption, true, selected, label)
        });
        parts::chosen(&response, selected);
        // Choosing a row only selects it. Opening always takes the button or Enter.
        if response.clicked() {
            self.selected = Some(profile.id);
            response.request_focus();
        }
        response.context_menu(|ui| self.row_menu(ui, profile, view.status));

        let inside = Rect::from_min_max(rect.min + vec2(12.0, 0.0), rect.max - vec2(8.0, 0.0));
        parts::inside(ui, inside, Layout::right_to_left(Align::Center), |ui| {
            self.more_button(ui, app, profile, view.status);
            self.action_button(ui, app, profile, view.action, selected, tight);
            if column {
                ui.add_space(space::S);
                let (state, _) = ui.allocate_exact_size(vec2(116.0, 20.0), Sense::hover());
                paint_status(ui, state, view.status);
            }
            ui.add_space(space::S);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                parts::mark(ui, &look(profile), 34.0);
                ui.add_space(space::XS);
                ui.vertical(|ui| {
                    let lines = if column { 36.0 } else { 54.0 };
                    ui.add_space(((height - lines) / 2.0).max(0.0));
                    ui.spacing_mut().item_spacing = vec2(6.0, 1.0);
                    ui.spacing_mut().interact_size.y = 18.0;
                    ui.horizontal(|ui| {
                        if profile.favorite {
                            // Placed first, so a long name can still be cut at the end.
                            ui.label(RichText::new(ph::STAR).size(14.0).color(p.muted));
                        }
                        ui.add(egui::Label::new(theme::text(&profile.label, theme::identity())).truncate());
                    });
                    let quiet = match &view.caution {
                        Some(caution) => RichText::new(format!("{} {caution}", ph::WARNING)).color(p.warning),
                        None => RichText::new(format!(
                            "{} {}",
                            route_glyph(profile),
                            if tight { short_route_words(profile) } else { words.clone() }
                        ))
                        .color(p.muted),
                    };
                    ui.add(egui::Label::new(quiet.small()).truncate());
                    if !column {
                        let (state, _) = ui.allocate_exact_size(vec2(150.0, 17.0), Sense::hover());
                        paint_status(ui, state, view.status);
                    }
                });
            });
        });
        if let Some(problem) = self.problems.get(&profile.id).cloned() {
            self.row_problem(ui, profile.id, &problem);
        }
    }

    fn row_problem(&mut self, ui: &mut Ui, id: Uuid, problem: &str) {
        Frame::new().inner_margin(Margin { left: 58, right: 8, top: 2, bottom: 8 }).show(ui, |ui| {
            parts::note_with(ui, Tone::Bad, problem, |ui| {
                if parts::secondary(ui, true, "Try again").clicked() {
                    self.actions.push_back(Action::Open(id));
                }
                if parts::quiet(ui, "Dismiss").clicked() {
                    self.actions.push_back(Action::DismissProblem(id));
                }
            });
        });
    }

    fn action_button(
        &mut self,
        ui: &mut Ui,
        app: &str,
        profile: &Profile,
        action: RowAction,
        selected: bool,
        tight: bool,
    ) {
        let size = vec2(if tight { 84.0 } else { 124.0 }, 32.0);
        let enabled = action != RowAction::Opening;
        // Only the selected row carries the accent, so there is one obvious next step.
        let strong =
            selected && !self.details && matches!(action, RowAction::Open | RowAction::SetUp | RowAction::Focus);
        let button = if strong {
            parts::filled(ui, enabled, action.label(), size)
        } else {
            parts::sized(ui, enabled, action.label(), size)
        };
        parts::name(&button, Role::Button, &format!("{} {app}, {}", action.label(), profile.label));
        if button.clicked() {
            self.actions.push_back(Action::Activate(profile.id));
        }
    }

    fn more_button(&mut self, ui: &mut Ui, app: &str, profile: &Profile, status: Status) {
        let label = format!("More for {app}, {}", profile.label);
        let button = parts::icon_button(ui, ph::DOTS_THREE, &label);
        egui::Popup::menu(&button).accessible_name(label).show(|ui| self.row_menu(ui, profile, status));
    }

    fn row_menu(&mut self, ui: &mut Ui, profile: &Profile, status: Status) {
        ui.set_width(228.0);
        ui.spacing_mut().item_spacing.y = 1.0;
        let id = profile.id;
        let terminal = profile.route.kind() == RouteKind::Terminal;
        let closed = matches!(status, Status::Closed);
        let mut chosen = None;
        let mut item = |ui: &mut Ui, on: bool, glyph: &str, label: &str, action: Action| {
            if parts::menu_item(ui, on, glyph, label, false).clicked() {
                chosen = Some(action);
            }
        };
        item(ui, true, ph::PENCIL_SIMPLE, "Rename", Action::Rename(id));
        let star = if profile.favorite { "Remove from favourites" } else { "Add to favourites" };
        item(ui, true, ph::STAR, star, Action::Favorite(id, !profile.favorite));
        if parts::menu_item(ui, true, ph::INFO, "Details", false).clicked() {
            self.selected = Some(id);
            self.actions.push_back(Action::Details(true));
            ui.close();
        }
        let mut item = |ui: &mut Ui, on: bool, glyph: &str, label: &str, action: Action| {
            if parts::menu_item(ui, on, glyph, label, false).clicked() {
                chosen = Some(action);
            }
        };
        if !terminal {
            item(ui, true, ph::SIGN_IN, "Sign-in help", Action::Guide(vec![id]));
            let has = profile.shortcut.as_ref().is_some_and(|p| p.exists());
            let label = if has { "Shortcut exists" } else { "Create shortcut" };
            item(ui, !has, ph::ARROW_SQUARE_OUT, label, Action::Shortcut(id));
        }
        ui.separator();
        let label = if closed { "Archive" } else { "Archive (close it first)" };
        item(ui, closed, ph::ARCHIVE, label, Action::Archive(id));
        if let Some(action) = chosen {
            self.actions.push_back(action);
            ui.close();
        }
    }

    fn rename_row(&mut self, ui: &mut Ui, app: &str) {
        let p = palette(ui);
        let Some(rename) = &mut self.rename else { return };
        let mut save = false;
        let mut cancel = false;
        Frame::new().fill(p.selected).corner_radius(10).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.set_height(36.0);
                parts::mark_picker(ui, &mut rename.draft, 34.0);
                ui.add_space(space::XS);
                let width = (ui.available_width() - 190.0).clamp(80.0, 360.0);
                let font = theme::field_font(&rename.draft.label);
                let field = ui.add(
                    TextEdit::singleline(&mut rename.draft.label)
                        .font(font)
                        .char_limit(runapart_core::text::MAX_LABEL_CHARS)
                        .desired_width(width)
                        .margin(Margin::symmetric(10, 8)),
                );
                parts::name(&field, Role::TextInput, &format!("Name of this {app} profile"));
                if std::mem::take(&mut rename.fresh) {
                    field.request_focus();
                }
                let good = !rename.draft.label.trim().is_empty();
                save = good
                    && (parts::filled(ui, good, "Save", vec2(72.0, 32.0)).clicked()
                        || (field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))));
                cancel = parts::quiet(ui, "Cancel").clicked();
            });
        });
        if save {
            self.actions.push_back(Action::SaveRename);
        } else if cancel {
            self.rename = None;
            self.focus_row = true;
        }
    }

    /// The copy of the app that RunApart does not manage. Shown so nobody mistakes it for a profile.
    fn original_row(&mut self, ui: &mut Ui, app: &str, list: &[Profile]) {
        let Some(adapter) = list.iter().find_map(|p| match &p.route {
            Route::Desktop { adapter } => Some(adapter.clone()),
            _ => None,
        }) else {
            return;
        };
        let p = palette(ui);
        let running = self.originals.contains(&adapter);
        let path = self.snap.as_ref().and_then(|s| s.metadata.installs.get(&adapter).map(|a| a.path.clone()));
        let picture = self.icon(path.as_deref());
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
        let inside = Rect::from_min_max(rect.min + vec2(12.0, 0.0), rect.max - vec2(8.0, 0.0));
        parts::inside(ui, inside, Layout::left_to_right(Align::Center), |ui| {
            parts::app_icon(ui, picture, app, 34.0);
            ui.add_space(space::XS);
            ui.vertical(|ui| {
                ui.add_space(6.0);
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(format!("Your normal {app}")).color(p.ink));
                let state = if running { "Open now. " } else { "" };
                let text = format!("{state}Not managed here. Open it as you always do.");
                ui.add(egui::Label::new(RichText::new(text).small().color(p.muted)).truncate());
            });
        });
    }

    fn first_use(&mut self, ui: &mut Ui) {
        // A little above the middle, where the eye rests.
        ui.add_space(((ui.clip_rect().height() - 260.0) * 0.36).clamp(8.0, 260.0));
        let p = palette(ui);
        let over = Self::dropping(ui);
        centered(ui, 520.0, |ui| {
            Frame::new()
                .fill(if over { p.selected } else { p.panel })
                .corner_radius(16)
                .inner_margin(Margin::symmetric(24, 32))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let rect = ui.max_rect();
                    ui.vertical_centered(|ui| {
                        three_marks(ui);
                        ui.add_space(space::L);
                        ui.label(theme::text(
                            if over { "Drop it to have a look" } else { "Drop an app here" },
                            theme::title(),
                        ));
                        parts::muted(ui, "Your original app stays where it is. Each new profile starts signed out.");
                        ui.add_space(space::L);
                        parts::centered_row(ui, "first-actions", |ui| {
                            if parts::primary(ui, true, "Choose installed app").clicked() {
                                self.actions.push_back(Action::Add(AddFilter::Apps));
                            }
                            if parts::sized(ui, true, "Add website", vec2(0.0, 36.0)).clicked() {
                                self.actions.push_back(Action::Add(AddFilter::Websites));
                            }
                        });
                    });
                    // The outline is the drop target, so it is drawn as a visible control.
                    let area = Rect::from_min_max(
                        rect.min - vec2(24.0, 32.0),
                        pos2(rect.right() + 24.0, ui.min_rect().bottom() + 32.0),
                    );
                    dashed(ui, area, if over { p.focus } else { p.control });
                });
        });
    }

    fn archived_list(&mut self, ui: &mut Ui, archived: &[Profile]) {
        if archived.is_empty() {
            return;
        }
        ui.add_space(space::L);
        let glyph = if self.show_archived { ph::CARET_DOWN } else { ph::CARET_RIGHT };
        let color = palette(ui).muted;
        let label = format!("{glyph}  {}", count(archived.len(), "archived profile"));
        if parts::quiet(ui, RichText::new(label).color(color)).clicked() {
            self.show_archived = !self.show_archived;
        }
        if !self.show_archived {
            return;
        }
        for profile in archived {
            let app = self.app_name(profile);
            ui.horizontal(|ui| {
                ui.set_height(48.0);
                ui.add_space(space::M);
                parts::mark(ui, &look(profile), 28.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(space::S);
                    let remove = parts::quiet(ui, "Remove…");
                    parts::name(&remove, Role::Button, &format!("Remove {app}, {}", profile.label));
                    if remove.clicked() {
                        self.actions.push_back(Action::AskRemove(profile.id));
                    }
                    let restore = parts::secondary(ui, true, "Restore");
                    parts::name(&restore, Role::Button, &format!("Restore {app}, {}", profile.label));
                    if restore.clicked() {
                        self.actions.push_back(Action::Restore(profile.id));
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(theme::text(&profile.label, theme::identity())).truncate());
                        ui.add(egui::Label::new(RichText::new(&app).small().color(color)).truncate());
                    });
                });
            });
        }
    }
}

fn route_glyph(profile: &Profile) -> &'static str {
    match profile.route.kind() {
        RouteKind::Web => ph::GLOBE_SIMPLE,
        RouteKind::Desktop => ph::APP_WINDOW,
        RouteKind::Terminal => ph::TERMINAL_WINDOW,
    }
}

/// A dot and a word. The dot's shape differs too, so colour is never the only sign.
fn paint_status(ui: &Ui, rect: Rect, status: Status) {
    let p = palette(ui);
    let at = rect.left_center() + vec2(6.0, 0.0);
    let painter = ui.painter();
    let ink = match status {
        Status::Running | Status::InTerminal => {
            painter.circle_filled(at, 4.0, p.success);
            p.ink
        }
        Status::Opening => {
            painter.circle_stroke(at, 3.5, Stroke::new(2.0, p.accent));
            p.ink
        }
        Status::Unknown => {
            painter.text(
                at,
                Align2::CENTER_CENTER,
                ph::QUESTION,
                theme::font(14.0, egui::FontFamily::Proportional),
                p.warning,
            );
            p.ink
        }
        Status::Closed => {
            painter.circle_stroke(at, 3.5, Stroke::new(1.0, p.control));
            p.muted
        }
    };
    painter.text(
        rect.left_center() + vec2(18.0, 0.0),
        Align2::LEFT_CENTER,
        status.label(),
        theme::font(13.0, egui::FontFamily::Proportional),
        ink,
    );
}

fn three_marks(ui: &mut Ui) {
    let marks = [
        ("Personal", ProfileColor::Blue, ProfileIcon::Person),
        ("Work", ProfileColor::Green, ProfileIcon::Briefcase),
        ("Client", ProfileColor::Amber, ProfileIcon::Handshake),
    ];
    let (rect, _) = ui.allocate_exact_size(vec2(48.0 * 3.0 + 24.0, 48.0), Sense::hover());
    for (i, (label, color, icon)) in marks.into_iter().enumerate() {
        let at = rect.min + vec2(i as f32 * 60.0, 0.0);
        parts::paint_mark(ui, Rect::from_min_size(at, vec2(48.0, 48.0)), &Draft { label: label.into(), color, icon });
    }
}

pub(crate) fn dashed(ui: &Ui, rect: Rect, color: Color32) {
    let radius = 16.0;
    let r = rect.shrink(1.0);
    let mut path = Vec::new();
    let corners = [
        (pos2(r.right() - radius, r.top() + radius), -90.0),
        (pos2(r.right() - radius, r.bottom() - radius), 0.0),
        (pos2(r.left() + radius, r.bottom() - radius), 90.0),
        (pos2(r.left() + radius, r.top() + radius), 180.0),
    ];
    for (center, from) in corners {
        for step in 0..=8 {
            let angle = f32::to_radians(from + step as f32 * 90.0 / 8.0);
            path.push(center + radius * vec2(angle.cos(), angle.sin()));
        }
    }
    path.push(path[0]);
    ui.painter().extend(egui::Shape::dashed_line(&path, Stroke::new(1.5, color), 6.0, 5.0));
}
