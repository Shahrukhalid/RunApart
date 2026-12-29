use eframe::egui::{self, Align, Frame, Layout, Margin, RichText, Role, Ui, vec2};
use egui_phosphor::regular as ph;
use runapart_core::adapter::{self, ADAPTERS, Adapter};
use runapart_core::catalog::{Catalog, Entry, REVIEWED_WEB, Surface};
use runapart_core::engine::Readiness;
use runapart_core::model::{RouteKind, date_text};

use super::chrome::choice_row;
use crate::app::{Action, App, CatalogFilter, Page, Subject, checkable};
use crate::parts;
use crate::theme::{self, palette, space};

pub const REQUEST_LINK: &str = "https://github.com/Shahrukhalid/RunApart/issues/new?template=app-request.yml";

impl App {
    pub(crate) fn compatibility_page(&mut self, ui: &mut Ui) {
        let query = self.catalog_query.trim().to_owned();
        parts::muted(ui, "What RunApart can open on this computer, and what was really tested.");
        ui.add_space(space::S);
        parts::segmented(
            ui,
            "Kind",
            &mut self.catalog_filter,
            &[
                (CatalogFilter::Everything, "All"),
                (CatalogFilter::Desktop, "Desktop"),
                (CatalogFilter::Web, "Web"),
                (CatalogFilter::Terminal, "Terminal"),
                (CatalogFilter::Extension, "Extension"),
                (CatalogFilter::Local, "Local service"),
            ],
        );
        let filter = self.catalog_filter;
        let fits = |surface: Surface| match filter {
            CatalogFilter::Everything => true,
            CatalogFilter::Desktop => matches!(surface, Surface::Desktop | Surface::Browser),
            CatalogFilter::Web => surface == Surface::Web,
            CatalogFilter::Terminal => surface == Surface::Cli,
            CatalogFilter::Extension => surface == Surface::Extension,
            CatalogFilter::Local => surface == Surface::Local,
        };
        let catalog = Catalog::built_in();
        let found: Vec<&'static Entry> = catalog.search(&query).into_iter().filter(|e| fits(e.surface)).collect();
        let (known, rest): (Vec<_>, Vec<_>) = found.into_iter().partition(|e| adapter::get(&e.id).is_some());

        if !known.is_empty() {
            ui.add_space(space::L);
            parts::heading(ui, "Tested apps and browsers");
            // In the order of the recipes: browsers first, then desktop, then terminal.
            for adapter in ADAPTERS.iter().filter(|a| known.iter().any(|e| e.id == a.id)) {
                self.adapter_row(ui, adapter);
                parts::divider(ui);
            }
        }
        if !rest.is_empty() {
            ui.add_space(space::L);
            parts::heading(ui, "Catalog");
            parts::small(
                ui,
                format!(
                    "{} collected on {}. Being listed does not mean it is supported.",
                    parts::count(rest.len(), "product"),
                    day(&catalog.as_of)
                ),
            );
            ui.add_space(space::XS);
            ui.spacing_mut().item_spacing.y = 0.0;
            // Only the rows in view are drawn; the catalog has hundreds.
            let row = 44.0;
            let top = ui.cursor().top();
            let view = ui.clip_rect();
            let first = (((view.top() - top) / row).floor().max(0.0) as usize).min(rest.len());
            let last = (((view.bottom() - top) / row).ceil().max(0.0) as usize + 1).min(rest.len());
            ui.add_space(first as f32 * row);
            for entry in &rest[first..last.max(first)] {
                self.entry_row(ui, entry, row);
            }
            ui.add_space((rest.len() - last.max(first)) as f32 * row);
        }
        if known.is_empty() && rest.is_empty() {
            ui.add_space(space::XXL);
            parts::heading(ui, "Not in the catalog");
            parts::muted(ui, "You can still add any public website. For an app, send a request.");
        }
        ui.add_space(space::L);
        ui.hyperlink_to("Request an app", REQUEST_LINK);
    }

    fn adapter_row(&mut self, ui: &mut Ui, adapter: &'static Adapter) {
        let p = palette(ui);
        let state =
            self.snap.as_ref().and_then(|s| s.readiness.get(adapter.id)).cloned().unwrap_or(Readiness::NotInstalled);
        let (glyph, word, tint) = match &state {
            Readiness::Ready(_) if adapter.route == RouteKind::Desktop => {
                (ph::CHECK_CIRCLE, "Storage checked, sign-in not tested", p.success)
            }
            Readiness::Ready(_) => (ph::CHECK_CIRCLE, "Checked", p.success),
            Readiness::NeedsCheck { previous: Some(_) } => (ph::ARROWS_CLOCKWISE, "Updated, check again", p.warning),
            Readiness::NeedsCheck { previous: None } => (ph::CIRCLE_DASHED, "Not checked yet", p.muted),
            Readiness::Failed(_) => (ph::WARNING_OCTAGON, "Check failed", p.danger),
            Readiness::Held(_) => (ph::PROHIBIT, "Unavailable", p.warning),
            Readiness::Documented => (ph::INFO, "Sign-in not tested", p.muted),
            Readiness::NotInstalled => (ph::MINUS, "Not installed", p.muted),
        };
        let detail = match &state {
            Readiness::Ready(e) => {
                format!("Version {} on {}, {}", e.app_version, date_text(e.at), e.method.label().to_lowercase())
            }
            Readiness::NotInstalled => String::new(),
            other => other.summary(),
        };
        let path = self.snap.as_ref().and_then(|s| {
            s.metadata
                .installs
                .get(adapter.id)
                .map(|a| a.path.clone())
                .or_else(|| s.app_paths.get(adapter.product).cloned())
        });
        let picture = self.icon(path.as_deref());
        let id = egui::Id::unique(("compat-open", adapter.id));
        let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        Frame::new().inner_margin(Margin::symmetric(0, 6)).show(ui, |ui| {
            ui.horizontal(|ui| {
                parts::app_icon(ui, picture, adapter.name, 30.0);
                ui.add_space(space::XS);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if open { "Hide what stays separate" } else { "Show what stays separate" };
                    let caret = if open { ph::CARET_UP } else { ph::CARET_DOWN };
                    let more = parts::icon_button(ui, caret, &format!("{label}: {}", adapter.name));
                    if more.clicked() {
                        open = !open;
                    }
                    if checkable(adapter.id) && !matches!(state, Readiness::NotInstalled | Readiness::Held(_)) {
                        let check = parts::secondary(ui, true, "Run check");
                        parts::name(&check, Role::Button, &format!("Run check: {}", adapter.name));
                        if check.clicked() {
                            self.actions
                                .push_back(Action::AskCheck { adapter: adapter.id.to_owned(), open_after: None });
                        }
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing = vec2(6.0, 1.0);
                            ui.spacing_mut().interact_size.y = 18.0;
                            if detail.is_empty() {
                                ui.add_space(7.0);
                            }
                            ui.horizontal_wrapped(|ui| {
                                ui.label(theme::text(adapter.name, theme::identity()));
                                ui.add_space(2.0);
                                let state = RichText::new(format!("{glyph} {word}")).small().color(tint);
                                ui.add(egui::Label::new(state).extend());
                            });
                            if !detail.is_empty() {
                                parts::small(ui, detail);
                            }
                        });
                    });
                });
            });
            if open {
                Frame::new().inner_margin(Margin { left: 42, right: 0, top: 4, bottom: 4 }).show(ui, |ui| {
                    super::details::separation(ui, adapter, "compat");
                });
            }
        });
        ui.data_mut(|d| d.insert_temp(id, open));
    }

    fn entry_row(&mut self, ui: &mut Ui, entry: &'static Entry, height: f32) {
        let p = palette(ui);
        let web = entry.surface == Surface::Web;
        let response = choice_row(
            ui,
            height,
            &format!("{}. {}. {}", entry.name, entry.surface.label(), entry.review.summary()),
            |ui| {
                ui.add_sized(vec2(200.0_f32.min(ui.available_width() * 0.45), 20.0), |ui: &mut Ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(&entry.name).family(theme::semibold())).truncate())
                    })
                    .inner
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(entry.surface.label()).small().color(p.muted));
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let words = if web && !REVIEWED_WEB.contains(&entry.id.as_str()) {
                            "You confirm the address before adding it."
                        } else {
                            entry.review.summary()
                        };
                        ui.add(egui::Label::new(RichText::new(words).small().color(p.muted)).truncate());
                    });
                });
            },
        );
        if response.clicked() {
            let site = entry.candidate_url.as_deref().map(runapart_core::site::Site::parse);
            let subject = match site {
                Some(Ok(site)) if !REVIEWED_WEB.contains(&entry.id.as_str()) => {
                    Subject::Site { site, name: entry.name.clone() }
                }
                _ => Subject::Record(entry),
            };
            self.page = Page::Add;
            self.actions.push_back(Action::Choose(subject));
        }
    }
}

/// "2026-12-29" as "29 Dec 2026", like every other date in the window.
fn day(iso: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut parts = iso.splitn(3, '-').map(|p| p.parse::<usize>().unwrap_or(0));
    match (parts.next(), parts.next(), parts.next()) {
        (Some(y), Some(m @ 1..=12), Some(d)) => format!("{d} {} {y}", MONTHS[m - 1]),
        _ => iso.to_owned(),
    }
}
