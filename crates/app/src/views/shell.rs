//! The frame around every page: the floating rail, the head with search and the main action, and
//! what is below it.

use eframe::egui::{self, Align, Align2, Key, Label, Layout, Modifiers, Rect, Role, Sense, Stroke, Ui, pos2, vec2};
use egui_phosphor::regular as ph;
use runapart_core::model::{Settings, ThemeChoice};

use crate::app::{Action, App, Page, Section, search_id};
use crate::glass::{self, Ground};
use crate::parts::{self, Tone};
use crate::theme::{self, colors, space};

/// What there is room for. Counted in points after the text size, so large text on a big screen is
/// treated like a small screen.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Room {
    pub apps: Apps,
    /// The details stay beside the profiles. Otherwise they slide over them.
    pub side: bool,
    /// The search has a line of its own.
    pub narrow: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Apps {
    Words,
    Icons,
    /// Among the choices above the list.
    Menu,
}

impl Room {
    pub fn of(size: egui::Vec2) -> Self {
        let apps = match size.x {
            x if x >= 900.0 => Apps::Words,
            x if x >= 660.0 => Apps::Icons,
            _ => Apps::Menu,
        };
        Self { apps, side: size.x >= 1220.0, narrow: size.x < 660.0 }
    }
}

impl App {
    pub(crate) fn shell(&mut self, ui: &mut Ui) {
        let whole = ui.ctx().content_rect().intersect(ui.max_rect());
        let room = Room::of(whole.size());
        self.room = Some(room);
        let solid = self.snap.as_ref().is_some_and(|s| s.metadata.settings.solid);
        glass::ground(ui.painter(), whole, if solid { Ground::Solid } else { self.ground });
        self.drag_by_the_head(ui, whole);

        let inner = whole.shrink(theme::INSET);
        // The system's own window buttons float above the rail on a Mac.
        let full = ui.input(|i| i.viewport().fullscreen.unwrap_or(false));
        let free = if cfg!(target_os = "macos") && !full { 26.0 / ui.ctx().zoom_factor() } else { 0.0 };
        let rail = Rect::from_min_max(inner.min + vec2(0.0, free), pos2(inner.left() + theme::RAIL, inner.bottom()));
        let list = self.snap.is_some() && self.recovery.is_none();
        self.rail(ui, rail, list);
        let mut rest = Rect::from_min_max(pos2(rail.right() + theme::INSET, inner.top()), inner.max);
        let height = if room.narrow { theme::HEAD + 34.0 } else { theme::HEAD };
        let head = Rect::from_min_size(rest.min, vec2(rest.width(), height));
        self.head(ui, head.shrink2(vec2(4.0, 0.0)), room, list);
        rest.min.y = head.bottom();

        if !list {
            return self.sheet(ui, rest, |app, ui| app.instead_of_the_list(ui));
        }
        match self.page {
            Page::Settings => self.sheet(ui, rest, |app, ui| app.settings_page(ui)),
            Page::Accounts => self.home(ui, rest, room),
        }
    }

    /// One panel with everything on it.
    fn sheet(&mut self, ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Self, &mut Ui)) {
        glass::sheet(ui.painter(), rect, theme::PANEL_RADIUS, colors().panel);
        parts::inside(ui, rect.shrink2(vec2(0.0, 6.0)), Layout::top_down(Align::Min), |ui| {
            egui::ScrollArea::vertical().id_salt("page").auto_shrink(false).show(ui, |ui| {
                let side = ((rect.width() - 680.0) / 2.0).clamp(space::L, 200.0);
                let mut inner = ui.available_rect_before_wrap();
                inner = inner.shrink2(vec2(side, 0.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    ui.add_space(space::L);
                    ui.set_width(ui.available_width());
                    add(self, ui);
                    ui.add_space(space::XL);
                });
            });
        });
    }

    fn instead_of_the_list(&mut self, ui: &mut Ui) {
        if let Some(recovery) = self.recovery.clone() {
            return self.recovery_page(ui, &recovery);
        }
        if let Some(why) = self.failure.clone() {
            return self.failure_note(ui, &why);
        }
        ui.horizontal(|ui| {
            ui.spinner();
            parts::muted(ui, "Looking for your apps");
        });
    }

    pub(crate) fn failure_note(&mut self, ui: &mut Ui, why: &str) {
        parts::note_with(ui, Tone::Bad, why, |ui| {
            if parts::secondary(ui, true, "Look again").clicked() {
                self.actions.push_back(Action::LookAgain);
            }
        });
        ui.add_space(space::M);
    }

    /// On a Mac the head takes the place of the title bar, so the window is moved by it.
    fn drag_by_the_head(&self, ui: &Ui, whole: Rect) {
        if !cfg!(target_os = "macos") {
            return;
        }
        let strip = Rect::from_min_size(whole.min, vec2(whole.width(), theme::HEAD + theme::INSET));
        let drag = ui.interact(strip, ui.scope_id().with("drag"), Sense::click_and_drag());
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        } else if drag.double_clicked() {
            let large = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!large));
        }
    }

    // ---- The rail ------------------------------------------------------------------------------

    fn rail(&mut self, ui: &mut Ui, rect: Rect, list: bool) {
        glass::sheet(ui.painter(), rect, theme::PANEL_RADIUS, colors().rail);
        let small = rect.height() < 440.0;
        parts::inside(ui, rect, Layout::top_down(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.y = if small { 2.0 } else { 8.0 };
            ui.add_space(12.0);
            crate::icon::draw_on_glass(ui, 46.0);
            ui.add_space(if small { 4.0 } else { 18.0 });
            let here = self.page == Page::Accounts && list;
            let mut entries: Vec<(&str, &str, &str, bool, Action, usize)> = Vec::new();
            if list {
                let attention = self.sections()[2].1;
                for section in [Section::All, Section::Running, Section::Attention, Section::Away] {
                    let on = here && self.section == section;
                    // Only there when something waits for the person.
                    if section == Section::Attention && attention == 0 && !on {
                        continue;
                    }
                    let count = if section == Section::Attention { attention } else { 0 };
                    let go = Action::ShowSection(section);
                    entries.push((section.tag(), section.name(), section.glyph(), on, go, count));
                }
            }
            for (tag, name, glyph, on, action, count) in entries {
                if rail_button(ui, tag, name, glyph, on, count) {
                    self.actions.push_back(action);
                }
            }
        });
        let bottom = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 60.0), rect.max);
        parts::inside(ui, bottom, Layout::top_down(Align::Center), |ui| {
            if rail_button(ui, "about", "About RunApart", ph::INFO, false, 0) {
                self.actions.push_back(Action::About);
            }
        });
    }

    // ---- The head ------------------------------------------------------------------------------

    fn head(&mut self, ui: &mut Ui, rect: Rect, room: Room, list: bool) {
        let line = Rect::from_min_size(rect.min, vec2(rect.width(), theme::HEAD));
        let some = list && self.snap.as_ref().is_some_and(|s| !s.metadata.profiles.is_empty());
        let usable = list && self.snap.as_ref().is_some_and(|s| s.installed.iter().any(|i| i.problem.is_none()));
        parts::inside(ui, line, Layout::right_to_left(Align::Center), |ui| {
            // Always there, also on the page of settings.
            self.settings_button(ui);
            self.theme_button(ui);
            ui.add_space(4.0);
            if usable {
                let new = parts::filled(ui, true, &format!("{}  New profile", ph::PLUS), vec2(0.0, 38.0));
                parts::tag(&new, "new-profile");
                if new.clicked() {
                    self.actions.push_back(Action::AskNew);
                }
                ui.add_space(4.0);
            }
            if some && !room.narrow {
                let width = (ui.available_width() - 170.0).clamp(150.0, 250.0);
                let (field, _) = ui.allocate_exact_size(vec2(width, 38.0), Sense::hover());
                self.search_in(ui, field);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add_space(8.0);
                let title = if self.page == Page::Settings { "Settings" } else { "RunApart" };
                ui.add(Label::new(theme::text(title, theme::title())).truncate());
            });
        });
        if some && room.narrow {
            let field = Rect::from_min_size(pos2(rect.left(), line.bottom() - 10.0), vec2(rect.width(), 36.0));
            self.search_in(ui, field);
        }
    }

    fn settings_button(&mut self, ui: &mut Ui) {
        let on = self.page == Page::Settings;
        let button = parts::round_button(ui, ph::GEAR_SIX, if on { "Back to your profiles" } else { "Settings" }, on);
        parts::tag(&button, "settings");
        if button.clicked() {
            self.actions.push_back(Action::Go(if on { Page::Accounts } else { Page::Settings }));
        }
    }

    /// One small button for the theme. It shows what is chosen, not what a click would do.
    fn theme_button(&mut self, ui: &mut Ui) {
        let Some(settings) = self.snap.as_ref().map(|s| s.metadata.settings.clone()) else { return };
        let choices = [
            (ThemeChoice::System, "System", ph::MONITOR),
            (ThemeChoice::Light, "Light", ph::SUN),
            (ThemeChoice::Dark, "Dark", ph::MOON),
        ];
        let (_, now, glyph) = choices.into_iter().find(|(c, ..)| *c == settings.theme).unwrap_or(choices[0]);
        let button = parts::round_button(ui, glyph, &format!("Theme: {now}"), false);
        parts::tag(&button, "theme");
        egui::Popup::menu(&button).align(egui::RectAlign::BOTTOM_END).accessible_name("Theme").show(|ui| {
            ui.set_width(168.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            for (theme, words, glyph) in choices {
                let item = parts::menu_choice(ui, theme == settings.theme, glyph, words);
                parts::tag(&item, format!("theme.{}", words.to_lowercase()));
                if item.clicked() {
                    self.actions.push_back(Action::Settings(Settings { theme, ..settings.clone() }));
                    ui.close();
                }
            }
        });
    }

    fn search_in(&mut self, ui: &mut Ui, field: Rect) {
        let keys = ui.ctx().format_shortcut(&egui::KeyboardShortcut::new(Modifiers::COMMAND, Key::K));
        parts::inside(ui, field, Layout::left_to_right(Align::Center), |ui| {
            parts::search_box(ui, search_id(), &mut self.search, "Search profiles", &keys);
        });
        if !self.search.is_empty() {
            self.page = Page::Accounts;
        }
    }

    /// The views with what is really in them.
    pub(crate) fn sections(&self) -> [(Section, usize); 4] {
        let (mut total, mut running, mut attention) = (0, 0, 0);
        for p in self.snap.iter().flat_map(|s| &s.metadata.profiles) {
            total += 1;
            running += usize::from(self.is_open(p.id));
            attention += usize::from(self.needs_attention(p));
        }
        let away = self.snap.as_ref().map_or(0, |s| s.metadata.set_aside.len() + s.metadata.removing.len());
        [(Section::All, total), (Section::Running, running), (Section::Attention, attention), (Section::Away, away)]
    }
}

/// A square in the rail. The chosen one lies on a tile and has a bar at its side.
fn rail_button(ui: &mut Ui, tag: &str, name: &str, glyph: &str, on: bool, count: usize) -> bool {
    let p = colors();
    let (rect, response) = ui.allocate_exact_size(vec2(46.0, 46.0), Sense::click());
    let shown = ui.ctx().animate_bool_with_time(response.id.with("on"), on, ui.style().animation_time);
    let warm = glass::warmth(ui, &response);
    if shown > 0.0 {
        ui.painter().rect_filled(rect, 14, p.selected.gamma_multiply(shown));
        glass::edge(ui.painter(), rect, 14);
        let half = 11.0 * shown;
        let x = rect.left() - 8.0;
        let bar = Rect::from_min_max(pos2(x, rect.center().y - half), pos2(x + 3.0, rect.center().y + half));
        ui.painter().rect_filled(bar, 2, if p.dark { p.ink } else { p.accent });
    } else if warm > 0.0 {
        ui.painter().rect_filled(rect, 14, p.hover.gamma_multiply(warm));
    }
    let ink = if on && !p.dark { p.accent_ink } else { p.ink };
    let font = theme::font(23.0, egui::FontFamily::Proportional);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, font, ink);
    if count > 0 {
        let at = rect.right_top() + vec2(-5.0, 7.0);
        ui.painter().circle(at, 8.5, p.accent, Stroke::NONE);
        let font = theme::font(11.0, theme::semibold());
        ui.painter().text(at, Align2::CENTER_CENTER, count, font, p.on_accent);
    }
    parts::ring(ui, &response, 14);
    let spoken = if count > 0 { format!("{name}, {count}") } else { name.to_owned() };
    response.widget_info(|| egui::WidgetInfo::selected(Role::Button, true, on, &spoken));
    parts::tag(&response, tag);
    let clicked = response.clicked();
    response.on_hover_text(name);
    clicked
}

/// A line that stands for one of several, in the panel of apps and in menus.
pub(crate) fn chosen_ground(ui: &Ui, rect: Rect, on: bool, warm: f32) {
    let p = colors();
    if on {
        ui.painter().rect_filled(rect, 14, p.selected);
        glass::edge(ui.painter(), rect, 14);
    } else if warm > 0.0 {
        ui.painter().rect_filled(rect, 14, p.hover.gamma_multiply(warm));
    }
}
