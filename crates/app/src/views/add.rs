use std::path::PathBuf;

use eframe::egui::{self, Align, Frame, Key, Layout, Margin, RichText, Role, TextEdit, Ui};
use egui_phosphor::regular as ph;
use runapart_core::adapter;
use runapart_core::catalog::{Catalog, Entry, REVIEWED_WEB, Surface};
use runapart_core::model::RouteKind;
use runapart_core::site::Site;

use super::chrome::choice_row;
use super::profiles::dashed;
use crate::app::{Action, AddFilter, App, Subject};
use crate::parts::{self, Tone};
use crate::theme::{self, palette, space};

enum Hit {
    Address(Site),
    /// An address that cannot be used, with the reason.
    NoAddress(String),
    Website(&'static Entry),
    Installed {
        name: String,
        path: PathBuf,
        known: bool,
    },
    Tool(&'static Entry),
    /// In the catalog, but not installed or not usable. Choosing it explains why.
    Other(&'static Entry),
}

impl App {
    fn hits(&self) -> Vec<Hit> {
        let query = self.add_query.trim().to_lowercase();
        let catalog = Catalog::built_in();
        let (apps, sites) = (self.add_filter != AddFilter::Websites, self.add_filter != AddFilter::Apps);
        let mut hits = Vec::new();
        let looks_like_address = query.contains('.') || query.contains("://");
        if sites && looks_like_address {
            hits.push(Site::parse(&self.add_query).map_or_else(|e| Hit::NoAddress(e.to_string()), Hit::Address));
        }
        let found: Vec<&'static Entry> = if query.is_empty() { Vec::new() } else { catalog.search(&query) };
        let is_known = |name: &str| {
            adapter::ADAPTERS.iter().any(|a| [a.name, a.product_name].iter().any(|n| n.eq_ignore_ascii_case(name)))
                || catalog.search(name).first().is_some_and(|e| {
                    adapter::get(&e.id).is_some()
                        && std::iter::once(&e.name).chain(&e.aliases).any(|n| n.eq_ignore_ascii_case(name))
                })
        };
        if apps {
            let mut list: Vec<Hit> = self
                .installed
                .iter()
                .flatten()
                .filter(|a| query.is_empty() || a.name.to_lowercase().contains(&query))
                .map(|a| Hit::Installed { name: a.name.clone(), path: a.path.clone(), known: is_known(&a.name) })
                .collect();
            list.sort_by_key(|h| !matches!(h, Hit::Installed { known: true, .. }));
            hits.append(&mut list);
            hits.extend(
                adapter::ADAPTERS
                    .iter()
                    .filter(|a| a.route == RouteKind::Terminal && runapart_core::engine::find_command(a).is_some())
                    .filter_map(|a| catalog.get(a.id))
                    .filter(|e| query.is_empty() || found.iter().any(|f| f.id == e.id))
                    .map(Hit::Tool),
            );
        }
        if sites {
            let websites = REVIEWED_WEB.iter().filter_map(|id| catalog.get(id));
            hits.extend(websites.filter(|e| query.is_empty() || found.iter().any(|f| f.id == e.id)).map(Hit::Website));
        }
        if !query.is_empty() {
            let shown = |e: &Entry| {
                hits.iter().any(|h| match h {
                    Hit::Website(o) | Hit::Tool(o) => o.id == e.id,
                    Hit::Installed { name, .. } => {
                        std::iter::once(&e.name).chain(&e.aliases).any(|n| n.eq_ignore_ascii_case(name))
                            || e.name.eq_ignore_ascii_case(&format!("{name} Desktop"))
                    }
                    _ => false,
                })
            };
            let rest: Vec<_> = found
                .iter()
                .filter(|e| if e.surface == Surface::Web { sites } else { apps })
                .filter(|e| !shown(e))
                .take(8)
                .copied()
                .collect();
            hits.extend(rest.into_iter().map(Hit::Other));
        }
        hits
    }

    pub(crate) fn add_page(&mut self, ui: &mut Ui) {
        let p = palette(ui);

        // One field for names and addresses.
        let mut query = std::mem::take(&mut self.add_query);
        let hint = match self.add_filter {
            AddFilter::Apps => "Search installed apps",
            AddFilter::Websites => "Search, or type an address such as example.com",
            AddFilter::All => "Search apps and websites, or type an address",
        };
        let field = ui.add(
            TextEdit::singleline(&mut query)
                .font(theme::font(16.0, egui::FontFamily::Proportional))
                .hint_text(RichText::new(hint).color(p.muted))
                .prefix(RichText::new(ph::MAGNIFYING_GLASS).size(16.0).color(p.muted))
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(14, 11)),
        );
        parts::name(&field, Role::SearchInput, hint);
        self.add_query = query;
        if std::mem::take(&mut self.focus_search) {
            field.request_focus();
        }
        ui.horizontal(|ui| {
            parts::segmented(
                ui,
                "Show",
                &mut self.add_filter,
                &[(AddFilter::All, "All"), (AddFilter::Apps, "Apps"), (AddFilter::Websites, "Websites")],
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.looking {
                    parts::muted(ui, "Looking at the app");
                    ui.spinner();
                    return;
                }
                if parts::secondary(ui, true, "Browse…").clicked() {
                    self.actions.push_back(Action::Browse);
                }
                if ui.available_width() > 190.0 {
                    ui.label(RichText::new("Or drop an app here").color(p.muted));
                }
            });
        });
        if let Some(problem) = self.add_problem.clone() {
            parts::note(ui, Tone::Bad, &problem);
        }
        if Self::dropping(ui) {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 96.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 16, p.selected);
            dashed(ui, rect, p.focus);
            let font = theme::font(16.0, theme::semibold());
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Drop it to have a look", font, p.ink);
        }
        ui.add_space(space::S);

        let hits = self.hits();
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        // Choosing only leads to the next page, so Enter may take the first usable result.
        if enter && !self.add_query.trim().is_empty() {
            let first = hits.iter().find(|h| !matches!(h, Hit::NoAddress(_)));
            self.actions.extend(first.map(|h| self.pick(h)));
        }
        if self.installed.is_none() && self.add_filter != AddFilter::Websites {
            ui.horizontal(|ui| {
                ui.spinner();
                parts::muted(ui, "Looking for installed apps");
            });
        }
        if hits.is_empty() && self.installed.is_some() {
            ui.add_space(space::XL);
            parts::heading(ui, "Nothing found");
            parts::muted(ui, "If it is a website, type its address. If it is an app, use Browse or drop it here.");
        }
        let mut last = "";
        ui.spacing_mut().item_spacing.y = 2.0;
        for hit in &hits {
            let title = match hit {
                Hit::Address(_) | Hit::NoAddress(_) => "Address",
                Hit::Installed { known: true, .. } => "Installed apps",
                Hit::Installed { .. } => "Other installed apps",
                Hit::Tool(_) => "Terminal tools",
                Hit::Website(_) => "Websites",
                Hit::Other(_) => "More from the catalog",
            };
            if title != last {
                if !last.is_empty() {
                    ui.add_space(space::M);
                }
                Frame::new().inner_margin(Margin { left: 12, top: 4, bottom: 4, right: 0 }).show(ui, |ui| {
                    ui.label(theme::text(title, theme::strong()).color(p.muted));
                });
                last = title;
            }
            self.hit_row(ui, hit);
        }
    }

    fn pick(&self, hit: &Hit) -> Action {
        match hit {
            Hit::Address(site) => {
                let name = site.host.strip_prefix("www.").unwrap_or(&site.host).chars().take(40).collect();
                Action::Choose(Subject::Site { site: site.clone(), name })
            }
            Hit::NoAddress(_) => Action::Add(self.add_filter),
            Hit::Installed { path, .. } => Action::Pick(path.clone()),
            // Without a reviewed address, the address itself is confirmed on the next page.
            Hit::Other(e) if e.surface == Surface::Web => match e.candidate_url.as_deref().map(Site::parse) {
                Some(Ok(site)) => Action::Choose(Subject::Site { site, name: e.name.clone() }),
                _ => Action::Choose(Subject::Record(e)),
            },
            Hit::Website(e) | Hit::Tool(e) | Hit::Other(e) => Action::Choose(Subject::Record(e)),
        }
    }

    fn hit_row(&mut self, ui: &mut Ui, hit: &Hit) {
        let p = palette(ui);
        if let Hit::NoAddress(why) = hit {
            Frame::new().inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| parts::muted(ui, why));
            return;
        }
        let (name, detail, picture) = match hit {
            Hit::Address(site) => (format!("Open {}", site.host), "Website".to_owned(), None),
            Hit::Installed { name, path, .. } => {
                // Two versions of one app are told apart by where they are.
                let same = self.installed.iter().flatten().filter(|a| a.name == *name).count() > 1;
                let place = if same { path.display().to_string() } else { String::new() };
                (name.clone(), place, self.icon(Some(path)))
            }
            Hit::Website(e) => {
                let host = e.candidate_url.as_deref().unwrap_or_default().trim_start_matches("https://");
                (e.name.clone(), host.trim_end_matches('/').to_owned(), None)
            }
            Hit::Tool(e) => (e.name.clone(), "Runs in your terminal".to_owned(), None),
            Hit::Other(e) => (e.name.clone(), e.surface.label().to_owned(), None),
            Hit::NoAddress(_) => return,
        };
        let response = choice_row(ui, 44.0, &format!("{name}. {detail}"), |ui| {
            if matches!(hit, Hit::Address(_)) {
                ui.label(RichText::new(ph::GLOBE_SIMPLE).size(22.0).color(p.muted));
                ui.add_space(4.0);
            } else {
                parts::app_icon(ui, picture, &name, 26.0);
                ui.add_space(4.0);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(ph::CARET_RIGHT).size(14.0).color(p.muted));
                ui.label(RichText::new(&detail).small().color(p.muted));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(&name)).truncate());
                });
            });
        });
        if response.clicked() {
            self.actions.push_back(self.pick(hit));
        }
    }
}
