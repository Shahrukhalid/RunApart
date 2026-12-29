use eframe::egui::{self, Context, Id, Modal, Ui};
use runapart_core::adapter::{self, Gate};
use runapart_core::engine::human_size;
use runapart_core::model::Outcome;

use crate::app::{Action, App, CheckState};
use crate::theme::{self, Note};

impl App {
    pub(crate) fn dialogs(&mut self, ctx: &Context) {
        self.check_dialog(ctx);
        self.edit_dialog(ctx);
        self.remove_dialog(ctx);
        self.workspace_dialog(ctx);
    }

    fn check_dialog(&mut self, ctx: &Context) {
        let Some(check) = &self.check else { return };
        let Some(adapter) = adapter::get(&check.adapter) else {
            return;
        };
        let running = matches!(check.state, CheckState::Running(_));
        let modal = modal(ctx, Id::unique("check")).show(ctx, |ui| {
            ui.set_width(430.0);
            ui.label(theme::text(format!("Check {}", adapter.name), theme::title()));
            match &check.state {
                CheckState::Ask => {
                    if adapter.gate == Gate::BrowserCheck {
                        ui.label("RunApart opens two temporary browser windows with a local test page, closes them and opens them again. It takes about 20 seconds. The test page is on this computer.");
                    } else {
                        ui.label(format!(
                            "RunApart opens two empty copies of {} for about 40 seconds and closes them again. Do not sign in to them.",
                            adapter.name
                        ));
                        theme::note(ui, Note::Warn, &format!("Close every {} window first. The check watches your normal data folder to make sure it stays untouched.", adapter.name));
                    }
                    theme::small(ui, "The result counts for this exact version. After an update, the check runs again.");
                    buttons(ui, |ui| {
                        if theme::primary(ui, true, "Start check").clicked() {
                            self.actions.push_back(Action::StartCheck);
                        }
                        if theme::secondary(ui, true, "Cancel").clicked() {
                            self.actions.push_back(Action::CloseCheck);
                        }
                    });
                }
                CheckState::Running(step) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(step);
                    });
                    theme::small(ui, "Leave the test windows alone. They close by themselves.");
                }
                CheckState::Done(evidence) => {
                    let pass = evidence.outcome == Outcome::Pass;
                    theme::note(ui, if pass { Note::Good } else { Note::Bad }, &evidence.detail);
                    if !pass {
                        ui.label("RunApart will not open profiles this way. Nothing in your normal app was changed by RunApart.");
                    }
                    buttons(ui, |ui| {
                        if theme::primary(ui, true, "Done").clicked() {
                            self.actions.push_back(Action::CloseCheck);
                        }
                        if !pass && theme::secondary(ui, true, "Check again").clicked() {
                            self.actions.push_back(Action::StartCheck);
                        }
                    });
                }
                CheckState::Stopped(why) => {
                    theme::note(ui, Note::Warn, why);
                    buttons(ui, |ui| {
                        if theme::primary(ui, true, "Try again").clicked() {
                            self.actions.push_back(Action::StartCheck);
                        }
                        if theme::secondary(ui, true, "Cancel").clicked() {
                            self.actions.push_back(Action::CloseCheck);
                        }
                    });
                }
            }
        });
        if modal.should_close() && !running {
            self.actions.push_back(Action::CloseCheck);
        }
    }

    fn edit_dialog(&mut self, ctx: &Context) {
        let Some(edit) = &mut self.edit else { return };
        let mut close = false;
        let modal = modal(ctx, Id::unique("edit")).show(ctx, |ui| {
            ui.set_width(500.0);
            ui.label(theme::text("Rename and style", theme::title()));
            super::review::draft_editor(ui, &mut edit.draft, 0);
            theme::small(ui, "An open window keeps its old name until you open it again.");
            let ok = !edit.draft.label.trim().is_empty();
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter)) && ok;
            buttons(ui, |ui| {
                if theme::primary(ui, ok, "Save").clicked() || enter {
                    self.actions.push_back(Action::SaveEdit);
                }
                close = theme::secondary(ui, true, "Cancel").clicked();
            });
        });
        if close || modal.should_close() {
            self.edit = None;
        }
    }

    fn remove_dialog(&mut self, ctx: &Context) {
        let Some(remove) = &self.remove else { return };
        let label = self.profile(remove.id).map_or_else(|| "this profile".to_owned(), |p| p.label.clone());
        let bin = if cfg!(target_os = "macos") { "Trash" } else { "Recycle Bin" };
        let working = remove.working;
        let mut close = false;
        let modal = modal(ctx, Id::unique("remove")).show(ctx, |ui| {
            ui.set_width(430.0);
            ui.label(theme::text(format!("Remove {label}?"), theme::title()));
            let size = remove.bytes.map_or_else(|| "Its data".to_owned(), |b| format!("Its {} of data", human_size(b)));
            ui.label(format!("{size}, including the sign-in on this computer, moves to the {bin}. Your account with the service and your project files are not affected."));
            if let Some(why) = &remove.failed {
                theme::note(ui, Note::Bad, why);
            }
            buttons(ui, |ui| {
                if remove.failed.is_some() {
                    if theme::primary(ui, !working, "Delete permanently").clicked() {
                        self.actions.push_back(Action::Remove { permanently: true });
                    }
                } else if theme::primary(ui, !working && remove.bytes.is_some(), &format!("Move to {bin}")).clicked() {
                    self.actions.push_back(Action::Remove { permanently: false });
                }
                close = theme::secondary(ui, !working, "Keep profile").clicked();
                if working {
                    ui.spinner();
                }
            });
        });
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
        let modal = modal(ctx, Id::unique("workspace-run")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(theme::text(format!("Open {name}"), theme::title()));
            let Some(preview) = &run.preview else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Looking at the profiles");
                });
                return;
            };
            if run.started {
                for (kind, line) in &run.lines {
                    theme::note(ui, *kind, line);
                }
                if !run.finished {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Opening one after another");
                    });
                    return;
                }
                buttons(ui, |ui| {
                    if theme::primary(ui, true, "Done").clicked() {
                        self.actions.push_back(Action::CloseWorkspaceRun);
                    }
                });
                return;
            }
            for item in &preview.items {
                ui.horizontal(|ui| {
                    theme::mark(ui, item.profile.color, item.profile.icon, item.running, 28.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(theme::text(format!("{} {}", item.app_name, item.profile.label), theme::strong()));
                        if let Some(folder) = &item.folder {
                            theme::small(ui, folder.display().to_string());
                        }
                        theme::small(
                            ui,
                            item.problem.clone().unwrap_or_else(|| {
                                if item.running { "Already open".into() } else { "Will open".into() }
                            }),
                        );
                    });
                });
            }
            for warning in &preview.warnings {
                theme::note(ui, Note::Warn, warning);
            }
            let any = preview.items.iter().any(|i| i.problem.is_none());
            buttons(ui, |ui| {
                if theme::primary(ui, any, "Open workspace").clicked() {
                    self.actions.push_back(Action::RunWorkspace);
                }
                if theme::secondary(ui, true, "Cancel").clicked() {
                    self.actions.push_back(Action::CloseWorkspaceRun);
                }
            });
        });
        if modal.should_close() && (!run.started || run.finished) {
            self.actions.push_back(Action::CloseWorkspaceRun);
        }
    }
}

fn modal(ctx: &Context, id: Id) -> Modal {
    let p = theme::palette_of(ctx);
    let frame =
        egui::Frame::new().fill(p.surface).stroke(egui::Stroke::new(1.0, p.line)).corner_radius(12).inner_margin(22);
    Modal::new(id).frame(frame)
}

fn buttons(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(8.0);
    ui.horizontal(add);
}
