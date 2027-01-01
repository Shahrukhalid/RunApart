//! Draws every screen with made-up accounts, checks what is on it by its spoken names, and can
//! save pictures: `RUNAPART_PICTURES=<folder> cargo test -p runapart --test screens`.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};

use eframe::egui::{self, Key, TexturesDelta, Theme, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, LazyRenderer, TestRenderer};
use image::RgbaImage;
use runapart_app::LinkDialog;
use runapart_app::app::{Action, App, Page, Section};
use runapart_app::glass::Ground;
use runapart_app::jobs::{Event, Message, Snapshot};
use runapart_core::Error;
use runapart_core::adapter::{self, ADAPTERS};
use runapart_core::added::{Added, What};
use runapart_core::engine::{Closed, Installed, Opened};
use runapart_core::error::Recovery;
use runapart_core::handover::{Link, Receivers};
use runapart_core::model::{
    Check, Metadata, Profile, ProfileColor, ProfileIcon, Removal, SetAside, Settings, SignIn, ThemeChoice, Why, now,
};
use runapart_core::platform;
use runapart_core::process::RunState;
use uuid::Uuid;

thread_local! {
    /// The theme of the pictures that follow, on glass over a synthetic desktop. Without one the
    /// window is light and solid, as on a system without glass.
    static THEME: std::cell::Cell<Theme> = const { std::cell::Cell::new(Theme::Light) };
    static ON_GLASS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Stands in for what the system shows through its glass: soft lights in the colours of the
/// theme's usual wallpapers. Made of plain shapes, only in these tests.
fn desktop(ui: &egui::Ui, dark: bool) {
    let rect = ui.ctx().content_rect();
    let [ground, a, b, c] =
        if dark { [0x26283c, 0x8a5a34, 0x5a3f8a, 0x2b4a7a] } else { [0xc9d6e8, 0xf0c890, 0xa8c8f0, 0xc4dca8] };
    let color = |x: u32| egui::Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8);
    ui.painter().rect_filled(rect, 0, color(ground));
    for (x, y, r, tint) in
        [(0.15, 0.2, 0.3, a), (0.5, 0.9, 0.35, b), (0.85, 0.3, 0.4, c), (0.65, 0.1, 0.2, b), (0.3, 0.7, 0.25, a)]
    {
        let at = rect.min + rect.size() * vec2(x, y);
        for step in (1..=40).rev() {
            let part = step as f32 / 40.0;
            ui.painter().circle_filled(at, rect.width() * r * part, color(tint).gamma_multiply(0.045));
        }
    }
}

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
        // A folder of its own for each, as in a real list.
        dir: format!("copy{n:06}"),
        created_at: 1_798_500_000,
        last_opened: Some(1_798_540_000),
        shortcut: None,
        sign_in: SignIn::Confirmed,
        check: Some(Check {
            kept: true,
            app_version: "1.0".into(),
            revision: adapter::get(app).map_or(0, |a| a.revision),
            os: platform::os_version().into(),
            mark: Some(Installed::example(app, None).build.mark),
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

fn snapshot(profiles: Vec<Profile>) -> Snapshot {
    let theme = if THEME.get() == Theme::Dark { ThemeChoice::Dark } else { ThemeChoice::Light };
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

fn sample() -> App {
    App::preview(snapshot(accounts()), states(&[1, 2, 3], 5), &["claude-desktop"])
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

fn harness(app: App, size: egui::Vec2) -> Harness<'static, App> {
    let mut ready = false;
    let draw = move |ui: &mut egui::Ui, app: &mut App| {
        if !ready {
            runapart_app::theme::install(ui.ctx());
            ui.ctx().set_theme(THEME.get());
            ready = true;
            return;
        }
        if ON_GLASS.get() {
            desktop(ui, ui.ctx().theme() == Theme::Dark);
            app.ground = Ground::Glass;
        }
        app.show(ui);
    };
    // The machines of the checks draw with the processor. A quarter of the dots is enough there.
    let sharp = if std::env::var_os("CI").is_some() { 1.0 } else { 2.0 };
    let builder = Harness::builder().with_size(size).with_pixels_per_point(sharp).with_theme(THEME.get());
    let mut harness = builder.renderer(OneAtATime::default()).build_ui_state(draw, app);
    harness.run_steps(6);
    icons(&mut harness);
    harness
}

/// For pictures as they are on a computer with the apps: `RUNAPART_ICONS` names a folder with the
/// official icon of each, such as `cursor`. There is none in this repository.
fn icons(h: &mut Harness<'static, App>) {
    let Some(folder) = std::env::var_os("RUNAPART_ICONS").map(std::path::PathBuf::from) else { return };
    let ctx = h.ctx.clone();
    for app in ADAPTERS {
        let Ok(bytes) = std::fs::read(folder.join(app.id)) else { continue };
        let picture = runapart_core::icon_file::read(&bytes).map(runapart_app::icon::as_icon);
        h.state_mut().handle(&ctx, 0, Event::Icon(Installed::example(app.id, None).path, picture.clone()));
        h.state_mut().handle(&ctx, 0, Event::Logo(app.id, picture));
    }
    h.run_steps(2);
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

/// Finds a control by the name that never changes, whatever its words say.
fn by_id<'h>(h: &'h Harness<'static, App>, tag: &str) -> Option<egui_kittest::Node<'h>> {
    let tag = tag.to_owned();
    h.query_by(move |n| n.author_id() == Some(tag.as_str()))
}

fn click_id(h: &mut Harness<'static, App>, tag: &str) {
    by_id(h, tag).unwrap_or_else(|| panic!("no control {tag}")).click();
    h.run_steps(6);
}

/// How many are being opened, as the rows say it.
fn opening(h: &Harness<'static, App>) -> usize {
    h.query_all_by_label_contains("Opening… ").count()
}

/// Chooses an app and asks for new copies of it, with the number that is set.
fn new_copies(h: &mut Harness<'static, App>, app: &str) {
    if by_id(h, &format!("new.{app}")).is_none() {
        act(h, Action::ShowApp(Some(app.into())));
    }
    click_id(h, &format!("new.{app}"));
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
        // The test kit waits ten seconds, which a busy processor can need for one picture alone.
        let drawn = (0..6).find_map(|_| h.render().ok()).expect("render");
        drawn.save(std::path::Path::new(&dir).join(format!("{name}.png"))).expect("save");
    }
}

/// Closed in its own window before anybody signed in: closed, without a dot that looks like running.
#[test]
fn a_closed_copy_does_not_look_open_on_the_home_screen() {
    let mut list = accounts();
    list[3].sign_in = SignIn::Pending;
    list[3].last_opened = Some(1);
    let mut h = harness(App::preview(snapshot(list), states(&[1, 3, 4], 5), &["claude-desktop"]), TALL);
    act(&mut h, Action::ShowSection(Section::Home));
    picture(&mut h, "home-open");
    tell(&mut h, Event::States(Ok(states(&[1, 3], 5))));
    picture(&mut h, "home-closed");
    assert!(!h.state().warns_about(id(4)));
    // It is still in the list of what waits for the person.
    act(&mut h, Action::ShowSection(Section::Attention));
    assert!(has(&h, "Not signed in"));
}

#[test]
fn one_click_on_an_app_opens_a_new_copy() {
    let mut h = harness(App::preview(snapshot(vec![]), HashMap::new(), &[]), TALL);
    act(&mut h, Action::ShowSection(Section::Home));
    assert!(has(&h, "Choose an app and how many copies you want."));
    // What is not here yet can be had from its maker, and from nobody else.
    // Some are for one system only, and are not offered on the other.
    for app in ADAPTERS {
        let shown = by_id(&h, &format!("card.{}", app.id)).is_some();
        assert_eq!(shown, app.is_for_this_system(), "{} on the home screen", app.name);
    }
    act(&mut h, Action::AskNew);
    by_id(&h, "new.app.kimi-desktop").unwrap().click_accesskit();
    h.run_steps(6);
    assert!(has(&h, "You need to download the official Kimi desktop app first."));
    assert!(by_id(&h, "get.kimi-desktop").is_some());
    picture(&mut h, "not-installed");
    click(&mut h, "Cancel");
    picture(&mut h, "first");

    // No form and no question. A double click still makes one copy.
    new_copies(&mut h, "claude-desktop");
    act(&mut h, Action::New("claude-desktop"));
    assert_eq!(sent(&h, "create"), 1);
    let copy = |n: u128| new_copy(n, "claude-desktop", &format!("Claude {}", n + 1));
    let list = |up_to: u128, signed_in: u128| {
        let one = |n| {
            let sign_in = if n <= signed_in { SignIn::Confirmed } else { SignIn::Pending };
            Profile { sign_in, ..copy(n) }
        };
        Event::Loaded(Ok(Box::new(snapshot((1..=up_to).map(one).collect()))))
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
    started(&mut h, 1);
    assert!(has(&h, "Sign in to the new Claude window."));
    picture(&mut h, "sign-in");
    click(&mut h, "I am signed in");
    assert!(!has(&h, "Sign in to the new"));
    tell(&mut h, list(1, 0));
    assert!(!has(&h, "Sign in to the new"), "an older list does not undo the answer");
    tell(&mut h, list(1, 1));
    tell(&mut h, Event::SignInSaved(id(1), Ok(())));
    assert!(!has(&h, "Sign in to the new"));

    // Three more. The choice goes back to one afterwards.
    click(&mut h, "One more: Copies of Claude");
    click(&mut h, "One more: Copies of Claude");
    picture(&mut h, "three");
    h.get_by_label("Open 3 new copies of Claude");
    new_copies(&mut h, "claude-desktop");
    assert_eq!(sent(&h, "create"), 2);
    assert!(!has(&h, "3 new copies"));
    tell(&mut h, list(4, 1));
    tell(&mut h, Event::Created("claude-desktop", (2..=4).map(|n| Ok(copy(n))).collect()));
    // The first of them opens, and each next one when the one before it is signed in.
    assert_eq!(sent(&h, "open"), 2);
    started(&mut h, 2);
    picture(&mut h, "three-cards");
    act(&mut h, Action::ShowSection(Section::All));
    assert_eq!(h.query_all_by_label_contains("Waits for its turn to sign in").count(), 2);
    assert_eq!(h.query_all_by_label_contains("Sign in to the new").count(), 1);
    assert!(has(&h, "Sign in to Claude 3, then the next one opens. 2 more copies waiting."));
    picture(&mut h, "three-waiting");
    click(&mut h, "I am signed in");
    assert_eq!(sent(&h, "open"), 2, "only an answer that was saved counts");
    tell(&mut h, list(4, 2));
    tell(&mut h, Event::SignInSaved(id(2), Ok(())));
    assert_eq!(sent(&h, "open"), 3);
    started(&mut h, 3);
    // A wrong account stops that. The last one stays closed until the person opens it.
    click(&mut h, "Wrong account");
    assert_eq!(sent(&h, "open"), 3);
    assert!(has(&h, "Paused, because Claude 4 showed the wrong account. 1 more copy waiting."));
    assert!(has(&h, "This Claude window showed the wrong account."));
    picture(&mut h, "wrong-account");
    click(&mut h, "It is right now");
    tell(&mut h, list(4, 3));
    tell(&mut h, Event::SignInSaved(id(3), Ok(())));
    assert_eq!(sent(&h, "open"), 3, "a stopped line does not start again by itself");
    click_id(&mut h, "queue.next.claude-desktop");
    assert_eq!(sent(&h, "open"), 4);
    assert!(h.query_by_label("Opening… Claude 5").is_some());
}

#[test]
fn the_number_of_copies_can_be_typed_for_each_app() {
    let mut h = harness(App::preview(snapshot(vec![]), HashMap::new(), &[]), NORMAL);
    let type_in = |h: &mut Harness<'static, App>, id: &str, app: &str, text: &str| {
        act(h, Action::ShowApp(Some(id.into())));
        let field = format!("Copies of {app}");
        h.get_by_label(&field).focus();
        h.run_steps(3);
        h.get_by_label(&field).type_text(text);
        h.run_steps(3);
    };
    // Typing replaces the 1. Every app has its own number.
    type_in(&mut h, "claude-desktop", "Claude", "6");
    h.get_by_label("Open 6 new copies of Claude");
    click(&mut h, "One less: Copies of Claude");
    h.get_by_label("Open 5 new copies of Claude");
    picture(&mut h, "number");
    // Letters are ignored, too much becomes the most that makes sense, and nothing counts as one.
    type_in(&mut h, "chatgpt-desktop", "ChatGPT", "99");
    h.get_by_label("Open 20 new copies of ChatGPT");
    type_in(&mut h, "cursor", "Cursor (Grok Build)", "x");
    h.get_by_label("Open new copy of Cursor (Grok Build)");
    // Enter in the field opens them.
    act(&mut h, Action::ShowApp(Some("claude-desktop".into())));
    h.get_by_label("Open 5 new copies of Claude");
    type_in(&mut h, "claude-desktop", "Claude", "3");
    press(&mut h, Key::Enter);
    assert_eq!(sent(&h, "create"), 1);
}

#[test]
fn open_all_opens_what_is_closed_and_nothing_twice() {
    let mut h = harness(sample(), TALL);
    // For one app: nothing left to open, only one, and one that has its own button.
    for app in ["claude-desktop", "cursor", "chatgpt-desktop"] {
        click_id(&mut h, &format!("app.{app}"));
        assert!(by_id(&h, "open-ready").is_none(), "{app}");
    }
    click_id(&mut h, "section.all");
    h.get_by_label("Open 2 ready profiles");
    click_id(&mut h, "open-ready");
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
    let mut h = harness(App::preview(snapshot(list.clone()), states(&[1], 25), &[]), NORMAL);
    picture(&mut h, "many");
    // One app only, and then the rest of them.
    click_id(&mut h, "app.cursor");
    h.get_by_label("Open 5 ready profiles");
    click_id(&mut h, "section.all");
    h.get_by_label("Open 14 ready profiles");
    click_id(&mut h, "open-ready");
    assert_eq!(sent(&h, "open"), 1, "one request for all of them");
    assert_eq!(opening(&h), 14, "all but the one that is open");
    // One that fails does not hold up the rest.
    let open: Vec<u128> = (1..=25).filter(|n| *n != 2).collect();
    tell(&mut h, Event::States(Ok(states(&open, 25))));
    tell(&mut h, Event::Opened(id(2), Err(Error::Launch("It closed again.".into()))));
    for p in &list[2..] {
        tell(&mut h, Event::Opened(p.id, Ok(Opened::Started(9))));
    }
    assert_eq!(
        h.query_all_by_label_contains("Show ")
            .filter(|n| n.accesskit_node().label().is_some_and(|l| l.contains(", Account")))
            .count(),
        14
    );
    h.get_by_label("Open Claude, Account 2");
    assert!(by_id(&h, "open-ready").is_none(), "one is left, and it has its own button");
}

#[test]
fn the_normal_app_has_its_own_button_and_accounts_can_be_closed() {
    let mut h = harness(sample(), TALL);
    click_id(&mut h, "normal-apps");
    h.get_by_label("Show your normal Claude");
    picture(&mut h, "normal-apps");
    click(&mut h, "Open your normal ChatGPT");
    act(&mut h, Action::OpenNormal("chatgpt-desktop"));
    assert_eq!(sent(&h, "normal"), 1);
    assert_eq!(sent(&h, "open"), 0);
    let running = |id| (id, RunState::Running(1));
    tell(&mut h, Event::Originals([running("claude-desktop"), running("chatgpt-desktop")].into()));
    tell(&mut h, Event::NormalOpened("chatgpt-desktop", Ok(Opened::Started(1))));
    // It is in reach where the app is chosen too.
    act(&mut h, Action::ShowApp(Some("chatgpt-desktop".into())));
    h.get_by_label("Show your normal ChatGPT");
    act(&mut h, Action::ShowSection(Section::All));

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
    let mut h = harness(sample(), TALL);
    click(&mut h, "Open ChatGPT, Client");
    tell(&mut h, Event::Opened(id(4), Err(Error::Launch("ChatGPT closed right after it started.".into()))));
    assert!(has(&h, "ChatGPT closed right after it started."));
    picture(&mut h, "problem");
    click(&mut h, "Try again");
    assert!(!has(&h, "closed right after"));
    assert_eq!(sent(&h, "open"), 2);
    tell(&mut h, Event::Opened(id(4), Err(Error::Busy("Client".into()))));
    // When the list of programs cannot be read, nothing is called closed.
    tell(&mut h, Event::States(Err(Error::Launch("The list of programs could not be read.".into()))));
    assert!(has(&h, "Not sure"));
    assert!(by_id(&h, "open-ready").is_none(), "nothing is started on a guess");
    click(&mut h, "More for ChatGPT, Client");
    h.get_by_label("Remove (not sure if open)");
    for tag in ["menu.remove", "menu.put-away"] {
        assert!(by_id(&h, tag).unwrap().accesskit_node().is_disabled(), "{tag}");
    }
    picture(&mut h, "not-sure");
}

#[test]
fn an_account_can_be_renamed_and_removed() {
    let mut h = harness(sample(), TALL);
    click(&mut h, "More for ChatGPT, Client");
    picture(&mut h, "more");
    click(&mut h, "Name and colour");
    // The old name is selected, so typing replaces it.
    h.get_by_label("Name of this profile").type_text("Client North");
    h.run_steps(4);
    press(&mut h, Key::Enter);
    assert_eq!(sent(&h, "rename"), 1);
    tell(&mut h, Event::Renamed(Err(Error::Invalid("That name is already used.".into()))));
    assert!(has(&h, "That name is already used."));
    press(&mut h, Key::Escape);
    assert!(h.query_by_label("Name of this profile").is_none());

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

    // One that is open is closed first, and then asked about.
    click(&mut h, "More for Claude, Work");
    click(&mut h, "Close and remove…");
    assert_eq!(sent(&h, "close"), 1);
    assert!(!has(&h, "Remove Claude, Work?"));
    tell(&mut h, Event::Closed(id(2), Ok(Closed::Gone)));
    assert!(has(&h, "Remove Claude, Work?"));
    click(&mut h, "Keep it");
    assert_eq!(sent(&h, "remove"), 1, "only the one from before");
}

#[test]
fn every_screen_in_all_sizes() {
    let sizes = [(SMALL, "small"), (NORMAL, "normal"), (vec2(1200.0, 800.0), "usual"), (LARGE, "large")];
    for (size, name) in sizes {
        let mut h = harness(sample(), size);
        picture(&mut h, &format!("profiles-{name}"));
        // The one thing most people come for is in reach at every size.
        let ready = by_id(&h, "open-ready").expect("the main action").rect();
        assert!(ready.right() <= size.x && ready.bottom() <= size.y, "{name}: {ready:?}");
        click_id(&mut h, "settings");
        assert!(has(&h, "Text size"));
        picture(&mut h, &format!("settings-{name}"));
        press(&mut h, Key::Escape);
        assert!(has(&h, "Details of Claude, Work"));
    }
    let mut h = harness(sample(), SMALL);
    act(&mut h, Action::Rename(id(4)));
    picture(&mut h, "rename-small");
    h.get_by_label("Save");
}

/// The bar has only symbols in a narrow window. Everything in it is still there, and still has a name.
#[test]
fn a_narrow_window_has_the_same_ways() {
    let mut h = harness(sample(), SMALL);
    for tag in ["section.home", "section.running", "section.away", "app.cursor", "add-app"] {
        assert!(by_id(&h, tag).is_some(), "{tag}");
    }
    click_id(&mut h, "view");
    picture(&mut h, "menu-small");
    for tag in ["sort.app", "sort.recent"] {
        assert!(by_id(&h, tag).is_some(), "{tag}");
    }
    press(&mut h, Key::Escape);
    click_id(&mut h, "app.cursor");
    assert!(has(&h, "Details of Cursor, Work") && !has(&h, "Details of Claude"));
}

/// The button at the top asks two things and types nothing.
#[test]
fn a_new_profile_needs_two_answers() {
    let mut h = harness(sample(), NORMAL);
    click_id(&mut h, "new-profile");
    click_id(&mut h, "new.app.chatgpt-desktop");
    click(&mut h, "One more: How many");
    picture(&mut h, "new-profile");
    click_id(&mut h, "new.go");
    assert_eq!(sent(&h, "create"), 1);
    assert!(h.query_by_label("How many").is_none(), "answered");
    click_id(&mut h, "new-profile");
    press(&mut h, Key::Escape);
    assert_eq!(sent(&h, "create"), 1, "Escape asks for nothing");
}

#[test]
fn every_control_can_be_told_apart_and_reached_with_tab() {
    let mut h = harness(sample(), TALL);
    let names: Vec<String> = h
        .query_all_by(|n| n.role() == egui::accesskit::Role::Button && !n.is_disabled())
        .filter_map(|n| n.accesskit_node().label())
        .collect();
    assert_eq!(names.iter().collect::<HashSet<_>>().len(), names.len(), "{names:?}");
    let mut reached = HashSet::new();
    for _ in 0..names.len() + 16 {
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
    list[1].label = "Zoë’s Büro, Łódź".into();
    list.extend(
        (10..40)
            .map(|n| account(n, "chatgpt-desktop", &format!("Account {n}"), ProfileColor::Teal, ProfileIcon::Letter)),
    );
    let mut snap = snapshot(list);
    snap.metadata.settings.text_scale = 1.5;
    snap.installed[2] = Installed::example(
        "cursor",
        Some("This copy of Grok Build is not signed by its maker, so RunApart does not open it."),
    );
    let mut h = harness(App::preview(snap, HashMap::new(), &[]), NORMAL);
    picture(&mut h, "unusual");
    act(&mut h, Action::ShowApp(Some("cursor".into())));
    picture(&mut h, "unusual-app");
    assert!(has(&h, "not signed by its maker"));
    assert!(h.query_by_label("Open new copy of Cursor (Grok Build)").is_none());
    act(&mut h, Action::AskApps);
    let what = |n: u32| What::MacApp { bundle: format!("a.b{n}"), team: "T".into(), editor: false };
    let long = |n: u32| Added::new(&"A long name of an app ".repeat(3), what(n));
    tell(&mut h, Event::Others((0..30).map(|n| long(n).unwrap()).collect()));
    picture(&mut h, "unusual-apps");
}

fn question(copies: &[u128]) -> LinkDialog {
    let copies = copies.iter().map(|n| id(*n)).collect();
    let link = Link::read("claude://login?code=example").unwrap();
    LinkDialog::new(link, Receivers { copies, normal: Some("/Applications/Claude.app".into()) })
}

/// The end of a sign-in goes where the person says, and is never shown.
#[test]
fn asks_which_copy_a_link_is_for() {
    let mut list = accounts();
    list[1].sign_in = SignIn::Pending;
    let mut h = harness(App::preview(snapshot(list), states(&[1, 2], 5), &[]), NORMAL);
    let came = |copies: &[u128]| {
        let LinkDialog { link, who, .. } = question(copies);
        Event::LinkCame(link, Ok(who))
    };
    tell(&mut h, came(&[2, 1]));
    assert!(has(&h, "Which Claude is this for?") && has(&h, "Claude, Work. Waiting for its sign-in"));
    assert!(has(&h, "Claude, Personal. Open") && has(&h, "My normal Claude"));
    assert!(!has(&h, "example"), "what is in the link stays hidden");
    picture(&mut h, "link");
    // The one that waits has the keyboard.
    press(&mut h, Key::Enter);
    assert_eq!(sent(&h, "pass on"), 1);
    act(&mut h, Action::PassOn(None));
    assert_eq!(sent(&h, "pass on"), 1, "a link goes to one window only");
    let op = last(&h, "pass on");
    answer(&mut h, op, Event::PassedOn(Err(Error::Blocked("Work is not open any more.".into()))));
    assert!(has(&h, "Work is not open any more."));
    picture(&mut h, "link-failed");
    click_id(&mut h, "link.normal");
    let op = last(&h, "pass on");
    answer(&mut h, op, Event::PassedOn(Ok(())));
    assert!(!has(&h, "Which Claude is this for?") && has(&h, "Passed on to your normal app."));

    // With no copy open nobody is asked.
    tell(&mut h, came(&[]));
    assert_eq!(sent(&h, "pass on"), 3);
    assert!(!has(&h, "Which Claude is this for?"));
    let op = last(&h, "pass on");
    answer(&mut h, op, Event::PassedOn(Ok(())));
    tell(&mut h, came(&[1]));
    click(&mut h, "Don't pass it on");
    assert_eq!(sent(&h, "pass on"), 3);
    assert!(!has(&h, "Which Claude is this for?"));
}

/// The page one sees first: a card for each app, with its copies behind it and on it.
#[test]
fn a_card_for_each_app() {
    for theme in [Theme::Light, Theme::Dark] {
        THEME.set(theme);
        let mut list = accounts();
        list.push(account(6, "web-deepseek", "Client", ProfileColor::Slate, ProfileIcon::Letter));
        list.push(account(7, "kimi-desktop", "Studio", ProfileColor::Violet, ProfileIcon::Star));
        let mut snap = snapshot(list);
        for id in ["google-antigravity-app", "vs-code", "web-deepseek"] {
            snap.installed.push(Installed::example(id, None));
        }
        let mut h = harness(App::preview(snap, states(&[1, 3], 7), &[]), egui::vec2(980.0, 640.0));
        act(&mut h, Action::ShowSection(Section::Home));
        for app in ["claude-desktop", "chatgpt-desktop", "cursor", "google-antigravity-app", "vs-code", "web-deepseek"]
        {
            assert!(by_id(&h, &format!("card.{app}")).is_some(), "{app}");
        }
        assert!(has(&h, "Profiles of Claude. 2 copies, 1 running"));
        assert!(has(&h, "Profiles of Kimi. Not installed") && by_id(&h, "card.fix.kimi-desktop").is_some());
        click(&mut h, "One more: Copies of ChatGPT");
        click(&mut h, "One more: Copies of ChatGPT");
        h.get_by_label("Open 3 new copies of ChatGPT");
        let end = if theme == Theme::Dark { "dark" } else { "light" };
        let over = by_id(&h, "card.claude-desktop").unwrap().rect().center();
        h.hover_at(over);
        h.run_steps(12);
        picture(&mut h, &format!("cards-{end}"));
        // The marks on a card are the copies themselves.
        click(&mut h, "Open Claude, Work now");
        assert_eq!(sent(&h, "open"), 1);
        click_id(&mut h, "card.cursor");
        assert!(has(&h, "Details of Cursor, Work"));
        picture(&mut h, &format!("cards-app-{end}"));
        act(&mut h, Action::ShowSection(Section::All));
        picture(&mut h, &format!("cards-all-{end}"));
    }
    THEME.set(Theme::Light);
}

/// The menus say what can be done now. A Mac shows them at the top of the screen, so only the list is
/// looked at there.
#[test]
fn the_menus_have_everything_and_do_it() {
    let mut h = harness(sample(), NORMAL);
    let menus = h.state().menus();
    assert_eq!(menus.iter().map(|m| m.name).collect::<Vec<_>>(), ["File", "Profile", "View", "Apps", "Help"]);
    let all: Vec<_> = menus.iter().flat_map(|m| runapart_app::menu::steps(&m.items)).collect();
    let tags: HashSet<_> = all.iter().map(|s| &s.tag).collect();
    assert_eq!(tags.len(), all.len(), "each has a name of its own");
    let keys: Vec<_> = all.iter().filter_map(|s| s.keys).collect();
    assert_eq!(keys.iter().collect::<HashSet<_>>().len(), keys.len(), "and keys of its own");
    if cfg!(target_os = "macos") {
        let ctx = h.ctx.clone();
        h.state_mut().handle(&ctx, 0, Event::Menu("bar.section.running".into()));
        h.run_steps(4);
        assert!(has(&h, "Details of Claude, Work") && !has(&h, "Details of ChatGPT, Client"));
        return;
    }
    click_id(&mut h, "menu.file");
    picture(&mut h, "bar-file");
    // The one next to it opens as soon as the pointer is there.
    let view = by_id(&h, "menu.view").unwrap().rect().center();
    h.hover_at(view);
    h.run_steps(6);
    assert!(by_id(&h, "bar.new").is_none(), "one at a time");
    picture(&mut h, "bar-view");
    click_id(&mut h, "bar.section.running");
    assert!(has(&h, "Details of Claude, Work") && !has(&h, "Details of ChatGPT, Client"));
    click(&mut h, "Details of Claude, Work");
    press(&mut h, Key::Escape);
    click_id(&mut h, "menu.profile");
    assert!(h.query_by_label("Claude, Work").is_some(), "it says which one it is for");
    picture(&mut h, "bar-profile");
    click_id(&mut h, "bar.rename");
    h.get_by_label("Save");
    press(&mut h, Key::Escape);
    click_id(&mut h, "menu.apps");
    picture(&mut h, "bar-apps");
    click_id(&mut h, "bar.normal.cursor");
    assert_eq!(sent(&h, "normal"), 1);
    // The same with keys only.
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::N);
    h.run_steps(6);
    assert!(by_id(&h, "new.go").is_some());
    press(&mut h, Key::Escape);
    h.key_press_modifiers(egui::Modifiers::ALT, Key::H);
    h.run_steps(6);
    assert!(by_id(&h, "bar.guide").is_some());
    press(&mut h, Key::Escape);
    press(&mut h, Key::F10);
    assert!(by_id(&h, "bar.add").is_some());
    for (key, there) in [(Key::ArrowRight, "bar.find"), (Key::ArrowRight, "bar.larger"), (Key::ArrowLeft, "bar.find")] {
        press(&mut h, key);
        assert!(by_id(&h, there).is_some(), "{there}");
    }
}

/// Websites from before 0.8: who has copies keeps them, and nobody is offered new ones.
#[test]
fn copies_of_websites_stay_and_there_are_no_new_ones() {
    let mut list = accounts();
    list.push(account(6, "web-grok", "Grok 2", ProfileColor::Pink, ProfileIcon::Letter));
    let mut snap = snapshot(list);
    snap.installed.push(Installed::example("web-grok", None));
    let mut h = harness(App::preview(snap, states(&[1], 6), &[]), TALL);
    act(&mut h, Action::ShowSection(Section::Home));
    assert!(by_id(&h, "app.web-grok").is_some() && by_id(&h, "card.web-grok").is_some());
    assert!(by_id(&h, "card.web-deepseek").is_none() && by_id(&h, "new.web-grok").is_none());
    picture(&mut h, "old-website");
    click_id(&mut h, "card.show.web-grok");
    assert!(has(&h, "Grok 2") && by_id(&h, "new.web-grok").is_none() && by_id(&h, "strip.normal").is_none());
    picture(&mut h, "service");
    act(&mut h, Action::AskNew);
    h.run_steps(3);
    picture(&mut h, "new-all");
    assert!(by_id(&h, "new.app.web-grok").is_none() && by_id(&h, "new.go").is_some(), "another app is chosen");
    act(&mut h, Action::Open(vec![id(6)]));
    assert_eq!(sent(&h, "open"), 1);

    // Without copies nothing of them is left.
    let h = harness(App::preview(snapshot(accounts()), states(&[], 5), &[]), TALL);
    assert!(adapter::OLD_SITES.iter().all(|a| by_id(&h, &format!("card.{}", a.id)).is_none()));
}

#[test]
fn says_what_to_do_when_nothing_is_installed_or_readable() {
    let mut snap = snapshot(vec![]);
    snap.installed.clear();
    let mut h = harness(App::preview(snap, HashMap::new(), &[]), NORMAL);
    // The official app has to be there first, and only its maker has it.
    act(&mut h, Action::ShowSection(Section::Home));
    assert!(has(&h, "Get the official app: Claude") && has(&h, "Get the official app: Kimi"));
    assert!(by_id(&h, "new.claude-desktop").is_none());
    picture(&mut h, "none");
    act(&mut h, Action::ShowApp(Some("claude-desktop".into())));
    assert!(has(&h, "You need to download the official Claude desktop app first."));
    click(&mut h, "Look again");
    assert_eq!(sent(&h, "load"), 1);
    tell(&mut h, Event::Loaded(Err(Error::Corrupt("The saved list cannot be read.".into()))));
    assert!(has(&h, "The saved list cannot be read."));
}

/// The app that handles a removal said it is busy. That is no reason to delete for good.
#[test]
fn a_failed_removal_never_turns_into_deleting_for_good() {
    let mut h = harness(sample(), TALL);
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
    let mut h = harness(sample(), TALL);
    let rename = |h: &mut Harness<'static, App>, who: &str, to: &str| {
        click(h, &format!("More for {who}"));
        click(h, "Name and colour");
        h.get_by_label("Name of this profile").type_text(to);
        h.run_steps(4);
    };
    rename(&mut h, "ChatGPT, Client", "Client North");
    press(&mut h, Key::Enter);
    let first = last(&h, "rename");
    press(&mut h, Key::Escape);
    rename(&mut h, "Claude, Work", "Unfinished");
    answer(&mut h, first, Event::Renamed(Ok(())));
    assert!(h.query_by_label("Name of this profile").is_some(), "the other draft is still there");
    answer(&mut h, first, Event::Renamed(Err(Error::Invalid("That name is taken.".into()))));
    assert!(has(&h, "The name was not changed. That name is taken."), "said outside the dialog");
    // Typed on while the first version was being saved.
    press(&mut h, Key::Enter);
    let second = last(&h, "rename");
    assert_ne!(first, second);
    h.get_by_label("Name of this profile").focus();
    h.run_steps(2);
    h.get_by_label("Name of this profile").type_text(" name");
    h.run_steps(2);
    answer(&mut h, second, Event::Renamed(Ok(())));
    assert!(h.query_by_label("Name of this profile").is_some(), "newer words are not thrown away");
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
    new_copies(&mut h, "claude-desktop");
    answer(&mut h, 999, Event::Created("claude-desktop", vec![Ok(new_copy(9, "claude-desktop", "X"))]));
    assert_eq!(sent(&h, "open"), 1);
}

#[test]
fn an_older_look_never_replaces_a_newer_one() {
    let mut h = harness(sample(), TALL);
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
    take(&mut h, 20, Event::Loaded(Ok(Box::new(snapshot(accounts()[..2].to_vec())))));
    take(&mut h, 19, Event::Loaded(Ok(Box::new(snapshot(accounts())))));
    assert!(!has(&h, "Client"));

    // A setting that is still being saved is newer than any list.
    let big = Settings { text_scale: 1.1, reduce_motion: true, ..Settings::default() };
    act(&mut h, Action::Settings(big));
    take(&mut h, 21, Event::Loaded(Ok(Box::new(snapshot(accounts())))));
    act(&mut h, Action::Go(Page::Settings));
    assert!(has(&h, "110%"));
}

#[test]
fn nothing_is_called_closed_before_it_was_looked_at() {
    let app = App::preview(snapshot(accounts()), HashMap::new(), &[]);
    let mut h = harness(app, TALL);
    assert_eq!(h.query_all_by_label("Checking").count(), 5);
    assert!(by_id(&h, "open-ready").is_none());
    click(&mut h, "More for Claude, Work");
    assert!(h.get_by_label("Remove (not sure if open)").accesskit_node().is_disabled());
    press(&mut h, Key::Escape);
    tell(&mut h, Event::States(Err(Error::Launch("Scan unavailable".into()))));
    assert!(has(&h, "Not sure") && has(&h, "Scan unavailable"));
    tell(&mut h, Event::States(Ok(states(&[1], 5))));
    h.get_by_label("Show Claude, Personal");
    by_id(&h, "open-ready").expect("the others are closed for certain now");
}

#[test]
fn copies_stay_in_reach_when_their_app_is_gone() {
    let mut snap = snapshot(accounts());
    snap.installed.retain(|i| i.adapter.id != "chatgpt-desktop");
    let mut h = harness(App::preview(snap, states(&[], 5), &[]), TALL);
    assert!(has(&h, "You need to download the official ChatGPT desktop app first."));
    picture(&mut h, "app-gone");
    // A click on it says what is missing, and goes on by itself once that is there.
    click(&mut h, "Open ChatGPT, Client");
    assert!(has(&h, "ChatGPT is not installed") && has(&h, "Client opens as soon as it is there."));
    assert_eq!(sent(&h, "open"), 0);
    picture(&mut h, "missing");
    click_id(&mut h, "missing.again");
    assert_eq!(sent(&h, "load"), 1);
    let gone = |h: &mut Harness<'static, App>| {
        let mut snap = snapshot(accounts());
        snap.installed.retain(|i| i.adapter.id != "chatgpt-desktop");
        tell(h, Event::Loaded(Ok(Box::new(snap))));
    };
    gone(&mut h);
    assert!(has(&h, "ChatGPT is not installed"), "still not there");
    tell(&mut h, Event::Loaded(Ok(Box::new(snapshot(accounts())))));
    assert!(!has(&h, "ChatGPT is not installed") && sent(&h, "open") == 1);
    // The same from a shortcut on the desktop.
    gone(&mut h);
    let why = adapter::get("chatgpt-desktop").unwrap().missing();
    tell(&mut h, Event::Opened(id(4), Err(Error::Blocked(why))));
    assert!(has(&h, "ChatGPT is not installed"));
    press(&mut h, Key::Escape);
    assert!(!has(&h, "ChatGPT is not installed"));
    click(&mut h, "More for ChatGPT, Client");
    for tag in ["menu.rename", "menu.put-away", "menu.remove"] {
        assert!(!by_id(&h, tag).unwrap().accesskit_node().is_disabled(), "{tag}");
    }
    press(&mut h, Key::Escape);
    click(&mut h, "Details of ChatGPT, Client");
    tell(&mut h, Event::Size(id(4), 1_500_000_000));
    assert!(has(&h, "1.5 GB") && has(&h, "not found on this computer"));
    picture(&mut h, "details-drawer");
    click(&mut h, "Close details");
    // Nothing that opens several at once touches them.
    act(&mut h, Action::Go(Page::Accounts));
    click_id(&mut h, "open-ready");
    assert_eq!(opening(&h), 3);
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
    let mut h = harness(App::preview(snapshot(list), states(&[], 6), &[]), TALL);
    for words in [
        "Account not confirmed yet",
        "Checked when it opens",
        "Showed the wrong account",
        "Its own folder was not confirmed",
        "Needs review: open it by itself once",
    ] {
        assert!(has(&h, words), "{words}");
    }
    // Two facts, each only where it is true: what was seen, and what the person said.
    for (n, folder, account) in
        [(1, true, false), (2, false, true), (3, true, false), (4, false, true), (5, true, true)]
    {
        act(&mut h, Action::Details(id(n)));
        assert_eq!(has(&h, "Folder checked"), folder && n != 2, "{n}");
        assert_eq!(has(&h, "Account confirmed by you"), account, "{n}");
        press(&mut h, Key::Escape);
    }
    picture(&mut h, "remarks");
    // The updated one may not, although another copy was seen with the new version already.
    assert!(by_id(&h, "open-ready").is_none(), "there is only one left");
    act(&mut h, Action::OpenTogether(vec![id(5), id(6)]));
    assert_eq!(opening(&h), 1, "only the good one");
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
    list[1].label = "Zoë".into();
    let mut h = harness(App::preview(snapshot(list), states(&[1, 20], 110), &[]), NORMAL);
    let begin = std::time::Instant::now();
    h.run_steps(30);
    eprintln!("a frame with 105 copies: {:?}", begin.elapsed() / 30);
    let rows = |h: &Harness<'static, App>| h.query_all_by_label_contains("More for ").count();
    let find = |h: &mut Harness<'static, App>, words: &str| {
        if h.query_by_label("Empty the search").is_some() {
            click(h, "Empty the search");
        }
        h.get_by_label("Search profiles").focus();
        h.run_steps(2);
        h.get_by_label("Search profiles").type_text(words);
        h.run_steps(4);
    };
    assert_eq!(rows(&h), 105);
    find(&mut h, "client 10");
    assert_eq!(rows(&h), 11, "10 and 100 to 109");
    picture(&mut h, "search");
    find(&mut h, "cursor client 11");
    assert_eq!(rows(&h), 1, "the app's name counts too");
    find(&mut h, "Zoë");
    assert_eq!(rows(&h), 1);
    find(&mut h, "nobody");
    assert!(has(&h, "No profile has that name."));
    click(&mut h, "Empty the search");
    act(&mut h, Action::ShowSection(Section::Running));
    assert_eq!(rows(&h), 2);
    act(&mut h, Action::ShowSection(Section::All));
    click_id(&mut h, "view");
    click_id(&mut h, "sort.recent");
    let order: Vec<String> =
        h.query_all_by_label_contains("Details of ").filter_map(|n| n.accesskit_node().label()).collect();
    assert_eq!(order.len(), 105);
    assert!(order[..5].iter().any(|n| n.ends_with("Claude, Personal")), "the ones used last come first");
    assert!(order[5].ends_with("Client 109") && order[104].ends_with("Client 10"));
    picture(&mut h, "recent");
}

#[test]
fn put_away_copies_can_come_back() {
    let mut h = harness(sample(), TALL);
    click(&mut h, "More for ChatGPT, Client");
    click_id(&mut h, "menu.put-away");
    assert_eq!(sent(&h, "put away"), 1);
    tell(&mut h, Event::PutAway(id(4), Ok(())));
    picture(&mut h, "undo");
    // The offer goes after ten seconds, and a busy machine can need that long for the picture.
    tell(&mut h, Event::PutAway(id(4), Ok(())));
    click(&mut h, "Undo");
    assert_eq!(sent(&h, "restore"), 1);

    let mut snap = snapshot(accounts()[..3].to_vec());
    let aside =
        |n: usize, why, seen| SetAside { profile: accounts()[n].clone(), since: 1, why, seen, contested: false };
    snap.metadata.set_aside = vec![aside(3, Why::Archived, false), aside(4, Why::SameFolder, false)];
    snap.metadata.recovered = Some(now() - 7200);
    let mut h = harness(App::preview(snap, states(&[], 5), &[]), vec2(860.0, 1300.0));
    for words in ["backup from 2 hours ago", "1 copy was archived before version 0.3", "named the same folder"] {
        assert!(has(&h, words), "{words}");
    }
    assert!(!has(&h, "Restore ChatGPT, Client"));
    click(&mut h, "Show them");
    picture(&mut h, "put-away");
    click(&mut h, "Restore ChatGPT, Client");
    assert_eq!(sent(&h, "restore"), 1);
    click(&mut h, "More for Cursor, Work");
    click(&mut h, "Remove…");
    assert!(has(&h, "Remove Cursor, Work?") && has(&h, "Its data, including the login on this computer"));
    click(&mut h, "Keep it");
    click_id(&mut h, "notices.close");
    assert!(!has(&h, "backup from") && !has(&h, "archived before") && sent(&h, "seen") == 1);
}

#[test]
fn a_missing_or_damaged_list_is_a_question_not_an_empty_window() {
    let mut h = harness(sample(), NORMAL);
    let lost = |damaged, backup| Event::Loaded(Err(Error::Recover(Recovery { damaged, backup, stamp: 1 })));
    tell(&mut h, lost(false, Some((now() - 3 * 86_400, 4))));
    assert!(has(&h, "Your list of profiles is missing") && has(&h, "backup from 3 days ago with 4 profiles"));
    assert!(!has(&h, "Claude, Work") && by_id(&h, "open-ready").is_none(), "nothing from before can be clicked");
    picture(&mut h, "recovery");
    click(&mut h, "Use the backup");
    act(&mut h, Action::Recover { use_backup: false });
    assert_eq!(sent(&h, "recover"), 1, "one answer");
    tell(&mut h, lost(true, None));
    assert!(has(&h, "Your list of profiles is damaged") && h.query_by_label("Use the backup").is_none());
    click(&mut h, "Start with an empty list");
    assert_eq!(sent(&h, "recover"), 2);
    tell(&mut h, Event::Loaded(Ok(Box::new(snapshot(vec![])))));
    act(&mut h, Action::ShowSection(Section::Home));
    assert!(has(&h, "Choose an app and how many copies you want."));
}

#[test]
fn little_memory_and_half_made_batches_are_explained() {
    let mut h = harness(sample(), TALL);
    click_id(&mut h, "open-ready");
    tell(&mut h, Event::Held(vec![id(4), id(5)], 700_000_000));
    assert!(has(&h, "Only 700.0 MB of memory is free, so 2 copies were not opened."));
    assert!(h.query_by_label("Open ChatGPT, Client").is_some(), "no longer opening");
    picture(&mut h, "memory");
    click(&mut h, "Open them anyway");
    assert_eq!(sent(&h, "open"), 2);

    let mut list = accounts();
    list.extend([new_copy(6, "claude-desktop", "Claude 2"), new_copy(7, "claude-desktop", "Claude 3")]);
    new_copies(&mut h, "claude-desktop");
    tell(&mut h, Event::Loaded(Ok(Box::new(snapshot(list)))));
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
    let mut h = harness(sample(), TALL);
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

// ---- What the review of 0.3.1 found, kept as tests ---------------------------------------------

/// A9: every request has its own number, wherever it was made, and only its owner is answered.
#[test]
fn review31_tray_busy_must_not_consume_window_reply() {
    for first in [Error::Busy("Client".into()), Error::Launch("Something else.".into())] {
        let mut h = harness(sample(), TALL);
        click(&mut h, "Open ChatGPT, Client");
        let op = last(&h, "open");
        assert_ne!(op, 0);
        answer(&mut h, 0, Event::Opened(id(4), Err(first)));
        assert!(h.query_by_label("Opening… ChatGPT, Client").is_some());
        answer(&mut h, op, Event::Opened(id(4), Err(Error::FolderMissing("Client".into()))));
        assert!(has(&h, "Start with an empty folder"), "the genuine result was lost after another reply");
        // The other order: what comes too late changes nothing either.
        answer(&mut h, 0, Event::Opened(id(4), Ok(Opened::Started(1))));
        assert!(has(&h, "Start with an empty folder"));
    }
}

/// A9: one that starts in the menu bar is shown in the window, with its result.
#[test]
fn a_start_from_the_menu_bar_has_one_result_too() {
    let mut h = harness(sample(), TALL);
    answer(&mut h, 900, Event::Opening(id(4)));
    assert!(h.query_by_label("Opening… ChatGPT, Client").is_some());
    act(&mut h, Action::Open(vec![id(4)]));
    assert_eq!(sent(&h, "open"), 0, "it is being opened already");
    answer(&mut h, 900, Event::Opened(id(4), Ok(Opened::Unconfirmed(4))));
    assert!(has(&h, "did not see it use its own folder this time"));
}

/// A8: only the memory is overruled. What changed while the question was open counts.
#[test]
fn review31_held_batch_rechecks_wrong_account() {
    for change in 0..5 {
        let mut h = harness(sample(), TALL);
        click_id(&mut h, "open-ready");
        tell(&mut h, Event::Held(vec![id(4), id(5)], 700_000_000));
        let mut list = accounts();
        let mut snap = snapshot(Vec::new());
        match change {
            0 => list[3].sign_in = SignIn::WrongWindow,
            1 => drop(list.remove(3)),
            2 => list[3].check.as_mut().unwrap().kept = false,
            3 => list[3].check.as_mut().unwrap().app_version = "0.9".into(),
            _ => {
                let mut other = list[3].clone();
                other.id = id(77);
                let aside = SetAside { profile: other, since: 1, why: Why::SameFolder, seen: true, contested: true };
                snap.metadata.set_aside = vec![aside];
                list[3].dir = "sharedfoldr".into();
                snap.metadata.set_aside[0].profile.dir = "SHAREDFOLDR".into();
            }
        }
        if change == 3 {
            // The other one of this app was not looked at with the new version either.
            list[2].check.as_mut().unwrap().app_version = "0.9".into();
        }
        snap.metadata.profiles = list;
        tell(&mut h, Event::Loaded(Ok(Box::new(snap))));
        click_id(&mut h, "held.open");
        assert!(!has(&h, "Opening… ChatGPT, Client"), "change {change}: the memory was all that was overruled");
        assert!(has(&h, "Opening… Cursor, Work"), "change {change}: the other one is still fine");
        assert_eq!(has(&h, "Not opened with the others."), change != 1, "change {change} is explained");
        if change == 0 {
            // Putting it right by itself is still possible.
            click(&mut h, "Open it by itself");
            assert!(has(&h, "Opening… ChatGPT, Client"));
        }
    }
}

/// A10: one line for signing in, however many clicks made the copies.
#[test]
fn review31_two_batches_keep_one_sign_in_at_a_time() {
    let mut h = harness(App::preview(snapshot(vec![]), HashMap::new(), &[]), TALL);
    let copy = |n| new_copy(n, "claude-desktop", &format!("Claude {n}"));
    let list = |n: u128| Event::Loaded(Ok(Box::new(snapshot((1..=n).map(copy).collect()))));
    for n in 1..=3 {
        new_copies(&mut h, "claude-desktop");
        tell(&mut h, list(n));
        tell(&mut h, Event::Created("claude-desktop", vec![Ok(copy(n))]));
        if n == 1 {
            tell(&mut h, Event::States(Ok(states(&[1], 1))));
            tell(&mut h, Event::Opened(id(1), Ok(Opened::Started(1))));
            assert!(has(&h, "Sign in to the new Claude window."));
        }
        assert_eq!((sent(&h, "create"), sent(&h, "open")), (n as usize, 1), "one window until it is signed in");
    }
    assert!(has(&h, "Sign in to Claude 1, then the next one opens. 2 more copies waiting."));
    // Another app is not held up by it.
    new_copies(&mut h, "chatgpt-desktop");
    let other = new_copy(9, "chatgpt-desktop", "ChatGPT 2");
    tell(&mut h, Event::Loaded(Ok(Box::new(snapshot(vec![copy(1), copy(2), copy(3), other.clone()])))));
    tell(&mut h, Event::Created("chatgpt-desktop", vec![Ok(other)]));
    assert_eq!(sent(&h, "open"), 2);
    // An answer that could not be saved changes nothing, and says so where it was given.
    act(&mut h, Action::ShowApp(None));
    click(&mut h, "I am signed in");
    tell(&mut h, Event::SignInSaved(id(1), Err(Error::Blocked("The disk is full.".into()))));
    assert_eq!(sent(&h, "open"), 2);
    assert!(has(&h, "Your answer was not saved. The disk is full."));
    picture(&mut h, "queue-not-saved");
}

/// A10: what else can happen to the one whose turn it is.
#[test]
fn the_line_goes_on_after_closing_removing_and_a_restart() {
    let copy = |n| new_copy(n, "claude-desktop", &format!("Claude {n}"));
    let list = |ns: &[u128]| Event::Loaded(Ok(Box::new(snapshot(ns.iter().map(|n| copy(*n)).collect()))));
    let mut h = harness(App::preview(snapshot(vec![]), HashMap::new(), &[]), TALL);
    act(&mut h, Action::New("claude-desktop"));
    tell(&mut h, list(&[1, 2, 3, 4]));
    tell(&mut h, Event::Created("claude-desktop", (1..=4).map(|n| Ok(copy(n))).collect()));
    tell(&mut h, Event::States(Ok(states(&[1], 4))));
    tell(&mut h, Event::Opened(id(1), Ok(Opened::Started(1))));
    // Closed by hand before the person said anything: not signed in, so the others wait.
    tell(&mut h, Event::States(Ok(states(&[], 4))));
    assert_eq!(sent(&h, "open"), 1);
    assert!(has(&h, "Claude 1 was closed before you confirmed its account. 3 more copies waiting."));
    picture(&mut h, "queue-closed");
    // Removed: nobody is in the way any more.
    tell(&mut h, list(&[2, 3, 4]));
    assert_eq!(sent(&h, "open"), 2);
    tell(&mut h, Event::Opened(id(2), Err(Error::Launch("It closed again.".into()))));
    assert!(has(&h, "Paused, because Claude 2 needs a look first. 2 more copies waiting."));
    click(&mut h, "Try again");
    tell(&mut h, Event::States(Ok(states(&[2], 4))));
    tell(&mut h, Event::Opened(id(2), Ok(Opened::Started(2))));
    assert!(has(&h, "Sign in to Claude 2, then the next one opens."), "no trouble, no pause");
    click_id(&mut h, "queue.cancel.claude-desktop");
    assert!(!has(&h, "waiting"));
    h.get_by_label("Open Claude 3");

    // After a restart nothing opens by itself, and the line is still known.
    let mut h = harness(App::starting(), TALL);
    tell(&mut h, list(&[1, 2]));
    tell(&mut h, Event::States(Ok(states(&[], 2))));
    assert_eq!(sent(&h, "open"), 0);
    assert!(has(&h, "2 copies were never opened."));
    click_id(&mut h, "queue.next.claude-desktop");
    assert_eq!(sent(&h, "open"), 1);
}

/// An account that was confirmed can be doubted again, and then it no longer starts with others.
#[test]
fn a_confirmed_account_can_be_taken_back() {
    for (entry, words) in [
        ("Check account again", "Needs review: look at its account again"),
        ("Wrong account", "Showed the wrong account"),
    ] {
        let mut h = harness(sample(), TALL);
        by_id(&h, "open-ready").expect("two are ready");
        click(&mut h, "More for ChatGPT, Client");
        click(&mut h, entry);
        assert_eq!(sent(&h, "sign-in"), 1);
        assert!(has(&h, words), "{words}");
        assert!(by_id(&h, "open-ready").is_none(), "at once, not only when it is saved");
        act(&mut h, Action::OpenTogether(vec![id(5)]));
        tell(&mut h, Event::SignInSaved(id(4), Err(Error::Blocked("The disk is full.".into()))));
        assert!(has(&h, "Your answer was not saved."));
    }
}

/// After an update each one is opened by itself, and the person looks at its account.
#[test]
fn after_an_update_each_profile_is_looked_at_by_itself() {
    let mut list = accounts();
    for p in &mut list[..2] {
        p.check.as_mut().unwrap().app_version = "0.9".into();
    }
    let mut h = harness(App::preview(snapshot(list.clone()), states(&[], 5), &[]), TALL);
    assert!(has(&h, "Look at your 2 Claude profiles once more"));
    h.get_by_label("Open 3 ready profiles");
    picture(&mut h, "updated");
    click_id(&mut h, "review.claude-desktop");
    assert_eq!(sent(&h, "open"), 1, "one after another");
    assert!(has(&h, "Waits for its turn"));

    // The first is open. Its account counts only once the person has looked.
    let first = (0..2).find(|n| has(&h, &format!("Opening… Claude, {}", list[*n].label))).unwrap();
    list[first].check.as_mut().unwrap().app_version = "1.0".into();
    list[first].sign_in = SignIn::LookAgain;
    let (now, other) = (list[first].id, list[1 - first].id);
    tell(&mut h, Event::Loaded(Ok(Box::new(snapshot(list.clone())))));
    tell(&mut h, Event::States(Ok(states(&[first as u128 + 1], 5))));
    tell(&mut h, Event::Opened(now, Ok(Opened::Started(1))));
    assert!(has(&h, "Is it still the account you want in"));
    assert!(has(&h, "then the next one opens.") && !has(&h, "Sign in to"));
    picture(&mut h, "look-again");
    assert_eq!(sent(&h, "open"), 1);
    click(&mut h, "Yes, it is");
    assert_eq!(sent(&h, "open"), 1, "not before the answer is saved");
    tell(&mut h, Event::SignInSaved(now, Ok(())));
    assert_eq!(sent(&h, "open"), 2);
    assert!(has(&h, &format!("Opening… Claude, {}", list.iter().find(|p| p.id == other).unwrap().label)));
}

/// A6 and A1: what is half removed is in sight, and a dialog says when only a line goes.
#[test]
fn half_removed_copies_and_shared_folders_are_explained() {
    let mut snap = snapshot(accounts()[..2].to_vec());
    let removal = |n: usize, begun| Removal { profile: accounts()[n].clone(), aside: None, permanently: true, begun };
    snap.metadata.removing = vec![removal(2, true)];
    let mut left = accounts()[3].clone();
    left.dir = "contested12".into();
    snap.metadata.set_aside =
        vec![SetAside { profile: left, since: 1, why: Why::SameFolder, seen: true, contested: true }];
    let mut h = harness(App::preview(snap, states(&[], 5), &[]), TALL);
    act(&mut h, Action::ShowSection(Section::Away));
    assert!(has(&h, "Only partly deleted.") && has(&h, "Named the folder of another profile."));
    picture(&mut h, "half-removed");
    click(&mut h, "Finish removing ChatGPT, Personal");
    assert_eq!(sent(&h, "finish"), 1);
    click(&mut h, "More for ChatGPT, Client");
    click(&mut h, "Remove…");
    assert!(has(&h, "Only its line in the list goes.") && !has(&h, "Trash") && !has(&h, "Recycle Bin"));
    picture(&mut h, "remove-line");
    click_id(&mut h, "remove.go");
    assert_eq!(sent(&h, "remove"), 1);
}

/// The states that matter, large. Each is checked for what must be obvious in it.
#[test]
fn every_state_that_matters() {
    for (theme, name) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        THEME.set(theme);
        ON_GLASS.set(true);
        let save = |h: &mut Harness<'static, App>, what: &str| picture(h, &format!("state-{what}-{name}"));
        let start = |profiles: Vec<Profile>, open: &[u128]| {
            harness(App::preview(snapshot(profiles), states(open, 130), &["claude-desktop"]), LARGE)
        };
        let claude = |n: u128, label: &str| {
            let color = ProfileColor::ALL[n as usize % ProfileColor::ALL.len()];
            account(n, "claude-desktop", label, color, ProfileIcon::Letter)
        };

        let mut h = start(vec![], &[]);
        act(&mut h, Action::ShowSection(Section::Home));
        assert!(has(&h, "Several accounts, side by side"));
        save(&mut h, "first");

        let three = vec![claude(1, "Personal"), claude(2, "Work"), claude(3, "Client North")];
        let mut h = start(three.clone(), &[1, 2, 3]);
        assert!(has(&h, "3 profiles, 3 running"));
        save(&mut h, "three");

        let mut h = start(accounts(), &[1, 2, 3]);
        save(&mut h, "mixed");
        click(&mut h, "Details of Claude, Work");
        tell(&mut h, Event::Size(id(2), 1_240_000_000));
        assert!(has(&h, "Account confirmed by you") && has(&h, "RunApart cannot see which account it is."));
        assert!(h.query_by_label("Close details").is_some());
        save(&mut h, "details");
        press(&mut h, Key::Escape);
        assert!(h.query_by_label("Close details").is_none());
        click(&mut h, "More for ChatGPT, Client");
        save(&mut h, "menu");
        click(&mut h, "Remove…");
        tell(&mut h, Event::Size(id(4), 420_000_000));
        save(&mut h, "removal");

        let mut many = accounts();
        many.extend((10..105).map(|n| {
            let app = ["claude-desktop", "chatgpt-desktop", "cursor"][n as usize % 3];
            account(n, app, &format!("Client {n}"), ProfileColor::ALL[n as usize % 8], ProfileIcon::Letter)
        }));
        let mut h = start(many, &[1, 2, 14, 20]);
        assert!(has(&h, "100 profiles, 4 running") && has(&h, "Open 96 ready profiles"));
        save(&mut h, "hundred");

        let mut line = three.clone();
        line.truncate(1);
        line.extend((2..=4).map(|n| new_copy(n, "claude-desktop", &format!("Claude {n}"))));
        let mut h = start(vec![three[0].clone()], &[1]);
        act(&mut h, Action::New("claude-desktop"));
        tell(&mut h, Event::Loaded(Ok(Box::new(snapshot(line.clone())))));
        tell(&mut h, Event::Created("claude-desktop", line[1..].iter().cloned().map(Ok).collect()));
        tell(&mut h, Event::States(Ok(states(&[1, 2], 130))));
        tell(&mut h, Event::Opened(id(2), Ok(Opened::Started(2))));
        assert!(has(&h, "Sign in to Claude 2, then the next one opens."));
        save(&mut h, "queue");
        click(&mut h, "Wrong account");
        assert!(has(&h, "Paused, because Claude 2 showed the wrong account."));
        // Nothing runs out of the panel, also not where two buttons do not fit side by side.
        let stop = h.get_by_label_contains("Don't open the rest").rect();
        assert!(stop.right() <= LARGE.x - 16.0, "{stop:?}");
        save(&mut h, "wrong-account");

        let recovery = Recovery { damaged: true, backup: Some((now() - 7200, 5)), stamp: 1 };
        tell(&mut h, Event::Loaded(Err(Error::Recover(recovery))));
        assert!(has(&h, "Nothing is deleted either way."));
        save(&mut h, "recovery");
    }
}

// ---- What the review of 0.3.0 found, kept as reported -------------------------------------------

#[test]
fn audit_busy_cannot_turn_trash_into_permanent_delete() {
    let mut h = harness(sample(), TALL);
    click(&mut h, "More for ChatGPT, Client");
    click(&mut h, "Remove…");
    h.get_by_label_contains("Move to").click();
    h.run_steps(4);
    tell(&mut h, Event::Removed(id(4), Err(Error::Busy("Client".into()))));
    assert!(!has(&h, "for good"), "busy state promoted to permanent deletion");
}

#[test]
fn audit_uninstalled_app_profile_visible_for_management() {
    let mut snap = snapshot(accounts());
    snap.installed.retain(|i| i.adapter.id != "chatgpt-desktop");
    let h = harness(App::preview(snap, HashMap::new(), &[]), TALL);
    assert!(has(&h, "More for ChatGPT, Client"), "saved profile is missing from management");
}

#[test]
fn audit_unavailable_process_table_not_closed() {
    let mut h = harness(App::preview(snapshot(accounts()), HashMap::new(), &[]), TALL);
    tell(&mut h, Event::States(Err(Error::Launch("Scan unavailable".into()))));
    assert!(has(&h, "Scan unavailable") || has(&h, "Not sure"), "first scan error hidden");
}

#[test]
fn audit_rename_reply_does_not_discard_another_draft() {
    let mut h = harness(sample(), TALL);
    click(&mut h, "More for ChatGPT, Client");
    click(&mut h, "Name and colour");
    h.get_by_label("Name of this profile").type_text("Client North");
    h.run_steps(4);
    press(&mut h, Key::Enter);
    assert_eq!(sent(&h, "rename"), 1);
    press(&mut h, Key::Escape);
    assert!(h.query_by_label("Name of this profile").is_none());
    click(&mut h, "More for Claude, Work");
    click(&mut h, "Name and colour");
    h.get_by_label("Name of this profile").type_text("Unfinished");
    h.run_steps(4);
    tell(&mut h, Event::Renamed(Ok(())));
    assert!(has(&h, "Name of this profile"), "reply for ChatGPT closed Claude edit");
}

/// The window is closed right after a click on Open. What was asked for still starts, then the
/// program ends, and nothing of it stays behind.
#[test]
fn closing_the_window_finishes_what_was_asked_for() {
    use egui::{ViewportCommand as Command, ViewportEvent, ViewportId};
    let step = |h: &mut Harness<'static, App>, close: bool| -> Vec<Command> {
        let events = &mut h.input_mut().viewports.entry(ViewportId::ROOT).or_default().events;
        events.clear();
        if close {
            events.push(ViewportEvent::Close);
        }
        h.step();
        let commands = h.output().viewport_output[&ViewportId::ROOT].commands.clone();
        h.input_mut().viewports.entry(ViewportId::ROOT).or_default().events.clear();
        commands
    };
    // With nothing going on, it simply closes, whatever is open.
    let mut h = harness(sample(), vec2(1040.0, 680.0));
    assert!(!step(&mut h, true).contains(&Command::CancelClose));

    act(&mut h, Action::Open(vec![id(3)]));
    let op = last(&h, "open");
    let commands = step(&mut h, true);
    assert!(commands.contains(&Command::CancelClose) && commands.contains(&Command::Visible(false)), "{commands:?}");
    assert!(!step(&mut h, false).contains(&Command::Close), "it is still starting");
    let ctx = h.ctx.clone();
    h.state_mut().handle(&ctx, op, Event::Opened(id(3), Ok(Opened::Started(3))));
    assert!(step(&mut h, false).contains(&Command::Close));

    // It did not work. The window comes back and says so.
    let mut h = harness(sample(), vec2(1040.0, 680.0));
    act(&mut h, Action::Open(vec![id(3)]));
    let op = last(&h, "open");
    step(&mut h, true);
    let ctx = h.ctx.clone();
    h.state_mut().handle(&ctx, op, Event::Opened(id(3), Err(Error::launch("The app closed again right away."))));
    let commands = step(&mut h, false);
    assert!(commands.contains(&Command::Visible(true)) && !commands.contains(&Command::Close), "{commands:?}");
    h.run_steps(4);
    assert!(has(&h, "closed again right away"));
}

// ---- What the third review found ------------------------------------------------------------------

/// B1: the next window opens only once the answer about the one before is saved.
#[test]
fn parallel_signin_save_failure_keeps_second_copy_waiting() {
    let mut h = harness(App::preview(snapshot(vec![]), HashMap::new(), &[]), TALL);
    new_copies(&mut h, "claude-desktop");
    let items = vec![new_copy(1, "claude-desktop", "Claude 2"), new_copy(2, "claude-desktop", "Claude 3")];
    tell(&mut h, Event::Loaded(Ok(Box::new(snapshot(items.clone())))));
    tell(&mut h, Event::Created("claude-desktop", items.into_iter().map(Ok).collect()));
    tell(&mut h, Event::States(Ok(states(&[1], 2))));
    tell(&mut h, Event::Opened(id(1), Ok(Opened::Started(1))));
    assert_eq!(sent(&h, "open"), 1);
    click(&mut h, "I am signed in");
    assert_eq!((sent(&h, "sign-in"), sent(&h, "open")), (1, 1), "not before it is saved");
    tell(&mut h, Event::SignInSaved(id(1), Err(Error::Blocked("Could not save confirmation".into()))));
    assert_eq!(sent(&h, "open"), 1, "A second open request escaped before confirmation was saved");
    // The second try works, and then the next one opens.
    click(&mut h, "Save again");
    assert_eq!((sent(&h, "sign-in"), sent(&h, "open")), (2, 1), "it saves and opens nothing");
    tell(&mut h, Event::SignInSaved(id(1), Ok(())));
    assert_eq!(sent(&h, "open"), 2);
}

/// B3: opened from the menu bar without proof, and closed again before the list was read anew.
#[test]
fn parallel_tray_unconfirmed_cannot_reenter_batch() {
    let mut h = harness(App::preview(snapshot(accounts()), states(&[1, 2], 5), &[]), TALL);
    let op = 900;
    answer(&mut h, op, Event::Opening(id(4)));
    tell(&mut h, Event::States(Ok(states(&[1, 2, 4], 5))));
    answer(&mut h, op, Event::Opened(id(4), Ok(Opened::Unconfirmed(4))));
    assert!(has(&h, "did not see it use its own folder this time"));
    tell(&mut h, Event::States(Ok(states(&[1, 2], 5))));
    if by_id(&h, "open-ready").is_some() {
        click_id(&mut h, "open-ready");
    }
    assert!(
        !has(&h, "Opening… ChatGPT, Client"),
        "A failed tray folder check did not exclude the copy from the next batch"
    );
}

/// B4: a changed app version takes a profile out of the group until it was opened by itself.
#[test]
fn parallel_stale_version_needs_individual_review() {
    let mut list = accounts();
    list[3].check.as_mut().unwrap().app_version = "0.9".into();
    let mut h = harness(App::preview(snapshot(list), states(&[1, 2], 5), &[]), TALL);
    assert!(has(&h, "Needs review: open it by itself once"));
    click_id(&mut h, "open-ready");
    assert!(opening(&h) > 0);
    assert!(!has(&h, "Opening… ChatGPT, Client"), "Changed app version was queued with the batch");
}

// ---- The buttons at the top right -----------------------------------------------------------------

/// The theme has one small button beside the settings, on every page and in the smallest window.
#[test]
fn the_theme_has_a_button_beside_the_settings() {
    let mut h = harness(sample(), SMALL);
    let mut fresh = snapshot(accounts());
    fresh.metadata.settings = Settings::default();
    tell(&mut h, Event::Loaded(Ok(Box::new(fresh))));
    for page in [Page::Accounts, Page::Settings] {
        act(&mut h, Action::Go(page));
        let (theme, settings) = (by_id(&h, "theme").unwrap().rect(), by_id(&h, "settings").unwrap().rect());
        assert!(theme.right() <= settings.left() && settings.left() - theme.right() < 12.0, "{theme:?} {settings:?}");
        assert!(settings.right() <= SMALL.x && theme.width() >= 24.0 && theme.top() == settings.top());
        assert!(settings.right() > SMALL.x - 40.0, "at the right end");
    }
    act(&mut h, Action::Go(Page::Accounts));
    assert!(has(&h, "Theme: System"), "the default follows the computer");
    click_id(&mut h, "theme");
    for (tag, on) in [("theme.system", true), ("theme.light", false), ("theme.dark", false)] {
        let item = by_id(&h, tag).unwrap();
        assert_eq!(item.accesskit_node().toggled().is_some_and(|t| t == egui::accesskit::Toggled::True), on, "{tag}");
    }
    picture(&mut h, "theme-menu");
    click_id(&mut h, "theme.dark");
    assert_eq!(sent(&h, "settings"), 1, "it is saved");
    h.run_steps(4);
    assert_eq!(h.ctx.theme(), Theme::Dark, "at once");
    assert!(has(&h, "Theme: Dark"));
    // The page of settings shows the same choice, and a change there shows here.
    act(&mut h, Action::Go(Page::Settings));
    click(&mut h, "Appearance: Light");
    h.run_steps(4);
    assert!(has(&h, "Theme: Light") && h.ctx.theme() == Theme::Light);
}

/// With "System" the window changes with the computer, and with a choice it does not.
#[test]
fn only_the_system_theme_follows_the_computer() {
    let mut h = harness(sample(), SMALL);
    let computer = |h: &mut Harness<'static, App>, theme| {
        h.input_mut().system_theme = Some(theme);
        h.run_steps(4);
        h.ctx.theme()
    };
    act(&mut h, Action::Settings(Settings { theme: ThemeChoice::System, ..Settings::default() }));
    act(&mut h, Action::AskNew);
    assert_eq!(computer(&mut h, Theme::Dark), Theme::Dark, "also with a dialog open");
    assert!(has(&h, "Open new copy"), "and nothing else is lost");
    assert_eq!(computer(&mut h, Theme::Light), Theme::Light);
    act(&mut h, Action::Settings(Settings { theme: ThemeChoice::Light, ..Settings::default() }));
    assert_eq!(computer(&mut h, Theme::Dark), Theme::Light);
}

#[derive(Debug)]
struct Dragged(std::path::PathBuf);

impl egui::DroppedFile for Dragged {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        panic!("its content is nobody's business")
    }
}

/// An app can be dragged into the window instead of being chosen.
#[test]
fn an_app_can_be_dropped_on_the_window() {
    let mut h = harness(sample(), TALL);
    let drop = |h: &mut Harness<'static, App>, path: &str| {
        h.input_mut().dropped_files = vec![std::sync::Arc::new(Dragged(path.into()))];
        h.step();
        h.input_mut().dropped_files.clear();
        h.run_steps(6);
    };
    h.input_mut().hovered_files = vec![egui::HoveredFile::default()];
    h.run_steps(3);
    picture(&mut h, "drop");
    h.input_mut().hovered_files.clear();
    drop(&mut h, "/Applications/ChatGPT.app");
    assert!(h.query_by_label("Open new copy").is_some());
    press(&mut h, Key::Escape);
    drop(&mut h, "/Users/x/Downloads/Claude.app");
    assert!(has(&h, "You need to download the official Claude desktop app first."));
    drop(&mut h, "/Applications/Paint Shop.app");
    assert!(has(&h, "Paint Shop cannot keep its data in another folder"));
    assert_eq!(sent(&h, "create"), 0, "dropping alone opens nothing");
}

/// What is open can be shown and closed from the first screen, and a closed one can be removed.
#[test]
fn running_windows_are_in_reach() {
    let mut h = harness(sample(), TALL);
    act(&mut h, Action::ShowSection(Section::Home));
    assert!(has(&h, "Running now"));
    click(&mut h, "Show the window of Claude, Work");
    assert_eq!(sent(&h, "open"), 1);
    picture(&mut h, "running-now");
    click_id(&mut h, &format!("close.{}", id(1)));
    assert_eq!(sent(&h, "close"), 1);
    assert!(has(&h, "Closing…"));
    tell(&mut h, Event::Closed(id(1), Ok(Closed::Gone)));
    assert!(has(&h, "Personal is closed. Its login is kept."));

    act(&mut h, Action::ShowSection(Section::Running));
    picture(&mut h, "running");
    click_id(&mut h, "close-all");
    assert_eq!(sent(&h, "close"), 3, "both of them, and the one from before");

    act(&mut h, Action::ShowSection(Section::All));
    click_id(&mut h, &format!("remove.{}", id(4)));
    assert!(has(&h, "Remove ChatGPT, Client?") && sent(&h, "remove") == 0);
}

/// A click on the name of RunApart leads back, from wherever.
#[test]
fn the_logo_leads_home() {
    let mut h = harness(sample(), NORMAL);
    for way in [Action::Go(Page::Settings), Action::ShowApp(Some("cursor".into()))] {
        act(&mut h, way);
        assert!(!has(&h, "On this computer"));
        click_id(&mut h, "logo");
        assert!(has(&h, "On this computer"));
    }
}

/// Each notice has an X, and says it again only after something changed.
#[test]
fn a_notice_goes_with_its_x() {
    let mut list = accounts();
    list[0].sign_in = SignIn::WrongWindow;
    let mut h = harness(App::preview(snapshot(list), states(&[1], 5), &[]), NORMAL);
    let words = "showed the wrong account. Sign out";
    assert!(has(&h, words));
    picture(&mut h, "notice");
    click_id(&mut h, "note.close");
    assert!(!has(&h, words) && has(&h, "Showed the wrong account"), "its card still says it");
    act(&mut h, Action::Open(vec![id(1)]));
    tell(&mut h, Event::Opened(id(1), Ok(Opened::Started(1))));
    assert!(has(&h, words), "opened again, it is about a new window");
}

/// An app that is not among the supported ones.
#[test]
fn another_app_can_be_added() {
    let mut h = harness(App::preview(snapshot(accounts()), states(&[], 5), &[]), TALL);
    act(&mut h, Action::ShowSection(Section::Home));
    click_id(&mut h, "home.add");
    assert!(has(&h, "Looking for apps") && sent(&h, "others") == 1);
    let app = |name: &str, bundle: &str| {
        Added::new(name, What::MacApp { bundle: bundle.into(), team: "T".into(), editor: false }).unwrap()
    };
    tell(&mut h, Event::Others(vec![app("Some Assistant", "a.b"), app("Studio", "c.d")]));
    picture(&mut h, "add-app");
    assert!(!has(&h, "Address of the website"), "only desktop apps");
    click(&mut h, "Add Some Assistant");
    assert_eq!(sent(&h, "add"), 1);
    let added = app("Some Assistant", "a.b");
    let mut snap = snapshot(accounts());
    snap.metadata.added = vec![added.clone()];
    snap.installed.push(Installed { adapter: added.adapter(), ..Installed::example("vs-code", None) });
    tell(&mut h, Event::Loaded(Ok(Box::new(snap))));
    tell(&mut h, Event::AppAdded(Ok(added.adapter())));
    assert!(!has(&h, "Add another app") && has(&h, "Open new copy") && has(&h, "Take it off the list"));
    picture(&mut h, "added");
    act(&mut h, Action::ShowSection(Section::Home));
    assert!(by_id(&h, &format!("card.{}", added.id)).is_some());
}

/// Who made it, which version it is, and where to go from there.
#[test]
fn about_tells_who_and_which_version() {
    for size in [SMALL, NORMAL] {
        let mut h = harness(sample(), size);
        click_id(&mut h, "about");
        for words in ["RunApart", "Nexonic Technologies", "Developed by Nexonic Technologies", "Website", "MIT licence"]
        {
            assert!(has(&h, words), "{words}");
        }
        assert!(!has(&h, "Khalid"), "the company makes it, no person is named");
        assert!(has(&h, &format!("Version {}", runapart_core::VERSION)));
        picture(&mut h, if size == SMALL { "about-small" } else { "about" });
        press(&mut h, Key::Escape);
        assert!(!has(&h, "Developed by Nexonic Technologies"));
    }
}

/// The list of apps scrolls where it does not fit, so its buttons are always there.
#[test]
fn the_list_of_apps_fits_the_smallest_window() {
    let mut h = harness(App::preview(snapshot(accounts()), states(&[], 5), &[]), vec2(480.0, 400.0));
    act(&mut h, Action::AskApps);
    let last = h.get_by_label("Request an app").rect();
    assert!(last.bottom() < 400.0 && last.top() > 200.0, "{last:?}");
    picture(&mut h, "add-app-small");
}

/// A new version of RunApart itself, in every state it can be in.
#[test]
fn a_new_version_of_runapart() {
    use runapart_app::news::{News, Step, Wish, Wrong};
    use runapart_update::install::{Failed, Unfit};
    use runapart_update::manifest::Package;
    use runapart_update::{Memory, Offer, Refused, Trouble};
    let offer = Offer {
        version: "9.1.0".parse().unwrap(),
        published: 1_800_000_000,
        notes: "Faster and smaller:\n\n- **Starts** in half the time\n- The list is easier to read, also with `large text` and in small windows like this one".into(),
        package: Package {
            os: "macos".into(),
            arch: "aarch64".into(),
            name: "RunApart-9.1.0.dmg".into(),
            size: 5_400_000,
            sha256: "0".repeat(64),
            signer: None,
        },
    };
    let open = |step: Step| {
        let mut app = App::preview(snapshot(accounts()), states(&[1, 2], 5), &[]);
        app.news =
            News::preview(step, Memory { checked: Some(runapart_update::state::now() - 7200), ..Memory::default() });
        harness(app, NORMAL)
    };
    let mut h = open(Step::Found(offer.clone()));
    assert!(has(&h, "RunApart 9.1.0 is here") && has(&h, "Published 15 January 2027, 5.4 MB to download."));
    assert!(has(&h, "Starts in half the time") && !has(&h, "**"));
    picture(&mut h, "update-found");
    // Later: the dialog goes, and nothing asks again before tomorrow.
    click_id(&mut h, "update.later");
    assert!(!has(&h, "RunApart 9.1.0 is here") && !h.state().news.may_tell());

    let mut h = open(Step::Found(offer.clone()));
    act(&mut h, Action::Update(Wish::Hide));
    assert!(has(&h, "RunApart 9.1.0 is here."), "a line above the profiles stays");
    picture(&mut h, "update-line");
    click_id(&mut h, "update.show");
    click(&mut h, "Skip this version");
    assert!(!has(&h, "RunApart 9.1.0"));

    for (step, name, words) in [
        (Step::Checking, "checking", "Looking for a new version"),
        (Step::Newest, "newest", "You have the newest version"),
        (Step::Loading(offer.clone(), 2_300_000), "loading", "2.3 MB of 5.4 MB"),
        (Step::Loading(offer.clone(), 5_400_000), "verifying", "Checking that it is the real one"),
        (Step::Ready(offer.clone()), "ready", "The apps it opened stay open"),
        (Step::Installing(offer.clone()), "installing", "the version you have stays"),
        (Step::Wrong(Wrong::Trouble(Trouble::Offline), None), "offline", "Check your internet connection"),
        (Step::Wrong(Wrong::Trouble(Trouble::CutOff), Some(offer.clone())), "cut-off", "was cut off"),
        (Step::Wrong(Wrong::Refused(Refused::Untrusted), None), "untrusted", "not signed by Nexonic Technologies"),
        (Step::Wrong(Wrong::Failed(Failed::NotGenuine), None), "changed", "nothing was changed"),
        (
            Step::Wrong(Wrong::Failed(Failed::Step("There is not enough free space on this disk.".into())), None),
            "not-installed",
            "The version you have goes on working.",
        ),
        (Step::Wrong(Wrong::Failed(Failed::Unfit(Unfit::NotInstalled)), None), "unfit", "Applications folder"),
    ] {
        let mut h = open(step);
        assert!(has(&h, words), "{name}");
        picture(&mut h, &format!("update-{name}"));
    }

    // The switches depend on each other, and the page says what happens on the internet.
    let mut h = open(Step::Newest);
    act(&mut h, Action::Update(Wish::Hide));
    act(&mut h, Action::Go(Page::Settings));
    assert!(has(&h, "Look by itself") && has(&h, "look on GitHub for a newer version of itself"));
    picture(&mut h, "update-settings");
    by_id(&h, "update.look").unwrap().click_accesskit();
    h.run_steps(6);
    assert!(!h.state().news.memory.wishes.check && has(&h, "It does nothing on the internet by itself."));

    // A RunApart that does not look says so, and shows the way to the page.
    let mut h = harness(App::preview(snapshot(accounts()), states(&[], 5), &[]), NORMAL);
    act(&mut h, Action::Update(Wish::Show));
    assert!(has(&h, "It does not look for new versions by itself yet."));
    click(&mut h, "Close");
    act(&mut h, Action::Go(Page::Settings));
    assert!(!has(&h, "Look by itself"));
}

/// From the audit of 0.8.1: with its window closed nobody can say which account it is.
#[test]
fn an_account_is_only_confirmed_while_its_window_is_open() {
    let mut list = accounts();
    list[3].sign_in = SignIn::WrongWindow;
    let mut h = harness(App::preview(snapshot(list), states(&[], 5), &[]), NORMAL);
    act(&mut h, Action::Details(id(4)));
    assert!(!has(&h, "The account is right"));
    act(&mut h, Action::SignedIn(id(4), SignIn::Confirmed));
    assert_eq!(sent(&h, "sign-in"), 0);
    assert!(has(&h, "Open it first and look which account its window shows."));
    click(&mut h, "Open to check");
    assert_eq!(sent(&h, "open"), 1);
    tell(&mut h, Event::States(Ok(states(&[4], 5))));
    tell(&mut h, Event::Opened(id(4), Ok(Opened::Started(4))));
    act(&mut h, Action::SignedIn(id(4), SignIn::Confirmed));
    assert_eq!(sent(&h, "sign-in"), 1);
    // Something else was saved meanwhile. It is not pressed through, but looked at again.
    tell(&mut h, Event::SignInSaved(id(4), Err(Error::Outdated)));
    act(&mut h, Action::CloseDetails);
    assert!(has(&h, "Something about it changed since you answered."));
    assert!(!has(&h, "Save again"));
}

/// The same audit: the next one in the line was sent off although its app was gone.
#[test]
fn a_line_waits_while_its_app_is_missing() {
    let mut list = accounts();
    list.extend([6, 7].map(|n| new_copy(n, "claude-desktop", &format!("Claude {n}"))));
    let mut snap = snapshot(list);
    snap.installed.retain(|i| i.adapter.id != "claude-desktop");
    let mut h = harness(App::preview(snap, states(&[], 7), &[]), NORMAL);
    h.state_mut().line_up("claude-desktop", [id(6), id(7)]);
    h.run_steps(3);
    act(&mut h, Action::NextNew("claude-desktop".into()));
    assert_eq!(sent(&h, "open"), 0);
    assert!(has(&h, "You need to download the official Claude desktop app first."));
    act(&mut h, Action::LeaveMissing);
    assert!(by_id(&h, "queue.next.claude-desktop").is_some(), "nobody lost their place");
}

/// Emptying a profile is asked first, says what goes and what stays, and is sent once.
#[test]
fn a_profile_can_start_empty() {
    let mut h = harness(App::preview(snapshot(accounts()), states(&[1, 2], 5), &[]), NORMAL);
    // An open one cannot: its files are in use.
    act(&mut h, Action::AskReset(id(4)));
    assert!(has(&h, "Start ChatGPT, Client with an empty folder?") && has(&h, "Your account itself"));
    picture(&mut h, "reset");
    click(&mut h, "Keep as it is");
    assert_eq!(sent(&h, "reset"), 0);
    act(&mut h, Action::AskReset(id(4)));
    click(&mut h, "Empty it");
    assert_eq!(sent(&h, "reset"), 1);
    assert!(!has(&h, "with an empty folder?"));
}

/// One word tells what can be done with each profile.
#[test]
fn every_state_has_a_plain_word() {
    let mut list = accounts();
    list[2].sign_in = SignIn::Pending;
    list[3].sign_in = SignIn::WrongWindow;
    let mut snap = snapshot(list);
    snap.installed.retain(|i| i.adapter.id != "cursor");
    let mut h = harness(App::preview(snap, states(&[1], 5), &[]), NORMAL);
    for word in ["Running", "Ready", "Not signed in", "Needs review", "App missing"] {
        assert!(h.query_all_by_label(word).count() > 0, "{word}");
    }
    picture(&mut h, "states");
}

/// The windows of the Windows installer, which are drawn everywhere here.
#[test]
fn the_installer_explains_itself() {
    use runapart_app::setup::{Choice, Outcome, SIZE, Setup, Start, Step};
    use std::sync::Arc;
    for update in [false, true] {
        let asked: Arc<Mutex<Vec<Choice>>> = Arc::default();
        let list = asked.clone();
        let install = move |choice: &Choice| {
            let mut list = list.lock().unwrap();
            list.push(choice.clone());
            if list.len() == 1 { Err("There is not enough free space.".to_owned()) } else { Ok(()) }
        };
        let folder = std::path::PathBuf::from(r"C:\Users\Someone\AppData\Local\Programs\RunApart");
        let start = Start { version: "9.1.0".into(), folder: folder.clone(), update };
        let setup = Setup::new(start, Box::new(install));
        let outcome = setup.outcome();
        let mut ready = false;
        let draw = move |ui: &mut egui::Ui, setup: &mut Setup| {
            if !std::mem::replace(&mut ready, true) {
                runapart_app::theme::install(ui.ctx());
                ui.ctx().set_theme(Theme::Light);
                return;
            }
            setup.show(ui);
        };
        let builder = Harness::builder().with_size(SIZE).with_pixels_per_point(2.0).with_theme(Theme::Light);
        let mut h = builder.renderer(OneAtATime::default()).build_ui_state(draw, setup);
        h.run_steps(4);
        let shot = |h: &mut Harness<'static, Setup>, name: &str| {
            if let (Some(dir), false) = (std::env::var_os("RUNAPART_PICTURES"), update) {
                let drawn = (0..6).find_map(|_| h.render().ok()).expect("render");
                drawn.save(std::path::Path::new(&dir).join(format!("setup-{name}.png"))).expect("save");
            }
        };
        let has = |h: &Harness<'static, Setup>, words: &str| h.query_all_by_label_contains(words).count() > 0;
        assert!(has(&h, if update { "Update RunApart to 9.1.0" } else { "Welcome to RunApart" }));
        shot(&mut h, "welcome");
        // The main button has the keyboard at every step.
        h.key_press(Key::Enter);
        h.run_steps(4);
        assert!(has(&h, "Desktop shortcut") && has(&h, "AppData"));
        shot(&mut h, "options");
        let wait = |h: &mut Harness<'static, Setup>, step: Step| {
            let begin = std::time::Instant::now();
            while h.state().step != step && begin.elapsed().as_secs() < 20 {
                std::thread::sleep(std::time::Duration::from_millis(50));
                h.run_steps(1);
            }
            h.run_steps(3);
            assert_eq!(h.state().step, step);
        };
        h.get_by_label(if update { "Update" } else { "Install" }).click();
        h.run_steps(3);
        // A busy machine can be past this step already.
        if h.state().step == Step::Working {
            shot(&mut h, "working");
        }
        // What went wrong is said where it can be put right.
        wait(&mut h, Step::Options);
        assert!(has(&h, "RunApart was not installed. There is not enough free space."));
        assert_eq!(*outcome.lock().unwrap(), Outcome::Cancelled);
        shot(&mut h, "failed");
        h.get_by_role_and_label(egui::accesskit::Role::Switch, "Desktop shortcut").click_accesskit();
        h.run_steps(3);
        h.get_by_label(if update { "Update" } else { "Install" }).click();
        h.run_steps(3);
        wait(&mut h, Step::Ready);
        assert!(has(&h, "RunApart is ready") && has(&h, "Install the official app first"));
        shot(&mut h, "ready");
        assert_eq!(*outcome.lock().unwrap(), Outcome::Installed { open: true });
        let asked = asked.lock().unwrap();
        assert_eq!(*asked, [true, false].map(|desktop| Choice { folder: folder.clone(), desktop }));
    }
}
