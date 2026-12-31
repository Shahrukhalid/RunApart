use crate::symbols as ph;
use eframe::egui::text::CCursorRange;
use eframe::egui::{self, Context, Key, Margin, Role, TextEdit, vec2};
use runapart_core::adapter::{self, Adapter};
use runapart_core::engine::{Goes, Installed, human_size};
use runapart_core::links;
use runapart_core::model::Profile;
use runapart_core::text::MAX_LABEL_CHARS;
use uuid::Uuid;

use super::{app_name, look, title_of};
use crate::app::{Action, App, MOST_COPIES, NewDialog};
use crate::parts::{self, Tone, dialog, dialog_buttons};
use crate::theme::{self, colors, space};

fn width(ctx: &Context) -> f32 {
    390.0_f32.min(ctx.content_rect().width() - 80.0)
}

impl App {
    pub(crate) fn dialogs(&mut self, ctx: &Context) {
        self.link_dialog(ctx);
        self.new_dialog(ctx);
        self.apps_dialog(ctx);
        self.about_dialog(ctx);
        self.update_dialog(ctx);
        self.rename_dialog(ctx);
        self.remove_dialog(ctx);
        self.erase_dialog(ctx);
        self.end_dialog(ctx);
        self.missing_dialog(ctx);
        self.reset_dialog(ctx);
        self.drawer(ctx);
    }

    fn new_dialog(&mut self, ctx: &Context) {
        let Some(mut new) = self.new.take() else { return };
        let (mut go, mut close) = (false, false);
        let modal = dialog(ctx, "new").show(ctx, |ui| {
            ui.set_width(540.0_f32.min(ctx.content_rect().width() - 80.0));
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = parts::icon_button(ui, ph::X, "Cancel").clicked();
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(theme::text("New profile", theme::section()));
                    });
                });
            });
            parts::muted(ui, "A window of its own, with a login of its own. You can name it later.");
            ui.add_space(space::S);
            go = self.new_form(ui, &mut new, 280.0);
        });
        if go {
            if let Some(id) = self.installed(&new.app).map(|i| i.adapter.id) {
                self.counts.insert(id, new.count.clone());
                self.actions.push_back(Action::New(id));
            }
        } else if !close && !modal.should_close() {
            self.new = Some(new);
        }
    }

    /// Two questions, nothing to type: which app, and how many. Answers whether to go ahead. Apps
    /// that are not installed are there too, and say what is missing. `around` is the height that
    /// everything else needs.
    pub(crate) fn new_form(&mut self, ui: &mut egui::Ui, new: &mut NewDialog, around: f32) -> bool {
        let columns = ((ui.available_width() / 150.0) as usize).clamp(1, 3);
        let most = (ui.ctx().content_rect().height() - around).clamp(100.0, 400.0);
        egui::ScrollArea::vertical().id_salt("which app").max_height(most).show(ui, |ui| {
            let gap = space::S;
            // Room for the bar at the side.
            let free = ui.available_width() - 12.0;
            let wide = ((free - gap * (columns - 1) as f32) / columns as f32).floor();
            for (title, apps) in self.all_apps() {
                parts::small(ui, title);
                for line in apps.chunks(columns) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for app in line {
                            let art = self.art_of(app.id);
                            let here = self.installed(app.id).is_some();
                            let choice = parts::choice(ui, new.app == app.id, art, app.short_name(), wide, here);
                            parts::tag(&choice, format!("new.app.{}", app.id));
                            if choice.clicked() {
                                new.app = app.id.to_owned();
                            }
                            if new.app == app.id && !std::mem::replace(&mut new.seen, true) {
                                choice.scroll_to_me(None);
                            }
                        }
                    });
                }
                ui.add_space(space::XS);
            }
        });
        ui.add_space(space::S);
        let here = self.installed(&new.app).cloned();
        if let (None, Some(chosen)) = (&here, adapter::get(&new.app)) {
            self.missing_note(ui, chosen);
            return false;
        }
        if let Some(Installed { problem: Some(why), .. }) = &here {
            parts::note(ui, Tone::Warn, why);
            return false;
        }
        let count = parts::number_in(&new.count, MOST_COPIES);
        let mut go = false;
        ui.horizontal(|ui| {
            go = parts::number_box(ui, &mut new.count, MOST_COPIES, "How many", 64.0);
            let label = if count == 1 { "Open new copy".to_owned() } else { format!("Open {count} new copies") };
            let ready = here.is_some() && !self.is_creating(&new.app);
            let button = parts::filled(ui, ready, &label, vec2(ui.available_width(), 26.0));
            parts::tag(&button, "new.go");
            go |= button.clicked();
        });
        if count > 1 {
            parts::small(ui, "They open one after another, so you can sign in to each.");
        }
        go
    }

    /// Every supported app: those that are here first, and services without an app of their own apart.
    fn all_apps(&self) -> [(&'static str, Vec<&'static Adapter>); 2] {
        let (mut own, web): (Vec<&Adapter>, Vec<&Adapter>) = self.adapters().into_iter().partition(|a| a.web.is_none());
        own.sort_by_key(|a| self.installed(a.id).is_none());
        [("Desktop apps", own), ("In a browser window of their own", web)]
    }

    /// RunApart brings no app along. What is missing comes from its maker.
    pub(crate) fn missing_note(&mut self, ui: &mut egui::Ui, app: &'static Adapter) {
        parts::note_with(ui, Tone::Warn, &app.missing(), |ui| {
            self.get_button(ui, app);
            if parts::secondary(ui, true, "Look again").clicked() {
                self.actions.push_back(Action::LookAgain);
            }
        });
    }

    pub(crate) fn get_button(&mut self, ui: &mut egui::Ui, app: &'static Adapter) {
        if app.get_it().is_empty() {
            return;
        }
        let what = if app.web.is_some() { "Chrome" } else { app.short_name() };
        let get = parts::secondary(ui, true, &format!("Go to the {what} website"));
        parts::name(&get, Role::Link, &format!("Go to the {what} website"));
        parts::tag(&get, format!("get.{}", app.id));
        if get.clicked() {
            self.actions.push_back(Action::OpenLink(app.get_it()));
        }
    }

    /// What is not among the supported ones: a website, or another app on this computer.
    fn apps_dialog(&mut self, ctx: &Context) {
        if !self.apps_open {
            return;
        }
        let mut close = false;
        let modal = dialog(ctx, "apps").show(ctx, |ui| {
            ui.set_width(width(ctx));
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = parts::icon_button(ui, ph::X, "Close").clicked();
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(theme::text("Add another app", theme::section()));
                    });
                });
            });
            ui.add_space(space::XS);
            ui.label(theme::text("A website", theme::strong()));
            parts::small(ui, "Any service with a login. Each copy opens in a browser window of its own.");
            ui.add_space(space::XS);
            self.site_form(ui);
            ui.add_space(space::M);
            ui.label(theme::text("An app on this computer", theme::strong()));
            parts::small(ui, "Only apps that can keep their data in another folder are listed. You can also drag one onto the window.");
            ui.add_space(space::XS);
            let most = (ctx.content_rect().height() - 330.0).clamp(80.0, 280.0);
            egui::ScrollArea::vertical().id_salt("other apps").max_height(most).show(ui, |ui| self.other_apps(ui));
            dialog_buttons(ui, |ui| {
                if parts::quiet(ui, "Request an app").clicked() {
                    self.actions.push_back(Action::OpenLink(links::REQUEST_APP));
                }
            });
        });
        if close || modal.should_close() {
            self.apps_open = false;
        }
    }

    fn site_form(&mut self, ui: &mut egui::Ui) {
        let mut go = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let free = ui.available_width() - 58.0;
            let mut field = |ui: &mut egui::Ui, text: &mut String, hint: &str, name: &str, tag: &str, wide: f32| {
                let edit = TextEdit::singleline(text)
                    .font(theme::font(12.5, egui::FontFamily::Proportional))
                    .hint_text(hint)
                    .char_limit(500)
                    .desired_width(wide)
                    .margin(Margin::symmetric(9, 6))
                    .show(ui);
                let field = edit.response.response.clone();
                parts::name(&field, Role::TextInput, name);
                parts::tag(&field, tag);
                go |= field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            };
            let (address, name, _) = &mut self.site;
            field(ui, address, "chat.example.com", "Address of the website", "site.address", free * 0.6);
            field(ui, name, "Name", "Name of the website, if you like", "site.name", free * 0.4 - 6.0);
            let add = parts::primary(ui, !self.site.0.trim().is_empty(), "Add");
            parts::tag(&add, "site.add");
            go |= add.clicked();
        });
        if let Some(problem) = &self.site.2 {
            ui.add(egui::Label::new(egui::RichText::new(problem).small().color(colors().warning)).wrap());
        }
        if go {
            self.actions.push_back(Action::AddSite);
        }
    }

    fn other_apps(&mut self, ui: &mut egui::Ui) {
        let Some(others) = self.others.clone() else {
            ui.horizontal(|ui| {
                ui.spinner();
                parts::muted(ui, "Looking for apps");
            });
            return;
        };
        if others.is_empty() {
            parts::muted(ui, "No other app here can be used that way.");
        }
        for (n, app) in others.into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.set_height(30.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(12.0);
                    let add = parts::secondary(ui, true, "Add");
                    parts::name(&add, Role::Button, &format!("Add {}", app.name));
                    parts::tag(&add, format!("other.{n}"));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(&app.name).truncate());
                    });
                    if add.clicked() {
                        self.actions.push_back(Action::AddApp(app));
                    }
                });
            });
        }
    }

    fn rename_dialog(&mut self, ctx: &Context) {
        let Some(rename) = &mut self.rename else { return };
        let (mut save, mut close) = (false, false);
        let modal = dialog(ctx, "rename").show(ctx, |ui| {
            ui.set_width(width(ctx));
            ui.label(theme::text("Name and mark", egui::TextStyle::Heading).size(12.5));
            ui.add_space(space::S);
            ui.horizontal(|ui| {
                parts::mark_picker(ui, &mut rename.draft, 32.0);
                ui.add_space(space::S);
                let font = theme::font(12.5, egui::FontFamily::Proportional);
                let mut edit = TextEdit::singleline(&mut rename.draft.label)
                    .font(font)
                    .char_limit(MAX_LABEL_CHARS)
                    .desired_width(f32::INFINITY)
                    .margin(Margin::symmetric(9, 7))
                    .show(ui);
                let field = edit.response.response.clone();
                parts::name(&field, Role::TextInput, "Name of this profile");
                if std::mem::take(&mut rename.fresh) {
                    field.request_focus();
                    // Typing replaces the automatic name.
                    let all = CCursorRange::select_all(&edit.galley);
                    edit.state.cursor.set_char_range(Some(all));
                    edit.state.store(ui.ctx(), field.id);
                }
                save = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            });
            if let Some(problem) = &rename.problem {
                parts::note(ui, Tone::Bad, problem);
            }
            dialog_buttons(ui, |ui| {
                let good = !rename.draft.label.trim().is_empty() && rename.saving.is_none();
                save |= parts::primary(ui, good, "Save").clicked();
                save &= good;
                close = parts::sized(ui, true, "Cancel", vec2(0.0, 26.0)).clicked();
            });
        });
        if save {
            self.actions.push_back(Action::Save);
        } else if close || modal.should_close() {
            self.rename = None;
        }
    }

    /// In the list or put away.
    fn any(&self, id: Uuid) -> Option<Profile> {
        self.snap.as_ref()?.metadata.any(id).cloned()
    }

    fn remove_dialog(&mut self, ctx: &Context) {
        let Some(remove) = &self.remove else { return };
        let Some(account) = self.any(remove.id) else {
            self.remove = None;
            return;
        };
        let app = app_name(&account);
        let goes = self.snap.as_ref().map_or(Goes::Folder, |s| s.metadata.goes_with(remove.id));
        let bin = if ctx.os().is_mac() { "Trash" } else { "Recycle Bin" };
        let working = remove.working.is_some();
        let (mut close, mut go, mut erase) = (false, false, false);
        let modal = dialog(ctx, "remove").show(ctx, |ui| {
            ui.set_width(width(ctx));
            title(ui, &account, &format!("Remove {}?", title_of(&account)));
            if goes == Goes::LineOnly {
                ui.label("Only its line in the list goes. Another profile named the same folder, so the files in it stay where they are.");
            } else {
                let size = remove.bytes.map_or_else(|| "Its data".to_owned(), |b| format!("Its {} of data", human_size(b)));
                ui.label(format!("{size}, including the login on this computer, moves to the {bin}."));
            }
            parts::muted(ui, format!("Your account itself and your normal {app} are not affected."));
            if let Some(why) = &remove.failed {
                ui.add_space(space::XS);
                parts::note(ui, Tone::Bad, why);
                if remove.no_bin && parts::quiet(ui, "Remove it without the bin…").clicked() {
                    erase = true;
                }
            }
            dialog_buttons(ui, |ui| {
                let label = match (remove.failed.is_some(), goes) {
                    (true, _) => "Try again".to_owned(),
                    (_, Goes::LineOnly) => "Remove from the list".to_owned(),
                    _ => format!("Move to {bin}"),
                };
                let button = parts::primary(ui, !working, &label);
                parts::tag(&button, "remove.go");
                go = button.clicked();
                close = parts::sized(ui, !working, "Keep it", vec2(0.0, 26.0)).clicked();
                if working {
                    ui.spinner();
                }
            });
        });
        if erase {
            self.actions.push_back(Action::AskErase);
        } else if go {
            self.actions.push_back(Action::Remove);
        } else if (close || modal.should_close()) && !working {
            self.remove = None;
        }
    }

    /// Never reached by one click too many: it opens from a quiet line, names the copy, its app and
    /// its size, and the button works only after the box is ticked.
    fn erase_dialog(&mut self, ctx: &Context) {
        let Some(id) = self.erase.as_ref().map(|e| e.id) else { return };
        let Some(account) = self.any(id) else {
            self.erase = None;
            return;
        };
        let Some(erase) = &mut self.erase else { return };
        let working = erase.working.is_some();
        let (mut close, mut go) = (false, false);
        let modal = dialog(ctx, "erase").show(ctx, |ui| {
            ui.set_width(width(ctx));
            title(ui, &account, &format!("Delete {} for good?", account.label));
            let size = erase.bytes.map_or_else(|| "All data".to_owned(), human_size);
            ui.label(format!(
                "{size} of this {} copy is deleted at once: its login, chats and settings on this computer. It does not go to a bin and cannot be brought back.",
                app_name(&account)
            ));
            ui.add_space(space::S);
            ui.horizontal(|ui| {
                parts::switch(ui, &mut erase.sure, "I understand that this cannot be undone");
                ui.add_space(space::XS);
                ui.add(egui::Label::new("I understand that this cannot be undone").wrap());
            });
            if let Some(why) = &erase.failed {
                ui.add_space(space::XS);
                parts::note(ui, Tone::Bad, why);
            }
            dialog_buttons(ui, |ui| {
                go = parts::danger(ui, erase.sure && !working, "Delete for good").clicked();
                close = parts::sized(ui, !working, "Keep it", vec2(0.0, 26.0)).clicked();
                if working {
                    ui.spinner();
                }
            });
        });
        if go {
            self.actions.push_back(Action::Erase);
        } else if (close || modal.should_close()) && !working {
            self.erase = None;
        }
    }

    fn reset_dialog(&mut self, ctx: &Context) {
        let Some(account) = self.reset.and_then(|id| self.profile(id).cloned()) else {
            self.reset = None;
            return;
        };
        let (mut close, mut go) = (false, false);
        let bin = if cfg!(target_os = "macos") { "Trash" } else { "Recycle Bin" };
        let modal = dialog(ctx, "reset").show(ctx, |ui| {
            ui.set_width(width(ctx));
            title(ui, &account, &format!("Start {} with an empty folder?", title_of(&account)));
            ui.label(format!(
                "Its login, chats on this computer and settings move to the {bin}. Its name, colour and shortcut stay. Then you sign in again."
            ));
            parts::muted(ui, "Your account itself and all other profiles are not affected.");
            dialog_buttons(ui, |ui| {
                go = parts::danger(ui, true, "Empty it").clicked();
                close = parts::sized(ui, true, "Keep as it is", vec2(0.0, 26.0)).clicked();
            });
        });
        if go {
            self.actions.push_back(Action::Reset);
        } else if close || modal.should_close() {
            self.reset = None;
        }
    }

    fn end_dialog(&mut self, ctx: &Context) {
        let Some(id) = self.end else { return };
        let Some(account) = self.any(id) else {
            self.end = None;
            return;
        };
        let (mut close, mut go) = (false, false);
        let modal = dialog(ctx, "end").show(ctx, |ui| {
            ui.set_width(width(ctx));
            title(ui, &account, &format!("End {}?", title_of(&account)));
            ui.label("Anything it is still working on stops, and what it has not saved is lost. Its login and saved chats stay.");
            dialog_buttons(ui, |ui| {
                go = parts::danger(ui, true, "End it").clicked();
                close = parts::sized(ui, true, "Let it run", vec2(0.0, 26.0)).clicked();
            });
        });
        if go {
            self.actions.push_back(Action::End);
        } else if close || modal.should_close() {
            self.end = None;
        }
    }
}

impl App {
    /// The copy is here, but the app it opens is not on this computer.
    fn missing_dialog(&mut self, ctx: &Context) {
        let Some(id) = self.missing else { return };
        let (Some(profile), Some(app)) = (self.profile(id).cloned(), self.app_of(id)) else {
            self.missing = None;
            return;
        };
        let mut close = false;
        let modal = dialog(ctx, "missing").show(ctx, |ui| {
            ui.set_width(width(ctx));
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = parts::icon_button(ui, ph::X, "Close").clicked();
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let art = self.art_of(app.id);
                        parts::app_icon(ui, art, app.name, 28.0);
                        ui.add_space(space::XS);
                        let what = if app.web.is_some() { "needs a browser" } else { "is not installed" };
                        let words = format!("{} {what}", app.short_name());
                        ui.add(egui::Label::new(theme::text(words, theme::section())).truncate());
                    });
                });
            });
            ui.add_space(space::S);
            ui.add(egui::Label::new(app.missing()).wrap());
            ui.add_space(space::XS);
            let kept = format!("{} opens as soon as it is there. Its login and data are kept.", profile.label);
            parts::muted(ui, kept);
            dialog_buttons(ui, |ui| {
                if !app.get_it().is_empty() {
                    let what = if app.web.is_some() { "Get Chrome" } else { "Get the official app" };
                    let get = parts::primary(ui, true, what);
                    parts::tag(&get, "missing.get");
                    if get.on_hover_text(app.get_it()).clicked() {
                        self.actions.push_back(Action::OpenLink(app.get_it()));
                    }
                }
                let again = parts::sized(ui, true, "I have installed it", vec2(0.0, 26.0));
                parts::tag(&again, "missing.again");
                if again.clicked() {
                    self.actions.push_back(Action::LookAgain);
                }
            });
        });
        if close || modal.should_close() {
            self.actions.push_back(Action::LeaveMissing);
        }
    }
}

fn title(ui: &mut egui::Ui, account: &Profile, words: &str) {
    ui.horizontal(|ui| {
        parts::mark(ui, &look(account), 28.0);
        ui.add_space(space::XS);
        ui.add(egui::Label::new(theme::text(words, egui::TextStyle::Heading).size(12.5)).wrap());
    });
    ui.add_space(space::XS);
}
