//! Draws every screen with made-up profiles, checks what is on it by its spoken names, and can
//! save pictures: `RUNAPART_PICTURES=<folder> cargo test -p runapart --test screens`.

use std::collections::HashMap;

use eframe::egui::{self, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use runapart_app::app::{Action, App, Page, Subject};
use runapart_app::jobs::{Event, Snapshot};
use runapart_core::Error;
use runapart_core::adapter::{self, ADAPTERS};
use runapart_core::catalog::Catalog;
use runapart_core::engine::{BrowserOption, Draft, Inspection, Preview, PreviewItem, Readiness};
use runapart_core::model::*;
use runapart_core::platform::InstalledApp;
use runapart_core::process::RunState;
use uuid::Uuid;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn evidence(adapter: &str, version: &str, outcome: Outcome, detail: &str) -> Evidence {
    Evidence {
        adapter: adapter.into(),
        revision: 1,
        app_version: version.into(),
        os: "macos".into(),
        arch: "aarch64".into(),
        method: if adapter == "vs-code" { Method::LaunchCheck } else { Method::BrowserFixture },
        outcome,
        detail: detail.into(),
        at: 1_798_540_000,
    }
}

fn profile(n: u128, app: &str, label: &str, color: ProfileColor, icon: ProfileIcon, route: Route) -> Profile {
    Profile {
        id: id(n),
        app: app.into(),
        label: label.into(),
        color,
        icon,
        route,
        dir: "abcdefghjk".into(),
        created_at: 1_798_500_000,
        archived_at: None,
        last_opened: Some(1_798_540_000),
        sign_in: SignIn::Confirmed,
        shortcut: None,
    }
}

fn identity(name: &str, version: &str, bundle: &str, team: &str) -> AppIdentity {
    AppIdentity {
        name: name.into(),
        version: version.into(),
        identifier: bundle.into(),
        signer: Some(team.into()),
        path: format!("/Applications/{name}.app").into(),
        executable: format!("/Applications/{name}.app/Contents/MacOS/{name}").into(),
        packaging: Packaging::MacBundle,
    }
}

fn snapshot(with_profiles: bool) -> Snapshot {
    use ProfileColor as C;
    use ProfileIcon as I;
    let web = |url: &str| Route::Web { adapter: "google-chrome".into(), url: url.into() };
    let chrome = identity("Google Chrome", "159.0.8154.59", "com.google.Chrome", "EQHXZ8M8AV");
    let pass = evidence(
        "google-chrome",
        "159.0.8154.59",
        Outcome::Pass,
        "2 profiles kept their own cookies and storage while open together and after reopening in reverse order. This tests the browser, not website accounts.",
    );
    let mut metadata = Metadata::default();
    if with_profiles {
        metadata.apps = [("claude", "Claude"), ("chatgpt", "ChatGPT"), ("vs-code", "VS Code")]
            .map(|(key, name)| AppEntry { key: key.into(), name: name.into() })
            .to_vec();
        metadata.profiles = vec![
            profile(1, "claude", "Personal", C::Blue, I::Person, web("https://claude.ai/")),
            profile(2, "claude", "Work", C::Green, I::Briefcase, web("https://claude.ai/")),
            profile(3, "claude", "Client", C::Amber, I::Handshake, web("https://claude.ai/")),
            profile(4, "chatgpt", "Personal", C::Blue, I::Person, web("https://chatgpt.com/")),
            profile(5, "chatgpt", "Client", C::Amber, I::Handshake, web("https://chatgpt.com/")),
            profile(6, "vs-code", "Client", C::Amber, I::Handshake, Route::Desktop { adapter: "vs-code".into() }),
        ];
        metadata.profiles.push(Profile {
            archived_at: Some(1_798_540_000),
            ..profile(7, "claude", "Old project", C::Slate, I::Flask, web("https://claude.ai/"))
        });
        metadata.workspaces = vec![Workspace {
            id: id(50),
            name: "Client A".into(),
            items: [3, 5, 6].map(|n| WorkspaceItem { profile: id(n), folder: None }).to_vec(),
        }];
    }
    let mut readiness: HashMap<String, Readiness> =
        ADAPTERS.iter().map(|a| (a.id.to_owned(), Readiness::NotInstalled)).collect();
    readiness.insert("google-chrome".into(), Readiness::Ready(pass.clone()));
    readiness.insert(
        "vs-code".into(),
        Readiness::Ready(evidence("vs-code", "1.150.0", Outcome::Pass, "Two empty copies ran side by side, each with its own folder, and the normal folder did not change. Signing in with two accounts was not tested.")),
    );
    readiness.insert("claude-desktop".into(), Readiness::NeedsCheck { previous: None });
    for a in ADAPTERS {
        if let adapter::Gate::Hold(why) = a.gate {
            readiness.insert(a.id.into(), Readiness::Held(why.into()));
        }
    }
    Snapshot {
        metadata,
        browsers: vec![
            BrowserOption {
                adapter: adapter::get("google-chrome").unwrap(),
                app: Some(chrome),
                readiness: Readiness::Ready(pass),
            },
            BrowserOption {
                adapter: adapter::get("microsoft-edge").unwrap(),
                app: None,
                readiness: Readiness::NotInstalled,
            },
        ],
        readiness,
    }
}

fn harness(mut app: App, theme: Theme, size: egui::Vec2) -> Harness<'static, App> {
    app.set_theme(if theme == Theme::Dark { ThemeChoice::Dark } else { ThemeChoice::Light });
    let mut ready = false;
    let mut harness =
        Harness::builder().with_size(size).with_pixels_per_point(2.0).with_theme(theme).wgpu().build_ui_state(
            move |ui, app: &mut App| {
                if !ready {
                    runapart_app::theme::install(ui.ctx());
                    ui.ctx().set_theme(theme);
                    ready = true;
                    return;
                }
                app.show(ui);
            },
            app,
        );
    harness.run_steps(6);
    harness
}

fn sample() -> App {
    let states = [(1, RunState::Running(100)), (2, RunState::Running(101))].map(|(n, s)| (id(n), s)).into();
    App::preview(snapshot(true), states)
}

fn do_action(h: &mut Harness<'static, App>, action: Action) {
    let ctx = h.ctx.clone();
    h.state_mut().act(&ctx, action);
    h.run_steps(6);
}

fn tell(h: &mut Harness<'static, App>, event: Event) {
    let ctx = h.ctx.clone();
    h.state_mut().receive(&ctx, event);
    h.run_steps(6);
}

fn picture(h: &mut Harness<'static, App>, name: &str) {
    if let Some(dir) = std::env::var_os("RUNAPART_PICTURES") {
        h.render().expect("render").save(std::path::Path::new(&dir).join(format!("{name}.png"))).expect("save");
    }
}

const NORMAL: egui::Vec2 = vec2(1000.0, 700.0);

#[test]
fn first_start_offers_the_three_ways_to_add() {
    for theme in [Theme::Light, Theme::Dark] {
        let mut h = harness(App::preview(snapshot(false), HashMap::new()), theme, NORMAL);
        h.get_by_label("Drop an app here");
        h.get_by_label("Choose installed app");
        h.get_by_label("Add website");
        picture(&mut h, &format!("empty-{theme:?}").to_lowercase());
    }
}

#[test]
fn the_list_says_in_words_what_is_open() {
    for theme in [Theme::Light, Theme::Dark] {
        let mut h = harness(sample(), theme, NORMAL);
        assert_eq!(h.get_all_by_label("Show").count(), 2);
        assert_eq!(h.get_all_by_label("Closed").count(), 4);
        assert!(h.query_by_label_contains("sign-in not tested").is_some());
        picture(&mut h, &format!("profiles-{theme:?}").to_lowercase());
    }
}

#[test]
fn details_explain_what_is_shared() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    do_action(&mut h, Action::Select(Some(id(6))));
    h.get_by_label("What stays separate?");
    for area in adapter::AREAS {
        assert!(h.query_all_by_label(area).count() >= 1, "{area}");
    }
    picture(&mut h, "details-light");
}

#[test]
fn adding_shows_identity_before_creating() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    h.state_mut().set_installed(
        ["Calendar", "Claude", "Google Chrome", "Notes", "Visual Studio Code"]
            .map(|n| InstalledApp { name: n.into(), path: format!("/Applications/{n}.app").into() })
            .to_vec(),
    );
    do_action(&mut h, Action::Go(Page::Add));
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Website address");
    picture(&mut h, "add-light");

    let app = identity("Claude", "19.9903.1", "com.anthropic.claudefordesktop", "Q6L2SF6YDW");
    tell(
        &mut h,
        Event::Inspected(Ok(Box::new(Inspection {
            app,
            adapter: adapter::get("claude-desktop"),
            readiness: Readiness::NeedsCheck { previous: None },
            website: Catalog::built_in().get("claude"),
        }))),
    );
    assert_eq!(h.state().page(), Page::Review);
    assert!(h.query_all_by_label("19.9903.1").count() >= 1);
    assert!(h.query_all_by_label_contains("team Q6L2SF6YDW").count() >= 1);
    assert!(h.query_all_by_label("Name of profile 3").count() >= 1);
    // The names "Personal", "Work" and "Client" are taken in this list.
    assert!(h.query_all_by_value("Personal 2").count() >= 1);
    picture(&mut h, "review-light");
    h.get_by_label("One profile more").click();
    h.run_steps(4);
    assert!(h.query_all_by_label("Name of profile 4").count() >= 1);
}

#[test]
fn an_app_that_shares_its_sign_in_cannot_be_created() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    let record = Catalog::built_in().get("google-antigravity-app").unwrap();
    do_action(&mut h, Action::Choose(Subject::Record(record)));
    assert!(h.query_by_label("Create profiles").is_none());
    assert!(h.query_by_label_contains("sign-in is shared by every copy").is_some());
    picture(&mut h, "blocked-light");
}

#[test]
fn sign_in_is_guided_one_profile_at_a_time() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    do_action(&mut h, Action::Guide(vec![id(1), id(3)]));
    h.get_by_label("Where did the sign-in arrive?");
    picture(&mut h, "signin-light");
    h.get_by_label("In another window").click();
    h.run_steps(4);
    assert!(h.query_by_label_contains("now signed in to the other window").is_some());
    h.get_by_label("In Personal").click();
    h.run_steps(4);
    h.get_by_label("Open Client");
    h.get_by_label("Finish later").click();
    h.run_steps(4);
    assert_eq!(h.state().page(), Page::Profiles);
}

#[test]
fn an_updated_app_asks_for_a_check_first() {
    let mut h = harness(sample(), Theme::Dark, NORMAL);
    let result =
        Err(Error::CheckNeeded { adapter: "google-chrome".into(), app: "Google Chrome".into(), version: "160".into() });
    tell(&mut h, Event::Opened { id: id(3), result });
    h.get_by_label("Start check");
    picture(&mut h, "check-dark");
}

#[test]
fn removing_needs_a_second_step_and_shows_the_size() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    do_action(&mut h, Action::AskRemove(id(7)));
    tell(&mut h, Event::Size { id: id(7), bytes: 412_000_000 });
    assert!(h.query_by_label_contains("412.0 MB").is_some());
    h.get_by_label("Keep profile");
    picture(&mut h, "remove-light");
}

#[test]
fn workspaces_preview_before_opening() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    do_action(&mut h, Action::Go(Page::Workspaces));
    picture(&mut h, "workspaces-light");
    do_action(&mut h, Action::PreviewWorkspace(id(50)));
    let snap = snapshot(true);
    let items = [3, 5, 6]
        .map(|n| {
            let profile = snap.metadata.profile(id(n)).unwrap().clone();
            PreviewItem {
                app_name: snap.metadata.app_name(&profile.app).into(),
                folder: (n == 6).then(|| "/Users/sample/Projects/client-a".into()),
                running: n == 5,
                problem: None,
                profile,
            }
        })
        .to_vec();
    tell(
        &mut h,
        Event::Preview(
            id(50),
            Ok(Preview {
                items,
                warnings: vec!["Only 1.9 GB of memory is free. Opening 2 more may slow this computer down.".into()],
            }),
        ),
    );
    h.get_by_label("Open workspace");
    picture(&mut h, "workspace-open-light");
    do_action(&mut h, Action::CloseWorkspaceRun);
    do_action(&mut h, Action::EditWorkspace(Some(id(50))));
    picture(&mut h, "workspace-edit-light");
}

#[test]
fn compatibility_and_settings_render() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    do_action(&mut h, Action::Go(Page::Compatibility));
    assert!(h.query_all_by_label("Not available").count() >= 3);
    picture(&mut h, "compatibility-light");
    do_action(&mut h, Action::Go(Page::Settings));
    picture(&mut h, "settings-light");
}

#[test]
fn small_windows_large_text_and_other_scripts_fit() {
    let mut snap = snapshot(true);
    snap.metadata.settings.text_scale = 1.5;
    snap.metadata.profiles[0].label = "Личный Ünïcödé".into();
    snap.metadata.profiles[1].label = "A very long profile name that fills it".into();
    let mut h = harness(App::preview(snap, HashMap::new()), Theme::Light, vec2(620.0, 560.0));
    picture(&mut h, "small-light");
}

#[test]
fn every_control_has_a_name_and_the_keyboard_reaches_the_first_action() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    for page in [Page::Profiles, Page::Add, Page::Workspaces, Page::Compatibility, Page::Settings] {
        h.state_mut().set_installed(vec![]);
        do_action(&mut h, Action::Go(page));
        unnamed(h.root(), page);
    }
    do_action(&mut h, Action::Go(Page::Profiles));
    for _ in 0..12 {
        h.key_press(egui::Key::Tab);
        h.run_steps(2);
    }
    assert!(h.ctx.memory(|m| m.focused()).is_some(), "Tab moves focus");
    let _ = Draft::suggestions(1);
}

fn unnamed(node: egui_kittest::Node<'_>, page: Page) {
    use egui::accesskit::Role;
    for child in node.children_recursive() {
        let data = child.accesskit_node();
        if matches!(
            data.role(),
            Role::Button
                | Role::CheckBox
                | Role::RadioButton
                | Role::TextInput
                | Role::ComboBox
                | Role::Tab
                | Role::Slider
        ) {
            let label = data.label().unwrap_or_default();
            assert!(
                label.chars().any(char::is_alphanumeric),
                "{page:?}: a {:?} has no readable name ({label:?})",
                data.role()
            );
        }
    }
}
