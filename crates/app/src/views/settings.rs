use eframe::egui::{self, Slider, Ui};
use runapart_core::model::ThemeChoice;

use crate::app::{Action, App};
use crate::theme;

impl App {
    pub(crate) fn settings_page(&mut self, ui: &mut Ui) {
        let Some(snap) = &self.snap else { return };
        let mut settings = snap.metadata.settings.clone();
        ui.label(theme::text("Settings", theme::title()));

        ui.label(theme::text("Appearance", egui::TextStyle::Heading));
        ui.horizontal(|ui| {
            for (choice, label) in
                [(ThemeChoice::System, "Same as system"), (ThemeChoice::Light, "Light"), (ThemeChoice::Dark, "Dark")]
            {
                ui.radio_value(&mut settings.theme, choice, label);
            }
        });
        ui.horizontal(|ui| {
            let label = ui.label("Text size");
            // Applied when the slider is let go; otherwise it would move away under the pointer.
            let mut percent = ui.data(|d| d.get_temp(egui::Id::unique("scale"))).unwrap_or(settings.text_scale * 100.0);
            let slider =
                ui.add(Slider::new(&mut percent, 80.0..=200.0).step_by(10.0).suffix("%")).labelled_by(label.id);
            ui.data_mut(|d| d.insert_temp(egui::Id::unique("scale"), percent));
            if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
                settings.text_scale = percent / 100.0;
            }
        });
        ui.checkbox(&mut settings.reduce_motion, "Reduce motion");
        if settings != snap.metadata.settings {
            self.actions.push_back(Action::Settings(settings));
        }

        ui.add_space(12.0);
        ui.label(theme::text("Your data", egui::TextStyle::Heading));
        ui.label("Everything stays on this computer. RunApart has no account and sends nothing.");
        ui.label("Profiles separate accounts from each other. They are not a security barrier: any program you run can read files that belong to you.");
        if let Some(jobs) = &self.jobs {
            theme::small(ui, format!("Data folder: {}", jobs.engine.data().root().display()));
        }

        ui.add_space(12.0);
        ui.label(theme::text("Support", egui::TextStyle::Heading));
        ui.horizontal_wrapped(|ui| {
            if theme::secondary(ui, true, "Copy support summary").clicked() {
                self.actions.push_back(Action::CopyReport);
            }
            ui.hyperlink_to("Request an app", super::compatibility::REQUEST_LINK);
            ui.hyperlink_to("Project page", "https://github.com/Shahrukhalid/RunApart");
        });
        theme::small(ui, format!("RunApart {} by Shahrukh Khalid, Nexonic Technologies", runapart_core::VERSION));
    }
}
