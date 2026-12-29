//! Draws every screen with made-up profiles, checks what is on it by its spoken names, and can
//! save pictures: `RUNAPART_PICTURES=<folder> cargo test -p runapart --test screens`.

use std::collections::HashMap;

use eframe::egui::{self, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use runapart_app::app::{Action, AddFilter, App, Page, Subject};
use runapart_app::jobs::{Event, Snapshot};
use runapart_core::Error;
use runapart_core::adapter::{self, ADAPTERS};
use runapart_core::catalog::Catalog;
use runapart_core::engine::{BrowserOption, Inspection, Opened, Preview, PreviewItem, Readiness};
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
        favorite: false,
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
        app_paths: HashMap::new(),
        opens_at_login: Some(false),
    }
}

fn harness(mut app: App, theme: Theme, size: egui::Vec2) -> Harness<'static, App> {
    if let Some(settings) = app.settings_mut() {
        settings.theme = if theme == Theme::Dark { ThemeChoice::Dark } else { ThemeChoice::Light };
        settings.reduce_motion = true;
    }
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

const NORMAL: egui::Vec2 = vec2(1120.0, 740.0);
const SMALL: egui::Vec2 = vec2(720.0, 540.0);
const LARGE: egui::Vec2 = vec2(1440.0, 900.0);
const SIZES: [(egui::Vec2, &str); 3] = [(SMALL, "720"), (NORMAL, "1120"), (LARGE, "1440")];

fn press(h: &mut Harness<'static, App>, key: egui::Key) {
    h.key_press(key);
    h.run_steps(4);
}

fn command(h: &mut Harness<'static, App>, key: egui::Key) {
    h.key_press_modifiers(egui::Modifiers::COMMAND, key);
    h.run_steps(4);
}

fn click(h: &mut Harness<'static, App>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(6);
}

fn has(h: &Harness<'static, App>, words: &str) -> bool {
    h.query_all_by_label_contains(words).count() > 0
}

fn sent(h: &Harness<'static, App>, what: &str) -> usize {
    h.state().sent().iter().filter(|s| **s == what).count()
}

/// Stands in for the engine: changes the saved profiles and reports back, as the real one does.
fn save(h: &mut Harness<'static, App>, snap: &mut Snapshot, change: impl FnOnce(&mut Metadata)) {
    change(&mut snap.metadata);
    let settings = snap.metadata.settings.clone();
    let mut next = snap.clone();
    next.metadata.settings = Settings { reduce_motion: true, theme: ThemeChoice::Light, ..settings };
    tell(h, Event::Loaded(Ok(Box::new(next))));
}

#[test]
fn three_profiles_from_nothing_to_archive_and_back() {
    let mut snap = snapshot(false);
    let mut h = harness(App::preview(snap.clone(), HashMap::new()), Theme::Light, NORMAL);

    // Add the website and create the three suggested profiles.
    click(&mut h, "Add website");
    assert_eq!(h.state().page(), Page::Add);
    h.get_by_label_contains("Claude. claude.ai").click();
    h.run_steps(6);
    assert_eq!(h.state().page(), Page::Review);
    let names: Vec<_> = h.state().drafts().into_iter().map(|d| d.label).collect();
    assert_eq!(names, ["Personal", "Work", "Client"]);
    click(&mut h, "Create 3 profiles");
    assert_eq!(sent(&h, "create"), 1);
    let full = snapshot(true).metadata;
    let created: Vec<Profile> = full.profiles[..3]
        .iter()
        .map(|p| Profile { last_opened: None, sign_in: SignIn::NotConfirmed, ..p.clone() })
        .collect();
    save(&mut h, &mut snap, |m| {
        m.apps = full.apps[..1].to_vec();
        m.profiles = created.clone();
    });
    tell(&mut h, Event::Created(Ok(created)));
    assert!(has(&h, "Step 1 of 3"));
    click(&mut h, "Finish later");

    // Find "Client" by typing. Searching and choosing never open anything.
    command(&mut h, egui::Key::K);
    h.get_by_label("Search profiles").type_text("client");
    h.run_steps(6);
    assert!(has(&h, "Claude, Client, Claude website in Google Chrome"));
    assert!(!has(&h, "Claude, Work, "));
    press(&mut h, egui::Key::Enter);
    assert_eq!(h.state().selection(), Some(id(3)));
    assert_eq!(sent(&h, "open"), 0);
    save(&mut h, &mut snap, |m| {
        for p in &mut m.profiles {
            p.last_opened = Some(1_798_540_000);
        }
    });

    // Enter opens it, and pressing again while it opens does nothing more.
    press(&mut h, egui::Key::Enter);
    press(&mut h, egui::Key::Enter);
    do_action(&mut h, Action::Open(id(3)));
    assert_eq!(sent(&h, "open"), 1, "one launch, however often it is asked for");
    assert!(has(&h, "Opening…"));
    tell(&mut h, Event::Opened { id: id(3), result: Ok(Opened::Started(7)) });
    assert!(h.query_by_label("Focus Claude, Client").is_some());

    // Rename it. The other two keep their names.
    press(&mut h, egui::Key::F2);
    let field = h.get_by_label("Name of this Claude profile");
    field.focus();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by_label("Name of this Claude profile").type_text("Client North");
    h.run_steps(4);
    press(&mut h, egui::Key::Enter);
    assert_eq!(sent(&h, "rename"), 1);
    save(&mut h, &mut snap, |m| m.profiles[2].label = "Client North".into());
    assert!(has(&h, "Claude, Client North, "));

    // The browser updated: opening stops until the new version is checked, then goes on by itself.
    tell(&mut h, Event::States { states: Ok(HashMap::new()), originals: Default::default() });
    let ready = snap.readiness.clone();
    snap.readiness.insert("google-chrome".into(), Readiness::NeedsCheck { previous: Some("159.0.8154.59".into()) });
    save(&mut h, &mut snap, |_| {});
    assert!(has(&h, "App updated, needs a new check"));
    click(&mut h, "Review update Claude, Client North");
    assert!(has(&h, "Google Chrome was updated"));
    click(&mut h, "Start check");
    assert_eq!(sent(&h, "check"), 1);
    snap.readiness = ready;
    save(&mut h, &mut snap, |_| {});
    tell(&mut h, Event::Checked(Ok(evidence("google-chrome", "160.0", Outcome::Pass, "Separate."))));
    assert_eq!(sent(&h, "open"), 2);
    tell(&mut h, Event::Opened { id: id(3), result: Ok(Opened::Started(8)) });

    // Archive after it is closed, then undo.
    tell(&mut h, Event::States { states: Ok(HashMap::new()), originals: Default::default() });
    do_action(&mut h, Action::Archive(id(3)));
    save(&mut h, &mut snap, |m| m.profiles[2].archived_at = Some(1));
    tell(&mut h, Event::Archived(id(3), Ok(())));
    do_action(&mut h, Action::ClearSearch);
    assert!(!has(&h, "Claude, Client North, "));
    click(&mut h, "Undo");
    assert_eq!(sent(&h, "restore"), 1);
    save(&mut h, &mut snap, |m| m.profiles[2].archived_at = None);
    assert_eq!(h.state().selection(), Some(id(3)));
    for label in ["Personal", "Work", "Client North"] {
        assert!(has(&h, &format!("Claude, {label}, ")), "{label}");
    }
}

#[test]
fn first_start_offers_the_three_ways_to_add() {
    for theme in [Theme::Light, Theme::Dark] {
        let mut h = harness(App::preview(snapshot(false), HashMap::new()), theme, NORMAL);
        h.get_by_label("Drop an app here");
        h.get_by_label("Choose installed app");
        h.get_by_label("Add website");
        assert!(has(&h, "Each new profile starts signed out."));
        picture(&mut h, &format!("empty-{theme:?}").to_lowercase());
    }
    let mut h = harness(App::preview(snapshot(false), HashMap::new()), Theme::Light, SMALL);
    picture(&mut h, "empty-720");
}

#[test]
fn the_list_says_in_words_what_is_open() {
    for theme in [Theme::Light, Theme::Dark] {
        for (size, name) in SIZES {
            let mut h = harness(sample(), theme, size);
            assert!(h.query_by_label("Focus Claude, Personal").is_some());
            assert!(h.query_by_label("Open Claude, Client").is_some());
            assert!(has(&h, "Claude, Client, Claude website in Google Chrome, Not open"));
            do_action(&mut h, Action::Select(Some(id(3))));
            picture(&mut h, &format!("profiles-{theme:?}-{name}").to_lowercase());
        }
    }
}

#[test]
fn choosing_a_row_never_opens_it() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    h.get_by_label_contains("Claude, Client, Claude website").click();
    h.run_steps(4);
    assert_eq!(h.state().selection(), Some(id(3)));
    assert_eq!(sent(&h, "open"), 0);
    // Arrow keys move by what is on screen, and the selection stays with the profile when the
    // order changes.
    press(&mut h, egui::Key::ArrowDown);
    assert_eq!(h.state().selection(), Some(id(4)));
    let mut snap = snapshot(true);
    save(&mut h, &mut snap, |m| m.profiles[4].favorite = true);
    assert_eq!(h.state().selection(), Some(id(4)));
    press(&mut h, egui::Key::ArrowUp);
    assert_eq!(h.state().selection(), Some(id(5)), "the favourite is now above it");
    press(&mut h, egui::Key::Space);
    assert!(has(&h, "What stays separate?"));
    press(&mut h, egui::Key::Escape);
    assert!(!has(&h, "What stays separate?"));
    assert_eq!(sent(&h, "open"), 0);
}

/// Enter acts on the focused row, so the highlighted row and the focused row must never differ.
fn focus_is_on(h: &Harness<'static, App>, what: &str) {
    let row = h.get_by_label_contains(what);
    assert!(row.accesskit_node().is_focused(), "{what} has the keyboard");
    assert_eq!(row.accesskit_node().is_selected(), Some(true), "{what} is highlighted");
}

#[test]
fn the_highlight_and_the_keyboard_are_always_on_the_same_row() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    // Nothing had the keyboard before.
    press(&mut h, egui::Key::ArrowDown);
    focus_is_on(&h, "Claude, Personal, Claude website");
    press(&mut h, egui::Key::ArrowDown);
    focus_is_on(&h, "Claude, Work, Claude website");
    // From the search field.
    command(&mut h, egui::Key::K);
    press(&mut h, egui::Key::ArrowDown);
    focus_is_on(&h, "Claude, Personal, Claude website");
    // With Tab, past the buttons of the first row.
    for _ in 0..3 {
        press(&mut h, egui::Key::Tab);
    }
    focus_is_on(&h, "Claude, Work, Claude website");
    press(&mut h, egui::Key::ArrowUp);
    focus_is_on(&h, "Claude, Personal, Claude website");
}

#[test]
fn menus_are_only_as_wide_as_their_words() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    click(&mut h, "More for Claude, Client");
    let width = h.get_by_label("Rename").rect().width();
    assert!(width < 260.0, "{width}");
    assert!(h.query_by_label("Archive").is_some());
    picture(&mut h, "menu");
    press(&mut h, egui::Key::Escape);
    do_action(&mut h, Action::Rename(id(3)));
    h.get_by_label_contains("Change mark of Client").click();
    h.run_steps(6);
    assert!(h.query_by_label("Green").is_some());
    picture(&mut h, "mark-picker");
}

#[test]
fn keys_typed_into_a_field_stay_there() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    do_action(&mut h, Action::Select(Some(id(3))));
    do_action(&mut h, Action::Rename(id(3)));
    for key in [egui::Key::Space, egui::Key::ArrowDown, egui::Key::Home] {
        press(&mut h, key);
    }
    assert_eq!(h.state().selection(), Some(id(3)));
    assert!(!has(&h, "What stays separate?"));
    press(&mut h, egui::Key::Escape);
    assert!(h.query_by_label("Name of this Claude profile").is_none());
    assert_eq!(sent(&h, "rename"), 0);
}

#[test]
fn searching_without_a_match_is_not_the_first_start() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    command(&mut h, egui::Key::K);
    h.get_by_label("Search profiles").type_text("zzz");
    h.run_steps(6);
    h.get_by_label("No matching profiles");
    assert!(h.query_by_label("Drop an app here").is_none());
    picture(&mut h, "no-match");
    click(&mut h, "Clear search");
    assert!(h.query_by_label("Open Claude, Client").is_some());
}

#[test]
fn a_failed_open_explains_itself_in_its_row() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    do_action(&mut h, Action::Open(id(3)));
    let why = "Google Chrome closed again right after opening.";
    tell(&mut h, Event::Opened { id: id(3), result: Err(Error::Launch(why.into())) });
    assert!(has(&h, why));
    picture(&mut h, "row-problem");
    click(&mut h, "Try again");
    assert_eq!(sent(&h, "open"), 2);
    tell(&mut h, Event::Opened { id: id(3), result: Ok(Opened::Started(9)) });
    assert!(!has(&h, why));
}

#[test]
fn details_explain_what_is_shared() {
    for (size, name) in SIZES {
        let mut h = harness(sample(), Theme::Light, size);
        do_action(&mut h, Action::Select(Some(id(6))));
        do_action(&mut h, Action::Details(true));
        h.get_by_label("What stays separate?");
        for area in adapter::AREAS {
            assert!(has(&h, area), "{area}");
        }
        picture(&mut h, &format!("details-light-{name}"));
        if size == SMALL {
            click(&mut h, "Back to profiles");
            assert!(h.query_by_label("Open Claude, Client").is_some());
        }
    }
    let mut h = harness(sample(), Theme::Dark, NORMAL);
    do_action(&mut h, Action::Select(Some(id(2))));
    do_action(&mut h, Action::Details(true));
    picture(&mut h, "details-dark");
}

fn claude_app() -> Inspection {
    Inspection {
        app: identity("Claude", "19.9903.1", "com.anthropic.claudefordesktop", "Q6L2SF6YDW"),
        adapter: adapter::get("claude-desktop"),
        readiness: Readiness::NeedsCheck { previous: None },
        website: Catalog::built_in().get("claude"),
    }
}

#[test]
fn adding_shows_identity_before_creating() {
    for (theme, size, name) in
        [(Theme::Light, NORMAL, "light"), (Theme::Dark, NORMAL, "dark"), (Theme::Light, SMALL, "720")]
    {
        let mut h = harness(sample(), theme, size);
        h.state_mut().set_installed(
            ["Calendar", "Claude", "Google Chrome", "Notes", "Visual Studio Code"]
                .map(|n| InstalledApp { name: n.into(), path: format!("/Applications/{n}.app").into() })
                .to_vec(),
        );
        do_action(&mut h, Action::Add(AddFilter::All));
        assert!(has(&h, "type an address"));
        picture(&mut h, &format!("add-{name}"));

        do_action(&mut h, Action::Pick("/Applications/Claude.app".into()));
        let asked = h.state().asked();
        tell(&mut h, Event::Inspected(asked - 1, Err(Error::Launch("an old answer".into()))));
        assert!(!has(&h, "an old answer"), "a late answer to another question is ignored");
        tell(&mut h, Event::Inspected(asked, Ok(Box::new(claude_app()))));
        assert_eq!(h.state().page(), Page::Review);
        assert!(has(&h, "Version 19.9903.1"));
        assert!(has(&h, "team Q6L2SF6YDW"));
        // The names "Personal", "Work" and "Client" are taken in this list.
        assert_eq!(h.state().drafts()[0].label, "Personal 2");
        picture(&mut h, &format!("review-{name}"));

        // Going back and forward keeps what was typed.
        click(&mut h, "One profile more");
        h.get_by_label("Name of profile 4").focus();
        h.run_steps(2);
        h.get_by_label("Name of profile 4").type_text(" extra");
        h.run_steps(4);
        let typed = h.state().drafts()[3].label.clone();
        assert!(typed.ends_with("extra"), "{typed}");
        press(&mut h, egui::Key::Escape);
        do_action(&mut h, Action::Go(Page::Add));
        let asked = h.state().asked();
        tell(&mut h, Event::Inspected(asked, Ok(Box::new(claude_app()))));
        assert_eq!(h.state().drafts()[3].label, typed);

        // A refusal stays on the page, with the input.
        click(&mut h, "Create 4 profiles");
        tell(&mut h, Event::Created(Err(Error::Launch("The disk is full.".into()))));
        assert!(has(&h, "The disk is full."));
        assert_eq!(h.state().drafts().len(), 4);
    }
}

#[test]
fn a_rejected_drop_says_why_and_stays_on_the_page() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    do_action(&mut h, Action::Add(AddFilter::All));
    h.state_mut().set_installed(vec![]);
    do_action(&mut h, Action::Pick("/tmp/notes.pdf".into()));
    let asked = h.state().asked();
    tell(
        &mut h,
        Event::Inspected(
            asked,
            Err(Error::Invalid("notes.pdf is not an app. Drop an app, or choose one from the list.".into())),
        ),
    );
    assert_eq!(h.state().page(), Page::Add);
    assert!(has(&h, "notes.pdf"));
    picture(&mut h, "add-rejected");
}

#[test]
fn an_address_is_shown_in_full_before_it_is_used() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    do_action(&mut h, Action::Add(AddFilter::Websites));
    h.get_by_label_contains("type an address").type_text("app.example.com/login");
    h.run_steps(6);
    press(&mut h, egui::Key::Enter);
    assert_eq!(h.state().page(), Page::Review);
    assert!(has(&h, "Every profile will open app.example.com"));
    picture(&mut h, "review-website");
}

#[test]
fn an_app_that_shares_its_sign_in_cannot_be_created() {
    for theme in [Theme::Light, Theme::Dark] {
        let mut h = harness(sample(), theme, NORMAL);
        let record = Catalog::built_in().get("google-antigravity-app").unwrap();
        do_action(&mut h, Action::Choose(Subject::Record(record)));
        assert!(has(&h, "This version shares sign-in across local apps. Separate accounts are unavailable."));
        assert!(!has(&h, "Create 3 profiles"));
        picture(&mut h, &format!("blocked-{theme:?}").to_lowercase());
    }
}

#[test]
fn sign_in_is_guided_one_profile_at_a_time() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    do_action(&mut h, Action::Guide(vec![id(1), id(3)]));
    h.get_by_label("Confirm that Personal opened in the intended window");
    picture(&mut h, "signin-light");
    click(&mut h, "Wrong window");
    assert!(has(&h, "now signed in to the other window"));
    picture(&mut h, "signin-wrong");
    click(&mut h, "Try this profile again");
    click(&mut h, "Confirm window");
    h.get_by_label("Open Client");
    picture(&mut h, "signin-next");
    click(&mut h, "Finish later");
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
    // Page shortcuts stop while a dialog is in front.
    command(&mut h, egui::Key::N);
    assert_eq!(h.state().page(), Page::Profiles);
    press(&mut h, egui::Key::Escape);
    assert!(h.query_by_label("Start check").is_none());
}

#[test]
fn removing_needs_a_second_step_and_shows_the_size() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    do_action(&mut h, Action::AskRemove(id(7)));
    tell(&mut h, Event::Size { id: id(7), bytes: 412_000_000 });
    assert!(has(&h, "412.0 MB"));
    assert!(has(&h, "Remove Claude, Old project?"));
    picture(&mut h, "remove-light");
    click(&mut h, "Keep profile");
    assert_eq!(sent(&h, "remove"), 0);
}

fn preview(problem: Option<&str>) -> Preview {
    let snap = snapshot(true);
    let items = [3, 5, 6]
        .map(|n| {
            let profile = snap.metadata.profile(id(n)).unwrap().clone();
            PreviewItem {
                app_name: snap.metadata.app_name(&profile.app).into(),
                folder: (n == 6).then(|| "/Users/sample/Projects/client-a".into()),
                running: n == 5,
                problem: (n == 6).then(|| problem.map(str::to_owned)).flatten(),
                profile,
            }
        })
        .to_vec();
    let warnings = vec!["Only 1.9 GB of memory is free. Opening 2 more may slow this computer down.".into()];
    Preview { items, warnings }
}

#[test]
fn a_workspace_reports_each_profile_and_retries_only_what_failed() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    do_action(&mut h, Action::Go(Page::Workspaces));
    picture(&mut h, "workspaces-light");
    click(&mut h, "Open workspace Client A");
    tell(&mut h, Event::Preview(id(50), Ok(preview(None))));
    picture(&mut h, "workspace-open-light");
    click(&mut h, "Open workspace");
    assert_eq!(sent(&h, "open workspace"), 1);
    tell(&mut h, Event::WorkspaceItem { id: id(3), result: Ok(Opened::Started(1)) });
    tell(&mut h, Event::WorkspaceItem { id: id(5), result: Ok(Opened::AlreadyOpen { focused: true }) });
    let why = "The project folder is missing.";
    tell(&mut h, Event::WorkspaceItem { id: id(6), result: Err(Error::Launch(why.into())) });
    tell(&mut h, Event::WorkspaceDone);
    h.get_by_label("1 opened, 1 already open, 1 needs review");
    assert!(has(&h, why));
    picture(&mut h, "workspace-partial-light");
    click(&mut h, "Try 1 profile again");
    assert_eq!(sent(&h, "open workspace"), 2);
    assert_eq!(h.query_all_by_label_contains("Waiting").count(), 1, "only the failed one runs again");
    tell(&mut h, Event::WorkspaceItem { id: id(6), result: Ok(Opened::Started(2)) });
    tell(&mut h, Event::WorkspaceDone);
    h.get_by_label("2 opened, 1 already open");
    click(&mut h, "Done");

    do_action(&mut h, Action::EditWorkspace(Some(id(50))));
    picture(&mut h, "workspace-edit-light");
    let mut h = harness(App::preview(snapshot(false), HashMap::new()), Theme::Light, NORMAL);
    do_action(&mut h, Action::Go(Page::Workspaces));
    picture(&mut h, "workspaces-empty");
}

#[test]
fn compatibility_and_settings_render() {
    for (theme, size, name) in
        [(Theme::Light, NORMAL, "light"), (Theme::Dark, NORMAL, "dark"), (Theme::Light, SMALL, "720")]
    {
        let mut h = harness(sample(), theme, size);
        do_action(&mut h, Action::Go(Page::Compatibility));
        assert!(has(&h, "Tested apps and browsers"));
        picture(&mut h, &format!("compatibility-{name}"));
        command(&mut h, egui::Key::K);
        h.get_by_label("Search apps and tools").type_text("antigravity");
        h.run_steps(6);
        assert!(has(&h, "Antigravity"));
        picture(&mut h, &format!("compatibility-search-{name}"));
        do_action(&mut h, Action::Go(Page::Settings));
        picture(&mut h, &format!("settings-{name}"));
    }
}

#[test]
fn large_text_long_names_and_other_scripts_fit() {
    for (scale, size) in [(1.25, NORMAL), (1.5, SMALL), (2.0, NORMAL)] {
        let mut snap = snapshot(true);
        snap.metadata.settings.text_scale = scale;
        snap.metadata.profiles[0].label = "Личный Ünïcödé".into();
        snap.metadata.profiles[2].label = "فاطمہ کلائنٹ".into();
        snap.metadata.profiles[1].label = "A very long profile name that fills it".into();
        snap.metadata.profiles[1].favorite = true;
        let mut h = harness(App::preview(snap, HashMap::new()), Theme::Light, size);
        do_action(&mut h, Action::Select(Some(id(2))));
        picture(&mut h, &format!("text-{:.0}", scale * 100.0));
        do_action(&mut h, Action::Add(AddFilter::All));
        h.state_mut().set_installed(vec![]);
        h.run_steps(3);
        picture(&mut h, &format!("text-{:.0}-add", scale * 100.0));
        do_action(&mut h, Action::Go(Page::Settings));
        picture(&mut h, &format!("text-{:.0}-settings", scale * 100.0));
    }
}

#[test]
fn a_hundred_profiles_stay_easy_to_reach() {
    let mut snap = snapshot(true);
    let model = snap.metadata.profiles[0].clone();
    for n in 100..200_u128 {
        let label = format!("Client {n}");
        snap.metadata.profiles.push(Profile { id: id(n), label, icon: ProfileIcon::Letter, ..model.clone() });
    }
    let mut h = harness(App::preview(snap, HashMap::new()), Theme::Light, NORMAL);
    do_action(&mut h, Action::Select(Some(id(1))));
    picture(&mut h, "hundred");
    h.get_by_label_contains("Claude, Personal, Claude website").focus();
    h.run_steps(2);
    press(&mut h, egui::Key::End);
    assert_eq!(h.state().selection(), Some(id(6)), "End reaches the last row");
    let started = std::time::Instant::now();
    h.run_steps(20);
    let each = started.elapsed() / 20;
    assert!(each < std::time::Duration::from_millis(if cfg!(debug_assertions) { 250 } else { 40 }), "{each:?}");
}

#[test]
fn every_control_has_its_own_name() {
    let mut h = harness(sample(), Theme::Light, vec2(1120.0, 2400.0));
    h.state_mut().set_installed(vec![]);
    for page in [Page::Profiles, Page::Add, Page::Workspaces, Page::Compatibility, Page::Settings] {
        do_action(&mut h, Action::Go(page));
        let mut names = HashMap::<String, usize>::new();
        for child in h.root().children_recursive() {
            use egui::accesskit::Role;
            let data = child.accesskit_node();
            if !matches!(
                data.role(),
                Role::Button
                    | Role::CheckBox
                    | Role::RadioButton
                    | Role::TextInput
                    | Role::SearchInput
                    | Role::Switch
                    | Role::Tab
                    | Role::ListBoxOption
            ) {
                continue;
            }
            let label = data.label().unwrap_or_default();
            assert!(
                label.chars().any(char::is_alphanumeric),
                "{page:?}: a {:?} has no readable name ({label:?})",
                data.role()
            );
            assert!(!label.chars().any(|c| ('\u{e000}'..='\u{f8ff}').contains(&c)), "{page:?}: {label:?}");
            *names.entry(label).or_default() += 1;
        }
        let twice: Vec<_> = names.iter().filter(|(_, n)| **n > 1).collect();
        assert!(twice.is_empty(), "{page:?}: names used more than once: {twice:?}");
    }
}

#[test]
fn the_keyboard_alone_reaches_and_opens_a_profile() {
    let mut h = harness(sample(), Theme::Light, NORMAL);
    let mut seen = 0;
    for _ in 0..40 {
        press(&mut h, egui::Key::Tab);
        assert!(h.ctx.memory(|m| m.focused()).is_some(), "Tab always lands somewhere");
        seen += 1;
        let open = h.get_by_label("Open Claude, Client");
        if open.accesskit_node().is_focused() {
            break;
        }
    }
    assert!(seen < 40, "the button is reachable with Tab");
    picture(&mut h, "keyboard-focus");
    press(&mut h, egui::Key::Enter);
    assert_eq!(sent(&h, "open"), 1);
}
