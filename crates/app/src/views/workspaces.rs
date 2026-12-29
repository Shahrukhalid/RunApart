use eframe::egui::{self, Align, Frame, Layout, Margin, RichText, Role, Sense, TextEdit, Ui, vec2};
use egui_phosphor::regular as ph;
use runapart_core::engine::accepts_folder;
use runapart_core::model::{Profile, RouteKind, WorkspaceItem};

use super::profiles::look;
use crate::app::{Action, AddFilter, App, Page, route_words};
use crate::parts::{self, Tone, count};
use crate::theme::{self, palette, space};

impl App {
    pub(crate) fn workspaces_page(&mut self, ui: &mut Ui) {
        let Some(snap) = &self.snap else { return };
        let workspaces = snap.metadata.workspaces.clone();
        let any_profiles = snap.metadata.profiles.iter().any(|p| p.archived_at.is_none());
        let p = palette(ui);
        if workspaces.is_empty() {
            ui.add_space(72.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(ph::SQUARES_FOUR).size(36.0).color(p.muted));
                ui.add_space(space::S);
                parts::heading(ui, "Open everything for one client together");
                parts::muted(
                    ui,
                    "A workspace is a set of profiles, such as Claude for a client and the matching editor.",
                );
                ui.add_space(space::L);
                if any_profiles {
                    if parts::primary(ui, true, "New workspace").clicked() {
                        self.actions.push_back(Action::EditWorkspace(None));
                    }
                } else if parts::primary(ui, true, "Add your first profiles").clicked() {
                    self.actions.push_back(Action::Add(AddFilter::All));
                }
            });
            return;
        }
        parts::muted(ui, "Open the profiles for one client or project together.");
        ui.add_space(space::S);
        for w in &workspaces {
            Frame::new().inner_margin(Margin::symmetric(0, 10)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let more = parts::icon_button(ui, ph::DOTS_THREE, &format!("More for workspace {}", w.name));
                        egui::Popup::menu(&more).show(|ui| {
                            ui.set_width(272.0);
                            if parts::menu_item(ui, true, ph::PENCIL_SIMPLE, "Edit", false).clicked() {
                                self.actions.push_back(Action::EditWorkspace(Some(w.id)));
                                ui.close();
                            }
                            if parts::menu_item(ui, true, ph::TRASH, "Delete workspace, keep profiles", true).clicked()
                            {
                                self.actions.push_back(Action::DeleteWorkspace(w.id));
                                ui.close();
                            }
                        });
                        let open = parts::sized(ui, !w.items.is_empty(), "Open…", vec2(96.0, 32.0));
                        parts::name(&open, Role::Button, &format!("Open workspace {}", w.name));
                        if open.clicked() {
                            self.actions.push_back(Action::PreviewWorkspace(w.id));
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                ui.label(theme::text(&w.name, theme::identity()));
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().interact_size.y = 20.0;
                                    for item in &w.items {
                                        if let Some(profile) = self.profile(item.profile).cloned() {
                                            parts::mark(ui, &look(&profile), 20.0);
                                            let words = format!("{}, {}", self.app_name(&profile), profile.label);
                                            ui.add(
                                                egui::Label::new(RichText::new(words).small().color(p.muted)).extend(),
                                            );
                                            ui.add_space(space::XS);
                                        }
                                    }
                                });
                            });
                        });
                    });
                });
            });
            parts::divider(ui);
        }
    }

    pub(crate) fn edit_workspace_page(&mut self, ui: &mut Ui) {
        let Some(snap) = &self.snap else { return };
        let profiles: Vec<Profile> = snap
            .metadata
            .profiles
            .iter()
            .filter(|p| p.archived_at.is_none() && p.route.kind() != RouteKind::Terminal)
            .cloned()
            .collect();
        let p = palette(ui);
        let label = ui.label(theme::text("Name", theme::strong()));
        let font = theme::field_font(&self.workspace.name);
        ui.add(
            TextEdit::singleline(&mut self.workspace.name)
                .font(font)
                .hint_text(RichText::new("Client A").color(p.muted))
                .char_limit(40)
                .desired_width(320.0)
                .margin(Margin::symmetric(10, 8)),
        )
        .labelled_by(label.id);
        ui.add_space(space::L);
        parts::heading(ui, "Profiles");
        ui.spacing_mut().item_spacing.y = 2.0;
        for profile in &profiles {
            let app = self.app_name(profile);
            let position = self.workspace.items.iter().position(|i| i.profile == profile.id);
            let on = position.is_some();
            let words = route_words(&app, profile);
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
            if on || response.hovered() {
                ui.painter().rect_filled(rect, 10, if on { p.selected } else { p.hover });
            }
            parts::ring(ui, &response, 10);
            response.widget_info(|| {
                egui::WidgetInfo::selected(Role::CheckBox, true, on, format!("{app}, {}, {words}", profile.label))
            });
            if response.clicked() {
                match position {
                    Some(i) => {
                        self.workspace.items.remove(i);
                    }
                    None => self.workspace.items.push(WorkspaceItem { profile: profile.id, folder: None }),
                }
            }
            parts::inside(ui, rect.shrink2(vec2(12.0, 0.0)), Layout::left_to_right(Align::Center), |ui| {
                let (tick, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                let edge = egui::Stroke::new(1.5, if on { p.accent } else { p.control });
                ui.painter().rect(tick, 6, if on { p.accent } else { p.panel }, edge, egui::StrokeKind::Inside);
                if on {
                    let font = theme::font(14.0, egui::FontFamily::Proportional);
                    ui.painter().text(tick.center(), egui::Align2::CENTER_CENTER, ph::CHECK, font, p.on_accent);
                }
                parts::mark(ui, &look(profile), 30.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let item = self.workspace.items.iter_mut().find(|i| i.profile == profile.id);
                    if let Some(item) = item.filter(|_| accepts_folder(&profile.route)) {
                        if item.folder.is_some()
                            && parts::icon_button(ui, ph::X, &format!("No project folder for {}", profile.label))
                                .clicked()
                        {
                            item.folder = None;
                        }
                        let text = item.folder.as_ref().map_or_else(
                            || "Project folder…".to_owned(),
                            |f| f.file_name().unwrap_or(f.as_os_str()).to_string_lossy().into_owned(),
                        );
                        if parts::secondary(ui, true, &format!("{}  {text}", ph::FOLDER_SIMPLE)).clicked() {
                            self.actions.push_back(Action::PickFolder(profile.id));
                        }
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.vertical(|ui| {
                            ui.add_space(9.0);
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.spacing_mut().interact_size.y = 17.0;
                            ui.add(egui::Label::new(theme::text(&profile.label, theme::identity())).truncate());
                            ui.add(egui::Label::new(RichText::new(words).small().color(p.muted)).truncate());
                        });
                    });
                });
            });
        }
        let folders: Vec<_> = self.workspace.items.iter().filter_map(|i| i.folder.clone()).collect();
        let same =
            folders.iter().enumerate().any(|(i, a)| folders[..i].iter().any(|b| a.starts_with(b) || b.starts_with(a)));
        if same {
            ui.add_space(space::S);
            parts::note(
                ui,
                Tone::Warn,
                "Two profiles open the same project files. If both change them, they can overwrite each other. Use a separate copy of the project for each.",
            );
        }
    }

    pub(crate) fn workspace_footer(&mut self, ui: &mut Ui) {
        let ready = !self.workspace.name.trim().is_empty() && !self.workspace.items.is_empty();
        if parts::primary(ui, ready, "Save workspace").clicked() {
            self.actions.push_back(Action::SaveWorkspace);
        }
        if parts::sized(ui, true, "Cancel", vec2(0.0, 36.0)).clicked() {
            self.actions.push_back(Action::Go(Page::Workspaces));
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            if ui.available_width() > 160.0 {
                parts::small(ui, format!("{} selected", count(self.workspace.items.len(), "profile")));
            }
        });
    }
}
