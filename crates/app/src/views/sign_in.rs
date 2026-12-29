use eframe::egui::{RichText, Ui};
use egui_phosphor::regular as ph;
use runapart_core::model::{Route, RouteKind, SignIn};
use runapart_core::process::RunState;

use crate::app::{Action, App, Page, route_text};
use crate::theme::{self, Note, palette};

impl App {
    /// One profile at a time, always in the vendor's own window.
    pub(crate) fn sign_in_page(&mut self, ui: &mut Ui) {
        let Some(id) = self.guide.queue.get(self.guide.at).copied() else {
            self.actions.push_back(Action::Go(Page::Profiles));
            return;
        };
        let Some(profile) = self.profile(id).cloned() else {
            return;
        };
        let app = self.snap.as_ref().map_or_else(String::new, |s| s.metadata.app_name(&profile.app).to_owned());
        let total = self.guide.queue.len();

        if total > 1 {
            ui.horizontal(|ui| {
                for (i, other) in self.guide.queue.clone().into_iter().enumerate() {
                    if let Some(other) = self.profile(other) {
                        let current = i == self.guide.at;
                        theme::mark(ui, other.color, other.icon, i < self.guide.at, 26.0);
                        let text = RichText::new(&other.label);
                        ui.label(if current { text.family(theme::semibold()) } else { text.color(palette(ui).muted) });
                        ui.add_space(8.0);
                    }
                }
            });
            ui.add_space(6.0);
        }
        ui.horizontal(|ui| {
            theme::mark(ui, profile.color, profile.icon, true, 44.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(theme::text(format!("Sign in to {}", profile.label), theme::title()));
                theme::muted(ui, format!("{app}. {}.", route_text(&profile)));
            });
        });
        ui.add_space(6.0);

        let state = self.states.get(&id).cloned().unwrap_or(RunState::Stopped);
        let running = matches!(state, RunState::Running(_));
        let opening = self.opening.contains(&id);

        theme::sheet(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !running {
                ui.label(format!("Open {} and sign in there with the account you want to keep in it.", profile.label));
                match profile.route.kind() {
                    RouteKind::Desktop => theme::note(
                        ui,
                        Note::Warn,
                        "Close the other windows of this app first. When the browser sends you back after signing in, the system may pick any open window.",
                    ),
                    _ => theme::note(
                        ui,
                        Note::Info,
                        "If the service emails you a sign-in link, copy it and paste it into this profile's address bar. Clicking it opens your normal browser instead.",
                    ),
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let label = if opening { "Opening".to_owned() } else { format!("Open {}", profile.label) };
                    if theme::primary(ui, !opening, &label).clicked() {
                        self.actions.push_back(Action::Open(id));
                    }
                    if opening {
                        ui.spinner();
                    }
                });
                return;
            }
            let title = match &profile.route {
                Route::Web { .. } => format!("The window named “{} ({app})” is open. Sign in there.", profile.label),
                _ => format!("{} is open. Sign in there.", profile.label),
            };
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(ph::CHECK_CIRCLE).color(palette(ui).good).size(17.0));
                ui.label(title);
                if theme::quiet(ui, "Show window").clicked() {
                    self.actions.push_back(Action::Open(id));
                }
            });
            ui.add_space(6.0);
            ui.label(theme::text("Where did the sign-in arrive?", theme::strong()));
            theme::small(ui, "RunApart does not read your account, so only you can see this.");
            ui.horizontal_wrapped(|ui| {
                if theme::primary(ui, true, &format!("In {}", profile.label)).clicked() {
                    self.actions.push_back(Action::Answer(id, SignIn::Confirmed));
                }
                if theme::secondary(ui, true, "In another window").clicked() {
                    self.actions.push_back(Action::Answer(id, SignIn::WrongWindow));
                }
            });
        });

        if self.guide.moved {
            ui.add_space(4.0);
            theme::note(
                ui,
                Note::Bad,
                if profile.route.kind() == RouteKind::Desktop {
                    "Setup stopped. This app sends sign-ins to the wrong window, so accounts could be mixed up. Check which account each window shows. RunApart will not open more copies of it until you run the check again."
                } else {
                    "That account is now signed in to the other window. Check it there and sign out if it does not belong. Then try again here, and paste any emailed link into this profile's address bar."
                },
            );
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let last = self.guide.at + 1 >= total;
            if theme::secondary(ui, true, if last { "Finish later" } else { "Skip for now" }).clicked() {
                self.actions.push_back(Action::GuideNext);
            }
            if !last && theme::quiet(ui, "Finish later").clicked() {
                self.actions.push_back(Action::Go(Page::Profiles));
            }
        });
    }
}
