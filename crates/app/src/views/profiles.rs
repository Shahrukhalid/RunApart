use eframe::egui::{self, Align, Layout, Margin, RichText, Sense, Stroke, Ui, vec2};
use egui_phosphor::regular as ph;
use runapart_core::engine::Readiness;
use runapart_core::model::{Profile, RouteKind, SignIn, date_text};
use runapart_core::process::RunState;

use crate::app::{Action, App, Page, Subject, count, route_text};
use crate::theme::{self, Note, palette};

impl App {
    pub(crate) fn profiles_page(&mut self, ui: &mut Ui) {
        let Some(snap) = &self.snap else { return };
        let query = self.query.trim().to_lowercase();
        let all: Vec<Profile> = snap.metadata.profiles.clone();
        let active: Vec<&Profile> = all.iter().filter(|p| p.archived_at.is_none()).collect();
        let archived: Vec<&Profile> = all.iter().filter(|p| p.archived_at.is_some()).collect();

        if active.is_empty() && query.is_empty() {
            self.empty_state(ui);
            self.archived_list(ui, &archived);
            return;
        }

        let mut groups: Vec<(String, Vec<&Profile>)> = Vec::new();
        for profile in &active {
            let app = snap.metadata.app_name(&profile.app).to_owned();
            let hit = query.is_empty()
                || profile.label.to_lowercase().contains(&query)
                || app.to_lowercase().contains(&query);
            if !hit {
                continue;
            }
            match groups.iter_mut().find(|(name, _)| *name == app) {
                Some((_, list)) => list.push(profile),
                None => groups.push((app, vec![profile])),
            }
        }
        for (app, list) in &groups {
            ui.add_space(4.0);
            ui.label(theme::text(app, egui::TextStyle::Heading));
            theme::sheet(ui).inner_margin(Margin::symmetric(6, 4)).show(ui, |ui| {
                for (i, profile) in list.iter().enumerate() {
                    if i > 0 {
                        let p = palette(ui);
                        let y = ui.cursor().top() - 2.0;
                        let x = ui.max_rect().x_range();
                        ui.painter().hline((x.min + 56.0)..=(x.max - 8.0), y, Stroke::new(1.0, p.line));
                    }
                    self.profile_row(ui, profile);
                }
            });
            if let Some(p) = list.iter().find(|p| p.route.kind() == RouteKind::Desktop) {
                let name = runapart_core::adapter::get(p.route.adapter()).map_or(app.as_str(), |a| a.name);
                theme::small(ui, format!("Your normal {name} is not in this list. Open it as you always do."));
            }
            ui.add_space(8.0);
        }
        if !query.is_empty() {
            self.search_results(ui, &query, groups.is_empty());
        } else {
            self.archived_list(ui, &archived);
        }
    }

    fn profile_row(&mut self, ui: &mut Ui, profile: &Profile) {
        let state = self.states.get(&profile.id).cloned().unwrap_or(RunState::Stopped);
        let open = matches!(state, RunState::Running(_));
        let opening = self.opening.contains(&profile.id);
        let selected = self.selected == Some(profile.id);
        let p = palette(ui);
        let ready = self.snap.as_ref().and_then(|s| s.readiness.get(profile.route.adapter())).cloned();

        egui::Frame::new()
            .fill(if selected { p.raised } else { egui::Color32::TRANSPARENT })
            .corner_radius(7)
            .inner_margin(Margin::symmetric(8, 9))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    theme::mark(ui, profile.color, profile.icon, open, 36.0);
                    ui.add_space(4.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.row_menu(ui, profile, open);
                        let label = &profile.label;
                        if opening {
                            ui.add_enabled(false, egui::Button::new("Opening").min_size(vec2(72.0, 32.0)));
                        } else if profile.route.kind() == RouteKind::Terminal {
                            if theme::secondary(ui, true, "Copy command").clicked() {
                                self.actions.push_back(Action::CopyCommand(profile.id));
                            }
                        } else if theme::secondary(
                            ui,
                            !matches!(state, RunState::Unknown(_)),
                            if open { "Show" } else { "Open" },
                        )
                        .on_hover_text(if open {
                            format!("Bring {label} to the front")
                        } else {
                            format!("Open {label}")
                        })
                        .clicked()
                        {
                            self.actions.push_back(Action::Open(profile.id));
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                let title = ui.add(
                                    egui::Label::new(theme::text(label, theme::strong()))
                                        .truncate()
                                        .selectable(false)
                                        .sense(Sense::click()),
                                );
                                if title.clicked() {
                                    self.actions.push_back(Action::Select((!selected).then_some(profile.id)));
                                }
                                let words = match &state {
                                    _ if opening => "Opening".to_owned(),
                                    RunState::Running(_) => "Open".to_owned(),
                                    RunState::Stopped if profile.route.kind() == RouteKind::Terminal => {
                                        "Not in use".to_owned()
                                    }
                                    RunState::Stopped => "Closed".to_owned(),
                                    RunState::Unknown(_) => "Can't tell if it is open".to_owned(),
                                };
                                ui.spacing_mut().interact_size.y = 17.0;
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    // Each fact moves to the next line as a whole.
                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                    let tint = if open { p.good } else { p.muted };
                                    ui.label(RichText::new(words).small().color(tint));
                                    theme::small(ui, route_text(profile));
                                    let (glyph, text, tint) = verification(ready.as_ref(), profile, p);
                                    ui.label(RichText::new(format!("{glyph} {text}")).small().color(tint));
                                });
                            });
                        });
                    });
                });
            });
    }

    fn row_menu(&mut self, ui: &mut Ui, profile: &Profile, open: bool) {
        let button = egui::Button::new(RichText::new(ph::DOTS_THREE).size(19.0))
            .fill(egui::Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .min_size(vec2(32.0, 32.0));
        let (response, _) = egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
            ui.set_min_width(190.0);
            let mut item = |ui: &mut Ui, enabled: bool, text: &str, action: Action| {
                let row = theme::row_button(theme::text(text, egui::TextStyle::Body), "", 30.0, ui.available_width());
                if ui.add_enabled(enabled, row.fill(egui::Color32::TRANSPARENT)).clicked() {
                    self.actions.push_back(action);
                    ui.close();
                }
            };
            item(ui, true, "What stays separate?", Action::Select(Some(profile.id)));
            item(ui, true, "Rename and style", Action::Edit(profile.id));
            if profile.route.kind() != RouteKind::Terminal {
                item(ui, true, "Sign-in help", Action::Guide(vec![profile.id]));
                item(
                    ui,
                    profile.shortcut.as_ref().is_none_or(|p| !p.exists()),
                    "Create shortcut",
                    Action::Shortcut(profile.id),
                );
            }
            ui.separator();
            item(ui, !open, if open { "Archive (close it first)" } else { "Archive" }, Action::Archive(profile.id));
        });
        crate::app::name(&response, egui::Role::Button, &format!("More actions for {}", profile.label));
    }

    fn empty_state(&mut self, ui: &mut Ui) {
        let p = palette(ui);
        let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
        ui.add_space(12.0);
        ui.label(theme::text("Keep every account open", theme::title()));
        theme::muted(ui, "Give each account its own named profile. Your existing apps and sign-ins stay as they are.");
        ui.add_space(8.0);
        egui::Frame::new()
            .fill(if hovering { p.focus.gamma_multiply(0.14) } else { p.surface })
            .stroke(Stroke::new(if hovering { 2.0 } else { 1.0 }, if hovering { p.focus } else { p.line }))
            .corner_radius(12)
            .inner_margin(Margin::symmetric(24, 26))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    // The idea in one picture: the same window three times, clearly apart.
                    use runapart_core::model::{ProfileColor as C, ProfileIcon as I};
                    for (c, i, open) in
                        [(C::Blue, I::Person, true), (C::Green, I::Briefcase, true), (C::Amber, I::Handshake, false)]
                    {
                        theme::mark(ui, c, i, open, 44.0);
                    }
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.label(theme::text("Drop an app here", theme::strong()));
                        theme::muted(ui, "RunApart shows what it is before anything is created.");
                    });
                });
                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| {
                    if theme::primary(ui, true, "Choose installed app").clicked() {
                        self.actions.push_back(Action::Go(Page::Add));
                    }
                    if theme::secondary(ui, true, "Add website").clicked() {
                        self.actions.push_back(Action::AddWebsite);
                    }
                });
            });
        if self.looking {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Looking at the app");
            });
        }
    }

    fn search_results(&mut self, ui: &mut Ui, query: &str, none_yet: bool) {
        let hits: Vec<_> = runapart_core::catalog::Catalog::built_in().search(query).into_iter().take(6).collect();
        ui.add_space(4.0);
        if hits.is_empty() {
            if none_yet {
                theme::muted(ui, format!("Nothing is called “{query}”. If it is a website, add its address."));
                if theme::secondary(ui, true, "Add website").clicked() {
                    self.actions.push_back(Action::AddWebsite);
                }
            }
            return;
        }
        ui.label(theme::text("Add from the catalog", egui::TextStyle::Heading));
        for entry in hits {
            self.catalog_row(ui, entry);
        }
    }

    pub(crate) fn catalog_row(&mut self, ui: &mut Ui, entry: &'static runapart_core::catalog::Entry) {
        use runapart_core::catalog::{REVIEWED_WEB, Surface};
        let web = entry.surface == Surface::Web;
        let reviewed = REVIEWED_WEB.contains(&entry.id.as_str());
        egui::Frame::new().inner_margin(Margin::symmetric(0, 6)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if web && !reviewed { "Review address" } else { "Choose" };
                    let button = theme::secondary(ui, true, label);
                    crate::app::name(
                        &button,
                        egui::Role::Button,
                        &format!("{label}: {} {}", entry.name, entry.surface.label()),
                    );
                    if button.clicked() {
                        if web && !reviewed {
                            self.actions.push_back(Action::Go(Page::Add));
                            self.actions.push_back(Action::Say(
                                Note::Info,
                                format!("Check that this is the address you use for {}, then continue.", entry.name),
                            ));
                            self.pending_address(entry);
                        } else {
                            self.actions.push_back(Action::Choose(Subject::Record(entry)));
                        }
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.horizontal(|ui| {
                                ui.label(theme::text(&entry.name, theme::strong()));
                                theme::small(ui, entry.surface.label());
                            });
                            let text = runapart_core::adapter::get(&entry.id)
                                .filter(|_| !web)
                                .and_then(|a| self.snap.as_ref()?.readiness.get(a.id))
                                .map_or_else(|| entry.review.summary().to_owned(), Readiness::summary);
                            ui.add(egui::Label::new(RichText::new(text).small().color(palette(ui).muted)).wrap());
                        });
                    });
                });
            });
        });
        ui.separator();
    }

    fn archived_list(&mut self, ui: &mut Ui, archived: &[&Profile]) {
        if archived.is_empty() {
            return;
        }
        ui.add_space(8.0);
        let glyph = if self.show_archived { ph::CARET_DOWN } else { ph::CARET_RIGHT };
        if theme::quiet(ui, &format!("{glyph}  {}", count(archived.len(), "archived profile"))).clicked() {
            self.show_archived = !self.show_archived;
        }
        if !self.show_archived {
            return;
        }
        theme::sheet(ui).inner_margin(Margin::symmetric(14, 8)).show(ui, |ui| {
            for profile in archived {
                ui.horizontal(|ui| {
                    theme::mark(ui, profile.color, profile.icon, false, 28.0);
                    ui.label(theme::text(&profile.label, theme::strong()));
                    if let Some(snap) = &self.snap {
                        theme::small(ui, snap.metadata.app_name(&profile.app));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::secondary(ui, true, "Remove").clicked() {
                            self.actions.push_back(Action::AskRemove(profile.id));
                        }
                        if theme::secondary(ui, true, "Restore").clicked() {
                            self.actions.push_back(Action::Restore(profile.id));
                        }
                    });
                });
            }
        });
    }
}

/// The short trust line on a row: what is known, never more than was tested.
fn verification(
    ready: Option<&Readiness>,
    profile: &Profile,
    p: theme::Palette,
) -> (&'static str, String, egui::Color32) {
    if profile.sign_in == SignIn::WrongWindow {
        return (ph::WARNING, "A sign-in arrived in another window".into(), p.warn);
    }
    match ready {
        Some(Readiness::Ready(e)) if profile.route.kind() == RouteKind::Desktop => {
            (ph::CHECK, format!("Storage checked {}, sign-in not tested", date_text(e.at)), p.muted)
        }
        Some(Readiness::Ready(e)) => (ph::CHECK, format!("Checked {}", date_text(e.at)), p.muted),
        Some(Readiness::NeedsCheck { previous: Some(_) }) => {
            (ph::ARROWS_CLOCKWISE, "Updated, needs a new check".into(), p.warn)
        }
        Some(Readiness::NeedsCheck { previous: None }) => (ph::CIRCLE_DASHED, "Not checked yet".into(), p.muted),
        Some(Readiness::Documented) => (ph::INFO, "Sign-in not tested".into(), p.muted),
        Some(Readiness::Failed(_)) => (ph::PROHIBIT, "The check failed".into(), p.bad),
        Some(Readiness::Held(_)) => (ph::PROHIBIT, "Not available".into(), p.bad),
        Some(Readiness::NotInstalled) | None => (ph::PROHIBIT, "App not found".into(), p.bad),
    }
}
