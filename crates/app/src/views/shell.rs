//! The frame around every page: the bar at the side, the head with search and the main action, and
//! what is below it.

use crate::symbols as ph;
use eframe::egui::{self, Align, Align2, Key, Label, Layout, Modifiers, Rect, Role, Sense, Stroke, Ui, pos2, vec2};
use runapart_core::adapter;
use runapart_core::model::{Settings, ThemeChoice};

use crate::app::{Action, App, Page, Section, search_id};
use crate::glass::{self, Ground};
use crate::parts::{self, Tone};
use crate::theme::{self, colors, space};

/// What there is room for. Counted in points after the text size, so large text on a big screen is
/// treated like a small screen.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Room {
    /// The bar at the side has words. Otherwise only symbols.
    pub words: bool,
    /// The details stay beside the profiles. Otherwise they slide over them.
    pub side: bool,
    /// The search has a line of its own.
    pub narrow: bool,
}

impl Room {
    pub fn of(size: egui::Vec2) -> Self {
        Self { words: size.x >= 720.0, side: size.x >= 1080.0, narrow: size.x < 600.0 }
    }
}

impl App {
    pub(crate) fn shell(&mut self, ui: &mut Ui) {
        let whole = ui.ctx().content_rect().intersect(ui.max_rect());
        let room = Room::of(whole.size());
        self.room = Some(room);
        let solid = self.snap.as_ref().is_some_and(|s| s.metadata.settings.solid);
        // The menus are above everything else, where the system does not have them.
        let all = whole;
        let mut whole = whole;
        if !cfg!(target_os = "macos") {
            whole.min.y += theme::MENU;
        }
        let (bar, page) =
            whole.split_left_right_at_x(whole.left() + if room.words { theme::BAR } else { theme::BAR_SMALL });
        glass::ground(ui.painter(), all, page, if solid { Ground::Solid } else { self.ground });
        self.drag_by_the_head(ui, whole);
        if whole.top() > all.top() {
            self.menu_bar(ui, Rect::from_min_max(all.min, pos2(all.right(), whole.top())));
        }

        // The system's own window buttons float above the bar on a Mac.
        let full = ui.input(|i| i.viewport().fullscreen.unwrap_or(false));
        let free = if cfg!(target_os = "macos") && !full { 30.0 / ui.ctx().zoom_factor() } else { 0.0 };
        let list = self.snap.is_some() && self.recovery.is_none();
        self.bar(ui, Rect::from_min_max(bar.min + vec2(0.0, free), bar.max), room.words, list);

        let height = if room.narrow { theme::HEAD + 28.0 } else { theme::HEAD };
        let (mut head, mut rest) = page.split_top_bottom_at_y(page.top() + height);
        let beside = list && room.side && self.page == Page::Accounts && self.details.is_some();
        if beside {
            head.max.x -= theme::SIDE;
        }
        self.head(ui, head.shrink2(vec2(theme::PAGE, 0.0)), room, list);
        if !list {
            return self.sheet(ui, rest, |app, ui| app.instead_of_the_list(ui));
        }
        if self.page == Page::Settings {
            return self.sheet(ui, rest, |app, ui| app.settings_page(ui));
        }
        if beside {
            let panel = Rect::from_min_max(pos2(rest.right() - theme::SIDE, page.top()), rest.max);
            ui.painter().rect_filled(panel, 0, colors().page);
            ui.painter().vline(panel.left(), panel.y_range(), Stroke::new(1.0, colors().rim));
            parts::inside(ui, panel.shrink2(vec2(18.0, 14.0)), Layout::top_down(Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("details").auto_shrink(false).show(ui, |ui| self.details(ui));
            });
            rest.max.x = panel.left();
        }
        self.home(ui, rest);
    }

    /// One panel with everything on it.
    fn sheet(&mut self, ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Self, &mut Ui)) {
        parts::inside(ui, rect, Layout::top_down(Align::Min), |ui| {
            egui::ScrollArea::vertical().id_salt("page").auto_shrink(false).show(ui, |ui| {
                let side = ((rect.width() - 620.0) / 2.0).clamp(theme::PAGE, 200.0);
                let mut inner = ui.available_rect_before_wrap();
                inner = inner.shrink2(vec2(side, 0.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    ui.add_space(space::S);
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
        let hide = parts::note_closable(ui, Tone::Bad, why, "failure.close", |ui| {
            if parts::secondary(ui, true, "Look again").clicked() {
                self.actions.push_back(Action::LookAgain);
            }
        });
        if hide {
            self.failure = None;
        }
        ui.add_space(space::M);
    }

    /// On a Mac the head takes the place of the title bar, so the window is moved by it.
    fn drag_by_the_head(&self, ui: &Ui, whole: Rect) {
        if !cfg!(target_os = "macos") {
            return;
        }
        let strip = Rect::from_min_size(whole.min, vec2(whole.width(), theme::HEAD));
        let drag = ui.interact(strip, ui.scope_id().with("drag"), Sense::click_and_drag());
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        } else if drag.double_clicked() {
            let large = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!large));
        }
    }

    // ---- The bar at the side --------------------------------------------------------------------

    /// Where one can go, and the apps that are here.
    fn bar(&mut self, ui: &mut Ui, rect: Rect, words: bool, list: bool) {
        let side = if words { 8.0 } else { 7.0 };
        let mut rest = rect.shrink2(vec2(side, 10.0));
        let (top, below) = rest.split_top_bottom_at_y(rest.top() + 28.0);
        parts::inside(ui, top, Layout::left_to_right(Align::Center), |ui| {
            ui.add_space(5.0);
            crate::icon::draw(ui, 22.0);
            if words {
                ui.add_space(2.0);
                ui.label(theme::text("RunApart", theme::strong()).size(13.0));
            }
        });
        let wide = if words { 118.0_f32.min(top.width()) } else { top.width() };
        let logo = Rect::from_min_size(top.min, vec2(wide, top.height()));
        let home = ui.interact(logo, ui.scope_id().with("logo"), Sense::click());
        parts::ring(ui, &home, theme::CONTROL_RADIUS);
        parts::name(&home, Role::Button, "RunApart. Back to the home screen");
        parts::tag(&home, "logo");
        let hand = home.on_hover_cursor(egui::CursorIcon::PointingHand);
        if hand.on_hover_text("Home").clicked() {
            self.actions.push_back(Action::ShowSection(Section::Home));
        }
        rest = Rect::from_min_max(below.min + vec2(0.0, 10.0), below.max);
        let (list_place, foot) = rest.split_top_bottom_at_y(rest.bottom() - theme::LINE);
        parts::inside(ui, list_place, Layout::top_down(Align::Min), |ui| {
            egui::ScrollArea::vertical().id_salt("bar").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                if list {
                    self.places(ui, words);
                    self.apps(ui, words);
                }
            });
        });
        parts::inside(ui, foot, Layout::top_down(Align::Min), |ui| {
            if bar_line(ui, "about", "About RunApart", Mark::Symbol(ph::INFO), false, "", words).clicked() {
                self.actions.push_back(Action::About);
            }
        });
    }

    fn places(&mut self, ui: &mut Ui, words: bool) {
        let here = self.page == Page::Accounts && self.app.is_none();
        for (section, count) in self.sections() {
            let on = here && self.section == section;
            // Only there when something waits for the person.
            if section == Section::Attention && count == 0 && !on {
                continue;
            }
            let count = if section == Section::Home || count == 0 { String::new() } else { count.to_string() };
            let line = bar_line(ui, section.tag(), section.name(), Mark::Symbol(section.glyph()), on, &count, words);
            if line.clicked() {
                self.actions.push_back(Action::ShowSection(section));
            }
        }
    }

    fn apps(&mut self, ui: &mut Ui, words: bool) {
        ui.add_space(if words { 14.0 } else { 8.0 });
        if words {
            ui.horizontal(|ui| {
                ui.set_height(24.0);
                ui.add_space(7.0);
                parts::small(ui, "Apps");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(2.0);
                    self.add_app(ui);
                    self.normal_apps(ui);
                });
            });
        } else {
            parts::divider(ui);
            ui.add_space(4.0);
        }
        for entry in self.entries() {
            let on = self.page == Page::Accounts && self.app.as_deref() == Some(entry.id.as_str());
            let art = self.art_of(&entry.id);
            let count = if entry.count == 0 { String::new() } else { entry.count.to_string() };
            let tag = format!("app.{}", entry.id);
            let line = bar_line(ui, &tag, &entry.name, Mark::App(art, entry.works), on, &count, words);
            if line.clicked() {
                self.actions.push_back(Action::ShowApp(Some(entry.id)));
            }
        }
        if !words {
            ui.vertical_centered(|ui| {
                self.normal_apps(ui);
                self.add_app(ui);
            });
        }
    }

    fn add_app(&mut self, ui: &mut Ui) {
        let add = parts::icon_button(ui, ph::PLUS, "Add app");
        parts::tag(&add, "add-app");
        if add.clicked() {
            self.actions.push_back(Action::AskApps);
        }
    }

    // ---- The head ------------------------------------------------------------------------------

    fn head(&mut self, ui: &mut Ui, rect: Rect, room: Room, list: bool) {
        let line = Rect::from_min_size(rect.min, vec2(rect.width(), theme::HEAD));
        let some = list && self.snap.as_ref().is_some_and(|s| !s.metadata.profiles.is_empty());
        parts::inside(ui, line, Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            // Always there, also on the page of settings.
            self.settings_button(ui);
            self.theme_button(ui);
            ui.add_space(6.0);
            if list {
                let new = parts::filled(ui, true, &format!("{}  New profile", ph::PLUS), vec2(0.0, 26.0));
                parts::tag(&new, "new-profile");
                if new.clicked() {
                    self.actions.push_back(Action::AskNew);
                }
                ui.add_space(4.0);
            }
            if some && !room.narrow {
                let width = (ui.available_width() - 170.0).clamp(110.0, 180.0);
                let (field, _) = ui.allocate_exact_size(vec2(width, 26.0), Sense::hover());
                self.search_in(ui, field);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let app = self.app.as_deref().map(|id| adapter::get(id).map_or(id, |a| a.short_name()).to_owned());
                let title = match (self.page, app) {
                    _ if !list => "RunApart".into(),
                    (Page::Settings, _) => "Settings".into(),
                    (_, Some(app)) => app,
                    (_, None) => self.section.name().to_owned(),
                };
                ui.add(Label::new(theme::text(title, theme::title())).truncate());
            });
        });
        if some && room.narrow {
            let field = Rect::from_min_size(pos2(rect.left(), line.bottom() - 6.0), vec2(rect.width(), 26.0));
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
            ui.set_width(150.0);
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
    pub(crate) fn sections(&self) -> [(Section, usize); 5] {
        let (mut total, mut running, mut attention) = (0, 0, 0);
        for p in self.snap.iter().flat_map(|s| &s.metadata.profiles) {
            total += 1;
            running += usize::from(self.is_open(p.id));
            attention += usize::from(self.needs_attention(p));
        }
        let away = self.snap.as_ref().map_or(0, |s| s.metadata.set_aside.len() + s.metadata.removing.len());
        [
            (Section::Home, total),
            (Section::All, total),
            (Section::Running, running),
            (Section::Attention, attention),
            (Section::Away, away),
        ]
    }
}

/// What stands before the words of a line in the bar.
enum Mark {
    Symbol(&'static str),
    /// An app, and whether it can be used.
    App(parts::Art, bool),
}

/// A line in the bar. Without words it is only as wide as its mark, and the words come as a tooltip.
fn bar_line(ui: &mut Ui, tag: &str, name: &str, mark: Mark, on: bool, count: &str, words: bool) -> egui::Response {
    let p = colors();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), theme::LINE), Sense::click());
    let shown = ui.ctx().animate_bool_with_time(response.id.with("on"), on, ui.style().animation_time);
    let warm = glass::warmth(ui, &response);
    ui.painter().rect_filled(rect, theme::CONTROL_RADIUS, p.hover.gamma_multiply(warm * (1.0 - shown)));
    if shown > 0.0 {
        ui.painter().rect_filled(rect, theme::CONTROL_RADIUS, p.selected.gamma_multiply(shown));
    }
    let at = pos2(if words { rect.left() + 15.0 } else { rect.center().x }, rect.center().y);
    let works = match mark {
        Mark::Symbol(glyph) => {
            let font = theme::font(14.5, egui::FontFamily::Proportional);
            ui.painter().text(at, Align2::CENTER_CENTER, glyph, font, if on { p.ink } else { p.muted });
            true
        }
        Mark::App(art, works) => {
            parts::paint_app_icon(ui, Rect::from_center_size(at, vec2(18.0, 18.0)), art, name);
            works
        }
    };
    if words {
        let small = theme::font(11.0, egui::FontFamily::Proportional);
        let right = rect.right_center() - vec2(8.0, 0.0);
        let taken = ui.painter().text(right, Align2::RIGHT_CENTER, count, small, p.muted).width();
        let place = Rect::from_min_max(pos2(at.x + 14.0, rect.top()), pos2(right.x - taken - 6.0, rect.bottom()));
        parts::inside(ui, place, Layout::left_to_right(Align::Center), |ui| {
            let style = if on { theme::strong() } else { egui::TextStyle::Body };
            // Quieter than the page. Only where one is stands out.
            let ink = if on { p.ink } else { p.muted.lerp_to_gamma(p.ink, if works { 0.45 } else { 0.0 }) };
            ui.add(Label::new(theme::text(name, style).color(ink)).truncate());
        });
    } else if !count.is_empty() && tag == "section.attention" {
        ui.painter().circle_filled(rect.right_top() + vec2(-7.0, 7.0), 3.5, p.warning);
    }
    parts::ring(ui, &parts::smaller(&response, 2.0), 6);
    let spoken = if count.is_empty() { name.to_owned() } else { format!("{name}, {count}") };
    response.widget_info(|| egui::WidgetInfo::selected(Role::Button, true, on, &spoken));
    parts::tag(&response, tag);
    if words { response } else { response.on_hover_text(spoken) }
}
