//! The profiles: which ones are shown, their state, their problems and what can be done.

use crate::symbols as ph;
use eframe::egui::{self, Align, Align2, Color32, Label, Layout, Rect, RichText, Role, Sense, Stroke, Ui, vec2};
use runapart_core::adapter;
use runapart_core::engine::Installed;
use runapart_core::model::{Profile, Separation, SetAside, SignIn, Why};
use runapart_core::platform;
use uuid::Uuid;

use super::{app_name, look, title_of};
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
    pub(crate) fn wanted(&self, p: &Profile) -> bool {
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
        let apps: Vec<&str> = self.adapters().iter().map(|a| a.id).collect();
        let place = |p: &Profile| apps.iter().position(|a| *a == p.app).unwrap_or(usize::MAX);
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
        self.profile_cards(ui, &works);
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
            ui.add_space(space::S);
            self.profile_cards(ui, &these);
        }
    }

    pub(crate) fn is_chosen(&self, id: Uuid) -> bool {
        self.details.as_ref().is_some_and(|d| d.id == id)
    }

    /// A click anywhere on a profile shows its details.
    pub(crate) fn choose(&mut self, ui: &Ui, rect: Rect, response: &egui::Response, profile: &Profile, title: &str) {
        let on = self.is_chosen(profile.id);
        parts::ring(ui, &egui::Response { rect, ..response.clone() }, 12);
        response.widget_info(|| egui::WidgetInfo::selected(Role::Button, true, on, format!("Details of {title}")));
        parts::tag(response, format!("details.{}", profile.id));
        if response.clicked() {
            self.actions.push_back(if on { Action::CloseDetails } else { Action::Details(profile.id) });
        }
    }

    /// The one thing about a profile that matters most besides its state.
    pub(crate) fn remark(&self, profile: &Profile, shown: &Shown) -> Option<String> {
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

    pub(crate) fn open_button(
        &mut self,
        ui: &mut Ui,
        profile: &Profile,
        shown: &Shown,
        title: &str,
        size: egui::Vec2,
        lit: f32,
    ) {
        let works = self.installed(&profile.app).is_some_and(|i| i.problem.is_none());
        let (label, button) = match shown {
            Shown::Opening => ("Opening…", parts::stepping(ui, false, "Opening…", size, 0.0)),
            Shown::Open => ("Show", parts::stepping(ui, works, "Show", size, lit)),
            // Without its app it says what is missing.
            _ if !works && !self.app_is_missing(profile.id) => ("Open", parts::stepping(ui, false, "Open", size, 0.0)),
            // Asked while it is not known, the engine looks again before it does anything.
            _ => ("Open", parts::stepping(ui, true, "Open", size, lit)),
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
            ui.set_width(188.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            let id = profile.id;
            let has_shortcut = profile.shortcut.as_ref().is_some_and(|s| s.exists());
            let shortcut = if has_shortcut { "Shortcut exists" } else { "Create shortcut" };
            let closing = self.closing.contains_key(&id);
            // Only what is certainly closed can be moved or removed.
            let (open, closed) = (*shown == Shown::Open, *shown == Shown::Closed);
            let remove = match shown {
                Shown::Open => "Close and remove…",
                Shown::Opening => "Remove (it is opening)",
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
                (
                    closed || open && !closing,
                    ph::TRASH,
                    remove,
                    closed || open,
                    "remove",
                    if open { Action::CloseAndRemove(id) } else { Action::AskRemove(id) },
                ),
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

    /// What has to be answered before anything else, for every copy in sight. It stands above the
    /// cards, so nothing jumps between them.
    pub(crate) fn under_all(&mut self, ui: &mut Ui) {
        let here: Vec<Profile> =
            self.snap.iter().flat_map(|s| &s.metadata.profiles).filter(|p| self.wanted(p)).cloned().collect();
        for profile in here {
            let id = profile.id;
            if let Some(problem) = self.problems.get(&id).cloned() {
                self.problem_note(ui, &profile, &problem);
            } else if let Some(adapter) = adapter::get(&profile.app)
                && !self.is_hidden(&sign_in_notice(id, self.sign_in_of(&profile)))
                && self.is_open(id)
                && self.next_to_sign_in(&profile.app) == Some(id)
            {
                self.sign_in_note(ui, &profile, adapter);
            } else {
                continue;
            }
            ui.add_space(space::S);
        }
    }

    /// What to know when signing in, and what happens at the end of it.
    fn sign_in_words(&self, adapter: &adapter::Adapter) -> String {
        let asks = self.snap.as_ref().is_some_and(|s| s.metadata.settings.ask_links);
        let end = match (adapter.links.is_empty(), asks) {
            (true, _) => "",
            (_, true) if platform::is_from_store() => {
                " Your browser opens for it. So that RunApart can ask which window the end of it is for, choose it once for these links in the Windows settings."
            }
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
        let hide = parts::note_closable(ui, tone, words.trim(), "note.close", |ui| {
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
            if platform::is_from_store() && !adapter.links.is_empty() {
                let choose = parts::secondary(ui, true, "Open the Windows settings");
                parts::tag(&choose, "choose-links");
                if choose.clicked() {
                    self.actions.push_back(Action::ChooseForLinks);
                }
            }
            if parts::quiet(ui, "Give it a name").clicked() {
                self.actions.push_back(Action::Rename(id));
            }
        });
        if hide {
            self.actions.push_back(Action::Hide(sign_in_notice(id, self.sign_in_of(profile))));
        }
    }

    fn problem_note(&mut self, ui: &mut Ui, profile: &Profile, problem: &Problem) {
        let (id, title) = (profile.id, title_of(profile));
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
        let hide = parts::note_closable(ui, tone, &format!("{title}: {words}"), "note.close", |ui| {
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
        });
        if hide {
            self.actions.push_back(Action::Dismiss(id));
        }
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
                let button = parts::sized(ui, true, "Finish removing", vec2(0.0, 24.0));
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
                    ui.set_width(188.0);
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
                let button = parts::sized(ui, true, "Restore", vec2(68.0, 24.0));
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
        glass::sheet(ui.painter(), rect, theme::PANEL_RADIUS, p.card);
        let inner = Rect::from_min_max(rect.min + vec2(14.0, 0.0), rect.max - vec2(10.0, 0.0));
        parts::inside(ui, inner, Layout::right_to_left(Align::Center), |ui| {
            buttons(self, ui, &title);
            ui.add_space(space::S);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                parts::mark(ui, &look(profile), 30.0);
                ui.add_space(space::XS);
                two_lines(ui, 34.0, |ui| {
                    ui.add(Label::new(theme::text(&title, theme::identity())).truncate());
                    ui.add(Label::new(RichText::new(why).small().color(p.muted)).truncate()).on_hover_text(why);
                });
            });
        });
    }
}

/// What the notice about a sign-in is known by. Another answer makes another notice.
fn sign_in_notice(id: Uuid, answer: SignIn) -> String {
    format!("sign-in {id} {answer:?}")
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
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, 16.0), Sense::hover());
    let at = rect.center();
    let glyph = |ui: &Ui, glyph: &str, ink: Color32| {
        let font = theme::font(12.5, egui::FontFamily::Proportional);
        ui.painter().text(at, Align2::CENTER_CENTER, glyph, font, ink);
    };
    match shown {
        Shown::Open => drop(ui.painter().circle_filled(at, 3.2, p.success)),
        Shown::Opening => drop(ui.painter().circle_stroke(at, 2.8, Stroke::new(1.3, p.accent_ink))),
        Shown::Closed => drop(ui.painter().circle_filled(at, 3.0, p.control.gamma_multiply(0.6))),
        Shown::Checking => glyph(ui, ph::DOTS_THREE, p.muted),
        Shown::Unknown(_) => glyph(ui, ph::QUESTION, p.warning),
    }
}
