//! The profiles, as rows or as cards, each with its state, its problems and what can be done.

use crate::symbols as ph;
use eframe::egui::{
    self, Align, Align2, Color32, Frame, Label, Layout, Margin, Rect, RichText, Role, Sense, Stroke, Ui, pos2, vec2,
};
use runapart_core::adapter::{self, ADAPTERS};
use runapart_core::engine::Installed;
use runapart_core::model::{Profile, Separation, SetAside, SignIn, Why};
use uuid::Uuid;

use super::shell::chosen_ground;
use super::{app_name, look, short_name, title_of};
use crate::app::{Action, App, Order, Problem, Section, Shown};
use crate::glass;
use crate::parts::{self, Tone};
use crate::theme::{self, colors, space};

impl App {
    pub(crate) fn is_open(&self, id: Uuid) -> bool {
        self.shown(id) == Shown::Open
    }

    pub(crate) fn in_app(&self, app: &str) -> bool {
        self.app.as_deref().is_none_or(|chosen| chosen == app)
    }

    /// Something about it waits for the person.
    pub(crate) fn needs_attention(&self, p: &Profile) -> bool {
        let app = self.installed(&p.app).filter(|i| i.problem.is_none());
        let failed = app.is_some_and(|a| p.separation(a.adapter.revision, Some(&a.build)) == Separation::Failed);
        let unconfirmed = matches!(self.sign_in_of(p), SignIn::Pending | SignIn::LookAgain) && p.last_opened.is_some();
        self.problems.contains_key(&p.id)
            || self.sign_in_of(p) == SignIn::WrongWindow
            || failed
            || unconfirmed
            || app.is_none()
            || matches!(self.shown(p.id), Shown::Unknown(_))
    }

    /// Whether the choices on the left and the search let a copy through.
    fn wanted(&self, p: &Profile) -> bool {
        let words = self.search.trim().to_lowercase();
        let (label, app) = (p.label.to_lowercase(), app_name(p).to_lowercase());
        let found = words.split_whitespace().all(|w| label.contains(w) || app.contains(w));
        let section = match self.section {
            Section::Running => self.is_open(p.id),
            Section::Attention => self.needs_attention(p),
            _ => true,
        };
        found && section && self.in_app(&p.app)
    }

    pub(crate) fn profiles(&mut self, ui: &mut Ui) {
        let mut list: Vec<Profile> =
            self.snap.iter().flat_map(|s| &s.metadata.profiles).filter(|p| self.wanted(p)).cloned().collect();
        let place = |p: &Profile| ADAPTERS.iter().position(|a| a.id == p.app).unwrap_or(usize::MAX);
        match self.order {
            Order::App => list.sort_by_key(place),
            Order::Recent => list.sort_by_key(|p| std::cmp::Reverse(p.last_opened)),
        }
        // Copies stay in reach whatever happened to their app.
        let (works, gone): (Vec<_>, Vec<_>) =
            list.into_iter().partition(|p| self.installed(&p.app).is_some_and(|i| i.problem.is_none()));
        if works.is_empty() && gone.is_empty() {
            let nothing = match self.section {
                _ if !self.search.trim().is_empty() => "No profile has that name.",
                Section::Running => "Nothing is running.",
                Section::Attention => "Nothing needs your attention.",
                _ => "No profiles of this app yet. Choose above how many you want.",
            };
            ui.add_space(space::S);
            parts::muted(ui, nothing);
        }
        self.rows(ui, &works);
        let mut apps: Vec<String> = Vec::new();
        for p in &gone {
            if !apps.contains(&p.app) {
                apps.push(p.app.clone());
            }
        }
        for app in apps {
            ui.add_space(space::M);
            let name = adapter::get(&app).map_or(app.as_str(), |a| a.name).to_owned();
            let missing = adapter::get(&app).filter(|_| self.installed(&app).is_none());
            let words = match (self.installed(&app), missing) {
                (Some(Installed { problem: Some(why), .. }), _) => why.clone(),
                (_, Some(adapter)) => adapter.missing(),
                _ => format!("This version of RunApart does not support {name}."),
            };
            parts::note_with(ui, Tone::Warn, &format!("{words} Their logins and data are kept."), |ui| {
                if let Some(adapter) = missing {
                    self.get_button(ui, adapter);
                }
                if parts::secondary(ui, true, "Look again").clicked() {
                    self.actions.push_back(Action::LookAgain);
                }
            });
            let these: Vec<Profile> = gone.iter().filter(|p| p.app == app).cloned().collect();
            self.rows(ui, &these);
        }
    }

    fn rows(&mut self, ui: &mut Ui, list: &[Profile]) {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (n, p) in list.iter().enumerate() {
                self.row(ui, p, n == 0);
            }
        });
    }

    // ---- One profile ---------------------------------------------------------------------------

    fn row(&mut self, ui: &mut Ui, profile: &Profile, first: bool) {
        let (id, title) = (profile.id, title_of(profile));
        let shown = self.shown(id);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), theme::ROW), Sense::click());
        if !first {
            let across = egui::Rangef::new(rect.left() + 4.0, rect.right() - 4.0);
            ui.painter().hline(across, rect.top(), Stroke::new(1.0, colors().divider));
        }
        chosen_ground(ui, rect.expand2(vec2(6.0, -3.0)), self.is_chosen(id), glass::warmth(ui, &response));
        self.choose(ui, rect.expand2(vec2(4.0, -5.0)), &response, profile, &title);

        let inner = Rect::from_min_max(rect.min + vec2(6.0, 0.0), rect.max);
        let press = if rect.width() < 420.0 { 74.0 } else { 86.0 };
        let buttons = Rect::from_min_max(pos2(inner.right() - press - 48.0, inner.top()), inner.max);
        parts::inside(ui, buttons, Layout::right_to_left(Align::Center), |ui| {
            if adapter::get(&profile.app).is_some() {
                self.more_button(ui, &title, profile, &shown);
                self.open_button(ui, profile, &shown, &title, vec2(press, 34.0));
            }
        });
        // The state has a column of its own where there is room for one.
        let wide = rect.width() > 470.0;
        let state = if wide { 124.0 } else { 0.0 };
        let name = Rect::from_min_max(inner.min, pos2(buttons.left() - 10.0 - state, inner.bottom()));
        parts::inside(ui, name, Layout::left_to_right(Align::Center), |ui| {
            parts::mark(ui, &look(profile), 42.0);
            ui.add_space(space::S);
            two_lines(ui, 40.0, |ui| {
                let words = theme::text(&profile.label, theme::identity());
                ui.add(Label::new(words).truncate()).on_hover_text(&profile.label);
                let remark = self.remark(profile, &shown);
                let muted = |words: String| Label::new(RichText::new(words).small().color(colors().muted)).truncate();
                if wide {
                    let app = short_name(profile);
                    ui.add(muted(remark.map_or_else(|| app.to_owned(), |r| format!("{app}. {r}"))));
                } else {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        state_dot(ui, &shown);
                        let word = remark.unwrap_or_else(|| {
                            format!("{}, {}", self.state_word(profile, &shown), short_name(profile))
                        });
                        ui.add(muted(word));
                    });
                }
            });
        });
        if wide {
            let place = Rect::from_min_size(name.right_top(), vec2(state, name.height()));
            parts::inside(ui, place, Layout::left_to_right(Align::Center), |ui| {
                state_dot(ui, &shown);
                ui.add(Label::new(self.state_word(profile, &shown)).truncate());
            });
        }
        self.under(ui, profile, 56);
    }

    fn is_chosen(&self, id: Uuid) -> bool {
        self.details.as_ref().is_some_and(|d| d.id == id)
    }

    /// A click anywhere on a profile shows its details.
    fn choose(&mut self, ui: &Ui, rect: Rect, response: &egui::Response, profile: &Profile, title: &str) {
        let on = self.is_chosen(profile.id);
        parts::ring(ui, &egui::Response { rect, ..response.clone() }, 12);
        response.widget_info(|| egui::WidgetInfo::selected(Role::Button, true, on, format!("Details of {title}")));
        parts::tag(response, format!("details.{}", profile.id));
        if response.clicked() {
            self.actions.push_back(if on { Action::CloseDetails } else { Action::Details(profile.id) });
        }
    }

    /// The one thing about a profile that matters most besides its state.
    fn remark(&self, profile: &Profile, shown: &Shown) -> Option<String> {
        match shown {
            Shown::Unknown(why) => return Some(why.clone()),
            Shown::Opening | Shown::Checking => return None,
            Shown::Open | Shown::Closed => {}
        }
        let build = self.installed(&profile.app).map(|a| &a.build);
        let revision = adapter::get(&profile.app).map_or(0, |a| a.revision);
        let words = match (self.sign_in_of(profile), profile.separation(revision, build)) {
            (SignIn::WrongWindow, _) => "Showed the wrong account",
            (_, Separation::Failed) => "Its own folder was not confirmed",
            _ if self.is_waiting(profile) && profile.last_opened.is_some() => "Waits for its turn",
            _ if self.is_waiting(profile) => "Waits for its turn to sign in",
            (SignIn::Pending, _) if profile.last_opened.is_none() => "Not signed in yet",
            (SignIn::Pending, _) => "Account not confirmed yet",
            (SignIn::LookAgain, _) => "Needs review: look at its account again",
            (_, Separation::Verified) => return None,
            _ if self.is_open(profile.id) => return None,
            (_, Separation::Unverified) => "Checked when it opens",
            (_, Separation::NeedsReview) => "Needs review: open it by itself once",
        };
        Some(words.to_owned())
    }

    pub(crate) fn open_button(&mut self, ui: &mut Ui, profile: &Profile, shown: &Shown, title: &str, size: egui::Vec2) {
        let works = self.installed(&profile.app).is_some_and(|i| i.problem.is_none());
        let (label, button) = match shown {
            Shown::Opening => ("Opening…", parts::sized(ui, false, "Opening…", size)),
            Shown::Open => ("Show", parts::sized(ui, works, "Show", size)),
            _ if !works => ("Open", parts::sized(ui, false, "Open", size)),
            // Asked while it is not known, the engine looks again before it does anything.
            _ => ("Open", parts::sized(ui, true, "Open", size)),
        };
        parts::name(&button, Role::Button, &format!("{label} {title}"));
        parts::tag(&button, format!("open.{}", profile.id));
        if button.clicked() {
            self.actions.push_back(Action::Open(vec![profile.id]));
        }
    }

    pub(crate) fn more_button(&mut self, ui: &mut Ui, title: &str, profile: &Profile, shown: &Shown) {
        let label = format!("More for {title}");
        let button = parts::icon_button(ui, ph::DOTS_THREE, &label);
        parts::tag(&button, format!("more.{}", profile.id));
        egui::Popup::menu(&button).accessible_name(label).show(|ui| {
            ui.set_width(236.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            let id = profile.id;
            let has_shortcut = profile.shortcut.as_ref().is_some_and(|s| s.exists());
            let shortcut = if has_shortcut { "Shortcut exists" } else { "Create shortcut" };
            let closing = self.closing.contains_key(&id);
            // Only what is certainly closed can be moved or removed.
            let (open, closed) = (*shown == Shown::Open, *shown == Shown::Closed);
            let remove = match shown {
                Shown::Open | Shown::Opening => "Remove (close it first)",
                Shown::Closed => "Remove…",
                Shown::Checking | Shown::Unknown(_) => "Remove (not sure if open)",
            };
            let confirmed = self.sign_in_of(profile) == SignIn::Confirmed;
            let wrong = self.sign_in_of(profile) == SignIn::WrongWindow;
            let mut items = vec![(
                open && !closing,
                ph::X,
                if closing { "Closing…" } else { "Close" },
                false,
                "close",
                Action::Close(id),
            )];
            // The answer about an account can be taken back at any time.
            if confirmed {
                items.push((
                    true,
                    ph::ARROWS_CLOCKWISE,
                    "Check account again",
                    false,
                    "recheck",
                    Action::SignedIn(id, SignIn::LookAgain),
                ));
            } else {
                items.push((
                    true,
                    ph::USER_CHECK,
                    "Account is right",
                    false,
                    "right",
                    Action::SignedIn(id, SignIn::Confirmed),
                ));
            }
            if !wrong {
                items.push((
                    true,
                    ph::USER_SWITCH,
                    "Wrong account",
                    false,
                    "wrong",
                    Action::SignedIn(id, SignIn::WrongWindow),
                ));
            }
            items.extend([
                (true, ph::PENCIL_SIMPLE, "Name and colour", false, "rename", Action::Rename(id)),
                (!has_shortcut, ph::ARROW_SQUARE_OUT, shortcut, false, "shortcut", Action::Shortcut(id)),
                (true, ph::FOLDER_OPEN, "Show folder", false, "folder", Action::ShowFolder(id)),
                (closed, ph::ARCHIVE, "Put away", false, "put-away", Action::PutAway(id)),
                (closed, ph::ARROWS_CLOCKWISE, "Start empty…", false, "reset", Action::AskReset(id)),
                (closed, ph::TRASH, remove, closed, "remove", Action::AskRemove(id)),
            ]);
            for (on, glyph, words, danger, tag, action) in items {
                let item = parts::menu_item(ui, on, glyph, words, danger);
                parts::tag(&item, format!("menu.{tag}"));
                if item.clicked() {
                    self.actions.push_back(action);
                    ui.close();
                }
            }
        });
    }

    // ---- Under a profile -----------------------------------------------------------------------

    /// Signing in works best one after another, so only one copy of an app shows the advice.
    fn next_to_sign_in(&self, app: &str) -> Option<Uuid> {
        let open = |p: &&Profile| self.sign_in_of(p) != SignIn::Confirmed && self.is_open(p.id);
        self.accounts_of(app).iter().find(open).map(|p| p.id)
    }

    fn under(&mut self, ui: &mut Ui, profile: &Profile, left: i8) {
        let id = profile.id;
        let margin = Margin { left, right: 0, top: 0, bottom: 10 };
        if let Some(problem) = self.problems.get(&id).cloned() {
            Frame::new().inner_margin(margin).show(ui, |ui| self.problem_note(ui, id, &problem));
        } else if let Some(adapter) = adapter::get(&profile.app)
            && self.is_open(id)
            && self.next_to_sign_in(&profile.app) == Some(id)
        {
            Frame::new().inner_margin(margin).show(ui, |ui| self.sign_in_note(ui, profile, adapter));
        }
    }

    /// What to know when signing in, and what happens at the end of it.
    fn sign_in_words(&self, adapter: &adapter::Adapter) -> String {
        let asks = self.snap.as_ref().is_some_and(|s| s.metadata.settings.ask_links);
        let end = match (adapter.links.is_empty(), asks) {
            (true, _) => "",
            // An app from a package keeps its links, and only Windows itself can offer another one.
            (_, true) if cfg!(windows) && adapter.is_packaged() => {
                " At the end Windows may ask which app opens the link. Choose RunApart, and then this window."
            }
            (_, true) => {
                " Your browser opens for it. At the end RunApart asks which window it is for. Choose this one."
            }
            (_, false) => " At the end your browser may open another window of this app than this one.",
        };
        format!("{}{end}", adapter.sign_in)
    }

    fn sign_in_note(&mut self, ui: &mut Ui, profile: &Profile, adapter: &adapter::Adapter) {
        let (id, name) = (profile.id, adapter.name);
        let wrong = self.sign_in_of(profile) == SignIn::WrongWindow;
        let again = self.sign_in_of(profile) == SignIn::LookAgain;
        let seen = profile.check.as_ref().is_none_or(|c| c.kept);
        let (tone, words) = if wrong {
            (
                Tone::Warn,
                format!(
                    "This {name} window showed the wrong account. Sign out in it, then sign in again with the right one. {}",
                    self.sign_in_words(adapter)
                ),
            )
        } else if again {
            (Tone::Info, format!("Look at this {name} window. Is it still the account you want in {}?", profile.label))
        } else if seen {
            (Tone::Info, format!("Sign in to the new {name} window. {}", self.sign_in_words(adapter)))
        } else {
            (Tone::Warn, format!("Look which account the {name} window shows. {}", self.sign_in_words(adapter)))
        };
        let words = if again { words } else { format!("{words} {}", adapter.shared) };
        parts::note_with(ui, tone, words.trim(), |ui| {
            let right = if wrong {
                "It is right now"
            } else if again {
                "Yes, it is"
            } else {
                "I am signed in"
            };
            let button = parts::secondary(ui, true, right);
            parts::tag(&button, "signed-in");
            if button.clicked() {
                self.actions.push_back(Action::SignedIn(id, SignIn::Confirmed));
            }
            if !wrong {
                let button = parts::secondary(ui, true, "Wrong account");
                parts::tag(&button, "wrong-account");
                if button.clicked() {
                    self.actions.push_back(Action::SignedIn(id, SignIn::WrongWindow));
                }
            }
            if parts::quiet(ui, "Give it a name").clicked() {
                self.actions.push_back(Action::Rename(id));
            }
        });
    }

    fn problem_note(&mut self, ui: &mut Ui, id: Uuid, problem: &Problem) {
        let (tone, words) = match problem {
            Problem::Failed(words) | Problem::NotSaved(_, words) | Problem::Missing(words) => (Tone::Bad, words.clone()),
            Problem::Skipped(why) => (Tone::Warn, format!("Not opened with the others. {why}")),
            Problem::Unconfirmed => (
                Tone::Warn,
                "It is open, but RunApart did not see it use its own folder this time. Look which account its window shows before you use it.".into(),
            ),
            Problem::PerhapsTwice => (
                Tone::Warn,
                "It was asked for its window, and another program turned up. RunApart cannot tell whether it started that one, so it left it alone. If you see two windows, close the new one.".into(),
            ),
            Problem::Background => (
                Tone::Warn,
                "Its window is closed, but it goes on working in the background. Quit it from its icon in the notification area, or end it here.".into(),
            ),
        };
        parts::note_with(ui, tone, &words, |ui| {
            let way = match problem {
                Problem::Failed(_) => Some(("Try again", Action::Open(vec![id]))),
                Problem::NotSaved(answer, _) => Some(("Save again", Action::SignedIn(id, *answer))),
                Problem::Skipped(_) => Some(("Open it by itself", Action::Open(vec![id]))),
                Problem::Missing(_) => Some(("Start with an empty folder", Action::StartAfresh(id))),
                Problem::Unconfirmed => Some(("Wrong account", Action::SignedIn(id, SignIn::WrongWindow))),
                Problem::Background => Some(("End it…", Action::AskEnd(id))),
                Problem::PerhapsTwice => None,
            };
            if let Some((label, action)) = way {
                let button = parts::secondary(ui, true, label);
                parts::tag(&button, format!("fix.{id}"));
                if button.clicked() {
                    self.actions.push_back(action);
                }
            }
            if parts::quiet(ui, "Dismiss").clicked() {
                self.actions.push_back(Action::Dismiss(id));
            }
        });
    }

    // ---- Put away ------------------------------------------------------------------------------

    pub(crate) fn away_list(&mut self, ui: &mut Ui) {
        let Some(snap) = &self.snap else { return };
        let words = self.search.trim().to_lowercase();
        let found = |p: &Profile| self.in_app(&p.app) && title_of(p).to_lowercase().contains(&words);
        let removing: Vec<_> = snap.metadata.removing.iter().filter(|r| found(&r.profile)).cloned().collect();
        let away: Vec<_> = snap.metadata.set_aside.iter().filter(|a| found(&a.profile)).cloned().collect();
        if removing.is_empty() && away.is_empty() {
            parts::muted(
                ui,
                "Nothing is put away. A profile that you put away keeps its login and data, and can come back at any time.",
            );
            return;
        }
        ui.spacing_mut().item_spacing.y = 6.0;
        for removal in removing {
            let id = removal.profile.id;
            let why = if removal.begun {
                "Only partly deleted. What is left cannot be used"
            } else {
                "Its removal was not finished"
            };
            self.away_row(ui, &removal.profile, why, |app, ui, title| {
                let button = parts::sized(ui, true, "Finish removing", vec2(0.0, 32.0));
                parts::name(&button, Role::Button, &format!("Finish removing {title}"));
                parts::tag(&button, format!("finish.{id}"));
                if button.clicked() {
                    app.actions.push_back(Action::FinishRemoval(id));
                }
            });
        }
        for entry in away {
            let (id, why) = (entry.profile.id, why_away(&entry));
            self.away_row(ui, &entry.profile, why, |app, ui, title| {
                let label = format!("More for {title}");
                let button = parts::icon_button(ui, ph::DOTS_THREE, &label);
                parts::tag(&button, format!("more.{id}"));
                egui::Popup::menu(&button).accessible_name(label).show(|ui| {
                    ui.set_width(228.0);
                    for (glyph, words, danger, action) in [
                        (ph::INFO, "Details", false, Action::Details(id)),
                        (ph::FOLDER_OPEN, "Show folder", false, Action::ShowFolder(id)),
                        (ph::TRASH, "Remove…", true, Action::AskRemove(id)),
                    ] {
                        if parts::menu_item(ui, true, glyph, words, danger).clicked() {
                            app.actions.push_back(action);
                            ui.close();
                        }
                    }
                });
                let button = parts::sized(ui, true, "Restore", vec2(96.0, 32.0));
                parts::name(&button, Role::Button, &format!("Restore {title}"));
                parts::tag(&button, format!("restore.{id}"));
                if button.clicked() {
                    app.actions.push_back(Action::Restore(id));
                }
            });
        }
    }

    fn away_row(&mut self, ui: &mut Ui, profile: &Profile, why: &str, buttons: impl FnOnce(&mut Self, &mut Ui, &str)) {
        let (p, title) = (colors(), title_of(profile));
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::ROW), Sense::hover());
        ui.painter().rect_filled(rect, 16, p.note);
        glass::edge(ui.painter(), rect, 16);
        let inner = Rect::from_min_max(rect.min + vec2(14.0, 0.0), rect.max - vec2(10.0, 0.0));
        parts::inside(ui, inner, Layout::right_to_left(Align::Center), |ui| {
            buttons(self, ui, &title);
            ui.add_space(space::S);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                parts::mark(ui, &look(profile), 36.0);
                ui.add_space(space::XS);
                two_lines(ui, 38.0, |ui| {
                    ui.add(Label::new(theme::text(&title, theme::identity())).truncate());
                    ui.add(Label::new(RichText::new(why).small().color(p.muted)).truncate()).on_hover_text(why);
                });
            });
        });
    }
}

fn why_away(entry: &SetAside) -> &'static str {
    match entry.why {
        Why::LeftBehind => "Files that two profiles named. Whose login is in them is not known",
        _ if entry.contested => "Named the folder of another profile. Restored, it gets an empty one",
        Why::Archived => "Its login and data are kept",
        Why::SameFolder => "Named the folder of another profile. Restored, it gets an empty one",
        Why::SameId => "Had the number of another profile. Look which account it shows",
        Why::BadFolder => "Its folder name was unusable. Restored, it gets an empty one",
    }
}

/// One or two lines of text in the middle of a row.
fn two_lines(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.add_space(((ui.available_height() - height) / 2.0).max(0.0));
        ui.spacing_mut().item_spacing = vec2(6.0, 2.0);
        ui.spacing_mut().interact_size.y = 18.0;
        add(ui);
    });
}

impl App {
    /// What a person wants to know at a glance, in a word or two. The reason stands beside it.
    pub(crate) fn state_word(&self, profile: &Profile, shown: &Shown) -> &'static str {
        match shown {
            Shown::Opening => return "Opening",
            Shown::Checking => return "Checking",
            Shown::Unknown(_) => return "Not sure",
            Shown::Open | Shown::Closed => {}
        }
        let app = self.installed(&profile.app);
        let revision = adapter::get(&profile.app).map_or(0, |a| a.revision);
        let separation = profile.separation(revision, app.map(|a| &a.build));
        let open = *shown == Shown::Open;
        match (app, self.sign_in_of(profile), separation) {
            (None, ..) if !open => "App missing",
            (Some(app), ..) if !open && app.problem.is_some() => "Unavailable",
            (_, SignIn::WrongWindow | SignIn::LookAgain, _) => "Needs review",
            (_, _, Separation::Failed) => "Needs review",
            (_, SignIn::Pending, _) => "Not signed in",
            _ if open => "Running",
            (_, _, Separation::NeedsReview) => "Needs review",
            _ => "Ready",
        }
    }
}

/// The state as a shape. A word always stands next to it, so colour is never the only sign.
pub(crate) fn state_dot(ui: &mut Ui, shown: &Shown) {
    let p = colors();
    let (rect, _) = ui.allocate_exact_size(vec2(11.0, 18.0), Sense::hover());
    let at = rect.center();
    let glyph = |ui: &Ui, glyph: &str, ink: Color32| {
        let font = theme::font(14.0, egui::FontFamily::Proportional);
        ui.painter().text(at, Align2::CENTER_CENTER, glyph, font, ink);
    };
    match shown {
        Shown::Open => drop(ui.painter().circle_filled(at, 5.0, p.success)),
        Shown::Opening => drop(ui.painter().circle_stroke(at, 3.5, Stroke::new(2.0, p.accent_ink))),
        Shown::Closed => drop(ui.painter().circle_filled(at, 4.5, p.control.gamma_multiply(0.85))),
        Shown::Checking => glyph(ui, ph::DOTS_THREE, p.muted),
        Shown::Unknown(_) => glyph(ui, ph::QUESTION, p.warning),
    }
}
