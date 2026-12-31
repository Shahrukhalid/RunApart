//! What RunApart is, which version, and who makes it. What is said about the company is what its own
//! website says.

use crate::symbols as ph;
use eframe::egui::{self, Align, Context, Layout, Rect, Role, Ui, vec2};
use runapart_core::{VERSION, links};

use crate::app::{Action, App};
use crate::parts::{self, dialog};
use crate::theme::{self, colors, space};

const WHAT: &str = "Manage multiple profiles for supported desktop apps and use different accounts side by side, all from one simple, lightweight window.";
const COMPANY: &str =
    "A digital marketing and web agency building websites, SEO, AI automation and open-source software.";

impl App {
    pub(crate) fn about_dialog(&mut self, ctx: &Context) {
        if !self.about {
            return;
        }
        let mut close = false;
        let modal = dialog(ctx, "about").show(ctx, |ui| {
            ui.set_width(350.0_f32.min(ctx.content_rect().width() - 80.0));
            let corner = ui.max_rect().right_top();
            let most = ctx.content_rect().height() - 110.0;
            let page = egui::ScrollArea::vertical().id_salt("about").max_height(most).min_scrolled_height(most);
            page.show(ui, |ui| self.about_page(ui));
            let place = Rect::from_min_size(corner - vec2(24.0, 0.0), vec2(24.0, 24.0));
            parts::inside(ui, place, Layout::left_to_right(Align::Center), |ui| {
                close = parts::icon_button(ui, ph::X, "Close").clicked();
            });
        });
        if close || modal.should_close() {
            self.about = false;
        }
    }

    fn about_page(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            crate::icon::draw(ui, 56.0);
            ui.add_space(space::S);
            ui.label(theme::text("RunApart", theme::title()));
            parts::muted(ui, format!("Version {VERSION} for {}", system()));
            ui.add_space(space::XS);
            ui.label(WHAT);
            ui.add_space(space::S);
            if runapart_core::platform::is_from_store() {
                return parts::muted(ui, "The Microsoft Store keeps it up to date.");
            }
            let button = parts::secondary(ui, true, "Check for updates");
            parts::tag(&button, "about.updates");
            if button.clicked() {
                self.actions.push_back(Action::Update(crate::news::Wish::Show));
            }
            button
        });
        ui.add_space(space::M);
        parts::group(ui, |ui| {
            ui.add_space(space::XS);
            ui.horizontal(|ui| {
                crate::icon::company(ui, 30.0);
                ui.add_space(space::XS);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(theme::text("Developed by Nexonic Technologies", theme::strong()));
                    parts::small(ui, COMPANY);
                });
            });
            ui.add_space(space::XS);
            ui.horizontal_wrapped(|ui| {
                self.link(ui, "Website", links::COMPANY);
                self.link(ui, "GitHub", links::ORGANISATION);
            });
            ui.add_space(space::XS);
        });
        ui.add_space(space::S);
        ui.horizontal_wrapped(|ui| {
            self.link(ui, "Project page", links::PROJECT);
            self.link(ui, "What is new", links::RELEASES);
            self.link(ui, "Report a problem", links::PROBLEM);
            self.link(ui, "MIT licence", links::LICENCE);
            if let Some(file) = notices()
                && parts::quiet(ui, "Third-party notices").clicked()
            {
                self.actions.push_back(Action::ShowFile(file));
            }
        });
        parts::small(ui, "Copyright © 2026 Nexonic Technologies. Product names belong to their owners.");
    }

    fn link(&mut self, ui: &mut Ui, words: &str, url: &'static str) {
        let link = parts::quiet(ui, egui::RichText::new(words).color(colors().accent_ink));
        parts::name(&link, Role::Link, words);
        if link.on_hover_text(url).clicked() {
            self.actions.push_back(Action::OpenLink(url));
        }
    }
}

fn system() -> String {
    let (os, arch) = runapart_core::platform::os_and_arch();
    let os = match os {
        "macos" => "macOS",
        "windows" => "Windows",
        other => other,
    };
    let arch = match (os, arch) {
        ("macOS", "aarch64") => "Apple silicon",
        ("macOS", _) => "Intel",
        (_, "x86_64") => "64-bit PCs",
        (_, other) => other,
    };
    format!("{os}, {arch}")
}

/// The licences of what is inside lie next to the program.
fn notices() -> Option<std::path::PathBuf> {
    let program = std::env::current_exe().ok()?;
    let folder = program.parent()?;
    [folder.join("THIRD-PARTY.txt"), folder.join("../Resources/THIRD-PARTY.txt")].into_iter().find(|f| f.is_file())
}
