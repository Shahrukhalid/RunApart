use eframe::egui::{
    self, Align, Align2, Color32, Frame, Layout, Margin, Panel, Rect, RichText, Role, Sense, Stroke, Ui, vec2,
};
use egui_phosphor::regular as ph;
use runapart_core::adapter::{self, ADAPTERS};
use runapart_core::engine::{Draft, Installed, human_size};
use runapart_core::error::Recovery;
use runapart_core::model::{Profile, Separation, SetAside, SignIn, Why, now};
use runapart_core::text::ago;
use uuid::Uuid;

use crate::app::{Action, App, Filter, MOST_COPIES, Page, Problem, Shown, search_id};
use crate::parts::{self, Tone};
use crate::theme::{self, palette, space};

pub(crate) fn look(profile: &Profile) -> Draft {
    Draft { label: profile.label.clone(), color: profile.color, icon: profile.icon }
}

impl App {
    pub(crate) fn toolbar(&mut self, ui: &mut Ui) {
        let p = palette(ui);
        Panel::top("toolbar")
            .exact_size(theme::TOOLBAR)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.panel))
            .show(ui, |ui| {
                let side = ((ui.available_width() - theme::COLUMN) / 2.0).max(theme::INSET);
                let rect = ui.max_rect().shrink2(vec2(side, 10.0));
                parts::inside(ui, rect, Layout::left_to_right(Align::Center), |ui| {
                    if self.page == Page::Settings {
                        if parts::icon_button(ui, ph::ARROW_LEFT, "Back").clicked() {
                            self.actions.push_back(Action::Go(Page::Accounts));
                        }
                        ui.label(theme::text("Settings", theme::title()));
                        return;
                    }
                    crate::icon::draw(ui, 28.0);
                    ui.add_space(4.0);
                    ui.label(theme::text("RunApart", theme::title()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if parts::icon_button(ui, ph::GEAR_SIX, "Settings").clicked() {
                            self.actions.push_back(Action::Go(Page::Settings));
                        }
                        let (apps, ready) = self.ready_accounts();
                        // With one app its own "Open all" does the same.
                        if apps > 1 && parts::primary(ui, true, "Open everything").clicked() {
                            self.actions.push_back(Action::Open(ready));
                        }
                    });
                });
            });
    }

    /// How many apps have copies, and those that can start together, in the order of the list.
    fn ready_accounts(&self) -> (usize, Vec<Uuid>) {
        if self.recovery.is_some() {
            return (0, Vec::new());
        }
        let usable = self.snap.iter().flat_map(|s| &s.installed).filter(|i| i.problem.is_none());
        let groups: Vec<_> = usable.map(|i| self.accounts_of(i.adapter.id)).filter(|a| !a.is_empty()).collect();
        let ready: Vec<Uuid> = groups.iter().flat_map(|a| self.ready(a)).collect();
        (if ready.len() > 1 { groups.len() } else { 0 }, ready)
    }

    pub(crate) fn accounts_page(&mut self, ui: &mut Ui) {
        let Some(snap) = &self.snap else { return };
        let (installed, away) = (snap.installed.clone(), snap.metadata.set_aside.clone());
        let total = snap.metadata.profiles.len();
        self.notices(ui, &away);
        if installed.is_empty() && total == 0 {
            self.nothing_installed(ui);
            self.put_away_list(ui, &away);
            return;
        }
        if !installed.is_empty() {
            parts::muted(ui, "Choose how many copies you want. Each one is separate, with its own data folder.");
            ui.add_space(space::XS);
            self.tiles(ui, &installed);
            ui.add_space(space::L);
        }
        if total > FEW {
            self.finder(ui);
        } else {
            (self.search, self.filter) = (String::new(), Filter::All);
        }
        if self.filter == Filter::Recent {
            self.recent(ui);
        } else {
            self.groups(ui, &installed);
        }
        self.put_away_list(ui, &away);
        let missing: Vec<&str> = ADAPTERS
            .iter()
            .filter(|a| a.paused.is_none() && !installed.iter().any(|i| i.adapter.id == a.id))
            .map(|a| a.name)
            .collect();
        if !missing.is_empty() {
            parts::small(ui, format!("Also works with {}, once installed.", list(&missing)));
        }
    }

    /// Whether the search and the filter let a copy through.
    fn wanted(&self, profile: &Profile) -> bool {
        let words = self.search.trim().to_lowercase();
        let app = adapter::get(&profile.app).map_or("", |a| a.name).to_lowercase();
        let found = words.split_whitespace().all(|w| profile.label.to_lowercase().contains(w) || app.contains(w));
        found && (self.filter != Filter::Open || self.shown(profile.id) == Shown::Open)
    }

    fn groups(&mut self, ui: &mut Ui, installed: &[Installed]) {
        let mut any = false;
        for app in installed.iter().filter(|a| a.problem.is_none()) {
            let accounts: Vec<_> = self.accounts_of(app.adapter.id).into_iter().filter(|a| self.wanted(a)).collect();
            if !accounts.is_empty() {
                any = true;
                self.app_group(ui, app, &accounts);
                ui.add_space(space::L);
            }
        }
        // Copies stay in reach whatever happened to their app.
        let mut apps: Vec<String> = Vec::new();
        for p in self.snap.iter().flat_map(|s| &s.metadata.profiles) {
            let works = installed.iter().any(|i| i.adapter.id == p.app && i.problem.is_none());
            if !works && self.wanted(p) && !apps.contains(&p.app) {
                apps.push(p.app.clone());
            }
        }
        if !apps.is_empty() {
            parts::heading(ui, "Not available at the moment");
            ui.add_space(space::XS);
        }
        for app in &apps {
            any = true;
            let accounts: Vec<_> = self.accounts_of(app).into_iter().filter(|a| self.wanted(a)).collect();
            self.unavailable_group(ui, app, &accounts);
            ui.add_space(space::L);
        }
        if !any && (self.filter == Filter::Open || !self.search.trim().is_empty()) {
            let nothing = if self.search.trim().is_empty() { "No copy is open." } else { "No copy has that name." };
            parts::muted(ui, nothing);
            ui.add_space(space::L);
        }
    }

    /// The ones used last, whatever app they belong to.
    fn recent(&mut self, ui: &mut Ui) {
        let mut all: Vec<Profile> = self.snap.iter().flat_map(|s| s.metadata.profiles.clone()).collect();
        all.retain(|p| p.last_opened.is_some() && self.wanted(p));
        all.sort_by_key(|p| std::cmp::Reverse(p.last_opened));
        all.truncate(LATEST);
        if all.is_empty() {
            parts::muted(ui, "Nothing to show yet.");
        }
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            all.iter().for_each(|p| self.account_row(ui, p, true));
        });
        ui.add_space(space::L);
    }

    fn finder(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let choices = [(Filter::All, "All"), (Filter::Open, "Open"), (Filter::Recent, "Recent")];
            let wide = ui.available_width() > 420.0;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if wide {
                    parts::segmented(ui, "Show", &mut self.filter, &choices);
                    ui.add_space(space::S);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    parts::search_box(ui, search_id(), &mut self.search, "Search your copies");
                });
            });
            if !wide {
                self.filter = Filter::All;
            }
        });
        ui.add_space(space::S);
    }

    // ---- What RunApart has to say ----------------------------------------------------------------

    fn notices(&mut self, ui: &mut Ui, away: &[SetAside]) {
        if let Some((ids, free)) = self.held.clone() {
            let words = format!(
                "Only {} of memory is free, so {} not opened. Close something first, or open them anyway.",
                human_size(free),
                parts::count_copies(ids.len())
            );
            parts::note_with(ui, Tone::Warn, &words, |ui| {
                if parts::secondary(ui, true, "Open them anyway").clicked() {
                    self.actions.push_back(Action::OpenHeld);
                }
                if parts::quiet(ui, "Leave them closed").clicked() {
                    self.actions.push_back(Action::ForgetHeld);
                }
            });
            ui.add_space(space::M);
        }
        let mut news = Vec::new();
        if let Some(at) = self.snap.as_ref().and_then(|s| s.metadata.recovered) {
            news.push(format!(
                "Your list could not be read, so RunApart went on with its backup from {}. A change made just before that may be missing. The unreadable list was kept.",
                ago(at, now())
            ));
        }
        let of = |why: &[Why]| away.iter().filter(|a| !a.seen && why.contains(&a.why)).count();
        let (archived, mixed) = (of(&[Why::Archived]), of(&[Why::SameFolder, Why::SameId, Why::BadFolder]));
        if archived > 0 {
            news.push(format!(
                "{} archived before version 0.3 and had come back by mistake. Look under Put away at the end of the list.",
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
                if archived + mixed > 0 && !self.show_put_away && parts::quiet(ui, "Show them").clicked() {
                    self.show_put_away = true;
                }
            });
            ui.add_space(space::M);
        }
    }

    /// Instead of the list, when there is none to show.
    pub(crate) fn recovery_page(&mut self, ui: &mut Ui, recovery: &Recovery) {
        ui.add_space(space::L);
        let (title, what) = if recovery.damaged {
            ("Your list of copies is damaged", "The file with their names cannot be read.")
        } else {
            (
                "Your list of copies is missing",
                "RunApart was used on this computer before, but the file with the names of your copies is gone.",
            )
        };
        ui.label(theme::text(title, theme::title()));
        ui.add_space(space::XS);
        parts::muted(
            ui,
            format!("{what} The copies themselves, with their logins and chats, are still in their folders."),
        );
        ui.add_space(space::M);
        let busy = self.recovering;
        if let Some((at, copies)) = recovery.backup {
            parts::muted(
                ui,
                format!(
                    "There is a complete backup from {} with {}. A change made after that may be missing.",
                    ago(at, now()),
                    parts::count(copies, "copy").replace("copys", "copies")
                ),
            );
            ui.add_space(space::S);
        }
        ui.horizontal_wrapped(|ui| {
            if recovery.backup.is_some() && parts::primary(ui, !busy, "Use the backup").clicked() {
                self.actions.push_back(Action::Recover { use_backup: true });
            }
            if parts::sized(ui, !busy, "Start with an empty list", vec2(0.0, 36.0)).clicked() {
                self.actions.push_back(Action::Recover { use_backup: false });
            }
            if parts::quiet(ui, "Look again").clicked() {
                self.actions.push_back(Action::LookAgain);
            }
        });
        ui.add_space(space::S);
        parts::small(ui, "Nothing is deleted either way.");
        if let Some(jobs) = &self.jobs {
            parts::small(ui, format!("Data folder: {}", jobs.engine.data().root().display()));
        }
    }

    fn put_away_list(&mut self, ui: &mut Ui, away: &[SetAside]) {
        if away.is_empty() {
            return;
        }
        let glyph = if self.show_put_away { ph::CARET_DOWN } else { ph::CARET_RIGHT };
        let title = parts::quiet(ui, format!("{glyph}  Put away ({})", away.len()));
        if title.clicked() {
            self.show_put_away = !self.show_put_away;
        }
        if self.show_put_away {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                away.iter().for_each(|a| self.put_away_row(ui, a));
            });
        }
        ui.add_space(space::L);
    }

    fn put_away_row(&mut self, ui: &mut Ui, entry: &SetAside) {
        let (profile, id) = (&entry.profile, entry.profile.id);
        let title = title_of(profile);
        let why = match entry.why {
            Why::Archived => "Its login and data are kept",
            Why::SameFolder => "Named the folder of another copy. Restored, it gets an empty one",
            Why::SameId => "Had the number of another copy. Look which account it shows",
            Why::BadFolder => "Its folder name was unusable. Restored, it gets an empty one",
        };
        row(ui, |ui| {
            let label = format!("More for {title}");
            let button = parts::icon_button(ui, ph::DOTS_THREE, &label);
            egui::Popup::menu(&button).accessible_name(label).show(|ui| {
                ui.set_width(228.0);
                if parts::menu_item(ui, true, ph::INFO, "Details", false).clicked() {
                    self.actions.push_back(Action::Details(id));
                    ui.close();
                }
                if parts::menu_item(ui, true, ph::TRASH, "Remove…", true).clicked() {
                    self.actions.push_back(Action::AskRemove(id));
                    ui.close();
                }
            });
            let button = parts::sized(ui, true, "Restore", vec2(100.0, 32.0));
            parts::name(&button, Role::Button, &format!("Restore {title}"));
            if button.clicked() {
                self.actions.push_back(Action::Restore(id));
            }
            ui.add_space(space::S);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                parts::mark(ui, &look(profile), 34.0);
                ui.add_space(space::XS);
                two_lines(ui, |ui| {
                    ui.add(egui::Label::new(theme::text(&title, theme::identity())).truncate());
                    let muted = palette(ui).muted;
                    ui.add(egui::Label::new(RichText::new(why).small().color(muted)).truncate());
                });
            });
        });
    }

    /// One card per app: how many, and open them.
    fn tiles(&mut self, ui: &mut Ui, installed: &[Installed]) {
        let p = palette(ui);
        let (gap, least, most) = (space::M, 200.0, 260.0);
        let columns = (((ui.available_width() + gap) / (least + gap)) as usize).clamp(1, installed.len());
        let width = ((ui.available_width() - gap * (columns - 1) as f32) / columns as f32).min(most).floor();
        for line in installed.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for app in line {
                    let (id, name) = (app.adapter.id, app.adapter.name);
                    let starting = self.is_starting(id);
                    let picture = self.icon(&app.path);
                    let (rect, _) = ui.allocate_exact_size(vec2(width, 150.0), Sense::hover());
                    let edge = Stroke::new(1.0, p.divider);
                    ui.painter().rect(rect, theme::PANEL_RADIUS, p.canvas, edge, egui::StrokeKind::Inside);
                    let mut go = false;
                    parts::inside(ui, rect.shrink(14.0), Layout::top_down(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        ui.horizontal(|ui| {
                            ui.set_width(ui.available_width());
                            parts::app_icon(ui, picture, name, 32.0);
                            ui.add_space(2.0);
                            let words = theme::text(app.adapter.short_name(), egui::TextStyle::Heading);
                            ui.add(egui::Label::new(words).truncate());
                        });
                        if let Some(problem) = &app.problem {
                            let paused = app.adapter.paused.is_some();
                            let words = if paused { "One account for the whole computer" } else { "Not available" };
                            parts::muted(ui, words).on_hover_text(problem);
                            return;
                        }
                        let text = self.counts.entry(id).or_insert_with(|| "1".into());
                        go = parts::number_box(ui, text, MOST_COPIES, &format!("Copies of {name}"));
                        let label = match (starting, parts::number_in(text, MOST_COPIES)) {
                            (true, _) => "Opening…".to_owned(),
                            (_, 1) => "Open new copy".to_owned(),
                            (_, n) => format!("Open {n} new copies"),
                        };
                        let size = vec2(ui.available_width(), 34.0);
                        let button = parts::tonal(ui, !starting, &label, size);
                        parts::name(&button, Role::Button, &format!("{label} of {name}"));
                        go |= button.clicked();
                    });
                    if go {
                        self.actions.push_back(Action::New(id));
                    }
                }
            });
            ui.add_space(space::XS);
        }
    }

    /// Signing in works best one after another, so only one copy of an app shows the advice.
    fn next_to_sign_in(&self, app: &str) -> Option<Uuid> {
        let open = |p: &&Profile| self.sign_in_of(p) != SignIn::Confirmed && self.shown(p.id) == Shown::Open;
        self.accounts_of(app).iter().find(open).map(|p| p.id)
    }

    fn nothing_installed(&mut self, ui: &mut Ui) {
        ui.add_space(72.0);
        ui.vertical_centered(|ui| {
            parts::heading(ui, "No supported app found");
            let names: Vec<&str> = ADAPTERS.iter().filter(|a| a.paused.is_none()).map(|a| a.name).collect();
            parts::muted(ui, format!("Install one of these first: {}.", list(&names)));
            ui.add_space(space::M);
            if parts::primary(ui, true, "Look again").clicked() {
                self.actions.push_back(Action::LookAgain);
            }
        });
    }

    fn app_group(&mut self, ui: &mut Ui, app: &Installed, accounts: &[Profile]) {
        let (id, name) = (app.adapter.id, app.adapter.name);
        let picture = self.icon(&app.path);
        let ready = self.ready(accounts);
        self.group_title(ui, name, picture, |app, ui| {
            if accounts.len() > 1 && ready.len() > 1 {
                let all = parts::secondary(ui, true, "Open all");
                parts::name(&all, Role::Button, &format!("Open all {name} copies"));
                if all.clicked() {
                    app.actions.push_back(Action::Open(ready));
                }
            }
        });
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add_space(-4.0);
            // A search is for copies.
            if self.search.trim().is_empty() && self.filter == Filter::All {
                self.normal_row(ui, id, name, picture);
            }
            accounts.iter().for_each(|a| self.account_row(ui, a, false));
        });
    }

    fn group_title(
        &mut self,
        ui: &mut Ui,
        name: &str,
        picture: Option<egui::TextureId>,
        button: impl FnOnce(&mut Self, &mut Ui),
    ) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
        ui.painter().rect_filled(rect, 10, palette(ui).canvas);
        let inside = Rect::from_min_max(rect.min + vec2(12.0, 0.0), rect.max - vec2(8.0, 0.0));
        parts::inside(ui, inside, Layout::right_to_left(Align::Center), |ui| {
            button(self, ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                parts::app_icon(ui, picture, name, 24.0);
                ui.add_space(4.0);
                ui.add(egui::Label::new(theme::text(name, egui::TextStyle::Heading)).truncate());
            });
        });
    }

    /// Copies whose app is gone, moved or cannot be trusted. All but opening them still works.
    fn unavailable_group(&mut self, ui: &mut Ui, id: &str, accounts: &[Profile]) {
        let name = adapter::get(id).map_or(id, |a| a.name);
        let app = self.installed(id).cloned();
        let picture = app.as_ref().and_then(|a| self.icon(&a.path));
        self.group_title(ui, name, picture, |_, _| {});
        let words = app.and_then(|a| a.problem).unwrap_or_else(|| {
            format!("{name} was not found on this computer. Install it again to open these copies.")
        });
        parts::note_with(ui, Tone::Warn, &format!("{words} Their logins and data are kept."), |ui| {
            if parts::secondary(ui, true, "Look again").clicked() {
                self.actions.push_back(Action::LookAgain);
            }
        });
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            accounts.iter().for_each(|a| self.account_row(ui, a, false));
        });
    }

    /// The app as the person always uses it. Shown so nobody mistakes an account for it.
    fn normal_row(&mut self, ui: &mut Ui, id: &'static str, name: &str, picture: Option<egui::TextureId>) {
        let shown = self.normal_shown(id);
        row(ui, |ui| {
            // Keeps the buttons of all rows in one line.
            ui.add_space(MORE);
            if row_button(ui, &shown, true, &format!("your normal {name}")).clicked() {
                self.actions.push_back(Action::OpenNormal(id));
            }
            ui.add_space(space::S);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                parts::app_icon(ui, picture, name, 34.0);
                ui.add_space(space::XS);
                two_lines(ui, |ui| {
                    let ink = palette(ui).ink;
                    ui.add(egui::Label::new(RichText::new(format!("Your normal {name}")).color(ink)).truncate());
                    state_line(ui, &shown, None, false);
                });
            });
        });
    }

    /// The one thing about a copy that matters most besides its state, or that all is well.
    fn remark(&self, account: &Profile) -> (Option<&'static str>, bool) {
        let app = self.installed(&account.app);
        let revision = adapter::get(&account.app).map_or(0, |a| a.revision);
        let separation = account.separation(revision, app.map(|a| a.version.as_str()));
        let words = match (self.sign_in_of(account), separation) {
            (SignIn::WrongWindow, _) => "Showed the wrong account",
            (_, Separation::Failed) => "Its own folder was not confirmed",
            _ if self.is_waiting(account) => "Opens when the one before it is signed in",
            (SignIn::Pending, _) if account.last_opened.is_none() => "Not signed in yet",
            (SignIn::Pending, _) => "Account not confirmed yet",
            (_, Separation::Verified) => return (None, true),
            _ if self.shown(account.id) == Shown::Open => return (None, false),
            (_, Separation::Unverified) => "Checked when it opens",
            (_, Separation::NeedsReview) => "Checked again when it opens",
        };
        (Some(words), false)
    }

    /// `with_app`: the list is not grouped, so the name says which app it is.
    fn account_row(&mut self, ui: &mut Ui, account: &Profile, with_app: bool) {
        let id = account.id;
        let Some(adapter) = adapter::get(&account.app) else {
            return self.unknown_row(ui, account);
        };
        let (name, title) = (adapter.name, adapter.title(&account.label));
        let works = self.installed(adapter.id).is_some_and(|i| i.problem.is_none());
        let shown = self.shown(id);
        let (remark, good) = self.remark(account);
        row(ui, |ui| {
            self.more_button(ui, &title, account, &shown);
            if row_button(ui, &shown, works, &title).clicked() {
                self.actions.push_back(Action::Open(vec![id]));
            }
            ui.add_space(space::S);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                parts::mark(ui, &look(account), 34.0);
                ui.add_space(space::XS);
                two_lines(ui, |ui| {
                    let label = if with_app { &title } else { &account.label };
                    ui.add(egui::Label::new(theme::text(label, theme::identity())).truncate());
                    state_line(ui, &shown, remark, good);
                });
            });
        });
        let under = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
            Frame::new().inner_margin(Margin { left: 58, right: 8, top: 2, bottom: 8 }).show(ui, |ui| add(ui));
        };
        if let Some(problem) = self.problems.get(&id).cloned() {
            under(ui, &mut |ui| self.problem_note(ui, id, &problem));
        } else if shown == Shown::Open && self.next_to_sign_in(&account.app) == Some(id) {
            let wrong = self.sign_in_of(account) == SignIn::WrongWindow;
            let (tone, words) = if wrong {
                let others = if self.halted.contains(adapter.id) {
                    " The other new copies stay closed until you open them."
                } else {
                    ""
                };
                let words = format!(
                    "This {name} window showed the wrong account. Sign out in it, then sign in again with the right one. {}{others}",
                    adapter.sign_in
                );
                (Tone::Warn, words)
            } else if account.check.as_ref().is_some_and(|c| c.kept) || account.check.is_none() {
                (Tone::Info, format!("Sign in to the new {name} window. {}", adapter.sign_in))
            } else {
                (Tone::Warn, format!("Look which account the {name} window shows. {}", adapter.sign_in))
            };
            under(ui, &mut |ui| {
                parts::note_with(ui, tone, &words, |ui| {
                    let right = if wrong { "It is right now" } else { "I am signed in" };
                    if parts::secondary(ui, true, right).clicked() {
                        self.actions.push_back(Action::SignedIn(id, SignIn::Confirmed));
                    }
                    if !wrong && parts::sized(ui, true, "Wrong account", vec2(0.0, 32.0)).clicked() {
                        self.actions.push_back(Action::SignedIn(id, SignIn::WrongWindow));
                    }
                    if parts::quiet(ui, "Give it a name").clicked() {
                        self.actions.push_back(Action::Rename(id));
                    }
                });
                parts::small(ui, adapter.shared);
            });
        }
    }

    fn problem_note(&mut self, ui: &mut Ui, id: Uuid, problem: &Problem) {
        let (tone, words) = match problem {
            Problem::Failed(words) | Problem::Missing(words) => (Tone::Bad, words.as_str()),
            Problem::Unconfirmed => (
                Tone::Warn,
                "It is open, but RunApart did not see it use its own folder this time. Look which account its window shows before you use it.",
            ),
            Problem::Background => (
                Tone::Warn,
                "Its window is closed, but it goes on working in the background. Quit it from its icon in the notification area, or end it here.",
            ),
        };
        parts::note_with(ui, tone, words, |ui| {
            let (label, action) = match problem {
                Problem::Failed(_) => ("Try again", Action::Open(vec![id])),
                Problem::Missing(_) => ("Start with an empty folder", Action::StartAfresh(id)),
                Problem::Unconfirmed => ("Wrong account", Action::SignedIn(id, SignIn::WrongWindow)),
                Problem::Background => ("End it…", Action::AskEnd(id)),
            };
            if parts::secondary(ui, true, label).clicked() {
                self.actions.push_back(action);
            }
            if parts::quiet(ui, "Dismiss").clicked() {
                self.actions.push_back(Action::Dismiss(id));
            }
        });
    }

    /// An entry for an app that this version does not know. Kept, and nothing is done with it.
    fn unknown_row(&mut self, ui: &mut Ui, account: &Profile) {
        row(ui, |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                parts::mark(ui, &look(account), 34.0);
                ui.add_space(space::XS);
                ui.add(egui::Label::new(theme::text(&account.label, theme::identity())).truncate());
            });
        });
    }

    fn more_button(&mut self, ui: &mut Ui, title: &str, account: &Profile, shown: &Shown) {
        let label = format!("More for {title}");
        let button = parts::icon_button(ui, ph::DOTS_THREE, &label);
        egui::Popup::menu(&button).accessible_name(label).show(|ui| {
            ui.set_width(228.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            let id = account.id;
            let has_shortcut = account.shortcut.as_ref().is_some_and(|s| s.exists());
            let shortcut = if has_shortcut { "Shortcut exists" } else { "Create shortcut" };
            let closing = self.closing.contains_key(&id);
            // Only what is certainly closed can be moved or removed.
            let (open, closed) = (*shown == Shown::Open, *shown == Shown::Closed);
            let remove = match shown {
                Shown::Open | Shown::Opening => "Remove (close it first)",
                Shown::Closed => "Remove…",
                Shown::Checking | Shown::Unknown(_) => "Remove (not sure if open)",
            };
            for (on, glyph, words, danger, action) in [
                (open && !closing, ph::X, if closing { "Closing…" } else { "Close" }, false, Action::Close(id)),
                (true, ph::PENCIL_SIMPLE, "Rename", false, Action::Rename(id)),
                (true, ph::INFO, "Details", false, Action::Details(id)),
                (!has_shortcut, ph::ARROW_SQUARE_OUT, shortcut, false, Action::Shortcut(id)),
                (closed, ph::ARCHIVE, "Put away", false, Action::PutAway(id)),
                (closed, ph::TRASH, remove, closed, Action::AskRemove(id)),
            ] {
                if parts::menu_item(ui, on, glyph, words, danger).clicked() {
                    self.actions.push_back(action);
                    ui.close();
                }
            }
        });
    }
}

/// Up to this many copies, a search would only be in the way.
const FEW: usize = 6;
/// How many the list of recent ones shows.
const LATEST: usize = 12;

pub(crate) fn title_of(profile: &Profile) -> String {
    adapter::get(&profile.app).map_or_else(|| profile.label.clone(), |a| a.title(&profile.label))
}

/// Width of the menu button at the end of a row.
const MORE: f32 = 38.0;

fn row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::ROW), Sense::hover());
    if ui.rect_contains_pointer(rect) {
        ui.painter().rect_filled(rect, 10, palette(ui).hover);
    }
    let inside = Rect::from_min_max(rect.min + vec2(12.0, 0.0), rect.max - vec2(8.0, 0.0));
    parts::inside(ui, inside, Layout::right_to_left(Align::Center), add);
}

fn row_button(ui: &mut Ui, shown: &Shown, works: bool, what: &str) -> egui::Response {
    let size = vec2(100.0, 32.0);
    let (label, button) = match shown {
        Shown::Opening => ("Opening…", parts::sized(ui, false, "Opening…", size)),
        Shown::Open => ("Show", parts::sized(ui, works, "Show", size)),
        _ if !works => ("Open", parts::sized(ui, false, "Open", size)),
        // Asked while it is not known, the engine looks again before it does anything.
        _ => ("Open", parts::tonal(ui, true, "Open", size)),
    };
    parts::name(&button, Role::Button, &format!("{label} {what}"));
    button
}

/// Two lines of text in the middle of a row.
fn two_lines(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.add_space(((ui.available_height() - 38.0) / 2.0).max(0.0));
        ui.spacing_mut().item_spacing = vec2(6.0, 1.0);
        ui.spacing_mut().interact_size.y = 18.0;
        add(ui);
    });
}

/// A dot and a word. The dot's shape differs too, so colour is never the only sign. `good` adds a
/// mark for a copy that was seen in its own folder and whose account the person confirmed.
fn state_line(ui: &mut Ui, shown: &Shown, more: Option<&str>, good: bool) {
    let p = palette(ui);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(10.0, 18.0), Sense::hover());
        let at = rect.center();
        let glyph = |ui: &Ui, glyph: &str, ink: Color32| {
            let font = theme::font(14.0, egui::FontFamily::Proportional);
            ui.painter().text(at, Align2::CENTER_CENTER, glyph, font, ink);
        };
        let (word, more, ink) = match shown {
            Shown::Open => {
                ui.painter().circle_filled(at, 4.0, p.success);
                ("Open", more, p.ink)
            }
            Shown::Opening => {
                ui.painter().circle_stroke(at, 3.5, Stroke::new(2.0, p.accent));
                ("Opening", None, p.ink)
            }
            Shown::Closed => {
                ui.painter().circle_stroke(at, 3.5, Stroke::new(1.0, p.control));
                ("Not open", more, p.muted)
            }
            Shown::Checking => {
                glyph(ui, ph::DOTS_THREE, p.muted);
                ("Checking", None, p.muted)
            }
            Shown::Unknown(why) => {
                glyph(ui, ph::QUESTION, p.warning);
                ("Not sure if it is open", Some(why.as_str()), p.ink)
            }
        };
        let words = more.map_or_else(|| word.to_owned(), |more| format!("{word}. {more}"));
        ui.add(egui::Label::new(RichText::new(words).small().color(ink)).truncate());
        if good && matches!(shown, Shown::Open | Shown::Closed) {
            let mark = ui.label(RichText::new(ph::SEAL_CHECK).size(14.0).color(p.success));
            parts::name(&mark, Role::Image, GOOD);
            mark.on_hover_text(GOOD);
        }
    });
}

/// Says only what is known: the folder was seen in use, the account is the person's word.
const GOOD: &str = "Seen using its own folder. You confirmed the account.";

/// "Claude, ChatGPT and VS Code".
fn list(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}
