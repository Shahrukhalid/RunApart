use crate::symbols as ph;
use eframe::egui::text::CCursorRange;
use eframe::egui::{self, Context, Key, Margin, Role, TextEdit, vec2};
use runapart_core::adapter::{ADAPTERS, Adapter};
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
    440.0_f32.min(ctx.content_rect().width() - 80.0)
}

/// What is known about nearly every app so far.
const IN_TESTING: &str = "Separate copies start, and each was seen using its own folder. Nobody has tried it with two real accounts for us yet, so look at the account in each window.";

impl App {
    pub(crate) fn dialogs(&mut self, ctx: &Context) {
        self.new_dialog(ctx);
        self.apps_dialog(ctx);
        self.about_dialog(ctx);
        self.update_dialog(ctx);
        self.rename_dialog(ctx);
        self.remove_dialog(ctx);
        self.erase_dialog(ctx);
        self.end_dialog(ctx);
        self.reset_dialog(ctx);
        self.drawer(ctx);
    }

    fn new_dialog(&mut self, ctx: &Context) {
        let Some(mut new) = self.new.take() else { return };
        let (mut go, mut close) = (false, false);
        let modal = dialog(ctx, "new").show(ctx, |ui| {
            ui.set_width(width(ctx));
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
            go = self.new_form(ui, &mut new);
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

    /// Two questions, nothing to type: which app, and how many. Answers whether to go ahead.
    pub(crate) fn new_form(&mut self, ui: &mut egui::Ui, new: &mut NewDialog) -> bool {
        let good = |i: &Installed| i.problem.is_none();
        let apps: Vec<Installed> = self.snap.iter().flat_map(|s| s.installed.clone()).filter(good).collect();
        let columns = if ui.available_width() > 330.0 { 2 } else { 1 };
        let gap = space::S;
        let wide = ((ui.available_width() - gap * (columns - 1) as f32) / columns as f32).floor();
        for line in apps.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for app in line {
                    let (on, icon) = (new.app == app.adapter.id, self.icon(&app.path));
                    let choice = parts::choice(ui, on, icon, app.adapter.short_name(), wide);
                    parts::tag(&choice, format!("new.app.{}", app.adapter.id));
                    if choice.clicked() {
                        new.app = app.adapter.id.to_owned();
                    }
                }
            });
        }
        ui.add_space(space::S);
        let count = parts::number_in(&new.count, MOST_COPIES);
        let mut go = false;
        ui.horizontal(|ui| {
            go = parts::number_box(ui, &mut new.count, MOST_COPIES, "How many", 116.0);
            let label = if count == 1 { "Open new copy".to_owned() } else { format!("Open {count} new copies") };
            let ready = !apps.is_empty() && !self.is_creating(&new.app);
            let button = parts::filled(ui, ready, &label, vec2(ui.available_width(), 36.0));
            parts::tag(&button, "new.go");
            go |= button.clicked();
        });
        if count > 1 {
            parts::small(ui, "They open one after another, so you can sign in to each.");
        }
        go
    }

    /// What works with RunApart, what of it is here, and where to get the rest.
    fn apps_dialog(&mut self, ctx: &Context) {
        if !self.apps_open {
            return;
        }
        let mut close = false;
        let modal = dialog(ctx, "apps").show(ctx, |ui| {
            ui.set_width(width(ctx));
            ui.label(theme::text("Add app", theme::section()));
            parts::muted(ui, "Install an app the usual way, and it appears here by itself.");
            ui.add_space(space::S);
            // Those that cannot be used at the moment come last.
            let (paused, usable): (Vec<&Adapter>, Vec<&Adapter>) = ADAPTERS.iter().partition(|a| a.paused.is_some());
            let most = (ctx.content_rect().height() - 220.0).max(100.0);
            egui::ScrollArea::vertical().id_salt("all apps").max_height(most).show(ui, |ui| {
                for app in usable.into_iter().chain(paused) {
                    let here = self.installed(app.id).cloned();
                    let picture = here.as_ref().and_then(|i| self.icon(&i.path));
                    ui.horizontal(|ui| {
                        ui.set_height(44.0);
                        parts::app_icon(ui, picture, app.name, 32.0);
                        ui.add_space(space::XS);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let state = match &here {
                                _ if app.paused.is_some() => {
                                    Some(("Unavailable", app.paused.unwrap_or_default().to_owned()))
                                }
                                Some(Installed { problem: Some(why), .. }) => Some(("Needs review", why.clone())),
                                Some(_) => Some(match app.accounts_tried {
                                    Some(version) => (
                                        "Accounts tested",
                                        format!("Two accounts side by side, with version {version}."),
                                    ),
                                    None => ("In testing", IN_TESTING.to_owned()),
                                }),
                                None => None,
                            };
                            if let Some((state, why)) = state {
                                let muted = egui::RichText::new(state).small().color(colors().muted);
                                ui.label(muted).on_hover_text(why);
                            } else {
                                let get = parts::secondary(ui, true, "Get it");
                                parts::name(&get, Role::Link, &format!("Get {} from its maker", app.name));
                                parts::tag(&get, format!("get.{}", app.id));
                                if get.clicked() {
                                    self.actions.push_back(Action::OpenLink(app.website));
                                }
                            }
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.add(egui::Label::new(app.name).truncate());
                            });
                        });
                    });
                }
            });
            dialog_buttons(ui, |ui| {
                close = parts::primary(ui, true, "Done").clicked();
                if parts::sized(ui, true, "Look again", vec2(0.0, 36.0)).clicked() {
                    self.actions.push_back(Action::LookAgain);
                }
                if parts::quiet(ui, "Request an app").clicked() {
                    self.actions.push_back(Action::OpenLink(links::REQUEST_APP));
                }
            });
        });
        if close || modal.should_close() {
            self.apps_open = false;
        }
    }

    fn rename_dialog(&mut self, ctx: &Context) {
        let Some(rename) = &mut self.rename else { return };
        let (mut save, mut close) = (false, false);
        let modal = dialog(ctx, "rename").show(ctx, |ui| {
            ui.set_width(width(ctx));
            ui.label(theme::text("Name and mark", egui::TextStyle::Heading).size(17.0));
            ui.add_space(space::S);
            ui.horizontal(|ui| {
                parts::mark_picker(ui, &mut rename.draft, 38.0);
                ui.add_space(space::S);
                let font = theme::font(14.5, egui::FontFamily::Proportional);
                let mut edit = TextEdit::singleline(&mut rename.draft.label)
                    .font(font)
                    .char_limit(MAX_LABEL_CHARS)
                    .desired_width(f32::INFINITY)
                    .margin(Margin::symmetric(10, 9))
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
                close = parts::sized(ui, true, "Cancel", vec2(0.0, 36.0)).clicked();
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
                close = parts::sized(ui, !working, "Keep it", vec2(0.0, 36.0)).clicked();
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
                close = parts::sized(ui, !working, "Keep it", vec2(0.0, 36.0)).clicked();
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
                close = parts::sized(ui, true, "Keep as it is", vec2(0.0, 36.0)).clicked();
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
                close = parts::sized(ui, true, "Let it run", vec2(0.0, 36.0)).clicked();
            });
        });
        if go {
            self.actions.push_back(Action::End);
        } else if close || modal.should_close() {
            self.end = None;
        }
    }
}

fn title(ui: &mut egui::Ui, account: &Profile, words: &str) {
    ui.horizontal(|ui| {
        parts::mark(ui, &look(account), 36.0);
        ui.add_space(space::XS);
        ui.add(egui::Label::new(theme::text(words, egui::TextStyle::Heading).size(17.0)).wrap());
    });
    ui.add_space(space::XS);
}
