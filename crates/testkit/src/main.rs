//! A stand-in for a desktop app. The first part of its file name decides how it behaves, the second
//! which app it stands for: `honest-claude`. Without one it stands for ChatGPT. The two are told
//! where to keep things in different ways, and each here only listens to its own.
//!
//!
//! - `honest`: uses the folders it is given.
//! - `forgetful`: uses the folder for its windows, but looks for the login in the usual place.
//! - `stubborn`: ignores both folders.
//! - `single`: hands over to a copy that is already open anywhere, then exits.
//! - `polite`: like `honest`, and hands over to one that is already open on the same folder.
//! - `quiet`: like `honest` with an empty folder, but writes nothing when it finds files in it.
//! - `sharing`: like `honest`, but its login is in the usual place, which every copy uses.
//! - `inert`: writes nothing at all and goes away after a few seconds.
//! - `busy`: like `honest`, and does not quit when asked to.
//!
//! A link that `polite` is started with, or gets from macOS, goes into `links` in the folder of the
//! one that is open there.
//!
//! Every start adds a line to `starts` beside the program. A test that expects a refusal checks
//! that the program did run, so a start that failed for another reason does not pass for one.

use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

/// macOS waits for an app to report that it has started, and asks it politely to quit. A plain
/// program does neither, so the stand-in runs a real, empty app loop there.
#[cfg(target_os = "macos")]
fn main() {
    std::thread::spawn(|| {
        behave();
        std::process::exit(0);
    });
    runapart_core::platform::on_links(Box::new(|link| note_link(&given().expect("its own folder"), &link)));
    let main_thread = objc2::MainThreadMarker::new().expect("main thread");
    objc2_app_kit::NSApplication::sharedApplication(main_thread).run();
}

#[cfg(not(target_os = "macos"))]
fn main() {
    behave();
}

/// The folder for windows it was started with.
fn given() -> Option<PathBuf> {
    std::env::args().skip(1).find_map(|a| a.strip_prefix("--user-data-dir=").map(PathBuf::from))
}

/// A link that came from the browser.
fn note_link(data: &std::path::Path, link: &str) {
    let list = std::fs::OpenOptions::new().create(true).append(true).open(data.join("links"));
    writeln!(list.expect("list of links"), "{link}").expect("write");
}

fn behave() {
    let exe = std::env::current_exe().expect("own path");
    let name = exe.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_owned();
    let (mode, family) = name.split_once('-').unwrap_or((&name, "chatgpt"));
    // Beside the program, or beside the .app bundle on macOS.
    let normal =
        exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).unwrap_or(&exe).with_file_name("normal");
    let given = given();
    let told = |variable: &str| std::env::var_os(variable).map(PathBuf::from);
    // ChatGPT keeps its login in a second folder. Claude keeps it with its windows, and has the
    // second one for the tool inside it.
    let (login, second) = match family {
        "claude" => (told("CLAUDE_USER_DATA_DIR"), told("CLAUDE_CONFIG_DIR")),
        _ => (told("CODEX_HOME"), None),
    };
    let (data, login) = match mode {
        "honest" | "polite" | "quiet" | "busy" => {
            (given.unwrap_or_else(|| normal.clone()), login.unwrap_or_else(|| normal.clone()))
        }
        "forgetful" | "sharing" => (given.unwrap_or_else(|| normal.clone()), normal.clone()),
        _ => (normal.clone(), normal.clone()),
    };
    std::fs::create_dir_all(&normal).expect("normal folder");
    let mut starts = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(normal.with_file_name("starts"))
        .expect("list of starts");
    writeln!(starts, "{}", std::process::id()).expect("write");
    #[cfg(target_os = "linux")]
    if mode == "busy" {
        // SAFETY: ignoring a signal has no preconditions.
        unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
    }
    let alone_in = match mode {
        "single" => Some(&normal),
        "polite" => Some(&data),
        _ => None,
    };
    let _guard = alone_in.map(|dir| {
        std::fs::create_dir_all(dir).expect("folder");
        let file = std::fs::File::create(dir.join("lock")).expect("lock file");
        if file.try_lock().is_err() {
            if let Some(link) = std::env::args().next_back().filter(|a| a.contains("://")) {
                note_link(dir, &link);
            }
            std::process::exit(0);
        }
        file
    });
    if mode == "inert" {
        std::thread::sleep(Duration::from_secs(6));
        return;
    }
    let silent = mode == "quiet" && data.join("Preferences").exists();
    let own = std::process::id().to_string();
    if !silent {
        for dir in [Some(&data), Some(&login), second.as_ref()].into_iter().flatten() {
            std::fs::create_dir_all(dir).expect("folder");
        }
        std::fs::write(data.join("Preferences"), &own).expect("write");
        std::fs::write(login.join("session"), &own).expect("write");
        // Signs in at the first start, and is still signed in at the next.
        let account = login.join("auth.json");
        if !account.exists() {
            std::fs::write(account, &own).expect("write");
        }
        if let Some(second) = &second {
            std::fs::write(second.join("settings"), &own).expect("write");
        }
    }
    std::thread::sleep(Duration::from_secs(150));
}
