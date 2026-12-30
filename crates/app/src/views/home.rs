//! The workspace: the panel of apps, and the panel of profiles with what needs an answer.

use eframe::egui::{self, Align, Align2, Label, Layout, Margin, Rect, RichText, Role, Sense, Stroke, Ui, pos2, vec2};
use egui_phosphor::regular as ph;
use runapart_core::adapter;
use runapart_core::engine::{Installed, human_size};
use runapart_core::model::{Profile, SetAside, SignIn, Why, now};
use runapart_core::text::ago;

use super::shell::chosen_ground;
use super::{Apps, Room, short_name};
use crate::app::{Action, App, MOST_COPIES, Order, Section, Shown};
use crate::glass;
use crate::parts::{self, Tone};
use crate::queue::{Line, Pause};
use crate::theme::{self, colors, space};

/// An app as the panel shows it.
struct Entry {
    id: String,
    name: String,
    path: Option<std::path::PathBuf>,
    works: bool,
    count: usize,
}

impl App {
    pub(crate) fn home(&mut self, ui: &mut Ui, rect: Rect, room: Room) {
        let mut rest = rect;
        let apps = match room.apps {
            Apps::Words => theme::APPS,
            Apps::Icons => theme::APPS_SMALL,
            Apps::Menu => 0.0,
        };
        if apps > 0.0 {
            let panel = Rect::from_min_size(rest.min, vec2(apps, rest.height()));
            self.apps_panel(ui, panel, room.apps == Apps::Words);
            rest.min.x = panel.right() + theme::INSET;
        }
        if room.side && self.details.is_some() {
            let panel = Rect::from_min_max(pos2(rest.right() - theme::SIDE, rest.top()), rest.max);
            glass::sheet(ui.painter(), panel, theme::PANEL_RADIUS, colors().panel);
            parts::inside(ui, panel.shrink2(vec2(18.0, 12.0)), Layout::top_down(Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("details").auto_shrink(false).show(ui, |ui| self.details(ui));
            });
            rest.max.x = panel.left() - theme::INSET;
        }
        self.profiles_panel(ui, rest, room);
    }

    // ---- Apps ----------------------------------------------------------------------------------

    /// Every installed app, and those that are gone but still have profiles.
    fn entries(&self) -> Vec<Entry> {
        let Some(snap) = &self.snap else { return Vec::new() };
        let count = |id: &str| snap.metadata.profiles.iter().filter(|p| p.app == id).count();
        let mut entries: Vec<Entry> = Vec::new();
        for i in &snap.installed {
            entries.push(Entry {
                id: i.adapter.id.to_owned(),
                name: i.adapter.short_name().to_owned(),
                path: Some(i.path.clone()),
                works: i.problem.is_none(),
                count: count(i.adapter.id),
            });
        }
        for p in &snap.metadata.profiles {
            if !entries.iter().any(|e| e.id == p.app) {
                let name = short_name(p).to_owned();
                entries.push(Entry { id: p.app.clone(), name, path: None, works: false, count: count(&p.app) });
            }
        }
        entries
    }

    fn apps_panel(&mut self, ui: &mut Ui, rect: Rect, words: bool) {
        glass::sheet(ui.painter(), rect, theme::PANEL_RADIUS, colors().panel);
        let side = if words { 10.0 } else { 8.0 };
        let head = Rect::from_min_size(rect.min + vec2(18.0, 6.0), vec2(rect.width() - 30.0, 50.0));
        if words {
            parts::inside(ui, head, Layout::right_to_left(Align::Center), |ui| {
                self.normal_apps(ui);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(theme::text("Apps", theme::section()));
                });
            });
        }
        let top = if words { head.bottom() + 2.0 } else { rect.top() + 10.0 };
        let foot = Rect::from_min_max(pos2(rect.left() + 14.0, rect.bottom() - 52.0), rect.max - vec2(14.0, 14.0));
        let above = if words { 6.0 } else { 44.0 };
        let middle = Rect::from_min_max(pos2(rect.left() + side, top), pos2(rect.right() - side, foot.top() - above));
        if !words {
            let place = Rect::from_min_max(pos2(rect.left(), middle.bottom()), pos2(rect.right(), foot.top()));
            parts::inside(ui, place, Layout::top_down(Align::Center), |ui| self.normal_apps(ui));
        }
        parts::inside(ui, middle, Layout::top_down(Align::Min), |ui| {
            egui::ScrollArea::vertical().id_salt("apps").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let total = self.snap.as_ref().map_or(0, |s| s.metadata.profiles.len());
                let all = Entry { id: String::new(), name: "All apps".into(), path: None, works: true, count: total };
                self.app_line(ui, all, words);
                self.entries().into_iter().for_each(|entry| self.app_line(ui, entry, words));
            });
        });
        parts::inside(ui, foot, Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
            let label = if words { format!("{}  Add app", ph::PLUS) } else { ph::PLUS.to_owned() };
            let add = parts::sized(ui, true, &label, foot.size());
            parts::name(&add, Role::Button, "Add app");
            parts::tag(&add, "add-app");
            if add.clicked() {
                self.actions.push_back(Action::AskApps);
            }
        });
    }

    fn app_line(&mut self, ui: &mut Ui, entry: Entry, words: bool) {
        let p = colors();
        let all = entry.id.is_empty();
        let on = if all { self.app.is_none() } else { self.app.as_deref() == Some(entry.id.as_str()) };
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), theme::APP_ROW), Sense::click());
        chosen_ground(ui, rect, on, glass::warmth(ui, &response));
        let middle = if words { rect.left() + 29.0 } else { rect.center().x };
        let at = pos2(middle, rect.center().y);
        if all {
            let font = theme::font(24.0, egui::FontFamily::Proportional);
            ui.painter().text(at, Align2::CENTER_CENTER, ph::SQUARES_FOUR, font, p.ink);
        } else {
            let picture = entry.path.as_ref().and_then(|path| self.icon(path));
            parts::paint_app_icon(ui, Rect::from_center_size(at, vec2(34.0, 34.0)), picture, &entry.name);
        }
        if words {
            let ink = if entry.works { p.ink } else { p.muted };
            let count = if all { String::new() } else { entry.count.to_string() };
            let font = theme::font(15.0, egui::FontFamily::Proportional);
            let right = rect.right_center() - vec2(14.0, 0.0);
            let taken = ui.painter().text(right, Align2::RIGHT_CENTER, count, font.clone(), p.muted).width();
            let place = Rect::from_min_max(pos2(at.x + 29.0, rect.top()), pos2(right.x - taken - 8.0, rect.bottom()));
            parts::inside(ui, place, Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(RichText::new(&entry.name).font(font).color(ink)).truncate());
            });
        }
        parts::ring(ui, &parts::smaller(&response, 3.0), 12);
        let spoken =
            if all { entry.name.clone() } else { format!("{}, {}", entry.name, parts::count(entry.count, "profile")) };
        response.widget_info(|| egui::WidgetInfo::selected(Role::Button, true, on, &spoken));
        parts::tag(&response, if all { "app.all".to_owned() } else { format!("app.{}", entry.id) });
        if response.clicked() {
            self.actions.push_back(Action::ShowApp((!all).then_some(entry.id)));
        }
        if !words {
            response.on_hover_text(spoken);
        }
    }

    /// The apps as the person always uses them. On a Mac their own icons only bring forward whatever
    /// copy is open, so this is the sure way to them.
    fn normal_apps(&mut self, ui: &mut Ui) {
        let usable: Vec<Installed> =
            self.snap.iter().flat_map(|s| s.installed.clone()).filter(|i| i.problem.is_none()).collect();
        if usable.is_empty() {
            return;
        }
        let button = parts::icon_button(ui, ph::STACK, "Your normal apps");
        parts::tag(&button, "normal-apps");
        egui::Popup::menu(&button).accessible_name("Your normal apps").show(|ui| {
            ui.set_width(236.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            parts::small(ui, "Your normal apps, outside RunApart");
            ui.add_space(2.0);
            for app in &usable {
                let (id, name) = (app.adapter.id, app.adapter.name);
                let shown = self.normal_shown(id);
                let word = if shown == Shown::Open { "Show" } else { "Open" };
                let item =
                    parts::menu_item(ui, shown != Shown::Opening, ph::APP_WINDOW, &format!("{word} {name}"), false);
                parts::name(&item, Role::Button, &format!("{word} your normal {name}"));
                parts::tag(&item, format!("normal.{id}"));
                if item.clicked() {
                    self.actions.push_back(Action::OpenNormal(id));
                    ui.close();
                }
            }
        });
    }

    // ---- Profiles ------------------------------------------------------------------------------

    fn profiles_panel(&mut self, ui: &mut Ui, rect: Rect, room: Room) {
        glass::sheet(ui.painter(), rect, theme::PANEL_RADIUS, colors().panel);
        let Some(snap) = &self.snap else { return };
        let total = snap.metadata.profiles.len();
        let head = Rect::from_min_size(rect.min + vec2(20.0, 6.0), vec2(rect.width() - 34.0, 50.0));
        parts::inside(ui, head, Layout::right_to_left(Align::Center), |ui| {
            if total > 0 || self.sections()[3].1 > 0 {
                self.view_menu(ui, room);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let app = self.app.as_deref().map(|id| adapter::get(id).map_or(id, |a| a.short_name()).to_owned());
                let title = match (app, self.section) {
                    (Some(app), _) => app,
                    (None, Section::All) => "Profiles".into(),
                    (None, section) => section.name().into(),
                };
                ui.add(Label::new(theme::text(title, theme::section())).truncate());
            });
        });
        let foot = if total > 0 { 58.0 } else { 10.0 };
        let body = Rect::from_min_max(pos2(rect.left() + 10.0, head.bottom() + 2.0), rect.max - vec2(10.0, foot));
        parts::inside(ui, body, Layout::top_down(Align::Min), |ui| {
            egui::ScrollArea::vertical().id_salt("profiles").auto_shrink(false).show(ui, |ui| {
                egui::Frame::new().inner_margin(Margin::symmetric(8, 0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.body(ui, total);
                    ui.add_space(space::S);
                });
            });
        });
        if total > 0 {
            let line = pos2(rect.left(), rect.bottom() - foot + 1.0);
            let across = egui::Rangef::new(rect.left() + 20.0, rect.right() - 20.0);
            ui.painter().hline(across, line.y, Stroke::new(1.0, colors().divider));
            let foot = Rect::from_min_max(line + vec2(20.0, 2.0), rect.max - vec2(14.0, 2.0));
            parts::inside(ui, foot, Layout::right_to_left(Align::Center), |ui| self.foot(ui, total));
        }
    }

    fn body(&mut self, ui: &mut Ui, total: usize) {
        if let Some(why) = self.failure.clone() {
            self.failure_note(ui, &why);
        }
        let away = self.snap.as_ref().map(|s| s.metadata.set_aside.clone()).unwrap_or_default();
        self.notices(ui, &away);
        self.lines(ui);
        self.updates(ui);
        let some = self.snap.as_ref().is_some_and(|s| !s.installed.is_empty());
        if !some && total == 0 && away.is_empty() {
            return self.nothing_installed(ui);
        }
        if self.section == Section::Away {
            return self.away_list(ui);
        }
        if total == 0 && self.app.is_none() {
            return self.first_steps(ui);
        }
        if self.app.is_some() && self.search.trim().is_empty() {
            self.app_strip(ui);
        }
        self.profiles(ui);
    }

    /// Which profiles, from which app where there is no panel for that, and in which order.
    fn view_menu(&mut self, ui: &mut Ui, room: Room) {
        let now = if self.section == Section::All { "All" } else { self.section.name() };
        let button = parts::sized(ui, true, &format!("{now}   {}", ph::CARET_DOWN), vec2(92.0, 34.0));
        parts::name(&button, Role::Button, &format!("Show and sort. Now {now}"));
        parts::tag(&button, "view");
        let entries = if room.apps == Apps::Menu { self.entries() } else { Vec::new() };
        egui::Popup::menu(&button).accessible_name("Show and sort").show(|ui| {
            ui.set_width(220.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            for (section, count) in self.sections() {
                let words = if count > 0 { format!("{}, {count}", section.name()) } else { section.name().to_owned() };
                let item = parts::menu_choice(ui, self.section == section, section.glyph(), &words);
                parts::tag(&item, format!("view.{}", section.tag()));
                if item.clicked() {
                    self.actions.push_back(Action::ShowSection(section));
                    ui.close();
                }
            }
            if !entries.is_empty() {
                parts::menu_line(ui);
                if parts::menu_choice(ui, self.app.is_none(), ph::SQUARES_FOUR, "All apps").clicked() {
                    self.actions.push_back(Action::ShowApp(None));
                    ui.close();
                }
            }
            for entry in entries {
                let on = self.app.as_deref() == Some(entry.id.as_str());
                let item = parts::menu_choice(ui, on, ph::APP_WINDOW, &entry.name);
                parts::tag(&item, format!("app.{}", entry.id));
                if item.clicked() {
                    self.actions.push_back(Action::ShowApp(Some(entry.id)));
                    ui.close();
                }
            }
            parts::menu_line(ui);
            for (order, glyph, words, tag) in [
                (Order::App, ph::SORT_ASCENDING, "Sort by app", "sort.app"),
                (Order::Recent, ph::CLOCK, "Last used first", "sort.recent"),
            ] {
                let item = parts::menu_choice(ui, self.order == order, glyph, words);
                parts::tag(&item, tag);
                if item.clicked() {
                    self.order = order;
                    ui.close();
                }
            }
        });
    }

    /// Copies of the shown apps that can start together.
    pub(crate) fn ready_here(&self) -> Vec<uuid::Uuid> {
        let Some(snap) = &self.snap else { return Vec::new() };
        let mut ready = Vec::new();
        for app in snap.installed.iter().filter(|i| i.problem.is_none() && self.in_app(i.adapter.id)) {
            ready.extend(self.ready(&self.accounts_of(app.adapter.id)));
        }
        ready
    }

    fn foot(&mut self, ui: &mut Ui, total: usize) {
        let ready = if self.section == Section::All { self.ready_here() } else { Vec::new() };
        if ready.len() > 1 {
            let button = parts::sized(ui, true, &format!("{}  Open all", ph::PLAY), vec2(118.0, 36.0));
            parts::name(&button, Role::Button, &format!("Open {} ready profiles", ready.len()));
            parts::tag(&button, "open-ready");
            if button.clicked() {
                self.actions.push_back(Action::OpenTogether(ready.clone()));
            }
            button.on_hover_text(format!(
                "Opens the {} profiles whose folder was checked and whose account you confirmed",
                ready.len()
            ));
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let here: Vec<_> =
                self.snap.iter().flat_map(|s| &s.metadata.profiles).filter(|p| self.in_app(&p.app)).collect();
            let running = here.iter().filter(|p| self.is_open(p.id)).count();
            let shown = if self.app.is_some() { here.len() } else { total };
            let words = format!("{} · {running} running", parts::count(shown, "profile"));
            ui.add(Label::new(RichText::new(words).color(colors().muted)).truncate());
        });
    }

    /// With nothing set up yet, the first step is right here.
    fn first_steps(&mut self, ui: &mut Ui) {
        ui.add_space(space::L);
        ui.vertical_centered(|ui| {
            ui.set_max_width(420.0);
            ui.add(Label::new(theme::text("Several accounts, side by side", theme::section())).wrap());
            let words = "Choose an app and how many copies you want. Each opens in a window of its own, with a login of its own. Your normal app stays as it is.";
            parts::muted(ui, words);
            ui.add_space(space::M);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                let mut new = self.first.take().or_else(|| self.first_choice());
                if let Some(form) = &mut new
                    && self.new_form(ui, form)
                    && let Some(id) = self.installed(&form.app).map(|i| i.adapter.id)
                {
                    self.counts.insert(id, form.count.clone());
                    self.actions.push_back(Action::New(id));
                }
                self.first = new;
            });
        });
    }

    /// For one app: how many new copies, and the normal app.
    fn app_strip(&mut self, ui: &mut Ui) {
        let Some(app) = self.app.as_deref().and_then(|id| self.installed(id)).cloned() else { return };
        let (id, name) = (app.adapter.id, app.adapter.name);
        if let Some(problem) = &app.problem {
            parts::note(ui, Tone::Warn, problem);
            ui.add_space(space::S);
            return;
        }
        let creating = self.is_creating(id);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
        ui.painter().rect_filled(rect, 16, colors().note);
        glass::edge(ui.painter(), rect, 16);
        let inner = rect.shrink2(vec2(10.0, 9.0));
        let mut go = false;
        parts::inside(ui, inner, Layout::left_to_right(Align::Center), |ui| {
            let text = self.counts.entry(id).or_insert_with(|| "1".into());
            go = parts::number_box(ui, text, MOST_COPIES, &format!("Copies of {name}"), 112.0);
            let count = parts::number_in(text, MOST_COPIES);
            let label = match count {
                _ if creating => "Making…".to_owned(),
                1 => "Open new copy".to_owned(),
                n => format!("Open {n} new copies"),
            };
            let button = parts::tonal(ui, !creating, &label, vec2(0.0, 36.0));
            parts::name(&button, Role::Button, &format!("{label} of {name}"));
            parts::tag(&button, format!("new.{id}"));
            go |= button.clicked();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let shown = self.normal_shown(id);
                let word = if shown == Shown::Open { "Show normal app" } else { "Open normal app" };
                if ui.available_width() > 130.0 {
                    let button = parts::quiet(ui, word);
                    parts::name(&button, Role::Button, &format!("{} your normal {name}", &word[..4]));
                    parts::tag(&button, "strip.normal");
                    if button.clicked() {
                        self.actions.push_back(Action::OpenNormal(id));
                    }
                }
            });
        });
        if go {
            self.actions.push_back(Action::New(id));
        }
        ui.add_space(space::S);
    }

    // ---- What needs an answer ------------------------------------------------------------------

    /// After an update nobody knows whether the app still keeps to its folders, so one is tried
    /// before several start by themselves.
    fn updates(&mut self, ui: &mut Ui) {
        if !matches!(self.section, Section::All | Section::Attention) {
            return;
        }
        let good = |i: &Installed| i.problem.is_none() && self.in_app(i.adapter.id);
        let apps: Vec<Installed> = self.snap.iter().flat_map(|s| s.installed.clone()).filter(good).collect();
        for app in apps {
            let (id, name, revision) = (app.adapter.id, app.adapter.short_name(), app.adapter.revision);
            if self.snap.as_ref().is_none_or(|s| s.metadata.seen_with(id, revision, &app.version)) {
                continue;
            }
            let review = |p: &&Profile| {
                use runapart_core::model::Separation::NeedsReview;
                p.sign_in == SignIn::Confirmed && p.separation(revision, Some(&app.version)) == NeedsReview
            };
            let copies = self.accounts_of(id);
            let stale: Vec<&Profile> = copies.iter().filter(review).collect();
            let Some(one) = stale.iter().max_by_key(|p| p.last_opened).filter(|_| stale.len() > 1) else { continue };
            let words = format!(
                "{name}, this system or RunApart changed since your {name} profiles were checked. Open one by itself first. Once it was seen in its own folder, the others can start together."
            );
            parts::note_with(ui, Tone::Warn, &words, |ui| {
                let closed = self.shown(one.id) == Shown::Closed;
                let button = parts::secondary(ui, closed, &format!("Check with {}", one.label));
                parts::tag(&button, format!("check.{id}"));
                if button.clicked() {
                    self.actions.push_back(Action::Open(vec![one.id]));
                }
            });
            ui.add_space(space::S);
        }
    }

    fn notices(&mut self, ui: &mut Ui, away: &[SetAside]) {
        if let Some((ids, free)) = self.held.clone() {
            let words = format!(
                "Only {} of memory is free, so {} not opened. Close something first, or open them anyway.",
                human_size(free),
                parts::count_copies(ids.len())
            );
            parts::note_with(ui, Tone::Warn, &words, |ui| {
                let anyway = parts::secondary(ui, true, "Open them anyway");
                parts::tag(&anyway, "held.open");
                if anyway.clicked() {
                    self.actions.push_back(Action::OpenHeld);
                }
                if parts::quiet(ui, "Leave them closed").clicked() {
                    self.actions.push_back(Action::ForgetHeld);
                }
            });
            ui.add_space(space::S);
        }
        let mut news = Vec::new();
        if let Some(at) = self.snap.as_ref().and_then(|s| s.metadata.recovered) {
            news.push(format!(
                "Your list could not be read, so RunApart went on with its backup from {}. A change made just before that may be missing, so please confirm each account again. The unreadable list was kept.",
                ago(at, now())
            ));
        }
        let of = |why: &[Why]| away.iter().filter(|a| !a.seen && why.contains(&a.why)).count();
        let (archived, mixed) = (of(&[Why::Archived]), of(&[Why::SameFolder, Why::SameId, Why::BadFolder]));
        if archived > 0 {
            news.push(format!(
                "{} archived before version 0.3 and had come back by mistake. Look under Put away.",
                parts::count_copies(archived)
            ));
        }
        if mixed > 0 {
            news.push(format!(
                "{} put away, because the list named the same folder or number twice. Check which account the others show before you use them.",
                parts::count_copies(mixed)
            ));
        }
        for (n, words) in news.iter().enumerate() {
            if n + 1 < news.len() {
                parts::note(ui, Tone::Warn, words);
                ui.add_space(space::S);
                continue;
            }
            parts::note_with(ui, Tone::Warn, words, |ui| {
                if parts::secondary(ui, true, "Got it").clicked() {
                    self.actions.push_back(Action::NoticesSeen);
                }
                if archived + mixed > 0 && self.section != Section::Away && parts::quiet(ui, "Show them").clicked() {
                    self.actions.push_back(Action::ShowSection(Section::Away));
                }
            });
            ui.add_space(space::S);
        }
    }

    // ---- Turns for signing in ------------------------------------------------------------------

    /// Each app whose new copies are waiting, who holds them up, and how to go on.
    fn lines(&mut self, ui: &mut Ui) {
        let lines: Vec<(String, Line)> = self.queue.lines().map(|(app, line)| (app.to_owned(), line.clone())).collect();
        for (app, line) in lines {
            self.line(ui, &app, &line);
            ui.add_space(space::S);
        }
    }

    fn line(&mut self, ui: &mut Ui, app: &str, line: &Line) {
        let name = adapter::get(app).map_or(app, |a| a.short_name());
        let before = self.in_the_way(app, line);
        let label = before.as_ref().map(|b| b.label.clone()).unwrap_or_default();
        let shown = before.as_ref().map(|b| self.shown(b.id));
        let wait =
            if line.waiting.len() == 1 { "1 more copy".into() } else { format!("{} more copies", line.waiting.len()) };
        let wrong = before.as_ref().is_some_and(|b| b.sign_in == SignIn::WrongWindow);
        let (words, stuck) = match (&line.paused, &shown) {
            (Some(Pause::Restart), _) => {
                let count = parts::count_copies(line.waiting.len());
                (format!("{count} never opened. They open one after another, so you can sign in to each."), true)
            }
            (Some(Pause::WrongAccount), _) if wrong => {
                (format!("Paused, because {label} showed the wrong account. {wait} waiting."), true)
            }
            (Some(Pause::Trouble), _) => (format!("Paused, because {label} needs a look first. {wait} waiting."), true),
            (Some(_), _) | (None, None) => (format!("Paused. {wait} waiting."), true),
            (None, Some(Shown::Closed)) => {
                (format!("{label} was closed before you confirmed its account. {wait} waiting."), true)
            }
            (None, Some(Shown::Opening)) => (format!("{label} is opening. {wait} waiting."), false),
            (None, Some(_)) => (format!("Sign in to {label}, then the next one opens. {wait} waiting."), false),
        };
        parts::note_with(
            ui,
            if stuck { Tone::Warn } else { Tone::Info },
            &if words.contains(name) { words } else { format!("{name}: {words}") },
            |ui| {
                if stuck {
                    let next = parts::secondary(ui, true, "Open the next one");
                    parts::name(&next, Role::Button, &format!("Open the next new {name} copy"));
                    parts::tag(&next, format!("queue.next.{app}"));
                    if next.clicked() {
                        self.actions.push_back(Action::NextNew(app.to_owned()));
                    }
                }
                let stop = parts::quiet(ui, "Don't open the rest");
                parts::name(&stop, Role::Button, &format!("Don't open the rest of the new {name} copies"));
                parts::tag(&stop, format!("queue.cancel.{app}"));
                if stop.clicked() {
                    self.actions.push_back(Action::CancelWaiting(app.to_owned()));
                }
            },
        );
    }

    /// The copy that keeps the others waiting.
    fn in_the_way(&self, app: &str, line: &Line) -> Option<Profile> {
        let copies = self.accounts_of(app);
        let turn = line.turn.and_then(|id| copies.iter().find(|p| p.id == id));
        let open =
            |p: &&Profile| p.sign_in != SignIn::Confirmed && matches!(self.shown(p.id), Shown::Open | Shown::Opening);
        turn.or_else(|| copies.iter().find(open)).cloned()
    }
}
