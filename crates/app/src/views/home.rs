//! The page of profiles: what needs an answer, and then the cards.

use crate::symbols as ph;
use eframe::egui::{self, Align, Label, Layout, Margin, Rect, RichText, Role, Sense, Ui, pos2, vec2};
use runapart_core::adapter;
use runapart_core::engine::{Installed, human_size};
use runapart_core::model::{Profile, SetAside, SignIn, Why, now};
use runapart_core::text::ago;

use super::short_name;
use crate::app::{Action, App, MOST_COPIES, Order, Section, Shown};
use crate::glass;
use crate::parts::{self, Tone};
use crate::queue::{Line, Pause};
use crate::theme::{self, colors, space};

/// An app as the bar and the cards show it.
pub(crate) struct Entry {
    pub id: String,
    pub name: String,
    pub works: bool,
    pub count: usize,
}

impl App {
    /// Every installed app, and those that are gone but still have profiles.
    pub(crate) fn entries(&self) -> Vec<Entry> {
        let Some(snap) = &self.snap else { return Vec::new() };
        let count = |id: &str| snap.metadata.profiles.iter().filter(|p| p.app == id).count();
        let mut entries: Vec<Entry> = Vec::new();
        // Every browser could show all of the services, so only those in use are listed.
        for i in snap.installed.iter().filter(|i| i.adapter.web.is_none() || count(i.adapter.id) > 0) {
            entries.push(Entry {
                id: i.adapter.id.to_owned(),
                name: i.adapter.short_name().to_owned(),
                works: i.problem.is_none(),
                count: count(i.adapter.id),
            });
        }
        for p in &snap.metadata.profiles {
            if !entries.iter().any(|e| e.id == p.app) {
                let name = short_name(p).to_owned();
                entries.push(Entry { id: p.app.clone(), name, works: false, count: count(&p.app) });
            }
        }
        entries
    }

    /// The apps as the person always uses them. On a Mac their own icons only bring forward whatever
    /// copy is open, so this is the sure way to them.
    pub(crate) fn normal_apps(&mut self, ui: &mut Ui) {
        let own = |i: &Installed| i.problem.is_none() && i.adapter.web.is_none();
        let usable: Vec<Installed> = self.snap.iter().flat_map(|s| s.installed.clone()).filter(own).collect();
        if usable.is_empty() {
            return;
        }
        let button = parts::icon_button(ui, ph::APP_WINDOW, "Your normal apps");
        parts::tag(&button, "normal-apps");
        egui::Popup::menu(&button).accessible_name("Your normal apps").show(|ui| {
            ui.set_width(200.0);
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

    // ---- The page ------------------------------------------------------------------------------

    pub(crate) fn home(&mut self, ui: &mut Ui, rect: Rect) {
        let Some(total) = self.snap.as_ref().map(|s| s.metadata.profiles.len()) else { return };
        parts::inside(ui, rect, Layout::top_down(Align::Min), |ui| {
            egui::ScrollArea::vertical().id_salt("profiles").auto_shrink(false).show(ui, |ui| {
                egui::Frame::new().inner_margin(Margin::symmetric(theme::PAGE as i8, 0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.body(ui, total);
                    ui.add_space(space::XL);
                });
            });
        });
    }

    fn body(&mut self, ui: &mut Ui, total: usize) {
        if let Some(why) = self.failure.clone() {
            self.failure_note(ui, &why);
        }
        let away = self.snap.as_ref().map(|s| s.metadata.set_aside.clone()).unwrap_or_default();
        self.news_line(ui);
        self.notices(ui, &away);
        self.lines(ui);
        self.updates(ui);
        if self.section == Section::Away && self.app.is_none() {
            return self.away_list(ui);
        }
        let searching = !self.search.trim().is_empty();
        if total == 0 && self.app.is_none() && self.entries().is_empty() {
            return self.first_steps(ui);
        }
        if self.app.is_some() && !searching {
            self.app_strip(ui);
        }
        self.under_all(ui);
        if self.section == Section::Home && self.app.is_none() && !searching {
            if total == 0 {
                ui.add_space(space::S);
                ui.add(Label::new(theme::text("Several accounts, side by side", theme::section())).wrap());
                let words = "Choose an app and how many copies you want. Each has its own window and its own login.";
                parts::muted(ui, words);
                ui.add_space(space::S);
            } else {
                self.summary(ui, total);
            }
            return self.app_cards(ui);
        }
        if total > 0 {
            self.summary(ui, total);
        }
        self.profiles(ui);
    }

    /// How much there is, and what goes for all of it.
    fn summary(&mut self, ui: &mut Ui, total: usize) {
        ui.horizontal(|ui| {
            ui.set_height(26.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.section != Section::Home || self.app.is_some() {
                    self.order_menu(ui);
                }
                let ready =
                    if matches!(self.section, Section::Home | Section::All) { self.ready_here() } else { Vec::new() };
                if ready.len() > 1 {
                    let button = parts::secondary(ui, true, &format!("{}  Open all", ph::PLAY));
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
                    let words = format!("{}, {running} running", parts::count(shown, "profile"));
                    ui.add(Label::new(RichText::new(words).size(12.0).color(colors().muted)).truncate());
                });
            });
        });
        ui.add_space(space::XS);
    }

    fn order_menu(&mut self, ui: &mut Ui) {
        let now = if self.order == Order::App { "By app" } else { "Last used" };
        let button = parts::quiet(ui, format!("{now}  {}", ph::CARET_DOWN));
        parts::name(&button, Role::Button, &format!("Sort. Now {now}"));
        parts::tag(&button, "view");
        egui::Popup::menu(&button).align(egui::RectAlign::BOTTOM_END).accessible_name("Sort").show(|ui| {
            ui.set_width(170.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            for (order, glyph, words, tag) in [
                (Order::App, ph::SORT_ASCENDING, "By app", "sort.app"),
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

    /// With nothing set up yet, the first step is right here.
    fn first_steps(&mut self, ui: &mut Ui) {
        ui.add_space(space::S);
        ui.vertical_centered(|ui| {
            ui.set_max_width(560.0);
            ui.add(Label::new(theme::text("Several accounts, side by side", theme::section())).wrap());
            let words = "Choose an app and how many copies you want. Each has its own window and its own login.";
            parts::muted(ui, words);
            ui.add_space(space::M);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                let mut new = self.first.take().or_else(|| self.first_choice());
                if let Some(form) = &mut new
                    && self.new_form(ui, form, 360.0)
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
        let Some(chosen) = self.app.as_deref().and_then(adapter::get) else { return };
        let Some(app) = self.installed(chosen.id).cloned() else {
            // Its profiles say it themselves.
            if self.accounts_of(chosen.id).is_empty() {
                self.missing_note(ui, chosen);
                ui.add_space(space::S);
            }
            return;
        };
        let (id, name) = (app.adapter.id, app.adapter.name);
        if let Some(problem) = &app.problem {
            parts::note(ui, Tone::Warn, problem);
            ui.add_space(space::S);
            return;
        }
        let (creating, art) = (self.is_creating(id), self.art_of(id));
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
        glass::card(ui.painter(), rect, 0.0);
        let inner = rect.shrink2(vec2(12.0, 10.0));
        let icon = Rect::from_min_size(inner.min, vec2(36.0, 36.0));
        parts::paint_app_icon(ui, icon, art, name);
        let mut go = false;
        let line = Rect::from_min_max(pos2(icon.right() + 11.0, inner.top()), inner.max);
        parts::inside(ui, line, Layout::right_to_left(Align::Center), |ui| {
            let text = self.counts.entry(id).or_insert_with(|| "1".into());
            let count = parts::number_in(text, MOST_COPIES);
            let label = match count {
                _ if creating => "Making…".to_owned(),
                1 => "Open new copy".to_owned(),
                n => format!("Open {n} new copies"),
            };
            let button = parts::filled(ui, !creating, &label, vec2(0.0, 26.0));
            parts::name(&button, Role::Button, &format!("{label} of {name}"));
            parts::tag(&button, format!("new.{id}"));
            go |= button.clicked();
            go |= parts::number_box(ui, text, MOST_COPIES, &format!("Copies of {name}"), 46.0);
            if ui.available_width() > 150.0 && app.adapter.web.is_none() {
                let shown = self.normal_shown(id);
                let word = if shown == Shown::Open { "Show normal app" } else { "Open normal app" };
                let button = parts::quiet(ui, word);
                parts::name(&button, Role::Button, &format!("{} your normal {name}", &word[..4]));
                parts::tag(&button, "strip.normal");
                if button.clicked() {
                    self.actions.push_back(Action::OpenNormal(id));
                }
            }
            if ui.available_width() > 90.0 {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let words = egui::text::LayoutJob::single_section(
                        app.adapter.shared.to_owned(),
                        egui::TextFormat::simple(egui::TextStyle::Small.resolve(ui.style()), colors().muted),
                    );
                    let wrap = egui::text::TextWrapping { max_rows: 2, ..Default::default() };
                    let words = egui::text::LayoutJob { wrap, ..words };
                    ui.add(Label::new(words).wrap()).on_hover_text(app.adapter.shared);
                });
            }
        });
        if go {
            self.actions.push_back(Action::New(id));
        }
        ui.add_space(space::M);
    }

    // ---- What needs an answer ------------------------------------------------------------------

    /// After a change nobody knows whether the app still keeps to its folders and to its accounts, so
    /// each profile is opened by itself once.
    fn updates(&mut self, ui: &mut Ui) {
        if !matches!(self.section, Section::Home | Section::All | Section::Attention) {
            return;
        }
        let apps: Vec<_> = self.snap.iter().flat_map(|s| s.installed.iter().map(|i| i.adapter)).collect();
        for app in apps {
            if !self.in_app(app.id) {
                continue;
            }
            let (id, name, count) = (app.id, app.short_name(), self.to_review(app.id).len());
            // One alone says it in its own row.
            if count < 2 || self.queue.line(id).is_some() {
                continue;
            }
            let words = format!(
                "{name} or your system changed. Look at your {count} {name} profiles once more: they open one after another, and you say whether the account is right. After that they can open together again."
            );
            parts::note_with(ui, Tone::Warn, &words, |ui| {
                let button = parts::secondary(ui, true, "Look at them now");
                parts::tag(&button, format!("review.{id}"));
                if button.clicked() {
                    self.actions.push_back(Action::Review(id));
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
        let again = before.as_ref().is_some_and(|b| b.sign_in == SignIn::LookAgain);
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
            (None, Some(_)) if again => (format!("Look at {label}, then the next one opens. {wait} waiting."), false),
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
