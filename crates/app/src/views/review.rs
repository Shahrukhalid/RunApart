use eframe::egui::{self, Margin, Role, TextEdit, Ui, vec2};
use egui_phosphor::regular as ph;
use runapart_core::catalog::Surface;
use runapart_core::engine::{Draft, MAX_BATCH};
use runapart_core::model::{Packaging, ProfileColor, ProfileIcon, RouteKind};

use crate::app::{Action, App, Page, Subject, count, name};
use crate::theme::{self, Note};

/// Above this many, ask once more: each open profile is a whole browser or app.
const MANY: usize = 6;

impl App {
    pub(crate) fn review_page(&mut self, ui: &mut Ui) {
        let Some(review) = &self.review else {
            self.actions.push_back(Action::Go(Page::Add));
            return;
        };
        if theme::quiet(ui, &format!("{}  Back", ph::ARROW_LEFT)).clicked() {
            self.actions.push_back(Action::Go(Page::Add));
        }
        let routes = self.routes(&review.subject);
        identity(ui, &review.subject);

        ui.add_space(8.0);
        ui.label(theme::text("How should it open?", egui::TextStyle::Heading));
        let mut chosen = review.route;
        for (i, route) in routes.iter().enumerate() {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.spacing_mut().interact_size.y = 24.0;
                let radio = ui.add_enabled(
                    route.available,
                    egui::RadioButton::new(chosen == i && route.available, theme::text(&route.title, theme::strong())),
                );
                name(&radio, Role::RadioButton, &format!("{}, {}", route.kind.label(), route.title));
                if radio.clicked() {
                    chosen = i;
                }
                // Outside the disabled part, so the reason stays readable.
                ui.horizontal_top(|ui| {
                    ui.add_space(22.0);
                    ui.vertical(|ui| theme::small(ui, &route.detail));
                });
            });
            ui.add_space(4.0);
        }
        let picked = routes.get(chosen).filter(|r| r.available);
        if picked.is_none() {
            ui.add_space(4.0);
            theme::note(
                ui,
                Note::Info,
                "This cannot be opened with separate accounts here. If it has a website, add its address instead.",
            );
            if theme::secondary(ui, true, "Add website").clicked() {
                self.actions.push_back(Action::AddWebsite);
            }
            return;
        }
        let kind = picked.map(|r| r.kind);

        let Some(review) = &mut self.review else {
            return;
        };
        review.route = chosen;
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(theme::text("Profiles", egui::TextStyle::Heading));
            ui.add_space(8.0);
            let n = review.drafts.len();
            let less = ui.add_enabled(n > 1, egui::Button::new(ph::MINUS).min_size(vec2(32.0, 32.0)));
            name(&less, Role::Button, "One profile fewer");
            if less.clicked() {
                review.drafts.pop();
            }
            ui.label(theme::text(n.to_string(), theme::strong()));
            let more = ui.add_enabled(n < MAX_BATCH, egui::Button::new(ph::PLUS).min_size(vec2(32.0, 32.0)));
            name(&more, Role::Button, "One profile more");
            if more.clicked() {
                review.drafts.extend(Draft::suggestions(n + 1).pop());
            }
        });
        theme::sheet(ui).show(ui, |ui| {
            for (i, draft) in review.drafts.iter_mut().enumerate() {
                draft_editor(ui, draft, i);
            }
        });

        let n = review.drafts.len();
        if n > MANY {
            ui.checkbox(
                &mut review.many_ok,
                format!("Create {n} profiles. Opening them all together needs a lot of memory."),
            );
        }
        let names: Vec<String> = review.drafts.iter().map(|d| d.label.trim().to_lowercase()).collect();
        let problem = if names.iter().any(String::is_empty) {
            Some("Give every profile a name.")
        } else if names.iter().enumerate().any(|(i, n)| names[..i].contains(n)) {
            Some("Two profiles have the same name.")
        } else {
            None
        };
        if let Some(problem) = problem {
            theme::note(ui, Note::Warn, problem);
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let ready = problem.is_none() && !review.creating && (n <= MANY || review.many_ok);
            let label = if n == 1 { "Create profile" } else { "Create profiles" };
            if theme::primary(ui, ready, label).clicked() {
                self.actions.push_back(Action::Create);
            }
            theme::muted(
                ui,
                match kind {
                    Some(RouteKind::Terminal) => {
                        format!("{} with empty folders. You start the tool yourself.", count(n, "profile"))
                    }
                    _ => format!("{} with empty storage. Nothing opens yet.", count(n, "profile")),
                },
            );
        });
    }
}

fn identity(ui: &mut Ui, subject: &Subject) {
    let row = |ui: &mut Ui, name: &str, value: &str| {
        theme::muted(ui, name);
        ui.add(egui::Label::new(value).wrap());
        ui.end_row();
    };
    match subject {
        Subject::App(found) => {
            ui.label(theme::text(&found.app.name, theme::title()));
            egui::Grid::new("identity").num_columns(2).min_row_height(20.0).spacing(vec2(18.0, 4.0)).show(ui, |ui| {
                row(ui, "Version", &found.app.version);
                let signer = found.app.signer.as_deref().map_or_else(
                    || "No valid signature found".to_owned(),
                    |s| {
                        if found.app.packaging == Packaging::MacBundle {
                            format!("Verified Apple developer team {s}")
                        } else {
                            format!("{s}, verified")
                        }
                    },
                );
                row(ui, "Publisher", &signer);
                row(ui, "Location", &found.app.path.display().to_string());
            });
            theme::small(ui, "Your installed app and its normal sign-in are not changed.");
        }
        Subject::Record(entry) => {
            ui.label(theme::text(&entry.name, theme::title()));
            if entry.surface == Surface::Web
                && let Some(url) = &entry.candidate_url
            {
                theme::muted(ui, format!("Opens {}", url.trim_start_matches("https://")));
            }
        }
        Subject::Site { site, name } => {
            ui.label(theme::text(name, theme::title()));
            theme::muted(ui, format!("Opens {}", site.url.trim_start_matches("https://").trim_end_matches('/')));
        }
    }
}

/// Name, colour and icon in one line.
pub(crate) fn draft_editor(ui: &mut Ui, draft: &mut Draft, index: usize) {
    ui.push_id(("draft", index), |ui| {
        ui.horizontal(|ui| {
            theme::mark(ui, draft.color, draft.icon, true, 34.0);
            let field = ui.add(
                TextEdit::singleline(&mut draft.label)
                    .char_limit(runapart_core::text::MAX_LABEL_CHARS)
                    .desired_width(220.0)
                    .margin(Margin::symmetric(10, 7)),
            );
            name(&field, Role::TextInput, &format!("Name of profile {}", index + 1));
            let color = egui::ComboBox::from_id_salt("color").width(92.0).selected_text(draft.color.label()).show_ui(
                ui,
                |ui| {
                    for c in ProfileColor::ALL {
                        ui.selectable_value(&mut draft.color, *c, c.label());
                    }
                },
            );
            name(&color.response, Role::ComboBox, &format!("Colour of {}: {}", draft.label, draft.color.label()));
            let icon =
                egui::ComboBox::from_id_salt("icon").width(120.0).selected_text(draft.icon.label()).show_ui(ui, |ui| {
                    for i in ProfileIcon::ALL {
                        ui.selectable_value(&mut draft.icon, *i, format!("{}  {}", theme::icon(*i), i.label()));
                    }
                });
            name(&icon.response, Role::ComboBox, &format!("Icon of {}: {}", draft.label, draft.icon.label()));
        });
    });
}
