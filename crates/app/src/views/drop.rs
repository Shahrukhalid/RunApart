//! An app that is dragged onto the window. RunApart never copies or changes it; it only finds out
//! which of the supported ones it is.

use std::path::Path;

use eframe::egui::{self, Align2, Context, Id, LayerId, Order, vec2};
use egui_phosphor::regular as ph;
use runapart_core::adapter::{ADAPTERS, Adapter};

use crate::app::{Action, App};
use crate::parts::Tone;
use crate::theme::{self, colors};

impl App {
    /// Shows that something can be let go here, and takes it.
    pub(crate) fn watch_for_drops(&mut self, ctx: &Context) {
        if self.snap.is_none() || self.asking() {
            return;
        }
        let (over, dropped) = ctx.input(|i| (!i.raw.hovered_files.is_empty(), i.raw.dropped_files.clone()));
        if let Some(path) = dropped.first().map(|f| f.path().to_owned()) {
            self.actions.push_back(Action::Dropped(path));
        } else if over {
            let p = colors();
            let rect = ctx.content_rect().shrink(theme::INSET);
            let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("drop")));
            painter.rect_filled(rect, theme::PANEL_RADIUS, p.popup.gamma_multiply(0.94));
            let edge = egui::Stroke::new(2.0, p.focus);
            painter.rect_stroke(rect, theme::PANEL_RADIUS, edge, egui::StrokeKind::Inside);
            let middle = rect.center();
            let big = theme::font(46.0, egui::FontFamily::Proportional);
            painter.text(middle - vec2(0.0, 26.0), Align2::CENTER_CENTER, ph::DOWNLOAD_SIMPLE, big, p.accent_ink);
            let words = theme::font(19.0, theme::semibold());
            painter.text(middle + vec2(0.0, 26.0), Align2::CENTER_CENTER, "Drop the app here", words, p.ink);
        }
    }

    pub(crate) fn dropped(&mut self, path: &Path) {
        let full = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        let here =
            self.snap.iter().flat_map(|s| &s.installed).find(|i| same_app(&i.path, path) || same_app(&i.path, &full));
        if let Some(app) = here {
            let id = app.adapter.id;
            match &app.problem {
                Some(why) => self.say(Tone::Warn, why.clone()),
                None => self.new = self.choice_of(id),
            }
            return;
        }
        let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let words = match known(&name) {
            Some(app) if app.paused.is_some() => app.paused.unwrap_or_default().to_owned(),
            Some(app) => {
                format!("Install {} first, for example in the Applications folder. Then it appears here.", app.name)
            }
            None => format!("RunApart does not support {name} yet. You can ask for it under Add app."),
        };
        self.say(Tone::Info, words);
    }
}

/// The app itself, or a program inside its folder.
fn same_app(installed: &Path, dropped: &Path) -> bool {
    let fold = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
    let (app, dropped) = (fold(installed), fold(dropped));
    let app = app.trim_end_matches('\\');
    dropped == app || dropped.strip_prefix(app).is_some_and(|rest| rest.starts_with('\\'))
}

/// By its name only, to say something useful. Whether it is really that app is checked where it is
/// installed.
fn known(name: &str) -> Option<&'static Adapter> {
    let name = name.to_lowercase();
    ADAPTERS.iter().find(|a| a.name.to_lowercase() == name || a.short_name().to_lowercase() == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_app_is_recognised_by_its_place() {
        let app = Path::new("/Applications/Claude.app");
        assert!(same_app(app, Path::new("/Applications/Claude.app")));
        assert!(same_app(app, Path::new("/Applications/Claude.app/Contents/MacOS/Claude")));
        assert!(!same_app(app, Path::new("/Applications/Claude.app.old")));
        assert!(!same_app(app, Path::new("/Users/x/Downloads/Claude.app")));
        assert!(known("claude").is_some() && known("Something else").is_none());
    }
}
