//! The promise of RunApart, played through with real processes: several copies of one app at the
//! same time, each with its own folder and login, and nothing that ignores its folder stays open.

use std::path::{Path, PathBuf};
use std::time::Duration;

use runapart_core::engine::{Draft, Opened};
use runapart_core::model::{AppIdentity, Packaging, Profile};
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
    let (app, other) = (install(&home, mode), install(&home.join("other"), mode));
    let data = DataRoot::open(tmp.path().join("RunApart data ü")).unwrap();
    let engine = Engine::new(data).with_stand_in(APP, app.clone()).with_stand_in(OTHER, other.clone());
    Desk { engine, app, other, normal: home.join("normal"), _tmp: tmp }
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

    // Opening again brings it forward; it never starts a second copy on the same folder.
    let before = desk.pid(&accounts[1]);
    assert_eq!(desk.engine.open(accounts[1].id).unwrap(), Opened::AlreadyOpen);
    assert_eq!(desk.pid(&accounts[1]), before);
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
    let states = desk.engine.states().unwrap();
    let pids: std::collections::HashSet<_> = accounts
        .iter()
        .map(|a| match states[&a.id] {
            RunState::Running(pid) => pid,
            ref other => panic!("{} is {other:?}", a.label),
        })
        .collect();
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

    // Asked again it is brought forward. Without a window, as in the notification area, the app
    // itself is asked: a real one shows its window then, the stand-in just starts once more.
    desk.engine.open_normal(APP).unwrap();
    let expected = if cfg!(target_os = "macos") { 2 } else { 3 };
    assert_eq!(Table::scan().unwrap().of_app(&desk.app.executable).len(), expected);

    // Closing the account leaves the normal app alone.
    desk.engine.close(account.id).unwrap();
    assert_eq!(desk.pid(&account), None);
    assert!(copy.is_some() && desk.engine.originals_running(&apps).unwrap().contains(APP));
    desk.engine.close(account.id).unwrap();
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
        assert!(matches!(answer, Err(Error::Launch(_))), "{mode}: {answer:?}");
        assert!(Table::scan().unwrap().of_app(&desk.app.executable).is_empty(), "{mode} must not stay open");
        assert_eq!(desk.engine.metadata().unwrap().profiles[0].last_opened, None);
    }
}

#[test]
fn a_copy_that_hands_over_to_another_one_is_reported() {
    let desk = desk("single");
    let accounts = [desk.add(), desk.add()];
    for account in &accounts {
        assert!(desk.engine.open(account.id).is_err());
    }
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
