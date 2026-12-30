use eframe::egui::{
    self, Align, Align2, Color32, Frame, Layout, Margin, Panel, Rect, RichText, Role, Sense, Stroke, Ui, vec2,
};
use egui_phosphor::regular as ph;
use runapart_core::adapter::ADAPTERS;
use runapart_core::engine::{Draft, Installed};
use runapart_core::model::Profile;
use runapart_core::process::RunState;
use uuid::Uuid;

use crate::app::{Action, App, MOST_COPIES, Page};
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
                        let (apps, closed) = self.closed_accounts();
                        // With one app its own "Open all" does the same.
                        if apps > 1 && parts::primary(ui, true, "Open everything").clicked() {
                            self.actions.push_back(Action::Open(closed));
                        }
                    });
                });
            });
    }

    /// How many apps have accounts, and the accounts that are not open, in the order of the list.
    fn closed_accounts(&self) -> (usize, Vec<Uuid>) {
        let usable = self.snap.iter().flat_map(|s| &s.installed).filter(|i| i.problem.is_none());
        let groups: Vec<_> = usable.map(|i| self.accounts_of(i.adapter.id)).filter(|a| !a.is_empty()).collect();
        let closed: Vec<Uuid> = groups.iter().flatten().map(|a| a.id).filter(|id| !self.is_open(*id)).collect();
        (if closed.len() > 1 { groups.len() } else { 0 }, closed)
    }

    pub(crate) fn accounts_page(&mut self, ui: &mut Ui) {
        let Some(snap) = &self.snap else { return };
        let installed = snap.installed.clone();
        if installed.is_empty() {
            self.nothing_installed(ui);
            return;
        }
        parts::muted(ui, "Choose how many copies you want. Each one is separate, with its own login and data.");
        ui.add_space(space::XS);
        self.tiles(ui, &installed);
        ui.add_space(space::L);
        for app in &installed {
            if let Some(problem) = &app.problem {
                parts::note(ui, Tone::Warn, problem);
                ui.add_space(space::L);
            } else if !self.accounts_of(app.adapter.id).is_empty() {
                self.app_group(ui, app);
                ui.add_space(space::L);
            }
        }
        let missing: Vec<&str> =
            ADAPTERS.iter().filter(|a| !installed.iter().any(|i| i.adapter.id == a.id)).map(|a| a.name).collect();
        if !missing.is_empty() {
            parts::small(ui, format!("Also works with {}, once installed.", list(&missing)));
        }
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
                    let (starting, usable) = (self.is_starting(id), app.problem.is_none());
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
                        if !usable {
                            parts::muted(ui, "Not available");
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
        self.accounts_of(app).iter().map(|a| a.id).find(|id| self.hints.contains(id) && self.is_open(*id))
    }

    fn nothing_installed(&mut self, ui: &mut Ui) {
        ui.add_space(72.0);
        ui.vertical_centered(|ui| {
            parts::heading(ui, "No supported app found");
            let names: Vec<&str> = ADAPTERS.iter().map(|a| a.name).collect();
            parts::muted(ui, format!("Install one of these first: {}.", list(&names)));
            ui.add_space(space::M);
            if parts::primary(ui, true, "Look again").clicked() {
                self.actions.push_back(Action::LookAgain);
            }
        });
    }

    fn app_group(&mut self, ui: &mut Ui, app: &Installed) {
        let p = palette(ui);
        let (id, name) = (app.adapter.id, app.adapter.name);
        let accounts = self.accounts_of(id);
        let picture = self.icon(&app.path);
        let closed: Vec<_> = accounts.iter().map(|a| a.id).filter(|a| !self.is_open(*a)).collect();

        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
        ui.painter().rect_filled(rect, 10, p.canvas);
        let inside = Rect::from_min_max(rect.min + vec2(12.0, 0.0), rect.max - vec2(8.0, 0.0));
        parts::inside(ui, inside, Layout::right_to_left(Align::Center), |ui| {
            if accounts.len() > 1 && !closed.is_empty() {
                let all = parts::secondary(ui, true, "Open all");
                parts::name(&all, Role::Button, &format!("Open all {name} copies"));
                if all.clicked() {
                    self.actions.push_back(Action::Open(closed));
                }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                parts::app_icon(ui, picture, name, 24.0);
                ui.add_space(4.0);
                ui.add(egui::Label::new(theme::text(name, egui::TextStyle::Heading)).truncate());
            });
        });
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add_space(-4.0);
            self.normal_row(ui, id, name, picture);
            for account in &accounts {
                self.account_row(ui, app, account);
            }
        });
    }

    /// The app as the person always uses it. Shown so nobody mistakes an account for it.
    fn normal_row(&mut self, ui: &mut Ui, id: &'static str, name: &str, picture: Option<egui::TextureId>) {
        let opening = self.opening_normal.contains(id);
        let open = self.originals.contains(id) && !opening;
        row(ui, |ui| {
            // Keeps the buttons of all rows in one line.
            ui.add_space(MORE);
            if row_button(ui, open, opening, &format!("your normal {name}")).clicked() {
                self.actions.push_back(Action::OpenNormal(id));
            }
            ui.add_space(space::S);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                parts::app_icon(ui, picture, name, 34.0);
                ui.add_space(space::XS);
                two_lines(ui, |ui| {
                    let ink = palette(ui).ink;
                    ui.add(egui::Label::new(RichText::new(format!("Your normal {name}")).color(ink)).truncate());
                    state_line(
                        ui,
                        if opening {
                            Look::Opening
                        } else if open {
                            Look::Open
                        } else {
                            Look::Closed
                        },
                        "",
                    );
                });
            });
        });
    }

    fn account_row(&mut self, ui: &mut Ui, app: &Installed, account: &Profile) {
        let (id, name) = (account.id, app.adapter.name);
        let opening = self.opening.contains(&id);
        let unknown = match self.states.get(&id) {
            Some(RunState::Unknown(why)) if !opening => Some(why.clone()),
            _ => None,
        };
        let open = self.is_open(id) && !opening;
        row(ui, |ui| {
            self.more_button(ui, &app.adapter.title(&account.label), account, open);
            if row_button(ui, open, opening, &app.adapter.title(&account.label)).clicked() {
                self.actions.push_back(Action::Open(vec![id]));
            }
            ui.add_space(space::S);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                parts::mark(ui, &look(account), 34.0);
                ui.add_space(space::XS);
                two_lines(ui, |ui| {
                    ui.add(egui::Label::new(theme::text(&account.label, theme::identity())).truncate());
                    match &unknown {
                        Some(why) => state_line(ui, Look::Unknown, why),
                        None if opening => state_line(ui, Look::Opening, ""),
                        None if open && self.hints.contains(&id) => state_line(ui, Look::Open, "Not signed in yet"),
                        None if open => state_line(ui, Look::Open, ""),
                        None if account.last_opened.is_none() => state_line(ui, Look::Closed, "Not signed in yet"),
                        None => state_line(ui, Look::Closed, ""),
                    }
                });
            });
        });
        let under = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
            Frame::new().inner_margin(Margin { left: 58, right: 8, top: 2, bottom: 8 }).show(ui, |ui| add(ui));
        };
        if let Some(problem) = self.problems.get(&id).cloned() {
            under(ui, &mut |ui| {
                parts::note_with(ui, Tone::Bad, &problem, |ui| {
                    if parts::secondary(ui, true, "Try again").clicked() {
                        self.actions.push_back(Action::Open(vec![id]));
                    }
                    if parts::quiet(ui, "Dismiss").clicked() {
                        self.actions.push_back(Action::Dismiss(id));
                    }
                });
            });
        } else if open && self.next_to_sign_in(&account.app) == Some(id) {
            under(ui, &mut |ui| {
                let words = format!("Sign in to the new {name} window. {}", app.adapter.sign_in);
                parts::note_with(ui, Tone::Info, &words, |ui| {
                    if parts::secondary(ui, true, "I am signed in").clicked() {
                        self.actions.push_back(Action::Dismiss(id));
                    }
                    if parts::quiet(ui, "Give it a name").clicked() {
                        self.actions.push_back(Action::Rename(id));
                    }
                });
                parts::small(ui, app.adapter.shared);
            });
        }
    }

    fn more_button(&mut self, ui: &mut Ui, title: &str, account: &Profile, open: bool) {
        let label = format!("More for {title}");
        let button = parts::icon_button(ui, ph::DOTS_THREE, &label);
        egui::Popup::menu(&button).accessible_name(label).show(|ui| {
            ui.set_width(228.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            let id = account.id;
            let has_shortcut = account.shortcut.as_ref().is_some_and(|s| s.exists());
            let shortcut = if has_shortcut { "Shortcut exists" } else { "Create shortcut" };
            let closing = self.closing.contains(&id);
            let (close, remove) =
                (if closing { "Closing…" } else { "Close" }, if open { "Remove (close it first)" } else { "Remove…" });
            for (on, glyph, words, danger, action) in [
                (open && !closing, ph::X, close, false, Action::Close(id)),
                (true, ph::PENCIL_SIMPLE, "Rename", false, Action::Rename(id)),
                (!has_shortcut, ph::ARROW_SQUARE_OUT, shortcut, false, Action::Shortcut(id)),
                (!open, ph::TRASH, remove, !open, Action::AskRemove(id)),
            ] {
                if parts::menu_item(ui, on, glyph, words, danger).clicked() {
                    self.actions.push_back(action);
                    ui.close();
                }
            }
        });
    }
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

fn row_button(ui: &mut Ui, open: bool, opening: bool, what: &str) -> egui::Response {
    let (label, size) = (
        if opening {
            "Opening…"
        } else if open {
            "Show"
        } else {
            "Open"
        },
        vec2(100.0, 32.0),
    );
    let button =
        if open || opening { parts::sized(ui, !opening, label, size) } else { parts::tonal(ui, true, label, size) };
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

#[derive(Clone, Copy)]
enum Look {
    Open,
    Opening,
    Closed,
    Unknown,
}

/// A dot and a word. The dot's shape differs too, so colour is never the only sign.
fn state_line(ui: &mut Ui, state: Look, more: &str) {
    let p = palette(ui);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(10.0, 18.0), Sense::hover());
        let at = rect.center();
        let (word, ink) = match state {
            Look::Open => {
                ui.painter().circle_filled(at, 4.0, p.success);
                ("Open", p.ink)
            }
            Look::Opening => {
                ui.painter().circle_stroke(at, 3.5, Stroke::new(2.0, p.accent));
                ("Opening", p.ink)
            }
            Look::Closed => {
                ui.painter().circle_stroke(at, 3.5, Stroke::new(1.0, p.control));
                ("Not open", p.muted)
            }
            Look::Unknown => {
                let font = theme::font(14.0, egui::FontFamily::Proportional);
                ui.painter().text(at, Align2::CENTER_CENTER, ph::QUESTION, font, p.warning);
                ("Not sure", p.ink)
            }
        };
        let text = |words: String, ink: Color32| egui::Label::new(RichText::new(words).small().color(ink)).truncate();
        ui.add(text(if more.is_empty() { word.to_owned() } else { format!("{word}. {more}") }, ink));
    });
}

/// "Claude, ChatGPT and VS Code".
fn list(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}
