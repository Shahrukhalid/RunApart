use eframe::egui::{self, Frame, Margin, Panel, RichText, ScrollArea, Stroke, Ui};
use egui_phosphor::regular as ph;
use runapart_core::adapter::{self, AREAS, Adapter, Boundary};
use runapart_core::engine::Readiness;
use runapart_core::model::{Route, RouteKind, SignIn, date_text};
use runapart_core::process::RunState;

use crate::app::{Action, App, Page, checkable, route_text};
use crate::theme::{self, Note, palette};

impl App {
    pub(crate) fn details_panel(&mut self, ui: &mut Ui) {
        let Some(id) = self.selected.filter(|_| self.page == Page::Profiles) else {
            return;
        };
        if self.profile(id).is_none() {
            return;
        }
        let p = palette(ui);
        let width = 340.0_f32.min(ui.available_width() * 0.55);
        Panel::right("details")
            .exact_size(width)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.surface).stroke(Stroke::new(1.0, p.line)).inner_margin(Margin::same(16)))
            .show(ui, |ui| {
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.details(ui, id));
            });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) && self.check.is_none() && self.edit.is_none() {
            self.actions.push_back(Action::Select(None));
        }
    }

    fn details(&mut self, ui: &mut Ui, id: uuid::Uuid) {
        let Some(profile) = self.profile(id).cloned() else {
            return;
        };
        ui.horizontal(|ui| {
            theme::mark(
                ui,
                profile.color,
                profile.icon,
                matches!(self.states.get(&id), Some(RunState::Running(_))),
                32.0,
            );
            ui.label(theme::text(&profile.label, egui::TextStyle::Heading));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::icon_button(ui, ph::X, "Close details").clicked() {
                    self.actions.push_back(Action::Select(None));
                }
            });
        });
        theme::muted(ui, route_text(&profile));
        if let Route::Web { url, .. } = &profile.route {
            theme::small(ui, url.trim_start_matches("https://").trim_end_matches('/'));
        }
        if let Some(at) = profile.last_opened {
            theme::small(ui, format!("Last opened {}", date_text(at)));
        }
        match profile.sign_in {
            SignIn::Confirmed => theme::small(ui, "You confirmed the sign-in for this profile."),
            SignIn::NotConfirmed => theme::small(ui, "Sign-in not confirmed yet."),
            SignIn::WrongWindow => theme::small(ui, "You reported a sign-in that arrived in another window."),
        };
        if let Some(RunState::Unknown(why)) = self.states.get(&id) {
            theme::note(ui, Note::Warn, why);
        }
        let Some(adapter) = adapter::get(profile.route.adapter()) else {
            theme::note(
                ui,
                Note::Bad,
                "This profile uses a launch method that this version of RunApart does not have.",
            );
            return;
        };

        ui.add_space(8.0);
        ui.label(theme::text("What stays separate?", egui::TextStyle::Heading));
        boundaries(ui, adapter);

        ui.add_space(8.0);
        ui.label(theme::text("Evidence", egui::TextStyle::Heading));
        self.evidence(ui, adapter);

        ui.add_space(8.0);
        ui.label(theme::text("Troubleshoot", egui::TextStyle::Heading));
        theme::muted(
            ui,
            match adapter.route {
                RouteKind::Terminal => {
                    "If the wrong account appears, sign out in the tool while this profile is in use, then sign in again."
                }
                RouteKind::Web => {
                    "If the wrong account appears, sign out inside this profile's window. Other profiles stay signed in."
                }
                RouteKind::Desktop => {
                    "If the wrong account appears, close every window of the app, then open only this profile and sign in again."
                }
            },
        );
        ui.horizontal_wrapped(|ui| {
            if adapter.route != RouteKind::Terminal && theme::secondary(ui, true, "Sign-in help").clicked() {
                self.actions.push_back(Action::Guide(vec![id]));
            }
            if theme::secondary(ui, true, "Copy support summary").clicked() {
                self.actions.push_back(Action::CopyReport);
            }
        });
    }

    fn evidence(&mut self, ui: &mut Ui, adapter: &'static Adapter) {
        let state = self.snap.as_ref().and_then(|s| s.readiness.get(adapter.id)).cloned();
        match &state {
            Some(Readiness::Ready(e) | Readiness::Failed(e)) => {
                let kind = if matches!(state, Some(Readiness::Ready(_))) { Note::Good } else { Note::Bad };
                theme::note(ui, kind, &format!("{}: {}", e.outcome.label(), e.detail));
                theme::small(
                    ui,
                    format!(
                        "{} on version {}, {} {}, {}",
                        e.method.label(),
                        e.app_version,
                        e.os,
                        e.arch,
                        date_text(e.at)
                    ),
                );
            }
            Some(other) => {
                theme::muted(ui, other.summary());
            }
            None => {}
        }
        ui.horizontal_wrapped(|ui| {
            if checkable(adapter.id) && theme::secondary(ui, true, "Run the check").clicked() {
                self.actions.push_back(Action::AskCheck { adapter: adapter.id.to_owned(), open_after: None });
            }
            ui.hyperlink_to("Source", adapter.source).on_hover_text(adapter.source);
        });
    }
}

pub(crate) fn boundaries(ui: &mut Ui, adapter: &Adapter) {
    ui.scope(|ui| boundary_list(ui, adapter));
}

fn boundary_list(ui: &mut Ui, adapter: &Adapter) {
    let p = palette(ui);
    for (area, (boundary, why)) in AREAS.iter().zip(adapter.boundaries) {
        let (glyph, tint) = match boundary {
            Boundary::Separate => (ph::ARROWS_SPLIT, p.good),
            Boundary::Shared => (ph::ARROWS_MERGE, p.warn),
            Boundary::Unknown => (ph::QUESTION, p.muted),
            Boundary::NotApplicable => (ph::MINUS, p.muted),
        };
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.spacing_mut().interact_size.y = 18.0;
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new(glyph).size(15.0).color(tint));
            ui.label(theme::text(*area, egui::TextStyle::Button));
            ui.label(RichText::new(boundary.label()).color(tint));
        });
        ui.horizontal(|ui| {
            ui.add_space(21.0);
            ui.vertical(|ui| theme::small(ui, why));
        });
    }
}
