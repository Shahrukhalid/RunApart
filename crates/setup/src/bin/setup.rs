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
            tick: Some(("Create a desktop shortcut", wishes.desktop.unwrap_or_else(system::has_desktop_link))),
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

#[cfg(not(windows))]
fn main() {
    eprintln!("This installer is for Windows.");
    std::process::exit(1);
}
