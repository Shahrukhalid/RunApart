//! Draws every screen with made-up accounts, checks what is on it by its spoken names, and can
//! save pictures: `RUNAPART_PICTURES=<folder> cargo test -p runapart --test screens`.

use std::collections::{HashMap, HashSet};

use eframe::egui::{self, Key, Theme, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use runapart_app::app::{Action, App, Page};
use runapart_app::jobs::{Event, Snapshot};
use runapart_core::Error;
use runapart_core::adapter::ADAPTERS;
use runapart_core::engine::{Installed, Opened};
use runapart_core::model::{Metadata, Profile, ProfileColor, ProfileIcon, Settings, ThemeChoice};
use runapart_core::process::RunState;
use uuid::Uuid;

const NORMAL: egui::Vec2 = vec2(860.0, 700.0);
const SMALL: egui::Vec2 = vec2(480.0, 400.0);
const LARGE: egui::Vec2 = vec2(1440.0, 900.0);
/// Room for the whole sample without scrolling.
const TALL: egui::Vec2 = vec2(860.0, 1100.0);

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn account(n: u128, app: &str, label: &str, color: ProfileColor, icon: ProfileIcon) -> Profile {
    Profile {
        id: id(n),
        app: app.into(),
        label: label.into(),
        color,
        icon,
        dir: "abcdefghjk".into(),
        created_at: 1_798_500_000,
        last_opened: Some(1_798_540_000),
        shortcut: None,
    }
}

fn snapshot(theme: Theme, profiles: Vec<Profile>) -> Snapshot {
    let theme = if theme == Theme::Dark { ThemeChoice::Dark } else { ThemeChoice::Light };
    let settings = Settings { theme, reduce_motion: true, ..Settings::default() };
    Snapshot {
        metadata: Metadata { profiles, settings, ..Metadata::default() },
        installed: ["claude-desktop", "chatgpt-desktop", "google-antigravity-app"]
            .map(|id| Installed::example(id, None))
            .to_vec(),
        opens_at_login: Some(false),
    }
}

fn accounts() -> Vec<Profile> {
    use ProfileColor as C;
    use ProfileIcon as I;
    vec![
        account(1, "claude-desktop", "Personal", C::Blue, I::Person),
        account(2, "claude-desktop", "Work", C::Green, I::Briefcase),
        account(3, "chatgpt-desktop", "Personal", C::Blue, I::Person),
        account(4, "chatgpt-desktop", "Client", C::Amber, I::Handshake),
        account(5, "google-antigravity-app", "Work", C::Green, I::Briefcase),
    ]
}

fn sample(theme: Theme) -> App {
    let states = [1, 2, 3].map(|n| (id(n), RunState::Running(n as u32))).into();
    App::preview(snapshot(theme, accounts()), states, &["claude-desktop"])
}

fn harness(app: App, theme: Theme, size: egui::Vec2) -> Harness<'static, App> {
    let mut ready = false;
    let draw = move |ui: &mut egui::Ui, app: &mut App| {
        if !ready {
            runapart_app::theme::install(ui.ctx());
            ui.ctx().set_theme(theme);
            ready = true;
            return;
        }
        app.show(ui);
    };
    let builder = Harness::builder().with_size(size).with_pixels_per_point(2.0).with_theme(theme);
    let mut harness = builder.wgpu().build_ui_state(draw, app);
    harness.run_steps(6);
    harness
}

fn act(h: &mut Harness<'static, App>, action: Action) {
    h.state_mut().act(action);
    h.run_steps(6);
}

fn tell(h: &mut Harness<'static, App>, event: Event) {
    let ctx = h.ctx.clone();
    h.state_mut().handle(&ctx, event);
    h.run_steps(6);
}

fn click(h: &mut Harness<'static, App>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(6);
}

fn press(h: &mut Harness<'static, App>, key: Key) {
    h.key_press(key);
    h.run_steps(4);
}

fn has(h: &Harness<'static, App>, words: &str) -> bool {
    h.query_all_by_label_contains(words).count() > 0
}

fn sent(h: &Harness<'static, App>, what: &str) -> usize {
    h.state().sent().iter().filter(|s| **s == what).count()
}

fn picture(h: &mut Harness<'static, App>, name: &str) {
    if let Some(dir) = std::env::var_os("RUNAPART_PICTURES") {
        h.render().expect("render").save(std::path::Path::new(&dir).join(format!("{name}.png"))).expect("save");
    }
}

#[test]
fn one_click_on_an_app_opens_a_new_copy() {
    let mut h = harness(App::preview(snapshot(Theme::Light, vec![]), HashMap::new(), &[]), Theme::Light, NORMAL);
    assert!(has(&h, "Choose how many copies you want."));
    assert!(has(&h, "Also works with Antigravity IDE, Grok Build (Cursor) and VS Code"));
    picture(&mut h, "first");

    // No form and no question. A double click still makes one copy.
    click(&mut h, "Open new copy of Claude");
    act(&mut h, Action::New("claude-desktop"));
    assert_eq!(sent(&h, "create"), 1);
    let copy = |n: u128| Profile {
        last_opened: None,
        ..account(
            n,
            "claude-desktop",
            &format!("Claude {}", n + 1),
            ProfileColor::ALL[n as usize - 1],
            ProfileIcon::Letter,
        )
    };
    tell(&mut h, Event::Loaded(Ok(Box::new(snapshot(Theme::Light, vec![copy(1)])))));
    tell(&mut h, Event::Created("claude-desktop", Ok(vec![copy(1)])));
    assert_eq!(sent(&h, "open"), 1, "it opens by itself");
    act(&mut h, Action::New("claude-desktop"));
    assert_eq!(sent(&h, "create"), 1, "not while the first is still starting");
    tell(&mut h, Event::Opened(id(1), Ok(Opened::Started(1))));
    assert!(has(&h, "Sign in to the new Claude window."));
    picture(&mut h, "sign-in");
    click(&mut h, "I am signed in");
    assert!(!has(&h, "Sign in to the new"));

    // Three more at once. The choice goes back to one afterwards.
    click(&mut h, "One more: Copies of Claude");
    click(&mut h, "One more: Copies of Claude");
    picture(&mut h, "three");
    click(&mut h, "Open 3 new copies of Claude");
    assert_eq!(sent(&h, "create"), 2);
    assert!(!has(&h, "3 new copies"));
    let all: Vec<_> = (1..=4).map(copy).collect();
    tell(&mut h, Event::Loaded(Ok(Box::new(snapshot(Theme::Light, all.clone())))));
    tell(&mut h, Event::Created("claude-desktop", Ok(all[1..].to_vec())));
    for n in 2..=4 {
        tell(&mut h, Event::Opened(id(n), Ok(Opened::Started(n as u32))));
    }
    picture(&mut h, "three-open");
    for n in 2..=5 {
        h.get_by_label(&format!("Show Claude {n}"));
    }
    assert_eq!(h.query_all_by_label_contains("Sign in to the new").count(), 1, "one at a time");
}

#[test]
fn the_number_of_copies_can_be_typed_for_each_app() {
    let mut h = harness(App::preview(snapshot(Theme::Light, vec![]), HashMap::new(), &[]), Theme::Light, NORMAL);
    let type_in = |h: &mut Harness<'static, App>, app: &str, text: &str| {
        let field = format!("Copies of {app}");
        h.get_by_label(&field).focus();
        h.run_steps(3);
        h.get_by_label(&field).type_text(text);
        h.run_steps(3);
    };
    // Typing replaces the 1. Every app has its own number.
    type_in(&mut h, "Claude", "6");
    h.get_by_label("Open 6 new copies of Claude");
    h.get_by_label("Open new copy of ChatGPT");
    click(&mut h, "One less: Copies of Claude");
    h.get_by_label("Open 5 new copies of Claude");
    picture(&mut h, "number");
    // Letters are ignored, too much becomes the most that makes sense, and nothing counts as one.
    type_in(&mut h, "ChatGPT", "99");
    h.get_by_label("Open 20 new copies of ChatGPT");
    type_in(&mut h, "Antigravity", "x");
    h.get_by_label("Open new copy of Antigravity");
    // Enter in the field opens them.
    type_in(&mut h, "Claude", "3");
    press(&mut h, Key::Enter);
    assert_eq!(sent(&h, "create"), 1);
}

#[test]
fn open_all_opens_what_is_closed_and_nothing_twice() {
    let mut h = harness(sample(Theme::Light), Theme::Light, TALL);
    assert!(h.query_by_label("Open all Claude copies").is_none(), "all of them are open already");
    assert!(h.query_by_label("Open all Antigravity copies").is_none(), "there is only one");
    click(&mut h, "Open all ChatGPT copies");
    act(&mut h, Action::Open(vec![id(3), id(4)]));
    act(&mut h, Action::Open(vec![id(4)]));
    // The second request was only for the open one, which is brought forward.
    assert_eq!(sent(&h, "open"), 2);
}

#[test]
fn many_accounts_of_many_apps_open_with_one_button() {
    let list: Vec<Profile> = ["claude-desktop", "chatgpt-desktop", "google-antigravity-app"]
        .iter()
        .zip(0_u128..)
        .flat_map(|(app, a)| {
            (1..=5).map(move |n| {
                account(a * 10 + n, app, &format!("Account {n}"), ProfileColor::Teal, ProfileIcon::Letter)
            })
        })
        .collect();
    let open = [(id(1), RunState::Running(1))].into();
    let mut h = harness(App::preview(snapshot(Theme::Light, list.clone()), open, &[]), Theme::Light, NORMAL);
    picture(&mut h, "many");
    click(&mut h, "Open everything");
    assert_eq!(sent(&h, "open"), 1, "one request for all of them");
    assert_eq!(h.query_all_by_label_contains("Opening…").count(), 14, "all but the one that is open");
    // One that fails does not hold up the rest.
    tell(&mut h, Event::Opened(id(2), Err(Error::Launch("It closed again.".into()))));
    for p in &list[2..] {
        tell(&mut h, Event::Opened(p.id, Ok(Opened::Started(9))));
    }
    assert_eq!(h.query_all_by_label_contains("Show ").count(), 14);
    h.get_by_label("Open Claude, Account 2");
    assert!(h.query_by_label("Open everything").is_none(), "one is left, and it has its own button");
}

#[test]
fn the_normal_app_has_its_own_button_and_accounts_can_be_closed() {
    let mut h = harness(sample(Theme::Light), Theme::Light, TALL);
    h.get_by_label("Show your normal Claude");
    click(&mut h, "Open your normal ChatGPT");
    act(&mut h, Action::OpenNormal("chatgpt-desktop"));
    assert_eq!(sent(&h, "normal"), 1);
    assert_eq!(sent(&h, "open"), 0);
    tell(&mut h, Event::NormalOpened("chatgpt-desktop", Ok(())));
    h.get_by_label("Show your normal ChatGPT");

    click(&mut h, "More for Claude, Work");
    picture(&mut h, "more-open");
    click(&mut h, "Close");
    assert_eq!(sent(&h, "close"), 1);
    tell(&mut h, Event::Closed(id(2), Err(Error::Blocked("Work is still open.".into()))));
    assert!(has(&h, "Work is still open."));
}

#[test]
fn problems_stay_under_the_account_until_dealt_with() {
    let mut h = harness(sample(Theme::Light), Theme::Light, TALL);
    tell(&mut h, Event::Opened(id(4), Err(Error::Launch("ChatGPT closed right after it started.".into()))));
    assert!(has(&h, "ChatGPT closed right after it started."));
    picture(&mut h, "problem");
    click(&mut h, "Try again");
    assert!(!has(&h, "closed right after"));
    assert_eq!(sent(&h, "open"), 1);
    // When the list of programs cannot be read, nothing is called closed.
    tell(&mut h, Event::States(Err(Error::Launch("The list of programs could not be read.".into()))));
    assert!(has(&h, "Not sure"));
}

#[test]
fn an_account_can_be_renamed_and_removed() {
    let mut h = harness(sample(Theme::Light), Theme::Light, TALL);
    click(&mut h, "More for ChatGPT, Client");
    picture(&mut h, "more");
    click(&mut h, "Rename");
    // The old name is selected, so typing replaces it.
    h.get_by_label("Name of this copy").type_text("Client North");
    h.run_steps(4);
    press(&mut h, Key::Enter);
    assert_eq!(sent(&h, "rename"), 1);
    tell(&mut h, Event::Renamed(Err(Error::Invalid("That name is already used.".into()))));
    assert!(has(&h, "That name is already used."));
    press(&mut h, Key::Escape);
    assert!(h.query_by_label("Name of this copy").is_none());

    click(&mut h, "More for ChatGPT, Client");
    click(&mut h, "Remove…");
    tell(&mut h, Event::Size(id(4), 420_000_000));
    assert!(has(&h, "Remove ChatGPT, Client?"));
    picture(&mut h, "remove");
    assert_eq!(sent(&h, "remove"), 0, "nothing goes before the answer");
    h.get_by_label_contains("Move to").click();
    h.run_steps(4);
    assert_eq!(sent(&h, "remove"), 1);
    tell(&mut h, Event::Removed(id(4), Ok(())));
    assert!(has(&h, "Copy removed from this computer."));

    // An open account has to be closed first.
    click(&mut h, "More for Claude, Work");
    assert!(h.get_by_label("Remove (close it first)").accesskit_node().is_disabled());
}

#[test]
fn every_screen_in_both_themes_and_all_sizes() {
    for theme in [Theme::Light, Theme::Dark] {
        for (size, name) in [(SMALL, "small"), (NORMAL, "normal"), (LARGE, "large")] {
            let mut h = harness(sample(theme), theme, size);
            picture(&mut h, &format!("accounts-{theme:?}-{name}").to_lowercase());
            act(&mut h, Action::Go(Page::Settings));
            assert!(has(&h, "Text size"));
            picture(&mut h, &format!("settings-{theme:?}-{name}").to_lowercase());
            press(&mut h, Key::Escape);
            assert!(has(&h, "Your normal Claude"));
        }
        let mut h = harness(sample(theme), theme, SMALL);
        act(&mut h, Action::Rename(id(4)));
        picture(&mut h, &format!("rename-{theme:?}-small").to_lowercase());
        h.get_by_label("Save");
    }
}

#[test]
fn every_control_can_be_told_apart_and_reached_with_tab() {
    let mut h = harness(sample(Theme::Light), Theme::Light, TALL);
    let names: Vec<String> = h
        .query_all_by(|n| n.role() == egui::accesskit::Role::Button && !n.is_disabled())
        .filter_map(|n| n.accesskit_node().label())
        .collect();
    assert_eq!(names.iter().collect::<HashSet<_>>().len(), names.len(), "{names:?}");
    let mut reached = HashSet::new();
    for _ in 0..names.len() + 6 {
        press(&mut h, Key::Tab);
        let focused = h.query_all_by(|n| n.is_focused()).filter_map(|n| n.accesskit_node().label());
        reached.extend(focused.collect::<Vec<_>>());
    }
    for name in &names {
        assert!(reached.contains(name), "{name} is not reachable: {reached:?}");
    }
    assert!(names.iter().all(|n| n.is_ascii() || n.contains('…')), "spoken names have words only: {names:?}");
}

#[test]
fn unusual_content_still_fits() {
    let mut list = accounts();
    list[0].label = "A very long account name that goes on and on".into();
    list[1].label = "فاطمہ کا اکاؤنٹ".into();
    list.extend(
        (10..40)
            .map(|n| account(n, "chatgpt-desktop", &format!("Account {n}"), ProfileColor::Teal, ProfileIcon::Letter)),
    );
    let mut snap = snapshot(Theme::Light, list);
    snap.metadata.settings.text_scale = 1.5;
    snap.installed[2] = Installed::example(
        "google-antigravity-app",
        Some("This copy of Antigravity is not signed by its maker, so RunApart does not open it."),
    );
    let mut h = harness(App::preview(snap, HashMap::new(), &[]), Theme::Light, NORMAL);
    picture(&mut h, "unusual");
    assert!(has(&h, "not signed by its maker"));
    assert!(has(&h, "Not available"));
    assert!(h.query_by_label("Open new copy of Antigravity").is_none());
}

#[test]
fn says_what_to_do_when_nothing_is_installed_or_readable() {
    let mut snap = snapshot(Theme::Light, vec![]);
    snap.installed.clear();
    let mut h = harness(App::preview(snap, HashMap::new(), &[]), Theme::Light, NORMAL);
    assert!(has(&h, "No supported app found"));
    for app in ADAPTERS {
        assert!(has(&h, app.name), "{}", app.name);
    }
    picture(&mut h, "none");
    click(&mut h, "Look again");
    assert_eq!(sent(&h, "load"), 1);
    tell(&mut h, Event::Loaded(Err(Error::Corrupt("The saved list cannot be read.".into()))));
    assert!(has(&h, "The saved list cannot be read."));
}
