#![cfg_attr(windows, windows_subsystem = "windows")]
//! The Windows installer.

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use runapart_setup::talk::{Question, ask, tell};
    use runapart_setup::{PAYLOAD, VERSION, Wishes, files, pack, system};
    use std::process::ExitCode;

    let mut wishes = Wishes::read(std::env::args().skip(1));
    let stop = |why: &str| {
        if wishes.silent {
            eprintln!("{why}");
        } else {
            tell("RunApart was not installed", why, true);
        }
        ExitCode::FAILURE
    };
    let files = match pack::unpack(PAYLOAD) {
        Ok(files) if files.iter().any(|f| f.name == files::PROGRAM) => files,
        _ => return stop("This installer is incomplete. Download it again."),
    };
    if let Some(why) = system::unfit() {
        return stop(why);
    }
    let before = system::installed();
    // The windows are drawn by RunApart itself. Where that cannot be, Windows asks the same.
    if !wishes.silent {
        let place = wishes.folder.clone().or(before.clone()).or_else(|| system::usual_folder().ok());
        match place.and_then(|place| windows_of_its_own(&files, &place, before.is_some())) {
            Some(10) => {
                if let Some(place) = system::installed() {
                    let _ = std::process::Command::new(place.join(files::PROGRAM)).spawn();
                }
                return ExitCode::SUCCESS;
            }
            Some(0) => return ExitCode::SUCCESS,
            Some(2) => return ExitCode::from(2),
            _ => {}
        }
    }
    if !wishes.silent {
        let (title, action) = match before {
            Some(_) => (format!("Update RunApart to {VERSION}"), "Update"),
            None => (format!("Install RunApart {VERSION}"), "Install"),
        };
        let place = wishes.folder.clone().or(before).or_else(|| system::usual_folder().ok()).unwrap_or_default();
        let question = Question {
            title: &title,
            words: "Only for you, without administrator rights. Profiles you already have are kept.",
            action,
            note: &format!("In {}", place.display()),
            tick: Some(("Create a desktop shortcut", wishes.desktop.unwrap_or(true))),
            done: false,
        };
        let Some(desktop) = ask(&question) else { return ExitCode::from(2) };
        wishes.desktop = Some(desktop);
    }
    let place = match system::install(&wishes, &files) {
        Ok(place) => place,
        Err(e) => return stop(&e),
    };
    if !wishes.silent {
        let question = Question {
            title: "RunApart is ready",
            words: "You find it in the Start menu.",
            action: "Open RunApart",
            note: "Choose an app and how many copies you want.",
            tick: None,
            done: true,
        };
        if ask(&question).is_some() {
            let _ = std::process::Command::new(place.join(files::PROGRAM)).spawn();
        }
    }
    ExitCode::SUCCESS
}

/// Unpacks the program for a moment and lets it show the installation. It starts this installer
/// again to do the work.
#[cfg(windows)]
fn windows_of_its_own(files: &[runapart_setup::pack::File], place: &std::path::Path, update: bool) -> Option<i32> {
    use runapart_setup::files::PROGRAM;
    let program = files.iter().find(|f| f.name == PROGRAM)?;
    let folder = std::env::temp_dir().join(format!("RunApart-setup-{}", std::process::id()));
    // A new folder, so nothing that lies there already is ever started.
    std::fs::create_dir(&folder).ok()?;
    let path = folder.join(PROGRAM);
    let answer = std::fs::write(&path, &program.bytes).ok().and_then(|()| {
        let mut window = std::process::Command::new(&path);
        window.arg("--setup").arg(std::env::current_exe().ok()?).arg(place);
        if update {
            window.arg("--update");
        }
        window.status().ok()?.code()
    });
    // Windows holds the file for a moment after its program ended.
    for _ in 0..20 {
        if std::fs::remove_dir_all(&folder).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    answer
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This installer is for Windows.");
    std::process::exit(1);
}
