#![cfg_attr(windows, windows_subsystem = "windows")]
//! Removes RunApart from this user's computer. The profiles stay.

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use runapart_setup::talk::{Question, ask, tell};
    use runapart_setup::{Wishes, files, system};
    use std::path::PathBuf;
    use std::process::{Command, ExitCode};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let silent = Wishes::read(args.iter().cloned()).silent;
    let own = std::env::current_exe().unwrap_or_default();
    // A program cannot delete its own file, so a copy in the temporary folder does the work.
    let from = args.iter().position(|a| a == "--from").and_then(|n| args.get(n + 1)).map(PathBuf::from);
    let Some(place) = from else {
        let Some(place) = own.parent().filter(|p| p.join(files::PROGRAM).is_file()) else { return ExitCode::FAILURE };
        if !silent {
            let question = Question {
                title: "Remove RunApart?",
                words: "Your profiles, with their logins and chats, stay in your user folder. If you install RunApart again, they are all there.",
                action: "Remove RunApart",
                note: "The program, its links and its entry in the list of apps",
                tick: None,
                done: false,
            };
            if ask(&question).is_none() {
                return ExitCode::from(2);
            }
        }
        let copy = std::env::temp_dir().join(format!("RunApart-uninstall-{}.exe", std::process::id()));
        if std::fs::copy(&own, &copy).is_err() {
            return ExitCode::FAILURE;
        }
        let mut second = Command::new(&copy);
        second.arg("--from").arg(place);
        if silent {
            second.arg("/SILENT");
        }
        return if second.spawn().is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    };
    // Only ever the folder that Windows has noted for RunApart.
    if system::installed().as_ref().is_none_or(|noted| !same(noted, &place)) {
        return ExitCode::FAILURE;
    }
    // The first part has to be gone before its file can be.
    std::thread::sleep(std::time::Duration::from_millis(800));
    match system::uninstall(&place) {
        Ok(()) => {
            if !silent {
                tell("RunApart was removed", "Your profiles are kept.", false);
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            if !silent {
                tell("RunApart was not removed completely", &e, true);
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
fn same(a: &std::path::Path, b: &std::path::Path) -> bool {
    let plain = |p: &std::path::Path| p.to_string_lossy().trim_end_matches('\\').to_lowercase();
    plain(a) == plain(b)
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This program is for Windows.");
    std::process::exit(1);
}
