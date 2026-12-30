use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, mpsc};
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSString, NSURL};
use uuid::Uuid;

use crate::adapter::{Adapter, LaunchPlan};
use crate::error::{Error, Result};
use crate::model::{AppIdentity, Packaging};

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from)
}

pub fn local_data_dir() -> Option<PathBuf> {
    Some(home_dir()?.join("Library/Application Support"))
}

/// Apps put sockets inside their folder, and macOS limits those paths to about 100 characters.
/// The usual place is too long for that.
pub fn short_data_dir() -> Option<PathBuf> {
    Some(home_dir()?.join(".runapart"))
}

fn app_folders() -> Vec<PathBuf> {
    let mut folders = vec![PathBuf::from("/Applications"), PathBuf::from("/Applications/Utilities")];
    if let Some(home) = home_dir() {
        folders.push(home.join("Applications"));
    }
    folders
}

/// Every app in the Applications folders with what its own file says about it.
fn all_apps() -> Vec<(PathBuf, crate::bundle::BundleInfo)> {
    let folders = app_folders().into_iter().flat_map(|f| std::fs::read_dir(f).into_iter().flatten().flatten());
    folders
        .map(|entry| entry.path())
        .filter(|path| path.extension() == Some(OsStr::new("app")))
        .filter_map(|path| crate::bundle::read(&path).ok().map(|info| (path, info)))
        .collect()
}

/// Where each app was last time. Looked at first, so the folders are only searched when an app has
/// moved or is new.
static PLACES: Mutex<BTreeMap<&'static str, PathBuf>> = Mutex::new(BTreeMap::new());

/// Looks for the app in the Applications folders and reads what it is. Never runs it.
pub fn locate(adapter: &Adapter) -> Option<AppIdentity> {
    let want = adapter.mac?.bundle;
    let mut places = PLACES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let known = places.get(want).cloned();
    let there = known.and_then(|p| crate::bundle::read(&p).ok().map(|info| (p, info)));
    let (path, info) = match there.filter(|(_, info)| info.identifier == want) {
        Some(found) => found,
        None => {
            let found = all_apps().into_iter().find(|(_, info)| info.identifier == want)?;
            places.insert(want, found.0.clone());
            found
        }
    };
    Some(AppIdentity {
        version: info.version,
        signer: None,
        identifier: info.identifier,
        starter: info.executable.clone(),
        executable: info.executable,
        path,
        packaging: Packaging::MacBundle,
    })
}

pub fn signer(app: &AppIdentity) -> Option<String> {
    verified_team(&app.path, &app.identifier)
}

/// The Apple developer team that signed the app, only if the signature checks out.
fn verified_team(app: &Path, identifier: &str) -> Option<String> {
    let shown = Command::new("/usr/bin/codesign").args(["-d", "--verbose=2"]).arg(app).output().ok()?;
    let text = String::from_utf8_lossy(&shown.stderr);
    let team = text.lines().find_map(|l| l.strip_prefix("TeamIdentifier="))?.trim();
    let plain =
        |s: &str, extra: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c));
    if team.len() != 10 || !plain(team, "") || !plain(identifier, ".-_") {
        return None;
    }
    let requirement = format!(
        "-R=anchor apple generic and identifier \"{identifier}\" and certificate leaf[subject.OU] = \"{team}\""
    );
    // Resources are left to Gatekeeper; hashing a whole browser would take many seconds.
    let ok = Command::new("/usr/bin/codesign")
        .args(["--verify", "--ignore-resources"])
        .arg(requirement)
        .arg(app)
        .output()
        .ok()?
        .status
        .success();
    ok.then(|| team.to_owned())
}

/// `None` means that macOS has not answered yet, for example because it is asking the person
/// something. The caller then looks for the app itself.
///
/// Starts through the workspace, so macOS treats the copy as the app itself: its own permission
/// prompts, and the login session's environment instead of RunApart's.
pub fn spawn(plan: &LaunchPlan) -> Result<Option<u32>> {
    let Some(bundle) = &plan.bundle else {
        return Err(Error::launch("Only apps can be opened on macOS."));
    };
    let text = |s: &OsStr| {
        s.to_str().map(NSString::from_str).ok_or_else(|| Error::launch("The path contains unreadable characters."))
    };
    let url = NSURL::fileURLWithPath(&*text(bundle.as_os_str())?);
    let args = plan.args.iter().map(|a| text(a)).collect::<Result<Vec<_>>>()?;
    let keys: Vec<Retained<NSString>> = plan.env.iter().map(|(k, _)| NSString::from_str(k)).collect();
    let values = plan.env.iter().map(|(_, v)| text(v)).collect::<Result<Vec<_>>>()?;

    let config = NSWorkspaceOpenConfiguration::configuration();
    config.setCreatesNewApplicationInstance(true);
    config.setActivates(true);
    config.setAddsToRecentItems(false);
    config.setArguments(&NSArray::from_retained_slice(&args));
    let key_refs: Vec<&NSString> = keys.iter().map(|k| &**k).collect();
    config.setEnvironment(&NSDictionary::from_retained_objects(&key_refs, &values));

    let (send, receive) = mpsc::channel::<std::result::Result<u32, String>>();
    let done = RcBlock::new(move |app: *mut NSRunningApplication, error: *mut NSError| {
        // SAFETY: the system passes either a live object or null for each argument.
        let result = unsafe {
            match (app.as_ref(), error.as_ref()) {
                (Some(app), _) => Ok(app.processIdentifier() as u32),
                (None, Some(error)) => Err(error.localizedDescription().to_string()),
                (None, None) => Err("macOS gave no reason.".to_owned()),
            }
        };
        let _ = send.send(result);
    });
    NSWorkspace::sharedWorkspace().openApplicationAtURL_configuration_completionHandler(&url, &config, Some(&done));
    match receive.recv_timeout(Duration::from_secs(10)) {
        Ok(Ok(pid)) => Ok(Some(pid)),
        Ok(Err(reason)) => Err(Error::launch(format!("macOS could not open the app: {reason}"))),
        Err(_) => Ok(None),
    }
}

fn running(pid: u32) -> Option<Retained<NSRunningApplication>> {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid as libc::pid_t)
}

pub fn focus(pid: u32) -> super::Focus {
    match running(pid) {
        Some(app) if app.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows) => super::Focus::Shown,
        _ => super::Focus::Refused,
    }
}

/// Shows a folder in the Finder.
pub fn reveal(folder: &Path) -> Result<()> {
    let shown = Command::new("/usr/bin/open").arg("-R").arg(folder).status().map_err(Error::io(folder))?;
    if shown.success() { Ok(()) } else { Err(Error::launch("The Finder did not open the folder.")) }
}

pub fn ask_to_close(pid: u32) -> bool {
    running(pid).is_some_and(|app| app.terminate())
}

/// Being asked to quit is enough here, so an app that stays open has a reason.
pub fn has_window(_pid: u32) -> bool {
    true
}

pub fn reduce_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

pub fn reduce_transparency() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency()
}

/// A tiny app in ~/Applications/RunApart that asks RunApart to open one account.
pub fn create_shortcut(name: &str, program: &Path, profile: Uuid) -> Result<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let program = steady_path(program)?;
    let home = home_dir().ok_or_else(|| Error::invalid("Your home folder was not found."))?;
    let app = home.join("Applications/RunApart").join(format!("{}.app", super::safe_file_name(name)));
    if super::exists(&app) {
        return Err(Error::invalid(format!("{} already exists.", app.display())));
    }
    let bin = app.join("Contents/MacOS");
    std::fs::create_dir_all(&bin).map_err(Error::io(&bin))?;
    let mut info = plist::Dictionary::new();
    for (key, value) in [
        ("CFBundleIdentifier", format!("com.nexonictechnologies.runapart.shortcut.{}", profile.simple())),
        ("CFBundleName", name.to_owned()),
        ("CFBundleExecutable", "open-profile".to_owned()),
        ("CFBundlePackageType", "APPL".to_owned()),
        ("CFBundleShortVersionString", "1".to_owned()),
    ] {
        info.insert(key.to_owned(), value.into());
    }
    info.insert("LSUIElement".to_owned(), true.into());
    let file = app.join("Contents/Info.plist");
    plist::Value::Dictionary(info).to_file_xml(&file).map_err(|e| Error::launch(e.to_string()))?;
    let script = bin.join("open-profile");
    let quoted = program.replace('\'', r"'\''");
    std::fs::write(&script, shortcut_script(&quoted, profile)).map_err(Error::io(&script))?;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).map_err(Error::io(&script))?;
    Ok(app)
}

/// The second line is for a RunApart that was moved after the shortcut was made.
fn shortcut_script(quoted: &str, profile: Uuid) -> String {
    format!(
        "#!/bin/sh\n[ -x '{quoted}' ] && exec '{quoted}' --open {profile}\nexec /usr/bin/open -n -b com.nexonictechnologies.runapart --args --open {profile}\n"
    )
}

/// The app's own icon file, read as data. Nothing is started.
pub fn app_icon(app: &Path) -> Option<crate::icon_file::Picture> {
    let value = plist::Value::from_file(app.join("Contents/Info.plist")).ok()?;
    let name = value.as_dictionary()?.get("CFBundleIconFile")?.as_string()?;
    if name.contains('/') {
        return None;
    }
    let name = if name.ends_with(".icns") { name.to_owned() } else { format!("{name}.icns") };
    crate::icon_file::from_icns(&app.join("Contents/Resources").join(name))
}

const LOGIN_ITEM: &str = "com.nexonictechnologies.runapart";

fn login_file() -> Option<PathBuf> {
    Some(home_dir()?.join("Library/LaunchAgents").join(format!("{LOGIN_ITEM}.plist")))
}

pub fn opens_at_login() -> Option<bool> {
    Some(login_file()?.is_file())
}

/// A login item for this user only. macOS lists it under General, Login Items.
pub fn set_open_at_login(program: &Path, on: bool) -> Result<()> {
    let file = login_file().ok_or_else(|| Error::invalid("Your home folder was not found."))?;
    if !on {
        return match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::io(&file)(e)),
            _ => Ok(()),
        };
    }
    let program = steady_path(program)?;
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(Error::io(folder))?;
    }
    let mut info = plist::Dictionary::new();
    info.insert("Label".to_owned(), LOGIN_ITEM.into());
    info.insert("ProgramArguments".to_owned(), plist::Value::Array(vec![program.into()]));
    info.insert("RunAtLoad".to_owned(), true.into());
    info.insert("ProcessType".to_owned(), "Interactive".into());
    plist::Value::Dictionary(info).to_file_xml(&file).map_err(|e| Error::launch(e.to_string()))
}

/// Started from the disk image or a download, macOS runs apps from a place that disappears.
fn steady_path(program: &Path) -> Result<&str> {
    let program =
        program.to_str().ok_or_else(|| Error::invalid("RunApart is in a folder with unreadable characters."))?;
    if program.contains("/AppTranslocation/") || program.starts_with("/Volumes/") {
        return Err(Error::invalid("Move RunApart to your Applications folder first, then try again."));
    }
    Ok(program)
}
