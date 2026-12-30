//! A stand-in for a desktop app. Its file name decides how it behaves:
//!
//! - `honest`: uses the folders it is given.
//! - `forgetful`: uses the folder for its windows, but looks for the login in the usual place.
//! - `stubborn`: ignores both folders.
//! - `single`: hands over to a copy that is already open anywhere, then exits.
//! - `polite`: like `honest`, and hands over to one that is already open on the same folder.
//! - `quiet`: like `honest` with an empty folder, but writes nothing when it finds files in it.
//! - `busy`: like `honest`, and does not quit when asked to.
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
    let main_thread = objc2::MainThreadMarker::new().expect("main thread");
    objc2_app_kit::NSApplication::sharedApplication(main_thread).run();
}

#[cfg(not(target_os = "macos"))]
fn main() {
    behave();
}

fn behave() {
    let exe = std::env::current_exe().expect("own path");
    let mode = exe.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_owned();
    // Beside the program, or beside the .app bundle on macOS.
    let normal =
        exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).unwrap_or(&exe).with_file_name("normal");
    let given = std::env::args().skip(1).find_map(|a| a.strip_prefix("--user-data-dir=").map(PathBuf::from));
    let login = std::env::var_os("CODEX_HOME").map(PathBuf::from);
    let (data, login) = match mode.as_str() {
        "honest" | "polite" | "quiet" | "busy" => {
            (given.unwrap_or_else(|| normal.clone()), login.unwrap_or_else(|| normal.clone()))
        }
        "forgetful" => (given.unwrap_or_else(|| normal.clone()), normal.clone()),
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
    let alone_in = match mode.as_str() {
        "single" => Some(&normal),
        "polite" => Some(&data),
        _ => None,
    };
    let _guard = alone_in.map(|dir| {
        std::fs::create_dir_all(dir).expect("folder");
        let file = std::fs::File::create(dir.join("lock")).expect("lock file");
        if file.try_lock().is_err() {
            std::process::exit(0);
        }
        file
    });
    let silent = mode == "quiet" && data.join("Preferences").exists();
    for (dir, name) in [(&data, "Preferences"), (&login, "auth.json")] {
        if silent {
            break;
        }
        std::fs::create_dir_all(dir).expect("folder");
        std::fs::write(dir.join(name), format!("{}", std::process::id())).expect("write");
    }
    std::thread::sleep(Duration::from_secs(150));
}
