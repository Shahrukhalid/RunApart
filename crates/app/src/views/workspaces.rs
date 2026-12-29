use eframe::egui::{self, Align, Layout, Margin, Role, TextEdit, Ui};
use egui_phosphor::regular as ph;
use runapart_core::engine::accepts_folder;
use runapart_core::model::{RouteKind, WorkspaceItem};

use crate::app::{Action, App, Page, count, name};
use crate::theme::{self};

impl App {
    pub(crate) fn workspaces_page(&mut self, ui: &mut Ui) {
        let Some(snap) = &self.snap else { return };
        let workspaces = snap.metadata.workspaces.clone();
        let any_profiles = snap.metadata.profiles.iter().any(|p| p.archived_at.is_none());
        ui.label(theme::text("Workspaces", theme::title()));
        theme::muted(ui, "Open the profiles for one client or project together.");
        for w in &workspaces {
            theme::sheet(ui).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(theme::text(&w.name, theme::strong()));
                        ui.horizontal(|ui| {
                            for item in &w.items {
                                if let Some(p) = self.profile(item.profile) {
                                    theme::mark(ui, p.color, p.icon, false, 24.0);
                                }
                            }
                            theme::small(ui, count(w.items.len(), "profile"));
                        });
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::icon_button(ui, ph::TRASH, &format!("Delete workspace {}", w.name)).clicked() {
                            self.actions.push_back(Action::DeleteWorkspace(w.id));
                        }
                        if theme::secondary(ui, true, "Edit").clicked() {
                            self.actions.push_back(Action::EditWorkspace(Some(w.id)));
                        }
                        if theme::secondary(ui, !w.items.is_empty(), "Open").clicked() {
                            self.actions.push_back(Action::PreviewWorkspace(w.id));
                        }
                    });
                });
            });
        }
        ui.add_space(4.0);
        if any_profiles {
            if theme::primary(ui, true, "New workspace").clicked() {
                self.actions.push_back(Action::EditWorkspace(None));
            }
        } else {
            ui.label("Create some profiles first, then group them here.");
            if theme::primary(ui, true, "Add profiles").clicked() {
                self.actions.push_back(Action::Go(Page::Add));
            }
        }
    }

    pub(crate) fn edit_workspace_page(&mut self, ui: &mut Ui) {
        let Some(snap) = &self.snap else { return };
        let profiles: Vec<_> = snap
            .metadata
            .profiles
            .iter()
            .filter(|p| p.archived_at.is_none() && p.route.kind() != RouteKind::Terminal)
            .map(|p| (p.clone(), snap.metadata.app_name(&p.app).to_owned()))
            .collect();
        if theme::quiet(ui, &format!("{}  Back", ph::ARROW_LEFT)).clicked() {
            self.actions.push_back(Action::Go(Page::Workspaces));
        }
        ui.label(theme::text(
            if self.workspace.id.is_some() { "Edit workspace" } else { "New workspace" },
            theme::title(),
        ));
        let label = ui.label("Name");
        ui.add(
            TextEdit::singleline(&mut self.workspace.name)
                .hint_text("Client A")
                .char_limit(40)
                .desired_width(280.0)
                .margin(Margin::symmetric(10, 7)),
        )
        .labelled_by(label.id);
        ui.add_space(6.0);
        ui.label(theme::text("Profiles to open together", egui::TextStyle::Heading));
        theme::sheet(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (profile, app) in &profiles {
                let position = self.workspace.items.iter().position(|i| i.profile == profile.id);
                ui.horizontal(|ui| {
                    let mut on = position.is_some();
                    let check = ui.checkbox(&mut on, "");
                    name(&check, Role::CheckBox, &format!("{app} {}", profile.label));
                    if check.changed() {
                        match position {
                            Some(i) => {
                                self.workspace.items.remove(i);
                            }
                            None => self.workspace.items.push(WorkspaceItem { profile: profile.id, folder: None }),
                        }
                    }
                    theme::mark(ui, profile.color, profile.icon, on, 26.0);
                    ui.label(theme::text(&profile.label, theme::strong()));
                    theme::small(ui, app);
                    let item = self.workspace.items.iter_mut().find(|i| i.profile == profile.id);
                    if let Some(item) = item.filter(|_| accepts_folder(&profile.route)) {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if item.folder.is_some() && theme::icon_button(ui, ph::X, "Remove project folder").clicked()
                            {
                                item.folder = None;
                            }
                            let text = item.folder.as_ref().map_or_else(
                                || "Choose project folder".to_owned(),
                                |f| f.file_name().unwrap_or(f.as_os_str()).to_string_lossy().into_owned(),
                            );
                            if theme::secondary(ui, true, &format!("{}  {text}", ph::FOLDER)).clicked() {
                                self.actions.push_back(Action::PickFolder(profile.id));
                            }
                        });
                    }
                });
            }
        });
        ui.add_space(4.0);
        let ready = !self.workspace.name.trim().is_empty() && !self.workspace.items.is_empty();
        if theme::primary(ui, ready, "Save workspace").clicked() {
            self.actions.push_back(Action::SaveWorkspace);
        }
    }
}
