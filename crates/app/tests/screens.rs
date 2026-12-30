//! Draws every screen with made-up accounts, checks what is on it by its spoken names, and can
//! save pictures: `RUNAPART_PICTURES=<folder> cargo test -p runapart --test screens`.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};

use eframe::egui::{self, Key, TexturesDelta, Theme, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, LazyRenderer, TestRenderer};
use image::RgbaImage;
use runapart_app::app::{Action, App, Page};
use runapart_app::jobs::{Event, Message, Snapshot};
use runapart_core::Error;
use runapart_core::adapter::{self, ADAPTERS};
use runapart_core::engine::{Closed, Installed, Opened};
use runapart_core::error::Recovery;
use runapart_core::model::{
    Check, Metadata, Profile, ProfileColor, ProfileIcon, SetAside, Settings, SignIn, ThemeChoice, Why, now,
};
use runapart_core::platform;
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
        sign_in: SignIn::Confirmed,
        check: Some(Check {
            kept: true,
            app_version: "1.0".into(),
            revision: adapter::get(app).map_or(0, |a| a.revision),
            os: platform::os_version().into(),
            at: 1_798_540_000,
        }),
    }
}

/// A copy nobody has opened yet.
fn new_copy(n: u128, app: &str, label: &str) -> Profile {
    let color = ProfileColor::ALL[n as usize % ProfileColor::ALL.len()];
    Profile {
        last_opened: None,
        sign_in: SignIn::Pending,
        check: None,
        ..account(n, app, label, color, ProfileIcon::Letter)
    }
}

fn snapshot(theme: Theme, profiles: Vec<Profile>) -> Snapshot {
    let theme = if theme == Theme::Dark { ThemeChoice::Dark } else { ThemeChoice::Light };
    let settings = Settings { theme, reduce_motion: true, ..Settings::default() };
    Snapshot {
        metadata: Metadata { profiles, settings, ..Metadata::default() },
        installed: ["claude-desktop", "chatgpt-desktop", "cursor"].map(|id| Installed::example(id, None)).to_vec(),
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
        account(5, "cursor", "Work", C::Green, I::Briefcase),
    ]
}

fn sample(theme: Theme) -> App {
    App::preview(snapshot(theme, accounts()), states(&[1, 2, 3], 5), &["claude-desktop"])
}

/// These are open, the others up to `all` are not.
fn states(open: &[u128], all: u128) -> HashMap<Uuid, RunState> {
    let state = |n| if open.contains(&n) { RunState::Running(n as u32) } else { RunState::Stopped };
    (1..=all).map(|n| (id(n), state(n))).collect()
}

/// Starts the drawing only for a test that wants a picture, and never two at the same moment.
/// Twenty tests that all started and stopped their own now and then brought the whole program down
/// on Windows (0xc0000005), and drawing side by side takes too long without a graphics card.
#[derive(Default)]
struct OneAtATime(Option<LazyRenderer>);

static DRAWING: Mutex<()> = Mutex::new(());

impl TestRenderer for OneAtATime {
    fn handle_delta(&mut self, delta: &mut TexturesDelta) {
        let _one = DRAWING.lock().unwrap_or_else(PoisonError::into_inner);
        self.0.get_or_insert_default().handle_delta(delta);
    }

    fn render(&mut self, ctx: &egui::Context, output: &egui::FullOutput) -> Result<RgbaImage, String> {
        let _one = DRAWING.lock().unwrap_or_else(PoisonError::into_inner);
        self.0.get_or_insert_default().render(ctx, output)
    }
}

impl Drop for OneAtATime {
    fn drop(&mut self) {
        let _one = DRAWING.lock().unwrap_or_else(PoisonError::into_inner);
        self.0.take();
    }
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
    let mut harness = builder.renderer(OneAtATime::default()).build_ui_state(draw, app);
    harness.run_steps(6);
    harness
}

fn act(h: &mut Harness<'static, App>, action: Action) {
    h.state_mut().act(action);
    h.run_steps(6);
}

/// Answers the latest request that this kind of event belongs to.
fn tell(h: &mut Harness<'static, App>, event: Event) {
    let what = match &event {
        Event::Created(..) => "create",
        Event::Renamed(_) => "rename",
        Event::Opened(..) | Event::Held(..) => "open",
        Event::NormalOpened(..) => "normal",
        Event::Closed(..) => "close",
        Event::Ended(..) => "end",
        Event::Removed(..) if sent(h, "erase") > 0 => "erase",
        Event::Removed(..) => "remove",
        Event::SignInSaved(..) => "sign-in",
        Event::SettingsSaved(_) => "settings",
        _ => "",
    };
    let op = last(h, what);
    answer(h, op, event);
}

fn last(h: &Harness<'static, App>, what: &str) -> u64 {
    h.state().sent().iter().rev().find(|(w, _)| *w == what).map_or(0, |(_, op)| *op)
}

fn answer(h: &mut Harness<'static, App>, op: u64, event: Event) {
    let ctx = h.ctx.clone();
    h.state_mut().handle(&ctx, op, event);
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
    h.state().sent().iter().filter(|(w, _)| *w == what).count()
}

fn picture(h: &mut Harness<'static, App>, name: &str) {
    if let Some(dir) = std::env::var_os("RUNAPART_PICTURES") {
        h.render().expect("render").save(std::path::Path::new(&dir).join(format!("{name}.png"))).expect("save");
    }
}

#[test]
fn one_click_on_an_app_opens_a_new_copy() {
    let mut h = harness(App::preview(snapshot(Theme::Light, vec![]), HashMap::new(), &[]), Theme::Light, TALL);
    assert!(has(&h, "Choose how many copies you want."));
    assert!(has(&h, "Also works with VS Code, once installed."));
    picture(&mut h, "first");

    // No form and no question. A double click still makes one copy.
    click(&mut h, "Open new copy of Claude");
    act(&mut h, Action::New("claude-desktop"));
    assert_eq!(sent(&h, "create"), 1);
    let copy = |n: u128| new_copy(n, "claude-desktop", &format!("Claude {}", n + 1));
    let list = |up_to: u128, signed_in: u128| {
        let one = |n| {
            let sign_in = if n <= signed_in { SignIn::Confirmed } else { SignIn::Pending };
            Profile { sign_in, ..copy(n) }
        };
        Event::Loaded(Ok(Box::new(snapshot(Theme::Light, (1..=up_to).map(one).collect()))))
    };
    let started = |h: &mut Harness<'static, App>, n: u128| {
        let mut open = h.state().sent().iter().filter(|(w, _)| *w == "open").count() as u128;
        open = open.min(n);
        tell(h, Event::States(Ok(states(&(1..=open).collect::<Vec<_>>(), 4))));
        tell(h, Event::Opened(id(n), Ok(Opened::Started(n as u32))));
    };
    tell(&mut h, list(1, 0));
    tell(&mut h, Event::Created("claude-desktop", vec![Ok(copy(1))]));
    assert_eq!(sent(&h, "open"), 1, "it opens by itself");
    act(&mut h, Action::New("claude-desktop"));
    assert_eq!(sent(&h, "create"), 1, "not while the first is still starting");
    started(&mut h, 1);
    assert!(has(&h, "Sign in to the new Claude window."));
    picture(&mut h, "sign-in");
    click(&mut h, "I am signed in");
    assert!(!has(&h, "Sign in to the new"));
    tell(&mut h, list(1, 1));
    tell(&mut h, Event::SignInSaved(id(1), Ok(())));
    assert!(!has(&h, "Sign in to the new"));

    // Three more. The choice goes back to one afterwards.
    click(&mut h, "One more: Copies of Claude");
    click(&mut h, "One more: Copies of Claude");
    picture(&mut h, "three");
    click(&mut h, "Open 3 new copies of Claude");
    assert_eq!(sent(&h, "create"), 2);
    assert!(!has(&h, "3 new copies"));
    tell(&mut h, list(4, 1));
    tell(&mut h, Event::Created("claude-desktop", (2..=4).map(|n| Ok(copy(n))).collect()));
    // The first of them opens, and each next one when the one before it is signed in.
    assert_eq!(sent(&h, "open"), 2);
    started(&mut h, 2);
    assert_eq!(h.query_all_by_label_contains("Opens when the one before it is signed in").count(), 2);
    assert_eq!(h.query_all_by_label_contains("Sign in to the new").count(), 1);
    picture(&mut h, "three-waiting");
    click(&mut h, "I am signed in");
    assert_eq!(sent(&h, "open"), 3);
    started(&mut h, 3);
    // A wrong account stops that. The last one stays closed until the person opens it.
    click(&mut h, "Wrong account");
    assert_eq!(sent(&h, "open"), 3);
    assert!(has(&h, "The other new copies stay closed until you open them."));
    assert!(has(&h, "This Claude window showed the wrong account."));
    picture(&mut h, "wrong-account");
    click(&mut h, "It is right now");
    assert_eq!(sent(&h, "open"), 3, "a stopped row does not start again by itself");
    click(&mut h, "Open Claude 5");
    assert_eq!(sent(&h, "open"), 4);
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
    type_in(&mut h, "Grok Build (Cursor)", "x");
    h.get_by_label("Open new copy of Grok Build (Cursor)");
    // Enter in the field opens them.
    type_in(&mut h, "Claude", "3");
    press(&mut h, Key::Enter);
    assert_eq!(sent(&h, "create"), 1);
}

#[test]
fn open_all_opens_what_is_closed_and_nothing_twice() {
    let mut h = harness(sample(Theme::Light), Theme::Light, TALL);
    assert!(h.query_by_label("Open all Claude copies").is_none(), "all of them are open already");
    assert!(h.query_by_label("Open all Grok Build (Cursor) copies").is_none(), "there is only one");
    assert!(h.query_by_label("Open all ChatGPT copies").is_none(), "one is left, and it has its own button");
    click(&mut h, "Open everything");
    act(&mut h, Action::Open(vec![id(3), id(4)]));
    act(&mut h, Action::Open(vec![id(4)]));
    // The second request was only for the open one, which is brought forward.
    assert_eq!(sent(&h, "open"), 2);
}

#[test]
fn many_accounts_of_many_apps_open_with_one_button() {
    let list: Vec<Profile> = ["claude-desktop", "chatgpt-desktop", "cursor"]
        .iter()
        .zip(0_u128..)
        .flat_map(|(app, a)| {
            (1..=5).map(move |n| {
                account(a * 10 + n, app, &format!("Account {n}"), ProfileColor::Teal, ProfileIcon::Letter)
            })
        })
        .collect();
    let mut h =
        harness(App::preview(snapshot(Theme::Light, list.clone()), states(&[1], 25), &[]), Theme::Light, NORMAL);
    picture(&mut h, "many");
    click(&mut h, "Open everything");
    assert_eq!(sent(&h, "open"), 1, "one request for all of them");
    assert_eq!(h.query_all_by_label_contains("Opening…").count(), 14, "all but the one that is open");
    // One that fails does not hold up the rest.
    let open: Vec<u128> = (1..=25).filter(|n| *n != 2).collect();
    tell(&mut h, Event::States(Ok(states(&open, 25))));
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
    let running = |id| (id, RunState::Running(1));
    tell(&mut h, Event::Originals([running("claude-desktop"), running("chatgpt-desktop")].into()));
    tell(&mut h, Event::NormalOpened("chatgpt-desktop", Ok(Opened::Started(1))));
    h.get_by_label("Show your normal ChatGPT");

    click(&mut h, "More for Claude, Work");
    picture(&mut h, "more-open");
    click(&mut h, "Close");
    assert_eq!(sent(&h, "close"), 1);
    tell(&mut h, Event::Closed(id(2), Ok(Closed::Waiting)));
    assert!(has(&h, "Work is still open."));

    // One that goes on in the background is only ended after a question of its own.
    click(&mut h, "More for Claude, Work");
    click(&mut h, "Close");
    tell(&mut h, Event::Closed(id(2), Ok(Closed::Background)));
    assert!(has(&h, "it goes on working in the background"));
    picture(&mut h, "background");
    click(&mut h, "End it…");
    assert!(has(&h, "End Claude, Work?") && has(&h, "what it has not saved is lost"));
    picture(&mut h, "end");
    click(&mut h, "Let it run");
    assert_eq!(sent(&h, "end"), 0);
    click(&mut h, "End it…");
    click(&mut h, "End it");
    assert_eq!(sent(&h, "end"), 1);
    tell(&mut h, Event::Ended(id(2), Err(Error::Launch("Work is still running.".into()))));
    assert!(has(&h, "Work is still running."), "it is not called closed before it is");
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
    tell(&mut h, Event::Opened(id(4), Err(Error::Busy("Client".into()))));
    // When the list of programs cannot be read, nothing is called closed.
    tell(&mut h, Event::States(Err(Error::Launch("The list of programs could not be read.".into()))));
    assert!(has(&h, "Not sure"));
    assert!(h.query_by_label("Open everything").is_none(), "nothing is started on a guess");
    click(&mut h, "More for ChatGPT, Client");
    for words in ["Remove (not sure if open)", "Put away"] {
        assert!(h.get_by_label(words).accesskit_node().is_disabled(), "{words}");
    }
    picture(&mut h, "not-sure");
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
        "cursor",
        Some("This copy of Grok Build is not signed by its maker, so RunApart does not open it."),
    );
    snap.installed
        .push(Installed::example("google-antigravity-app", adapter::get("google-antigravity-app").unwrap().paused));
    let mut h = harness(App::preview(snap, HashMap::new(), &[]), Theme::Light, NORMAL);
    picture(&mut h, "unusual");
    assert!(has(&h, "not signed by its maker"));
    assert!(has(&h, "Not available"));
    assert!(has(&h, "One account for the whole computer"));
    for app in ["Antigravity", "Grok Build (Cursor)"] {
        assert!(h.query_by_label(&format!("Open new copy of {app}")).is_none());
    }
}

#[test]
fn says_what_to_do_when_nothing_is_installed_or_readable() {
    let mut snap = snapshot(Theme::Light, vec![]);
    snap.installed.clear();
    let mut h = harness(App::preview(snap, HashMap::new(), &[]), Theme::Light, NORMAL);
    assert!(has(&h, "No supported app found"));
    for app in ADAPTERS.iter().filter(|a| a.paused.is_none()) {
        assert!(has(&h, app.name), "{}", app.name);
    }
    picture(&mut h, "none");
    click(&mut h, "Look again");
    assert_eq!(sent(&h, "load"), 1);
    tell(&mut h, Event::Loaded(Err(Error::Corrupt("The saved list cannot be read.".into()))));
    assert!(has(&h, "The saved list cannot be read."));
}

/// The app that handles a removal said it is busy. That is no reason to delete for good.
#[test]
fn a_failed_removal_never_turns_into_deleting_for_good() {
    let mut h = harness(sample(Theme::Light), Theme::Light, TALL);
    let ask = |h: &mut Harness<'static, App>| {
        click(h, "More for ChatGPT, Client");
        click(h, "Remove…");
        tell(h, Event::Size(id(4), 420_000_000));
        h.get_by_label_contains("Move to").click();
        h.run_steps(4);
    };
    ask(&mut h);
    for e in [
        Error::Busy("Client".into()),
        Error::Blocked("Close Client first.".into()),
        Error::Io { path: "x".into(), source: std::io::ErrorKind::PermissionDenied.into() },
    ] {
        tell(&mut h, Event::Removed(id(4), Err(e)));
        for words in ["permanently", "for good", "without the bin"] {
            assert!(!has(&h, words), "{words}");
        }
        click(&mut h, "Try again");
    }
    assert_eq!((sent(&h, "remove"), sent(&h, "erase")), (4, 0));
    // Only when the bin itself refuses, and then as a separate question that needs a tick.
    tell(&mut h, Event::Removed(id(4), Err(Error::Bin("It could not be moved to the bin.".into()))));
    picture(&mut h, "remove-failed");
    click(&mut h, "Remove it without the bin…");
    assert!(has(&h, "Delete Client for good?") && has(&h, "420.0 MB of this ChatGPT copy"));
    assert!(h.get_by_label("Delete for good").accesskit_node().is_disabled());
    act(&mut h, Action::Erase);
    assert_eq!(sent(&h, "erase"), 0, "not without the tick");
    picture(&mut h, "erase");
    click(&mut h, "Keep it");
    assert!(!has(&h, "for good"));
    ask(&mut h);
    tell(&mut h, Event::Removed(id(4), Err(Error::Bin("It could not be moved to the bin.".into()))));
    click(&mut h, "Remove it without the bin…");
    h.query_all_by_label("I understand that this cannot be undone").next().unwrap().click();
    h.run_steps(4);
    click(&mut h, "Delete for good");
    act(&mut h, Action::Erase);
    assert_eq!(sent(&h, "erase"), 1);
}

/// Answers come in any order. Each only reaches the dialog that asked.
#[test]
fn a_late_answer_leaves_other_dialogs_and_newer_words_alone() {
    let mut h = harness(sample(Theme::Light), Theme::Light, TALL);
    let rename = |h: &mut Harness<'static, App>, who: &str, to: &str| {
        click(h, &format!("More for {who}"));
        click(h, "Rename");
        h.get_by_label("Name of this copy").type_text(to);
        h.run_steps(4);
    };
    rename(&mut h, "ChatGPT, Client", "Client North");
    press(&mut h, Key::Enter);
    let first = last(&h, "rename");
    press(&mut h, Key::Escape);
    rename(&mut h, "Claude, Work", "Unfinished");
    answer(&mut h, first, Event::Renamed(Ok(())));
    assert!(h.query_by_label("Name of this copy").is_some(), "the other draft is still there");
    answer(&mut h, first, Event::Renamed(Err(Error::Invalid("That name is taken.".into()))));
    assert!(has(&h, "The name was not changed. That name is taken."), "said outside the dialog");
    // Typed on while the first version was being saved.
    press(&mut h, Key::Enter);
    let second = last(&h, "rename");
    assert_ne!(first, second);
    h.get_by_label("Name of this copy").focus();
    h.run_steps(2);
    h.get_by_label("Name of this copy").type_text(" name");
    h.run_steps(2);
    answer(&mut h, second, Event::Renamed(Ok(())));
    assert!(h.query_by_label("Name of this copy").is_some(), "newer words are not thrown away");
    press(&mut h, Key::Escape);

    // The same for removing, opening and creating.
    click(&mut h, "More for ChatGPT, Client");
    click(&mut h, "Remove…");
    answer(&mut h, 999, Event::Removed(id(4), Err(Error::Busy("Client".into()))));
    assert!(h.get_by_label_contains("Move to").accesskit_node().label().is_some(), "this one has not asked yet");
    click(&mut h, "Keep it");
    click(&mut h, "Open ChatGPT, Client");
    answer(&mut h, 999, Event::Opened(id(4), Err(Error::Launch("Too late.".into()))));
    assert!(!has(&h, "Too late.") && h.query_by_label("Opening… ChatGPT, Client").is_some());
    click(&mut h, "Open new copy of Claude");
    answer(&mut h, 999, Event::Created("claude-desktop", vec![Ok(new_copy(9, "claude-desktop", "X"))]));
    assert_eq!(sent(&h, "open"), 1);
}

#[test]
fn an_older_look_never_replaces_a_newer_one() {
    let mut h = harness(sample(Theme::Light), Theme::Light, TALL);
    let take = |h: &mut Harness<'static, App>, at: u64, event: Event| {
        let ctx = h.ctx.clone();
        h.state_mut().take(&ctx, Message { op: 0, at, event });
        h.run_steps(4);
    };
    take(&mut h, 10, Event::States(Ok(states(&[4], 5))));
    take(&mut h, 9, Event::States(Ok(states(&[], 5))));
    h.get_by_label("Show ChatGPT, Client");
    take(&mut h, 8, Event::States(Err(Error::Launch("Old trouble.".into()))));
    assert!(!has(&h, "Not sure"));
    take(&mut h, 20, Event::Loaded(Ok(Box::new(snapshot(Theme::Light, accounts()[..2].to_vec())))));
    take(&mut h, 19, Event::Loaded(Ok(Box::new(snapshot(Theme::Light, accounts())))));
    assert!(!has(&h, "Client"));

    // A setting that is still being saved is newer than any list.
    let big = Settings { text_scale: 1.1, reduce_motion: true, ..Settings::default() };
    act(&mut h, Action::Settings(big));
    take(&mut h, 21, Event::Loaded(Ok(Box::new(snapshot(Theme::Light, accounts())))));
    act(&mut h, Action::Go(Page::Settings));
    assert!(has(&h, "110%"));
}

#[test]
fn nothing_is_called_closed_before_it_was_looked_at() {
    let app = App::preview(snapshot(Theme::Light, accounts()), HashMap::new(), &[]);
    let mut h = harness(app, Theme::Light, TALL);
    assert_eq!(h.query_all_by_label("Checking").count(), 5);
    assert!(h.query_by_label("Open everything").is_none());
    click(&mut h, "More for Claude, Work");
    assert!(h.get_by_label("Remove (not sure if open)").accesskit_node().is_disabled());
    press(&mut h, Key::Escape);
    tell(&mut h, Event::States(Err(Error::Launch("Scan unavailable".into()))));
    assert!(has(&h, "Not sure if it is open. Scan unavailable"));
    tell(&mut h, Event::States(Ok(states(&[1], 5))));
    h.get_by_label("Show Claude, Personal");
    h.get_by_label("Open everything");
}

#[test]
fn copies_stay_in_reach_when_their_app_is_gone() {
    let mut snap = snapshot(Theme::Light, accounts());
    snap.installed.retain(|i| i.adapter.id != "chatgpt-desktop");
    let mut h = harness(App::preview(snap, states(&[], 5), &[]), Theme::Light, TALL);
    assert!(has(&h, "Not available at the moment") && has(&h, "ChatGPT was not found on this computer."));
    picture(&mut h, "app-gone");
    assert!(h.get_by_label("Open ChatGPT, Client").accesskit_node().is_disabled());
    click(&mut h, "More for ChatGPT, Client");
    for words in ["Rename", "Details", "Put away", "Remove…"] {
        assert!(!h.get_by_label(words).accesskit_node().is_disabled(), "{words}");
    }
    click(&mut h, "Details");
    tell(&mut h, Event::Size(id(4), 1_500_000_000));
    assert!(has(&h, "1.5 GB") && has(&h, "Not found on this computer"));
    click(&mut h, "Done");
    // Nothing that opens several at once touches them.
    act(&mut h, Action::Go(Page::Accounts));
    click(&mut h, "Open everything");
    tell(&mut h, Event::States(Ok(states(&[1, 2, 5], 5))));
    assert!(!h.query_all_by_label_contains("Opening… ChatGPT").any(|_| true));
}

#[test]
fn only_checked_and_confirmed_copies_open_together() {
    let mut list = accounts();
    list[0].sign_in = SignIn::Pending;
    list[1].check = None;
    list[2].sign_in = SignIn::WrongWindow;
    list[3].check.as_mut().unwrap().kept = false;
    let mut updated = account(6, "claude-desktop", "Updated", ProfileColor::Red, ProfileIcon::Star);
    updated.check.as_mut().unwrap().app_version = "0.9".into();
    list.push(updated);
    let mut h = harness(App::preview(snapshot(Theme::Light, list), states(&[], 6), &[]), Theme::Light, TALL);
    for words in [
        "Not open. Account not confirmed yet",
        "Not open. Checked when it opens",
        "Not open. Showed the wrong account",
        "Not open. Its own folder was not confirmed",
        "Not open. Checked again when it opens",
    ] {
        assert!(has(&h, words), "{words}");
    }
    assert_eq!(h.query_all_by_label_contains("Seen using its own folder").count(), 1);
    picture(&mut h, "remarks");
    click(&mut h, "Open everything");
    assert_eq!(h.query_all_by_label_contains("Opening… ").count(), 2, "the good one and the updated one");
}

#[test]
fn many_copies_can_be_searched_and_filtered() {
    let mut list = accounts();
    for n in 10..110 {
        let app = ["claude-desktop", "chatgpt-desktop", "cursor"][n as usize % 3];
        let mut p = account(n, app, &format!("Client {n}"), ProfileColor::Teal, ProfileIcon::Letter);
        p.last_opened = Some(1_798_000_000 + n as i64);
        list.push(p);
    }
    list[1].label = "فاطمہ".into();
    let mut h = harness(App::preview(snapshot(Theme::Light, list), states(&[1, 20], 110), &[]), Theme::Light, NORMAL);
    let begin = std::time::Instant::now();
    h.run_steps(30);
    eprintln!("a frame with 105 copies: {:?}", begin.elapsed() / 30);
    let rows = |h: &Harness<'static, App>| h.query_all_by_label_contains("More for ").count();
    let find = |h: &mut Harness<'static, App>, words: &str| {
        if h.query_by_label("Empty the search").is_some() {
            click(h, "Empty the search");
        }
        h.get_by_label("Search your copies").focus();
        h.run_steps(2);
        h.get_by_label("Search your copies").type_text(words);
        h.run_steps(4);
    };
    assert_eq!(rows(&h), 105);
    find(&mut h, "client 10");
    assert_eq!(rows(&h), 11, "10 and 100 to 109");
    picture(&mut h, "search");
    find(&mut h, "cursor client 11");
    assert_eq!(rows(&h), 1, "the app's name counts too");
    find(&mut h, "فاطمہ");
    assert_eq!(rows(&h), 1);
    find(&mut h, "nobody");
    assert!(has(&h, "No copy has that name."));
    click(&mut h, "Empty the search");
    click(&mut h, "Show: Open");
    assert_eq!(rows(&h), 2);
    click(&mut h, "Show: Recent");
    assert_eq!(rows(&h), 12);
    h.get_by_label("Show Claude, Personal");
    picture(&mut h, "recent");
}

#[test]
fn put_away_copies_can_come_back() {
    let mut h = harness(sample(Theme::Light), Theme::Light, TALL);
    click(&mut h, "More for ChatGPT, Client");
    click(&mut h, "Put away");
    assert_eq!(sent(&h, "put away"), 1);
    tell(&mut h, Event::PutAway(id(4), Ok(())));
    picture(&mut h, "undo");
    click(&mut h, "Undo");
    assert_eq!(sent(&h, "restore"), 1);

    let mut snap = snapshot(Theme::Light, accounts()[..3].to_vec());
    let aside = |n: usize, why, seen| SetAside { profile: accounts()[n].clone(), since: 1, why, seen };
    snap.metadata.set_aside = vec![aside(3, Why::Archived, false), aside(4, Why::SameFolder, false)];
    snap.metadata.recovered = Some(now() - 7200);
    let mut h = harness(App::preview(snap, states(&[], 5), &[]), Theme::Light, vec2(860.0, 1300.0));
    for words in ["backup from 2 hours ago", "1 copy was archived before version 0.3", "named the same folder"] {
        assert!(has(&h, words), "{words}");
    }
    assert!(!has(&h, "Restore ChatGPT, Client"));
    click(&mut h, "Show them");
    picture(&mut h, "put-away");
    click(&mut h, "Restore ChatGPT, Client");
    assert_eq!(sent(&h, "restore"), 1);
    click(&mut h, "More for Grok Build, Work");
    click(&mut h, "Remove…");
    assert!(has(&h, "Remove Grok Build, Work?"));
    click(&mut h, "Keep it");
    click(&mut h, "Got it");
    assert!(!has(&h, "backup from") && !has(&h, "archived before") && sent(&h, "seen") == 1);
}

#[test]
fn a_missing_or_damaged_list_is_a_question_not_an_empty_window() {
    let mut h = harness(sample(Theme::Light), Theme::Light, NORMAL);
    let lost = |damaged, backup| Event::Loaded(Err(Error::Recover(Recovery { damaged, backup })));
    tell(&mut h, lost(false, Some((now() - 3 * 86_400, 4))));
    assert!(has(&h, "Your list of copies is missing") && has(&h, "backup from 3 days ago with 4 copies"));
    assert!(!has(&h, "Claude, Work") && !has(&h, "Open everything"), "nothing from before can be clicked");
    picture(&mut h, "recovery");
    click(&mut h, "Use the backup");
    act(&mut h, Action::Recover { use_backup: false });
    assert_eq!(sent(&h, "recover"), 1, "one answer");
    tell(&mut h, lost(true, None));
    assert!(has(&h, "Your list of copies is damaged") && h.query_by_label("Use the backup").is_none());
    click(&mut h, "Start with an empty list");
    assert_eq!(sent(&h, "recover"), 2);
    tell(&mut h, Event::Loaded(Ok(Box::new(snapshot(Theme::Light, vec![])))));
    assert!(has(&h, "Choose how many copies you want."));
}

#[test]
fn little_memory_and_half_made_batches_are_explained() {
    let mut h = harness(sample(Theme::Light), Theme::Light, TALL);
    click(&mut h, "Open everything");
    tell(&mut h, Event::Held(vec![id(4), id(5)], 700_000_000));
    assert!(has(&h, "Only 700.0 MB of memory is free, so 2 copies were not opened."));
    assert!(h.query_by_label("Open ChatGPT, Client").is_some(), "no longer opening");
    picture(&mut h, "memory");
    click(&mut h, "Open them anyway");
    assert_eq!(sent(&h, "open"), 2);

    click(&mut h, "Open new copy of Claude");
    let made = vec![
        Ok(new_copy(6, "claude-desktop", "Claude 2")),
        Ok(new_copy(7, "claude-desktop", "Claude 3")),
        Err(Error::Blocked("The disk is full.".into())),
    ];
    tell(&mut h, Event::Created("claude-desktop", made));
    assert!(has(&h, "2 copies were made. The next one failed: The disk is full."));
    assert_eq!(sent(&h, "open"), 3, "what was made is used");
}

#[test]
fn a_copy_without_its_folder_or_without_proof_asks_what_to_do() {
    let mut h = harness(sample(Theme::Light), Theme::Light, TALL);
    click(&mut h, "Open ChatGPT, Client");
    tell(&mut h, Event::Opened(id(4), Err(Error::FolderMissing("Client".into()))));
    assert!(has(&h, "RunApart did not make a new one."));
    picture(&mut h, "folder-missing");
    click(&mut h, "Start with an empty folder");
    assert_eq!(sent(&h, "afresh"), 1);
    click(&mut h, "Open ChatGPT, Client");
    tell(&mut h, Event::States(Ok(states(&[4], 5))));
    tell(&mut h, Event::Opened(id(4), Ok(Opened::Unconfirmed(4))));
    assert!(has(&h, "did not see it use its own folder this time"));
    picture(&mut h, "unconfirmed");
    click(&mut h, "Wrong account");
    assert_eq!(sent(&h, "sign-in"), 1);
}
