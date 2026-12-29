use eframe::egui::{self, Align, CollapsingHeader, Layout, Margin, Role, TextEdit, Ui};
use egui_phosphor::regular as ph;
use runapart_core::adapter::ADAPTERS;
use runapart_core::catalog::Catalog;
use runapart_core::engine::Readiness;

use crate::app::{Action, App, checkable, name};
use crate::theme::{self, palette};

pub const REQUEST_LINK: &str = "https://github.com/Shahrukhalid/RunApart/issues/new?template=app-request.yml";

impl App {
    pub(crate) fn compatibility_page(&mut self, ui: &mut Ui) {
        let p = palette(ui);
        ui.label(theme::text("Compatibility", theme::title()));
        theme::muted(ui, "What RunApart can open on this computer, and what was really tested.");
        ui.add_space(4.0);
        for adapter in ADAPTERS {
            let state = self
                .snap
                .as_ref()
                .and_then(|s| s.readiness.get(adapter.id))
                .cloned()
                .unwrap_or(Readiness::NotInstalled);
            let (glyph, word, tint) = match &state {
                Readiness::Ready(_) => (ph::CHECK_CIRCLE, "Checked", p.good),
                Readiness::NeedsCheck { .. } => (ph::CIRCLE_DASHED, "Needs a check", p.muted),
                Readiness::Failed(_) => (ph::PROHIBIT, "Failed", p.bad),
                Readiness::Held(_) => (ph::PROHIBIT, "Not available", p.warn),
                Readiness::Documented => (ph::INFO, "Not tested", p.muted),
                Readiness::NotInstalled => (ph::MINUS, "Not installed", p.muted),
            };
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(glyph).size(18.0).color(tint));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.horizontal(|ui| {
                        ui.label(theme::text(adapter.name, theme::strong()));
                        ui.label(egui::RichText::new(word).small().color(tint));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let can =
                                checkable(adapter.id) && !matches!(state, Readiness::NotInstalled | Readiness::Held(_));
                            if can {
                                let button = theme::secondary(ui, true, "Check");
                                name(&button, Role::Button, &format!("Check {}", adapter.name));
                                if button.clicked() {
                                    self.actions.push_back(Action::AskCheck {
                                        adapter: adapter.id.to_owned(),
                                        open_after: None,
                                    });
                                }
                            }
                        });
                    });
                    if !matches!(state, Readiness::NotInstalled) {
                        theme::small(ui, state.summary());
                    }
                    CollapsingHeader::new(egui::RichText::new("What stays separate?").small())
                        .id_salt(adapter.id)
                        .show(ui, |ui| {
                            super::details::boundaries(ui, adapter);
                        });
                });
            });
            ui.separator();
        }

        ui.add_space(10.0);
        ui.label(theme::text("Catalog", egui::TextStyle::Heading));
        let catalog = Catalog::built_in();
        theme::muted(
            ui,
            format!(
                "{} products collected for research. Being listed does not mean it is supported.",
                catalog.entries.len()
            ),
        );
        ui.horizontal_wrapped(|ui| {
            let field = ui.add(
                TextEdit::singleline(&mut self.compat_query)
                    .hint_text("Name or former name")
                    .prefix(ph::MAGNIFYING_GLASS)
                    .desired_width(260.0)
                    .margin(Margin::symmetric(10, 7)),
            );
            name(&field, Role::TextInput, "Search the catalog");
            ui.hyperlink_to("Request an app", REQUEST_LINK);
        });
        let query = self.compat_query.trim().to_owned();
        if !query.is_empty() {
            let hits: Vec<_> = catalog.search(&query).into_iter().take(20).collect();
            if hits.is_empty() {
                theme::muted(ui, "Not in the catalog. You can still add any public website, or request an app.");
            }
            for entry in hits {
                self.catalog_row(ui, entry);
            }
        }
    }
}
