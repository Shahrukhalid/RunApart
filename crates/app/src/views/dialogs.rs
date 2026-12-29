use eframe::egui::{self, Context, RichText, ScrollArea, Ui, vec2};
use egui_phosphor::regular as ph;
use runapart_core::adapter::{self, Gate};
use runapart_core::engine::{Opened, Readiness, human_size};
use runapart_core::model::Outcome;

use super::profiles::look;
use crate::app::{Action, App, CheckState, WorkspaceRun, route_words};
use crate::parts::{self, Tone, dialog, dialog_buttons};
use crate::theme::{self, palette, space};

impl App {
    pub(crate) fn dialogs(&mut self, ctx: &Context) {
        self.check_dialog(ctx);
        self.remove_dialog(ctx);
        self.workspace_dialog(ctx);
    }

    fn check_dialog(&mut self, ctx: &Context) {
        let Some(check) = &self.check else { return };
        let Some(adapter) = adapter::get(&check.adapter) else { return };
        let running = matches!(check.state, CheckState::Running(_));
        let next = check.open_after.and_then(|id| self.profile(id)).map(|p| p.label.clone());
        let updated = self.snap.as_ref().and_then(|s| match s.readiness.get(adapter.id) {
            Some(Readiness::NeedsCheck { previous }) => previous.clone(),
            _ => None,
        });
        let mut actions = Vec::new();
        let modal = dialog(ctx, "check").show(ctx, |ui| {
            ui.set_width(420.0_f32.min(ctx.content_rect().width() - 80.0));
            let title = if updated.is_some() { format!("{} was updated", adapter.name) } else { format!("Check {}", adapter.name) };
            ui.label(theme::text(title, egui::TextStyle::Heading).size(18.0));
            match &check.state {
                CheckState::Ask => {
                    if let Some(previous) = &updated {
                        ui.label(format!("Version {previous} passed the check. The new version has to pass it too before profiles open."));
                    }
                    if adapter.gate == Gate::BrowserCheck {
                        ui.label("RunApart opens two temporary browser windows with a test page from this computer, closes them and opens them again. This takes about 20 seconds.");
                    } else {
                        ui.label("RunApart opens two empty copies for about 40 seconds and closes them again. Do not sign in to them.");
                        parts::note(ui, Tone::Warn, &format!("Close every {} window first, so the check can see that your normal copy stays untouched.", adapter.name));
                    }
                    if let Some(next) = &next {
                        parts::small(ui, format!("{next} opens by itself when the check passes."));
                    }
                    dialog_buttons(ui, |ui| {
                        if parts::primary(ui, true, "Start check").clicked() {
                            actions.push(Action::StartCheck);
                        }
                        if parts::sized(ui, true, "Cancel", vec2(0.0, 36.0)).clicked() {
                            actions.push(Action::CloseCheck);
                        }
                    });
                }
                CheckState::Running(step) => {
                    ui.add_space(space::S);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(step);
                    });
                    parts::small(ui, "Leave the test windows alone. They close by themselves.");
                }
                CheckState::Done(evidence) => {
                    let pass = evidence.outcome == Outcome::Pass;
                    parts::note(ui, if pass { Tone::Good } else { Tone::Bad }, &evidence.detail);
                    if !pass {
                        parts::muted(ui, "RunApart will not open profiles this way.");
                    }
                    dialog_buttons(ui, |ui| {
                        if parts::primary(ui, true, "Done").clicked() {
                            actions.push(Action::CloseCheck);
                        }
                        if !pass && parts::sized(ui, true, "Check again", vec2(0.0, 36.0)).clicked() {
                            actions.push(Action::StartCheck);
                        }
                    });
                }
                CheckState::Stopped(why) => {
                    parts::note(ui, Tone::Warn, why);
                    dialog_buttons(ui, |ui| {
                        if parts::primary(ui, true, "Try again").clicked() {
                            actions.push(Action::StartCheck);
                        }
                        if parts::sized(ui, true, "Cancel", vec2(0.0, 36.0)).clicked() {
                            actions.push(Action::CloseCheck);
                        }
                    });
                }
            }
        });
        if modal.should_close() && !running {
            actions.push(Action::CloseCheck);
        }
        self.finish_dialog(actions);
    }

    fn remove_dialog(&mut self, ctx: &Context) {
        let Some(remove) = &self.remove else { return };
        let Some(profile) = self.profile(remove.id).cloned() else { return };
        let app = self.app_name(&profile);
        let bin = if ctx.os().is_mac() { "Trash" } else { "Recycle Bin" };
        let working = remove.working;
        let mut close = false;
        let mut actions = Vec::new();
        let modal = dialog(ctx, "remove").show(ctx, |ui| {
            ui.set_width(420.0_f32.min(ctx.content_rect().width() - 80.0));
            ui.horizontal(|ui| {
                parts::mark(ui, &look(&profile), 36.0);
                ui.add_space(space::XS);
                ui.label(theme::text(format!("Remove {app}, {}?", profile.label), egui::TextStyle::Heading).size(18.0));
            });
            ui.add_space(space::XS);
            let size = remove.bytes.map_or_else(|| "Its data".to_owned(), |b| format!("Its {} of data", human_size(b)));
            ui.label(format!("{size}, including the sign-in on this computer, moves to the {bin}."));
            parts::muted(
                ui,
                "Your account with the service, your project files and your original app are not affected.",
            );
            if let Some(why) = &remove.failed {
                parts::note(ui, Tone::Bad, why);
            }
            dialog_buttons(ui, |ui| {
                if remove.failed.is_some() {
                    if parts::primary(ui, !working, "Delete permanently").clicked() {
                        actions.push(Action::Remove { permanently: true });
                    }
                } else if parts::primary(ui, !working && remove.bytes.is_some(), &format!("Move to {bin}")).clicked() {
                    actions.push(Action::Remove { permanently: false });
                }
                close = parts::sized(ui, !working, "Keep profile", vec2(0.0, 36.0)).clicked();
                if working {
                    ui.spinner();
                }
            });
        });
        self.actions.extend(actions);
        if (close || modal.should_close()) && !working {
            self.remove = None;
        }
    }

    fn workspace_dialog(&mut self, ctx: &Context) {
        let Some(run) = &self.run else { return };
        let name = self
            .snap
            .as_ref()
            .and_then(|s| s.metadata.workspaces.iter().find(|w| w.id == run.id))
            .map_or_else(String::new, |w| w.name.clone());
        let mut actions = Vec::new();
        let modal = dialog(ctx, "workspace-run").show(ctx, |ui| {
            ui.set_width(480.0_f32.min(ctx.content_rect().width() - 80.0));
            let title = if run.finished { summary(run) } else { format!("Open {name}") };
            ui.label(theme::text(title, egui::TextStyle::Heading).size(18.0));
            let Some(preview) = &run.preview else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Looking at the profiles");
                });
                return;
            };
            ui.add_space(space::XS);
            ScrollArea::vertical().max_height(ctx.content_rect().height() * 0.5).show(ui, |ui| {
                for item in &preview.items {
                    workspace_line(ui, run, item);
                }
                if !run.started {
                    for warning in &preview.warnings {
                        parts::note(ui, Tone::Warn, warning);
                    }
                }
            });
            let ready = preview.items.iter().any(|i| i.problem.is_none() && !i.running);
            let retry = run.unresolved().len();
            dialog_buttons(ui, |ui| {
                if run.finished {
                    if parts::primary(ui, true, "Done").clicked() {
                        actions.push(Action::CloseWorkspaceRun);
                    }
                    if retry > 0
                        && parts::sized(
                            ui,
                            true,
                            &format!("Try {} again", parts::count(retry, "profile")),
                            vec2(0.0, 36.0),
                        )
                        .clicked()
                    {
                        actions.push(Action::RetryWorkspace);
                    }
                } else if !run.started {
                    if parts::primary(ui, ready, "Open workspace").clicked() {
                        actions.push(Action::RunWorkspace);
                    }
                    if parts::sized(ui, true, "Cancel", vec2(0.0, 36.0)).clicked() {
                        actions.push(Action::CloseWorkspaceRun);
                    }
                }
            });
        });
        if modal.should_close() && (!run.started || run.finished) {
            actions.push(Action::CloseWorkspaceRun);
        }
        self.finish_dialog(actions);
    }

    fn finish_dialog(&mut self, actions: Vec<Action>) {
        // Closing returns the keyboard to where it was: the selected row.
        if actions.iter().any(|a| matches!(a, Action::CloseCheck | Action::CloseWorkspaceRun)) {
            self.focus_row = true;
        }
        self.actions.extend(actions);
    }
}

fn summary(run: &WorkspaceRun) -> String {
    let opened = run.results.values().filter(|r| matches!(r, Ok(Opened::Started(_)))).count();
    let already = run.results.values().filter(|r| matches!(r, Ok(Opened::AlreadyOpen { .. }))).count();
    let failed = run.results.values().filter(|r| r.is_err()).count();
    let mut parts = Vec::new();
    if opened > 0 {
        parts.push(format!("{opened} opened"));
    }
    if already > 0 {
        parts.push(format!("{already} already open"));
    }
    if failed > 0 {
        parts.push(format!("{failed} {} review", if failed == 1 { "needs" } else { "need" }));
    }
    if parts.is_empty() { "Nothing was opened".to_owned() } else { parts.join(", ") }
}

fn workspace_line(ui: &mut Ui, run: &WorkspaceRun, item: &runapart_core::engine::PreviewItem) {
    let p = palette(ui);
    ui.horizontal(|ui| {
        parts::mark(ui, &look(&item.profile), 30.0);
        ui.add_space(space::XS);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.spacing_mut().interact_size.y = 17.0;
            let title = format!("{}, {}", item.app_name, item.profile.label);
            ui.add(egui::Label::new(theme::text(title, theme::identity())).truncate());
            let mut words = route_words(&item.app_name, &item.profile);
            if let Some(folder) = &item.folder {
                words = format!("{words}, in {}", folder.display());
            }
            parts::small(ui, words);
            let (glyph, tint, text) = match (run.results.get(&item.profile.id), run.started) {
                (Some(Ok(Opened::Started(_))), _) => (ph::CHECK_CIRCLE, p.success, "Opened".to_owned()),
                (Some(Ok(Opened::AlreadyOpen { .. })), _) => (ph::CHECK_CIRCLE, p.success, "Already open".to_owned()),
                (Some(Err(why)), _) => (ph::WARNING_OCTAGON, p.danger, why.clone()),
                (None, true) => (ph::CIRCLE_DASHED, p.muted, "Waiting".to_owned()),
                (None, false) => match (&item.problem, item.running) {
                    (Some(why), _) => (ph::WARNING, p.warning, why.clone()),
                    (None, true) => (ph::CHECK, p.muted, "Already open, stays as it is".to_owned()),
                    (None, false) => (ph::ARROW_RIGHT, p.muted, "Will open".to_owned()),
                },
            };
            ui.add(egui::Label::new(RichText::new(format!("{glyph} {text}")).small().color(tint)).wrap());
        });
    });
    ui.add_space(space::XS);
}
