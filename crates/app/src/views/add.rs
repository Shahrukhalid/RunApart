use eframe::egui::{self, Margin, Role, Stroke, TextEdit, Ui};
use egui_phosphor::regular as ph;
use runapart_core::adapter::{self};
use runapart_core::catalog::{Catalog, Entry, REVIEWED_WEB};
use runapart_core::model::RouteKind;
use runapart_core::site::Site;

use crate::app::{Action, App, Subject, name};
use crate::theme::{self, Note, palette};

impl App {
    /// Fills in a catalog address for the person to confirm. Nothing opens.
    pub(crate) fn pending_address(&mut self, entry: &Entry) {
        self.compat_query.clone_from(&entry.id);
    }

    pub(crate) fn add_page(&mut self, ui: &mut Ui) {
        // Set by "Review address" on a catalog row; the page change cleared the fields first.
        if let Some(entry) = Catalog::built_in().get(&self.compat_query)
            && let Some(url) = &entry.candidate_url
        {
            self.address.clone_from(url);
            self.site_name.clone_from(&entry.name);
            self.compat_query.clear();
        }
        let p = palette(ui);
        ui.label(theme::text("What do you want to open?", theme::title()));

        let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
        egui::Frame::new()
            .fill(if hovering { p.focus.gamma_multiply(0.14) } else { p.surface })
            .stroke(Stroke::new(if hovering { 2.0 } else { 1.0 }, if hovering { p.focus } else { p.line }))
            .corner_radius(10)
            .inner_margin(Margin::symmetric(16, 14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(ph::DOWNLOAD_SIMPLE).size(20.0).color(p.muted));
                    if self.looking {
                        ui.spinner();
                        ui.label("Looking at the app");
                    } else {
                        ui.label(theme::text("Drop an app here", theme::strong()));
                        theme::muted(ui, "or");
                        if theme::secondary(ui, true, "Browse").clicked() {
                            self.actions.push_back(Action::Browse);
                        }
                    }
                });
            });

        ui.add_space(8.0);
        ui.label(theme::text("Add website", egui::TextStyle::Heading));
        ui.horizontal_wrapped(|ui| {
            for id in REVIEWED_WEB {
                let Some(entry) = Catalog::built_in().get(id) else {
                    continue;
                };
                if theme::secondary(ui, true, &entry.name).clicked() {
                    self.actions.push_back(Action::Choose(Subject::Record(entry)));
                }
            }
        });
        self.address_form(ui);

        ui.add_space(8.0);
        ui.label(theme::text("Choose installed app", egui::TextStyle::Heading));
        self.installed_list(ui);
    }

    fn address_form(&mut self, ui: &mut Ui) {
        let mut submit = false;
        ui.horizontal_wrapped(|ui| {
            let field = ui.add(
                TextEdit::singleline(&mut self.address)
                    .hint_text("Another address, such as example.com")
                    .desired_width(300.0)
                    .margin(Margin::symmetric(10, 7)),
            );
            name(&field, Role::TextInput, "Website address");
            if std::mem::take(&mut self.focus_address) {
                field.request_focus();
            }
            submit |= field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let title = ui.add(
                TextEdit::singleline(&mut self.site_name)
                    .hint_text("Name (optional)")
                    .char_limit(40)
                    .desired_width(150.0)
                    .margin(Margin::symmetric(10, 7)),
            );
            name(&title, Role::TextInput, "Website name");
        });
        if self.address.trim().is_empty() {
            return;
        }
        match Site::parse(&self.address) {
            Ok(site) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("This will open");
                    ui.label(theme::text(&site.host, theme::strong()));
                });
                for notice in &site.notices {
                    theme::note(ui, Note::Warn, notice);
                }
                if theme::primary(ui, true, "Continue with this website").clicked() || submit {
                    let name = match self.site_name.trim() {
                        "" => site.host.strip_prefix("www.").unwrap_or(&site.host).chars().take(40).collect(),
                        name => name.to_owned(),
                    };
                    self.actions.push_back(Action::Choose(Subject::Site { site, name }));
                }
            }
            Err(e) => {
                theme::muted(ui, e.to_string());
            }
        }
    }

    fn installed_list(&mut self, ui: &mut Ui) {
        let tools: Vec<_> = adapter::ADAPTERS
            .iter()
            .filter(|a| a.route == RouteKind::Terminal && runapart_core::engine::find_command(a).is_some())
            .filter_map(|a| Catalog::built_in().get(a.id))
            .collect();
        let Some(installed) = self.installed.clone() else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Looking for apps");
            });
            return;
        };
        let query = self.query.trim().to_lowercase();
        let known: Vec<&str> =
            adapter::ADAPTERS.iter().map(|a| a.name).chain(adapter::ADAPTERS.iter().map(|a| a.product_name)).collect();
        // Apps with a reviewed recipe first; the rest stay reachable, so the reason can be shown.
        let mut apps: Vec<_> =
            installed.iter().filter(|a| query.is_empty() || a.name.to_lowercase().contains(&query)).collect();
        apps.sort_by_key(|a| !known.iter().any(|k| k.eq_ignore_ascii_case(&a.name)));

        theme::sheet(ui).inner_margin(Margin::symmetric(6, 6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            let row = |ui: &mut Ui, title: &str, detail: &str| {
                ui.add(
                    theme::row_button(theme::text(title, egui::TextStyle::Body), detail, 32.0, ui.available_width())
                        .fill(egui::Color32::TRANSPARENT),
                )
                .clicked()
            };
            for entry in tools {
                if row(ui, &entry.name, "Terminal tool") {
                    self.actions.push_back(Action::Choose(Subject::Record(entry)));
                }
            }
            if apps.is_empty() {
                ui.add_space(6.0);
                theme::muted(
                    ui,
                    if query.is_empty() {
                        "  No apps were found. Use Browse to choose one."
                    } else {
                        "  No installed app has that name."
                    },
                );
            }
            for app in apps {
                if row(ui, &app.name, "") {
                    self.actions.push_back(Action::Pick(app.path.clone()));
                }
            }
        });
    }
}
