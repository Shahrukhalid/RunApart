//! The promise of RunApart, played through with real processes: several copies of one app at the
//! same time, each with its own folder and login, and nothing that ignores its folder stays open.

use std::path::{Path, PathBuf};
use std::time::Duration;

use runapart_core::engine::{Closed, Draft, Opened, Seen};
use runapart_core::handover::{Link, Receivers};
use runapart_core::model::{AppIdentity, Packaging, Profile, Separation, SignIn, Why};
use runapart_core::paths::DataRoot;
use runapart_core::process::{self, RunState, Table};
use runapart_core::{Engine, Error};

const APP: &str = "chatgpt-desktop";
const OTHER: &str = "claude-desktop";

struct Desk {
    engine: Engine,
    app: AppIdentity,
    other: AppIdentity,
    normal: PathBuf,
    _tmp: tempfile::TempDir,
}

/// Installs the stand-in under a name that sets its behaviour. On macOS it becomes a real bundle,
/// because apps are started through the system there.
fn install(home: &Path, mode: &str) -> AppIdentity {
    let built = Path::new(env!("CARGO_BIN_EXE_fake-app"));
    std::fs::create_dir_all(home).unwrap();
    let (path, executable, packaging) = if cfg!(target_os = "macos") {
        let app = home.join(format!("{mode}.app"));
        let bin = app.join("Contents/MacOS");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::copy(built, bin.join(mode)).unwrap();
        let info = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>test.runapart.{mode}</string><key>CFBundleExecutable</key><string>{mode}</string><key>CFBundlePackageType</key><string>APPL</string><key>LSUIElement</key><true/></dict></plist>"#
        );
        std::fs::write(app.join("Contents/Info.plist"), info).unwrap();
        (app, bin.join(mode), Packaging::MacBundle)
    } else {
        let exe = home.join(format!("{mode}{}", std::env::consts::EXE_SUFFIX));
        std::fs::copy(built, &exe).unwrap();
        (exe.clone(), exe, if cfg!(windows) { Packaging::WindowsExe } else { Packaging::LinuxExe })
    };
    let executable = runapart_core::paths::canonical(&executable).unwrap();
    let starter = executable.clone();
    AppIdentity { version: "1.0".into(), identifier: mode.into(), signer: None, path, starter, executable, packaging }
}

fn desk(mode: &str) -> Desk {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("Apps with space");
    let (app, other) = (install(&home, mode), install(&home.join("other"), &format!("{mode}-claude")));
    let data = DataRoot::open(tmp.path().join("RunApart data ü")).unwrap();
    let engine = Engine::new(data).with_stand_in(APP, app.clone()).with_stand_in(OTHER, other.clone());
    Desk { engine, app, other, normal: home.join("normal"), _tmp: tmp }
}

/// What the person says after looking at the copy as it is now.
fn say(engine: &Engine, copy: &Profile, answer: SignIn) {
    let seen = Seen::of(engine.metadata().unwrap().any(copy.id).unwrap());
    engine.set_sign_in(copy.id, answer, &seen).unwrap();
}

impl Desk {
    fn add(&self) -> Profile {
        self.add_to(APP)
    }
    fn add_to(&self, app: &str) -> Profile {
        self.engine.create_next(app).unwrap()
    }
    fn pid(&self, profile: &Profile) -> Option<u32> {
        match self.engine.states().unwrap()[&profile.id] {
            RunState::Running(pid) => Some(pid),
            _ => None,
        }
    }
    fn close(&self, profile: &Profile) {
        let pid = self.pid(profile).expect("it is open");
        let table = Table::scan().unwrap();
        let proc = table.of_app(&self.app.executable).into_iter().find(|p| p.pid == pid).unwrap().clone();
        process::stop_ours(&proc, Duration::from_secs(5));
    }
    /// How often the stand-in really ran.
    fn starts(&self) -> usize {
        std::fs::read_to_string(self.normal.with_file_name("starts")).map_or(0, |s| s.lines().count())
    }
    fn saved(&self, profile: &Profile) -> Profile {
        self.engine.metadata().unwrap().profile(profile.id).expect("it is in the list").clone()
    }
    /// Everything of this app that runs, copies and normal ones.
    fn running(&self) -> usize {
        Table::scan().unwrap().of_app(&self.app.executable).len()
    }
    fn dir(&self, profile: &Profile) -> PathBuf {
        self.engine.data().profile_dir(&profile.dir).unwrap()
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let table = Table::scan().unwrap();
        for app in [&self.app, &self.other] {
            for proc in table.of_app(&app.executable) {
                process::stop_ours(proc, Duration::from_secs(5));
            }
        }
    }
}

#[test]
fn five_accounts_of_one_app_run_at_the_same_time() {
    let desk = desk("honest");
    let accounts = std::array::from_fn::<_, 5, _>(|_| desk.add());
    let names = accounts.clone().map(|p| p.label);
    assert_eq!(names, ["ChatGPT 2", "ChatGPT 3", "ChatGPT 4", "ChatGPT 5", "ChatGPT 6"]);
    for account in &accounts {
        assert!(matches!(desk.engine.open(account.id).unwrap(), Opened::Started(_)));
    }
    let mut pids: Vec<u32> = accounts.iter().map(|a| desk.pid(a).expect("all of them are open together")).collect();
    // Each copy wrote its login into its own folder, and the normal app's folder is untouched.
    for (account, pid) in accounts.iter().zip(&pids) {
        let login = std::fs::read_to_string(desk.dir(account).join("h").join("auth.json")).unwrap();
        assert_eq!(login, pid.to_string());
    }
    assert!(!desk.normal.join("auth.json").exists());
    pids.sort_unstable();
    pids.dedup();
    assert_eq!(pids.len(), 5);

    // Opening again never leaves a second one on the same folder. The stand-in has no window that
    // could be shown, except to macOS.
    let before = desk.pid(&accounts[1]);
    let again = if cfg!(target_os = "macos") { Opened::AlreadyOpen } else { Opened::NotShown };
    assert_eq!(desk.engine.open(accounts[1].id).unwrap(), again);
    assert_eq!(desk.pid(&accounts[1]), before);
    assert_eq!(desk.running(), 5);
    // After a restart RunApart recognises the same copies.
    let restarted = Engine::new(desk.engine.data().clone());
    assert_eq!(restarted.states().unwrap()[&accounts[2].id], RunState::Running(desk.pid(&accounts[2]).unwrap()));

    // An open account cannot be removed. A closed one goes, and the others stay open.
    assert!(matches!(desk.engine.remove(accounts[0].id, true), Err(Error::Blocked(_))));
    desk.close(&accounts[0]);
    let folder = desk.dir(&accounts[0]);
    assert!(folder.exists());
    desk.engine.remove(accounts[0].id, true).unwrap();
    assert!(!folder.exists());
    assert!(accounts[1..].iter().all(|a| desk.pid(a).is_some()));
}

#[test]
fn several_apps_with_several_accounts_run_at_the_same_time() {
    let desk = desk("honest");
    let accounts = [desk.add(), desk.add(), desk.add_to(OTHER), desk.add_to(OTHER)];
    // Asked for at the same moment, as "Open everything" and a second click would.
    std::thread::scope(|s| {
        for account in &accounts {
            s.spawn(|| assert!(matches!(desk.engine.open(account.id).unwrap(), Opened::Started(_))));
        }
    });
    let pids: std::collections::HashSet<_> = accounts.iter().filter_map(|a| desk.pid(a)).collect();
    assert_eq!(pids.len(), 4);
}

#[test]
fn the_normal_app_opens_beside_the_accounts() {
    let desk = desk("honest");
    let account = desk.add();
    desk.engine.open(account.id).unwrap();
    let copy = desk.pid(&account);
    let apps: Vec<_> = desk.engine.installed().into_iter().filter(|a| a.adapter.id == APP).collect();
    assert!(desk.engine.originals_running(&apps).unwrap().is_empty());

    // The open copy does not count as the normal app.
    desk.engine.open_normal(APP).unwrap();
    assert!(desk.engine.originals_running(&apps).unwrap().contains(APP));
    assert_eq!(Table::scan().unwrap().of_app(&desk.app.executable).len(), 2);

    // Asked again it is brought forward, or at least no second one stays.
    desk.engine.open_normal(APP).unwrap();
    assert_eq!(desk.running(), 2);

    // Closing the account leaves the normal app alone.
    desk.close(&account);
    assert_eq!(desk.pid(&account), None);
    assert!(copy.is_some() && desk.engine.originals_running(&apps).unwrap().contains(APP));
    assert_eq!(desk.engine.close(account.id).unwrap(), Closed::Gone, "it is closed already");
}

#[test]
fn the_login_is_still_there_after_closing_and_opening_again() {
    let desk = desk("honest");
    let account = desk.add();
    desk.engine.open(account.id).unwrap();
    let cookies = desk.dir(&account).join("d").join("cookies");
    std::fs::write(&cookies, "signed in").unwrap();
    desk.close(&account);
    assert_eq!(desk.engine.states().unwrap()[&account.id], RunState::Stopped);
    desk.engine.open(account.id).unwrap();
    assert_eq!(std::fs::read_to_string(cookies).unwrap(), "signed in");
}

#[test]
fn opening_twice_at_the_same_moment_gives_one_copy() {
    let desk = desk("honest");
    let account = desk.add();
    let answers: Vec<_> = std::thread::scope(|s| {
        let jobs = [0, 1].map(|_| s.spawn(|| desk.engine.open(account.id)));
        jobs.map(|j| j.join().unwrap()).into_iter().collect()
    });
    assert_eq!(answers.iter().filter(|a| matches!(a, Ok(Opened::Started(_)))).count(), 1, "{answers:?}");
    assert_eq!(Table::scan().unwrap().of_app(&desk.app.executable).len(), 1);
}

#[test]
fn a_copy_that_ignores_its_folder_is_closed_again() {
    for mode in ["forgetful", "stubborn"] {
        let desk = desk(mode);
        let account = desk.add();
        let answer = desk.engine.open(account.id);
        assert!(matches!(answer, Err(Error::NotSeparate(_))), "{mode}: {answer:?}");
        assert_eq!(desk.starts(), 1, "{mode} did run");
        let revision = runapart_core::adapter::get(APP).unwrap().revision;
        assert_eq!(desk.saved(&account).separation(revision, Some(&desk.app.build())), Separation::Failed);
        assert!(!desk.saved(&account).may_open_with_others());
        assert!(Table::scan().unwrap().of_app(&desk.app.executable).is_empty(), "{mode} must not stay open");
        assert_eq!(desk.engine.metadata().unwrap().profiles[0].last_opened, None);
    }
}

#[test]
fn a_copy_that_hands_over_to_the_normal_app_is_reported() {
    let desk = desk("single");
    desk.engine.open_normal(APP).unwrap();
    let account = desk.add();
    let answer = desk.engine.open(account.id);
    assert!(matches!(&answer, Err(Error::Launch(why)) if why.contains("closed again")), "{answer:?}");
    assert_eq!((desk.starts(), desk.running()), (2, 1), "it ran, went away, and the normal one stayed");
    assert_eq!(desk.saved(&account).last_opened, None);
}

/// Files from last time are no proof. The copy may hold work, so it stays open, with a warning.
#[test]
fn old_files_do_not_count_as_a_check() {
    let desk = desk("quiet");
    let account = desk.add();
    let revision = runapart_core::adapter::get(APP).unwrap().revision;
    let build = |version: &str| AppIdentity { version: version.into(), ..desk.app.clone() }.build();
    let seen = |version| desk.saved(&account).separation(revision, Some(&build(version)));
    assert_eq!(seen("1.0"), Separation::Unverified);
    assert!(matches!(desk.engine.open(account.id).unwrap(), Opened::Started(_)));
    assert_eq!(seen("1.0"), Separation::Verified);
    assert_eq!(seen("1.1"), Separation::NeedsReview, "after an update it has to be seen again");
    assert_eq!(desk.saved(&account).separation(revision + 1, Some(&build("1.0"))), Separation::NeedsReview);
    assert!(!desk.saved(&account).may_open_with_others(), "nobody has confirmed the account");
    say(&desk.engine, &account, SignIn::Confirmed);
    assert!(desk.saved(&account).may_open_with_others());

    desk.close(&account);
    assert!(matches!(desk.engine.open(account.id).unwrap(), Opened::Unconfirmed(_)));
    assert_eq!((seen("1.0"), desk.running()), (Separation::Failed, 1));
    assert!(!desk.saved(&account).may_open_with_others());
    // It is all still known after a restart of RunApart.
    let again = Engine::new(desk.engine.data().clone()).metadata().unwrap();
    assert_eq!(again.profile(account.id), Some(&desk.saved(&account)));
}

#[test]
fn a_hidden_window_is_asked_for_only_where_that_is_known_to_work() {
    if cfg!(target_os = "macos") {
        return;
    }
    let desk = desk("polite");
    let account = desk.add();
    desk.engine.open(account.id).unwrap();
    let pid = desk.pid(&account);
    assert_eq!(desk.engine.open(account.id).unwrap(), Opened::AlreadyOpen);
    assert_eq!((desk.starts(), desk.pid(&account), desk.running()), (2, pid, 1));
}

#[test]
fn closing_never_ends_a_program_by_force() {
    let desk = desk(if cfg!(target_os = "linux") { "busy" } else { "honest" });
    let account = desk.add();
    desk.engine.open(account.id).unwrap();
    let expected = if cfg!(windows) {
        Closed::Background
    } else if cfg!(target_os = "linux") {
        Closed::Waiting
    } else {
        Closed::Gone
    };
    assert_eq!(desk.engine.close(account.id).unwrap(), expected);
    assert_eq!(desk.pid(&account).is_some(), expected != Closed::Gone);
    // That takes a decision of its own, and is only called done when it is.
    desk.engine.end(account.id).unwrap();
    assert_eq!((desk.pid(&account), desk.running()), (None, 0));
}

/// Seen with ChatGPT on a Mac: parts of it go on for a while, or for good, after it was closed.
#[test]
fn a_copy_is_closed_at_once_although_a_helper_goes_on() {
    let desk = desk("honest");
    let account = desk.add();
    desk.engine.open(account.id).unwrap();
    let pid = desk.pid(&account).unwrap();
    // It lies somewhere else and only names the folder, so it might be anything.
    let tool = install(&desk._tmp.path().join("tools"), "stubborn");
    let place = format!("--database={}", desk.dir(&account).join("d/Crashpad").display());
    let mut helper = std::process::Command::new(&tool.executable).arg(place).spawn().unwrap();
    assert_eq!(desk.pid(&account), Some(pid), "beside the open copy it changes nothing");

    std::thread::scope(|all| {
        let noticed = all.spawn(|| desk.engine.wait_for_an_end(&[pid], Duration::from_secs(30)));
        desk.close(&account);
        assert!(noticed.join().unwrap());
    });
    assert_eq!(desk.engine.states().unwrap()[&account.id], RunState::Stopped);
    let login = std::fs::read(desk.dir(&account).join("h/auth.json")).unwrap();
    // Its folder is not touched while something may still use it.
    assert!(matches!(desk.engine.remove(account.id, true), Err(Error::Blocked(_))));

    assert!(matches!(desk.engine.open(account.id).unwrap(), Opened::Started(new) if new != pid));
    assert_eq!(std::fs::read(desk.dir(&account).join("h/auth.json")).unwrap(), login, "still signed in");
    desk.close(&account);
    helper.kill().unwrap();
    helper.wait().unwrap();
}

#[test]
fn a_program_that_ended_by_itself_is_simply_closed() {
    let desk = desk("honest");
    let account = desk.add();
    desk.engine.open(account.id).unwrap();
    desk.close(&account);
    // The note about the last start is still there, and its number may belong to anyone now.
    assert!(desk.engine.data().run_file(&account.dir).exists());
    assert_eq!(desk.engine.states().unwrap()[&account.id], RunState::Stopped);
    desk.engine.put_away(account.id).unwrap();
}

#[test]
fn a_put_away_copy_does_not_open_and_comes_back_whole() {
    let desk = desk("honest");
    let account = desk.add();
    desk.engine.open(account.id).unwrap();
    assert!(desk.engine.put_away(account.id).is_err(), "not while it is open");
    desk.close(&account);
    let before = desk.saved(&account);
    desk.engine.put_away(account.id).unwrap();
    assert!(desk.engine.metadata().unwrap().profiles.is_empty());
    assert!(desk.engine.open(account.id).is_err());
    assert_eq!(desk.starts(), 1);
    // Its name was taken in the meantime.
    assert_eq!(desk.add().label, before.label);
    let back = desk.engine.restore(account.id).unwrap();
    assert_eq!(back, Profile { label: format!("{} (2)", before.label), ..before });
    assert!(desk.dir(&account).join("d/Preferences").exists());
}

#[test]
fn a_missing_folder_is_never_replaced_by_an_empty_one() {
    let desk = desk("honest");
    let account = desk.add();
    desk.engine.open(account.id).unwrap();
    say(&desk.engine, &account, SignIn::Confirmed);
    desk.close(&account);
    let folder = desk.dir(&account);
    std::fs::rename(&folder, folder.with_file_name("elsewhere")).unwrap();
    assert!(matches!(desk.engine.open(account.id), Err(Error::FolderMissing(_))));
    assert!(!folder.exists() && desk.starts() == 1);
    desk.engine.start_afresh(account.id).unwrap();
    assert_eq!(desk.saved(&account).sign_in, SignIn::Pending);
    assert!(desk.engine.start_afresh(account.id).is_err(), "there is a folder now");
    assert!(matches!(desk.engine.open(account.id).unwrap(), Opened::Started(_)));
}

#[test]
fn opening_and_removing_at_the_same_moment_never_mix() {
    let desk = desk("honest");
    for round in 0..3 {
        let account = desk.add();
        let (opened, removed) = std::thread::scope(|s| {
            let open = s.spawn(|| desk.engine.open(account.id));
            std::thread::sleep(Duration::from_millis(round * 5));
            let remove = s.spawn(|| desk.engine.remove(account.id, true));
            (open.join().unwrap(), remove.join().unwrap())
        });
        let listed = desk.engine.metadata().unwrap().profile(account.id).is_some();
        match (&opened, &removed) {
            (Ok(_), Err(_)) => {
                assert!(listed && desk.dir(&account).exists() && desk.pid(&account).is_some());
                desk.close(&account);
            }
            (Err(_), Ok(())) => assert!(!listed && !desk.dir(&account).exists(), "it was not made again"),
            (Err(_), Err(_)) => panic!("one of them has to win: {opened:?} {removed:?}"),
            (Ok(_), Ok(())) => panic!("an open copy was removed"),
        }
    }
}

#[test]
fn many_requests_for_new_copies_at_once_get_different_names_and_folders() {
    let desk = desk("honest");
    std::thread::scope(|s| (0..6).for_each(|_| drop(s.spawn(|| (0..20).for_each(|_| drop(desk.add()))))));
    let all = desk.engine.metadata().unwrap().profiles;
    let count = |of: fn(&Profile) -> &str| all.iter().map(of).collect::<std::collections::HashSet<_>>().len();
    assert_eq!((all.len(), count(|p| &p.label), count(|p| &p.dir)), (120, 120, 120));
    let begin = std::time::Instant::now();
    assert!(desk.engine.states().unwrap().values().all(|s| *s == RunState::Stopped));
    assert!(begin.elapsed() < Duration::from_secs(5), "{:?} for 120 copies", begin.elapsed());
}

#[test]
fn an_entry_without_a_folder_of_its_own_only_loses_its_line() {
    let desk = desk("honest");
    let (first, second) = (desk.add(), desk.add());
    std::fs::write(desk.dir(&first).join("chat"), "work").unwrap();
    let mut list = desk.engine.metadata().unwrap();
    list.profiles[1].dir = first.dir.clone();
    std::fs::write(desk.engine.data().metadata_file(), serde_json::to_vec(&list).unwrap()).unwrap();
    let read = desk.engine.metadata().unwrap();
    assert_eq!(read.aside(second.id).unwrap().why, Why::SameFolder);
    // Restored it gets an empty folder, removed it leaves the other one's data alone.
    let back = desk.engine.restore(second.id).unwrap();
    assert!(back.dir != first.dir && desk.dir(&back).exists());
    std::fs::write(desk.engine.data().metadata_file(), serde_json::to_vec(&list).unwrap()).unwrap();
    desk.engine.remove(second.id, true).unwrap();
    assert_eq!(std::fs::read_to_string(desk.dir(&first).join("chat")).unwrap(), "work");
    assert_eq!(desk.engine.metadata().unwrap().profiles.len(), 1);
}

#[test]
fn a_removal_that_was_cut_short_is_undone() {
    let desk = desk("honest");
    let account = desk.add();
    std::fs::write(desk.dir(&account).join("chat"), "work").unwrap();
    let holding = desk.engine.data().holding_dir(&account.dir).unwrap();
    std::fs::rename(desk.dir(&account), holding.join("RunApart ChatGPT 2")).unwrap();
    desk.engine.finish_interrupted_removals().unwrap();
    assert_eq!(std::fs::read_to_string(desk.dir(&account).join("chat")).unwrap(), "work");
    assert!(!holding.exists());
}

/// What docs/RECOVERY.md tells people to do after a removal by mistake.
#[test]
fn a_folder_from_the_bin_works_in_a_new_copy() {
    let desk = desk("honest");
    let account = desk.add();
    desk.engine.open(account.id).unwrap();
    std::fs::write(desk.dir(&account).join("d/chat"), "work").unwrap();
    desk.close(&account);
    let bin = desk.normal.with_file_name("RunApart ChatGPT 2");
    std::fs::rename(desk.dir(&account), &bin).unwrap();
    desk.engine.remove(account.id, false).unwrap();
    let new = desk.add();
    std::fs::remove_dir_all(desk.dir(&new)).unwrap();
    std::fs::rename(&bin, desk.dir(&new)).unwrap();
    assert!(matches!(desk.engine.open(new.id).unwrap(), Opened::Started(_)));
    assert_eq!(std::fs::read_to_string(desk.dir(&new).join("d/chat")).unwrap(), "work");
}

#[test]
fn unknown_apps_get_no_copies() {
    let desk = desk("honest");
    assert!(matches!(desk.engine.create_next("something-else"), Err(Error::Blocked(_))));
}

/// A link from the browser goes to the copy that the person chose, and to no other.
#[test]
fn a_link_reaches_exactly_the_chosen_copy() {
    let desk = desk("polite");
    let accounts = [desk.add_to(OTHER), desk.add_to(OTHER), desk.add_to(OTHER)];
    let strange = desk.add();
    let link = Link::read("claude://login/callback?code=example&state=1").unwrap();
    assert_eq!(
        desk.engine.receivers(&link).unwrap(),
        Receivers { copies: vec![], normal: Some(desk.other.path.clone()) }
    );
    for account in &accounts[..2] {
        assert!(matches!(desk.engine.open(account.id).unwrap(), Opened::Started(_)));
    }
    say(&desk.engine, &accounts[1], SignIn::Confirmed);
    // The one that still waits for its sign-in comes first. The closed one is no choice at all.
    let copies = vec![accounts[0].id, accounts[1].id];
    assert_eq!(desk.engine.receivers(&link).unwrap().copies, copies);

    let pids = accounts.clone().map(|a| desk.pid(&a));
    desk.engine.pass_on(&link, Some(accounts[0].id)).unwrap();
    let links = |p: &Profile| std::fs::read_to_string(desk.dir(p).join("d/links")).unwrap_or_default();
    let begin = std::time::Instant::now();
    while links(&accounts[0]).is_empty() && begin.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(links(&accounts[0]), "claude://login/callback?code=example&state=1\n");
    assert_eq!(links(&accounts[1]), "");
    assert_eq!(accounts.clone().map(|a| desk.pid(&a)), pids, "nothing else was opened or closed");
    assert!(desk.engine.pass_on(&link, Some(accounts[2].id)).is_err(), "it is closed");
    assert!(desk.engine.pass_on(&link, Some(strange.id)).is_err(), "it is another app");
}

/// What one browser wrote into a folder, another one never opens.
#[test]
fn a_service_stays_with_the_browser_that_made_its_folder() {
    let desk = desk("honest");
    let with = |name: &str| {
        let browser = AppIdentity { identifier: name.into(), ..desk.app.clone() };
        desk.engine.clone().with_stand_in("web-grok", browser)
    };
    let first = with("com.google.Chrome");
    // Made with an earlier version. This one makes no more of them.
    assert!(first.create_next("web-grok").unwrap_err().to_string().contains("desktop apps"));
    let copy = desk.add();
    let file = desk.engine.data().metadata_file();
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace(APP, "web-grok")).unwrap();
    assert!(first.metadata().unwrap().apps().iter().any(|a| a.id == "web-grok"));
    // The stand-in keeps its login elsewhere, but the window's folder is all that counts here.
    assert!(matches!(first.open(copy.id).unwrap(), Opened::Started(_)));
    desk.close(&copy);
    let why = with("com.microsoft.edgemac").open(copy.id).unwrap_err().to_string();
    assert!(why.contains("Google Chrome"), "{why}");
    let saved = desk.saved(&copy);
    let app = runapart_core::adapter::get("web-grok").unwrap();
    let newer = AppIdentity { version: "2.0".into(), ..desk.app.clone() };
    assert_eq!(saved.separation(app.revision, Some(&app.build(&newer))), Separation::Verified, "browsers change often");
    assert!(first.open_normal("web-grok").is_err());
}

/// The build machines ask for it by name.
#[cfg(any(target_os = "macos", windows))]
#[test]
#[ignore = "writes into the real Desktop or Applications folder"]
fn a_shortcut_follows_the_name_and_goes_with_the_copy() {
    let desk = desk("honest");
    // On a Mac a shortcut is made from the small program that lies next to RunApart's own.
    let [program, small] = ["runapart", "open-profile"].map(|name| desk.normal.with_file_name(name));
    for path in [&program, &small] {
        std::fs::copy(env!("CARGO_BIN_EXE_fake-app"), path).unwrap();
    }
    let account = desk.add();
    let draft = |label: &str| Draft { label: label.into(), color: account.color, icon: account.icon };
    desk.engine.edit(account.id, &draft("Shortcut trial A")).unwrap();
    let first = desk.engine.create_shortcut(account.id, &program).unwrap();
    assert!(first.exists());
    desk.engine.edit(account.id, &draft("Shortcut trial فاطمہ")).unwrap();
    desk.engine.rename_shortcut(account.id, &program).unwrap();
    let second = desk.saved(&account).shortcut.unwrap();
    assert!(second.exists() && !first.exists());
    assert!(second.to_string_lossy().contains("فاطمہ"));
    desk.engine.remove(account.id, true).unwrap();
    assert!(!second.exists());
}

#[test]
fn names_are_checked() {
    let desk = desk("honest");
    let first = desk.add();
    let draft = |label: &str| Draft { label: label.into(), color: first.color, icon: first.icon };
    for bad in ["", "chatgpt 2", "a\u{202E}b"] {
        assert!(desk.engine.create(APP, &draft(bad)).is_err(), "{bad:?}");
    }
    assert!(desk.engine.create("something-else", &draft("X")).is_err());
    let second = desk.engine.create(APP, &draft("فاطمہ")).unwrap();
    assert!(desk.engine.edit(second.id, &draft("ChatGPT 2")).is_err());
    desk.engine.edit(second.id, &draft("Acme")).unwrap();
    assert_eq!(desk.engine.metadata().unwrap().profile(second.id).unwrap().label, "Acme");
}

/// The login of a copy: written by the stand-in at its first start, and only there.
fn login(dir: &Path, app: &str) -> PathBuf {
    dir.join(if app == OTHER { "d" } else { "h" }).join("auth.json")
}

/// Two apps that are told where to keep things in different ways, their normal ones beside them,
/// and what is asked of logins: apart, still there after a restart, and signing out of one is
/// signing out of one.
#[test]
fn logins_of_different_apps_and_copies_never_meet() {
    let desk = desk("honest");
    let read = |path: PathBuf| std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    for app in [APP, OTHER] {
        desk.engine.open_normal(app).unwrap();
    }
    let normal = [desk.normal.join("auth.json"), desk.other.executable.with_file_name("normal/auth.json")];
    let normal = if cfg!(target_os = "macos") {
        [normal[0].clone(), desk.other.path.with_file_name("normal/auth.json")]
    } else {
        normal
    };
    let copies: Vec<(Profile, &str)> = [APP, OTHER, APP, OTHER, OTHER].map(|app| (desk.add_to(app), app)).to_vec();
    for (copy, _) in &copies {
        assert!(matches!(desk.engine.open(copy.id).unwrap(), Opened::Started(_)));
    }
    let own = |n: usize| login(&desk.dir(&copies[n].0), copies[n].1);
    let all = || (0..copies.len()).map(own).chain(normal.clone()).map(read).collect::<Vec<_>>();
    let before = all();
    assert_eq!(before.iter().collect::<std::collections::HashSet<_>>().len(), 7, "seven logins: {before:?}");
    // The tool inside one of them has a folder of its own in each copy too.
    for (copy, _) in copies.iter().filter(|(_, app)| *app == OTHER) {
        assert!(desk.dir(copy).join("h/settings").exists());
        assert!(!desk.dir(copy).join("h/auth.json").exists());
    }

    // One is closed and opened again, and is still signed in.
    let (first, _) = &copies[0];
    desk.close(first);
    desk.engine.open(first.id).unwrap();
    assert_eq!(all(), before);
    // Signing out of one changes no other, and not the normal app.
    std::fs::remove_file(own(1)).unwrap();
    for n in [0, 2, 3, 4] {
        assert_eq!(read(own(n)), before[n]);
    }
    assert_eq!(normal.map(read), before[5..]);
}

/// An app that keeps its windows apart and its login not. A folder that is in use says nothing about
/// the account, so RunApart never says it does.
#[test]
fn a_shared_login_is_never_called_separate() {
    let desk = desk("sharing");
    // This one keeps its login where RunApart looks for it, so it is found out and closed.
    let watched = desk.add();
    assert!(matches!(desk.engine.open(watched.id), Err(Error::NotSeparate(_))));
    // This one keeps it with its windows. Those are in the right place, and the login is not.
    let copies = [desk.add_to(OTHER), desk.add_to(OTHER)];
    for copy in &copies {
        assert!(matches!(desk.engine.open(copy.id).unwrap(), Opened::Started(_)));
        assert!(!login(&desk.dir(copy), OTHER).exists(), "it is somewhere else");
        let saved = desk.saved(copy);
        assert_eq!(saved.sign_in, SignIn::Pending, "only the person can say which account it is");
        assert!(!saved.may_open_with_others());
    }
}

/// From the review of 0.3.0: files of an earlier session, and a program that writes nothing.
#[test]
fn audit_stale_files_cannot_certify_a_launch() {
    let tmp = tempfile::tempdir().unwrap();
    let identity = install(&tmp.path().join("app"), "inert");
    let root = runapart_core::paths::canonical(tmp.path()).unwrap();
    let plan = runapart_core::adapter::get(APP).unwrap().plan(&identity, &root).unwrap();
    assert_eq!(plan.proof.len(), 2);
    for path in &plan.proof {
        std::fs::create_dir_all(path).unwrap();
        std::fs::write(path.join("previous-session"), "unchanged").unwrap();
    }
    let observed = process::start(&plan, Duration::from_secs(3));
    let starts = std::fs::read_to_string(tmp.path().join("app/starts")).unwrap();
    assert_eq!(starts.lines().count(), 1, "it really ran");
    assert!(observed.is_err(), "old files alone passed the launch check: {observed:?}");
}

/// Again and again, because what goes wrong here only goes wrong sometimes.
#[test]
fn quick_clicks_never_start_a_second_program() {
    let desk = desk("honest");
    let copy = desk.add();
    for round in 0..20 {
        let gate = std::sync::Barrier::new(4);
        let answers: Vec<_> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..4)
                .map(|_| {
                    let (engine, gate) =
                        (Engine::new(desk.engine.data().clone()).with_stand_in(APP, desk.app.clone()), &gate);
                    s.spawn(move || {
                        gate.wait();
                        engine.open(copy.id)
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        let started = answers.iter().filter(|a| matches!(a, Ok(Opened::Started(_)))).count();
        assert_eq!((started, desk.running()), (1, 1), "round {round}: {answers:?}");
        desk.close(&copy);
    }
}

/// Asked to open together with others, a copy is looked at once more, right before it starts.
#[test]
fn what_changed_since_the_click_counts() {
    use runapart_core::engine::Way;
    let desk = desk("honest");
    let copy = desk.add();
    let skipped = |why: &str| match desk.engine.open_as(copy.id, Way::Together) {
        Err(Error::Skipped(words)) => assert!(words.contains(why), "{words}"),
        other => panic!("{why}: {other:?}"),
    };
    skipped("not confirmed");
    say(&desk.engine, &copy, SignIn::Confirmed);
    skipped("never seen");
    desk.engine.open(copy.id).unwrap();
    desk.close(&copy);
    assert!(matches!(desk.engine.open_as(copy.id, Way::Together).unwrap(), Opened::Started(_)));
    desk.close(&copy);
    say(&desk.engine, &copy, SignIn::WrongWindow);
    skipped("wrong account");
    say(&desk.engine, &copy, SignIn::Confirmed);
    // The app was updated in between, or replaced by one from somebody else or at another place.
    for other in [
        AppIdentity { signer: Some("Somebody else".into()), ..desk.app.clone() },
        AppIdentity { path: desk.app.path.with_file_name("elsewhere"), ..desk.app.clone() },
    ] {
        let engine = Engine::new(desk.engine.data().clone()).with_stand_in(APP, other);
        assert!(matches!(engine.open_as(copy.id, Way::Together), Err(Error::Skipped(_))));
    }
    let newer = AppIdentity { version: "2.0".into(), ..desk.app.clone() };
    let engine = Engine::new(desk.engine.data().clone()).with_stand_in(APP, newer);
    assert!(matches!(engine.open_as(copy.id, Way::Together), Err(Error::Skipped(_))));
    assert_eq!(desk.running(), 0);
    // Another copy that was looked at says nothing about this one.
    let second = desk.add();
    engine.open(second.id).unwrap();
    desk.close(&second);
    say(&engine, &second, SignIn::Confirmed);
    assert!(matches!(engine.open_as(copy.id, Way::Together), Err(Error::Skipped(_))));
    // By itself it opens. Its account may be another one now, so the person looks at it once more.
    engine.open(copy.id).unwrap();
    desk.close(&copy);
    assert_eq!(desk.saved(&copy).sign_in, SignIn::LookAgain);
    assert!(matches!(engine.open_as(copy.id, Way::Together), Err(Error::Skipped(_))));
    say(&engine, &copy, SignIn::Confirmed);
    engine.open_as(copy.id, Way::Together).unwrap();
    engine.put_away(copy.id).unwrap_err();
    desk.close(&copy);
    engine.put_away(copy.id).unwrap();
    assert!(engine.open_as(copy.id, Way::Together).is_err(), "it is put away now");
}

/// RunApart in a process of its own: opens the copies of a list and ends. Started by the test below.
#[test]
#[ignore = "a part of copies_go_on_without_runapart"]
fn opens_everything_and_ends() {
    let from = |name: &str| std::env::var_os(name).map(PathBuf::from).expect(name);
    let app = install(&from("RUNAPART_TRIAL_APP"), "honest");
    let engine = Engine::new(DataRoot::open(from("RUNAPART_TRIAL_DATA")).unwrap()).with_stand_in(APP, app);
    for profile in engine.metadata().unwrap().profiles {
        assert!(matches!(engine.open(profile.id).unwrap(), Opened::Started(_)));
    }
}

/// Nobody has to keep RunApart open for the copies it opened.
#[test]
fn copies_go_on_without_runapart() {
    let desk = desk("honest");
    let copies = [desk.add(), desk.add(), desk.add()];
    let home = desk.normal.parent().unwrap();
    // Into a file. The end of a pipe would only be seen once the copies that inherited it are gone.
    let words = home.join("words");
    let ended = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "--ignored", "opens_everything_and_ends"])
        .env("RUNAPART_TRIAL_APP", home)
        .env("RUNAPART_TRIAL_DATA", home.with_file_name("RunApart data ü"))
        .stdout(std::fs::File::create(&words).unwrap())
        .status()
        .unwrap();
    let words = std::fs::read_to_string(&words).unwrap();
    assert!(ended.success() && words.contains("1 passed"), "{words}");

    // The process that opened them is gone. They are not, and are still the same a while later.
    let pids = || copies.each_ref().map(|copy| desk.pid(copy).expect("it is still open"));
    let before = pids();
    std::thread::sleep(Duration::from_secs(5));
    assert_eq!(pids(), before);
    assert_eq!(desk.running(), 3);
    // Opened again, RunApart knows them, does not start them twice, and can close one.
    for copy in &copies {
        assert!(!matches!(desk.engine.open(copy.id).unwrap(), Opened::Started(_)));
    }
    assert_eq!(pids(), before);
}
