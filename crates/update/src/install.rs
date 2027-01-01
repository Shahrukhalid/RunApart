//! Putting a new version in place of this one, and the way back.
//!
//! The order is always the same: everything is prepared and tried beside the running program, a note
//! is written, and then one short step exchanges the two. The version from before stays until the
//! new one has shown its window. RunApart's data is not touched, and neither are the apps it opened.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use runapart_core::{paths, platform, program};
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::manifest::Package;
use crate::state::Journal;

pub const IDENTIFIER: &str = "com.nexonictechnologies.runapart";
/// How long a new version may take to show its window. A Mac looks through a new app at its first
/// start, which takes a while on a slow one.
const PATIENCE: Duration = Duration::from_secs(120);

/// Where this RunApart lives, and so how it is replaced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    Mac { app: PathBuf },
    Windows { folder: PathBuf, installed: bool },
}

/// Why RunApart cannot replace itself here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// Started from the disk image or from the downloads folder, where macOS shows only a copy.
    NotInstalled,
    /// Somebody else has to do it.
    NoRight,
    /// Not a RunApart as it is published.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failed {
    /// Another RunApart is at it.
    Busy,
    Unfit(Unfit),
    /// The package is not the one that was announced, or not signed by whom it should be.
    NotGenuine,
    /// Something went wrong. Nothing was changed, or it was changed back.
    Step(String),
}

fn step(e: impl std::fmt::Display) -> Failed {
    Failed::Step(e.to_string())
}

impl Place {
    pub fn of(program: &Path) -> Result<Self, Unfit> {
        let program = paths::canonical(program).map_err(|_| Unfit::Unknown)?;
        let place = if cfg!(target_os = "macos") {
            let app = program.ancestors().nth(3).filter(|a| a.extension().is_some_and(|e| e == "app"));
            let app = app.ok_or(Unfit::Unknown)?;
            if app.starts_with("/Volumes") || app.components().any(|c| c.as_os_str() == "AppTranslocation") {
                return Err(Unfit::NotInstalled);
            }
            Self::Mac { app: app.to_owned() }
        } else if cfg!(windows) {
            let folder = program.parent().ok_or(Unfit::Unknown)?;
            if !program.file_name().is_some_and(|n| n.eq_ignore_ascii_case(program::PROGRAM)) {
                return Err(Unfit::Unknown);
            }
            #[cfg(windows)]
            let installed = platform::is_installed_in(folder);
            #[cfg(not(windows))]
            let installed = false;
            Self::Windows { folder: folder.to_owned(), installed }
        } else {
            return Err(Unfit::Unknown);
        };
        if may_write(place.around()) { Ok(place) } else { Err(Unfit::NoRight) }
    }

    /// The folder in which things change their names.
    fn around(&self) -> &Path {
        match self {
            Self::Mac { app } => app.parent().unwrap_or(app),
            Self::Windows { folder, .. } => folder,
        }
    }

    pub fn program(&self) -> PathBuf {
        match self {
            Self::Mac { app } => app.join("Contents/MacOS/runapart"),
            Self::Windows { folder, .. } => folder.join(program::PROGRAM),
        }
    }
}

fn may_write(folder: &Path) -> bool {
    let trial = folder.join(format!(".runapart-{}", paths::new_token()));
    let made = fs::create_dir(&trial).is_ok();
    let _ = fs::remove_dir(&trial);
    made
}

/// Whether the package comes from whom the signed manifest names. A RunApart that is signed never
/// takes one that is not.
pub fn is_genuine(package: &Package, signed_by: Option<String>, own: Option<String>) -> bool {
    match &package.signer {
        Some(expected) => signed_by.as_ref() == Some(expected),
        None => own.is_none(),
    }
}

fn own_signer(place: &Place) -> Option<String> {
    match place {
        Place::Mac { app } => platform::signed_by(app, IDENTIFIER),
        Place::Windows { .. } => platform::signed_by(&place.program(), IDENTIFIER),
    }
}

/// Puts the new version in place. `note` is called with the journal right before the exchange.
pub fn install(
    place: &Place,
    package: &Package,
    file: &Path,
    versions: (&Version, &Version),
    work: &Path,
    note: &dyn Fn(&Journal) -> std::io::Result<()>,
) -> Result<Journal, Failed> {
    let journal = |before| Journal {
        from: versions.0.clone(),
        to: versions.1.clone(),
        place: place.clone(),
        before,
        starts: 0,
        back: false,
    };
    match place {
        Place::Mac { app } => {
            // Beside the app, so that the exchange only changes names.
            let stage = place.around().join(format!(".RunApart-{}", paths::new_token()));
            fs::create_dir(&stage).map_err(step)?;
            let new = stage.join("RunApart.app");
            let journal = journal(Some(new.clone()));
            let done = unpack(file, &new, work)
                .and_then(|()| {
                    let info = runapart_core::bundle::read(&new).map_err(step)?;
                    if info.identifier != IDENTIFIER || info.version != versions.1.to_string() {
                        return Err(Failed::NotGenuine);
                    }
                    if !is_genuine(package, platform::signed_by(&new, IDENTIFIER), own_signer(place)) {
                        return Err(Failed::NotGenuine);
                    }
                    says_its_version(&new.join("Contents/MacOS/runapart"), versions.1)
                })
                .and_then(|()| note(&journal).map_err(step))
                .and_then(|()| exchange(&new, app).map_err(step));
            if let Err(e) = done {
                let _ = paths::remove_tree(&stage);
                return Err(e);
            }
            Ok(journal)
        }
        Place::Windows { folder, installed } => {
            if !is_genuine(package, platform::signed_by(file, IDENTIFIER), own_signer(place)) {
                return Err(Failed::NotGenuine);
            }
            let journal = journal(None);
            program::tidy(folder);
            note(&journal).map_err(step)?;
            let mut setup = Command::new(file);
            setup.arg("/UPDATE").arg(format!("/DIR={}", folder.display()));
            if !installed {
                setup.arg("/PORTABLE");
            }
            let run = finish(setup, PATIENCE)?;
            if !run.0 {
                return Err(Failed::Step("The installer could not replace the files.".into()));
            }
            if let Err(e) = says_its_version(&place.program(), versions.1) {
                go_back(&journal).map_err(Failed::Step)?;
                return Err(e);
            }
            Ok(journal)
        }
    }
}

/// Takes the app out of its disk image.
fn unpack(image: &Path, to: &Path, work: &Path) -> Result<(), Failed> {
    let mount = work.join(format!("image-{}", paths::new_token()));
    fs::create_dir(&mount).map_err(step)?;
    let tool = |args: &[&std::ffi::OsStr]| -> Result<(), Failed> {
        let mut command = Command::new("/usr/bin/hdiutil");
        command.args(args);
        let (good, _) = finish(command, PATIENCE)?;
        if good { Ok(()) } else { Err(Failed::Step("The disk image cannot be opened.".into())) }
    };
    let words = |w: &'static [&'static str]| w.iter().map(std::ffi::OsStr::new);
    let mut open: Vec<_> = words(&["attach", "-readonly", "-nobrowse", "-noautoopen", "-mountpoint"]).collect();
    open.extend([mount.as_os_str(), image.as_os_str()]);
    let done = tool(&open).and_then(|()| {
        let mut copy = Command::new("/usr/bin/ditto");
        copy.arg(mount.join("RunApart.app")).arg(to);
        let copied = finish(copy, PATIENCE);
        let _ = tool(&[std::ffi::OsStr::new("detach"), mount.as_os_str()])
            .or_else(|_| tool(&[std::ffi::OsStr::new("detach"), std::ffi::OsStr::new("-force"), mount.as_os_str()]));
        if copied?.0 { Ok(()) } else { Err(Failed::Step("The app cannot be copied out of its image.".into())) }
    });
    let _ = fs::remove_dir(&mount);
    done
}

/// The two change places in one step, so there is a whole RunApart at every moment.
fn exchange(a: &Path, b: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        let name = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(std::io::Error::other);
        let (from, to) = (name(a)?, name(b)?);
        // SAFETY: both names live through the call and end with a zero.
        if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_SWAP) } == 0 {
            return Ok(());
        }
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::ENOTSUP) {
            return Err(e);
        }
    }
    // Disks that cannot do that: three names, and back if the second step fails.
    let aside = a.with_extension("aside");
    fs::rename(b, &aside)?;
    if let Err(e) = fs::rename(a, b) {
        fs::rename(&aside, b)?;
        return Err(e);
    }
    fs::rename(&aside, a)
}

/// Runs the new program for a moment. One that cannot run on this computer is noticed here, before
/// it takes the place of one that can.
fn says_its_version(program: &Path, version: &Version) -> Result<(), Failed> {
    let mut command = Command::new(program);
    command.arg("--version").env_remove("RUNAPART_TRIAL_VERSION");
    match finish(command, PATIENCE)? {
        (true, words) if words.trim() == version.to_string() => Ok(()),
        _ => Err(Failed::Step("The new version does not run on this computer.".into())),
    }
}

/// Runs something to its end, but not forever. Answers whether it went well, and what it said.
fn finish(mut command: Command, limit: Duration) -> Result<(bool, String), Failed> {
    use std::io::Read;
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = command.spawn().map_err(step)?;
    let out = child.stdout.take();
    let read = std::thread::spawn(move || {
        let mut words = String::new();
        let _ = out.map(|o| o.take(64 * 1024).read_to_string(&mut words));
        words
    });
    let Some(good) = wait(&mut child, limit) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Failed::Step("It took too long.".into()));
    };
    Ok((good, read.join().unwrap_or_default()))
}

fn wait(child: &mut Child, limit: Duration) -> Option<bool> {
    let begin = Instant::now();
    while begin.elapsed() < limit {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status.success());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}

/// Brings the version from before back.
pub fn go_back(journal: &Journal) -> Result<(), String> {
    match (&journal.place, &journal.before) {
        (Place::Mac { app }, Some(before)) if before.is_dir() => exchange(before, app).map_err(|e| e.to_string()),
        (Place::Mac { .. }, _) => Err("The version from before is not there any more.".into()),
        (Place::Windows { folder, installed }, _) => {
            program::go_back(folder)?;
            #[cfg(windows)]
            if *installed {
                platform::note_version(&journal.from.to_string());
            }
            #[cfg(not(windows))]
            let _ = installed;
            Ok(())
        }
    }
}

/// Removes what is no longer needed after either end.
pub fn tidy(journal: &Journal) {
    match (&journal.place, &journal.before) {
        (Place::Mac { app }, Some(before)) => {
            // Only the folder that `install` made, and only beside the app.
            let stage = before.parent().filter(|s| {
                s.parent() == app.parent()
                    && s.file_name().is_some_and(|n| n.to_string_lossy().starts_with(".RunApart-"))
            });
            if let Some(stage) = stage {
                let _ = paths::remove_tree(stage);
            }
        }
        (Place::Mac { .. }, None) => {}
        (Place::Windows { folder, .. }, _) => program::tidy(folder),
    }
}

/// Starts the new version and waits until it says that its window is there, which is when the
/// journal is gone. `false`: it ended before, or never got there.
pub fn starts_well(program: &Path, journal: &Path) -> bool {
    let mut command = Command::new(program);
    command.env_remove("RUNAPART_TRIAL_VERSION");
    let Ok(mut child) = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
        return false;
    };
    let begin = Instant::now();
    while begin.elapsed() < PATIENCE {
        if !journal.exists() {
            return true;
        }
        if !matches!(child.try_wait(), Ok(None)) {
            // It may have said so and been closed again within the same moment.
            return !journal.exists();
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // It hangs. This one is ours: we started it a moment ago.
    let _ = child.kill();
    let _ = child.wait();
    !journal.exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(signer: Option<&str>) -> Package {
        let signer = signer.map(Into::into);
        Package { os: String::new(), arch: String::new(), name: String::new(), size: 1, sha256: String::new(), signer }
    }

    #[test]
    fn a_signed_program_never_takes_an_unsigned_one() {
        let s = |t: &str| Some(t.to_owned());
        assert!(is_genuine(&package(Some("TEAM")), s("TEAM"), s("TEAM")));
        assert!(is_genuine(&package(Some("TEAM")), s("TEAM"), None), "the first signed version");
        assert!(is_genuine(&package(Some("NEW")), s("NEW"), s("TEAM")), "the signed manifest names another one");
        assert!(!is_genuine(&package(Some("TEAM")), s("OTHER"), s("TEAM")));
        assert!(!is_genuine(&package(Some("TEAM")), None, None), "announced as signed, but it is not");
        assert!(!is_genuine(&package(None), None, s("TEAM")));
        assert!(is_genuine(&package(None), None, None));
    }

    #[test]
    fn two_folders_change_places() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = (tmp.path().join("a"), tmp.path().join("b"));
        for (folder, words) in [(&a, "new"), (&b, "old")] {
            fs::create_dir(folder).unwrap();
            fs::write(folder.join("x"), words).unwrap();
        }
        exchange(&a, &b).unwrap();
        assert_eq!(fs::read_to_string(b.join("x")).unwrap(), "new");
        assert_eq!(fs::read_to_string(a.join("x")).unwrap(), "old");
        assert!(exchange(&tmp.path().join("nothing"), &b).is_err());
        assert_eq!(fs::read_to_string(b.join("x")).unwrap(), "new", "a failure changes nothing");
    }

    #[test]
    fn only_our_own_stage_is_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let app = tmp.path().join("RunApart.app");
        let v: Version = "1.0.0".parse().unwrap();
        for (name, goes) in [(".RunApart-abc", true), ("Documents", false)] {
            let before = tmp.path().join(name).join("RunApart.app");
            fs::create_dir_all(&before).unwrap();
            let place = Place::Mac { app: app.clone() };
            tidy(&Journal {
                from: v.clone(),
                to: v.clone(),
                place,
                before: Some(before.clone()),
                starts: 0,
                back: false,
            });
            assert_eq!(before.exists(), !goes, "{name}");
        }
    }
}
