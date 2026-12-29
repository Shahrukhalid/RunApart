use eframe::egui::{self, Align, Layout, RichText, Ui, vec2};
use egui_phosphor::regular as ph;
use runapart_core::model::{RouteKind, SignIn};
use runapart_core::process::RunState;

use super::profiles::look;
use crate::app::{Action, App, Page, route_words};
use crate::parts::{self, Tone};
use crate::theme::{self, palette, space};

impl App {
    /// One profile at a time, always in the maker's own window.
    pub(crate) fn sign_in_page(&mut self, ui: &mut Ui) {
        let Some(id) = self.guide.queue.get(self.guide.at).copied() else {
            self.page = Page::Profiles;
            return;
        };
        let Some(profile) = self.profile(id).cloned() else { return };
        let p = palette(ui);
        let app = self.app_name(&profile);
        let total = self.guide.queue.len();
        let desktop = profile.route.kind() == RouteKind::Desktop;

        if total > 1 {
            self.steps(ui, total);
            ui.add_space(space::L);
        }
        ui.horizontal(|ui| {
            parts::mark(ui, &look(&profile), 52.0);
            ui.add_space(space::S);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if total > 1 {
                    parts::small(ui, format!("Step {} of {total}", self.guide.at + 1));
                } else {
                    ui.add_space(6.0);
                }
                ui.label(theme::text(format!("{app}, {}", profile.label), egui::TextStyle::Heading).size(18.0));
                parts::small(ui, route_words(&app, &profile));
            });
        });
        ui.add_space(space::L);

        let state = self.states.get(&id).cloned().unwrap_or(RunState::Stopped);
        let running = matches!(state, RunState::Running(_));
        let opening = self.opening.contains(&id);

        if self.guide.wrong_window {
            let text = if desktop {
                "Setup is paused. This app sent the sign-in to another window, so accounts could be mixed up. Look at each window and check which account it shows. RunApart opens no more copies of this app until you run the check again."
            } else {
                "The account is now signed in to the other window. Sign out there if it does not belong. Then come back and sign in to this profile. If you got a link by email, paste it into this window's address bar."
            };
            parts::note_with(ui, Tone::Bad, text, |ui| {
                if !desktop && parts::secondary(ui, true, "Try this profile again").clicked() {
                    self.guide.wrong_window = false;
                }
                if parts::secondary(ui, true, "Finish later").clicked() {
                    self.actions.push_back(Action::Go(Page::Profiles));
                }
            });
            return;
        }

        if !running {
            ui.label(format!("Open {} and sign in there with the account you want to keep in it.", profile.label));
            ui.add_space(space::XS);
            if desktop {
                parts::note(
                    ui,
                    Tone::Warn,
                    &format!(
                        "Close other {app} windows first. When your browser sends you back after signing in, the system may pick any window that is open."
                    ),
                );
            } else {
                parts::note(
                    ui,
                    Tone::Info,
                    "Did the service email you a link? Copy it into this profile's address bar. Clicking it opens your normal browser.",
                );
            }
            if let Some(problem) = self.problems.get(&id) {
                parts::note(ui, Tone::Bad, problem);
            }
            ui.add_space(space::M);
            ui.horizontal(|ui| {
                let label = if opening { "Opening…".to_owned() } else { format!("Open {}", profile.label) };
                if parts::primary(ui, !opening, &label).clicked() {
                    self.actions.push_back(Action::Open(id));
                }
                self.leave(ui, total);
            });
            return;
        }

        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(ph::CHECK_CIRCLE).color(p.success).size(18.0));
            ui.label(if desktop {
                format!("{} is open. Sign in there.", profile.label)
            } else {
                format!("The window “{} ({app})” is open. Sign in there.", profile.label)
            });
            if parts::quiet(ui, "Show it").clicked() {
                self.actions.push_back(Action::Open(id));
            }
        });
        ui.add_space(space::M);
        parts::heading(ui, &format!("Confirm that {} opened in the intended window", profile.label));
        parts::muted(ui, "RunApart does not read your account, so only you can see where the sign-in arrived.");
        ui.add_space(space::S);
        ui.horizontal_wrapped(|ui| {
            if parts::primary(ui, true, "Confirm window").clicked() {
                self.actions.push_back(Action::Answer(id, SignIn::Confirmed));
            }
            if parts::sized(ui, true, "Wrong window", vec2(0.0, 36.0)).clicked() {
                self.actions.push_back(Action::Answer(id, SignIn::WrongWindow));
            }
            self.leave(ui, total);
        });
    }

    fn leave(&mut self, ui: &mut Ui, total: usize) {
        if self.guide.at + 1 < total && parts::quiet(ui, "Skip this one").clicked() {
            self.actions.push_back(Action::GuideNext);
        }
        if parts::quiet(ui, "Finish later").clicked() {
            self.actions.push_back(Action::Go(Page::Profiles));
        }
    }

    fn steps(&mut self, ui: &mut Ui, total: usize) {
        let p = palette(ui);
        let queue = self.guide.queue.clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (i, id) in queue.into_iter().enumerate() {
                let Some(profile) = self.profile(id).cloned() else { continue };
                ui.allocate_ui_with_layout(vec2(0.0, 28.0), Layout::left_to_right(Align::Center), |ui| {
                    parts::mark(ui, &look(&profile), 22.0);
                    let here = i == self.guide.at;
                    let text = RichText::new(&profile.label);
                    ui.label(if here { text.family(theme::semibold()).color(p.ink) } else { text.color(p.muted) });
                    if profile.sign_in == SignIn::Confirmed {
                        ui.label(RichText::new(ph::CHECK).size(14.0).color(p.success));
                    }
                });
                if i + 1 < total {
                    ui.label(RichText::new(ph::CARET_RIGHT).size(12.0).color(p.muted));
                }
            }
        });
    }
}
