use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSString, NSURL};
use uuid::Uuid;

use super::InstalledApp;
use crate::adapter::{Adapter, LaunchPlan, Mechanism};
use crate::error::{Error, Result};
use crate::model::{AppIdentity, Packaging};

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from)
}

pub fn local_data_dir() -> Option<PathBuf> {
    Some(home()?.join("Library/Application Support"))
}

pub fn normal_data_dir(adapter: &Adapter) -> Option<PathBuf> {
    if adapter.normal_data.0.is_empty() { None } else { Some(local_data_dir()?.join(adapter.normal_data.0)) }
}

fn app_folders() -> Vec<PathBuf> {
    let mut folders = vec![PathBuf::from("/Applications"), PathBuf::from("/Applications/Utilities")];
    if let Some(home) = home() {
        folders.push(home.join("Applications"));
    }
    folders
}

fn is_app(path: &Path) -> bool {
    path.extension() == Some(OsStr::new("app")) && path.is_dir()
}

fn all_app_paths() -> Vec<PathBuf> {
    let mut found = Vec::new();
    for folder in app_folders() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if is_app(&path) {
                found.push(path);
            }
        }
    }
    found
}

pub fn find_installed(adapter: &Adapter) -> Option<PathBuf> {
    let want = adapter.mac?.bundle;
    all_app_paths().into_iter().find(|p| crate::bundle::read(p).is_ok_and(|info| info.identifier == want))
}

pub fn installed_apps() -> Vec<InstalledApp> {
    let mut apps: Vec<_> = all_app_paths()
        .into_iter()
        .filter_map(|path| Some(InstalledApp { name: crate::bundle::read(&path).ok()?.name, path }))
        .collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

pub fn inspect(path: &Path) -> Result<AppIdentity> {
    if !is_app(path) {
        return Err(Error::invalid("Choose an app from your Applications folder."));
    }
    let path = crate::paths::canonical(path)?;
    let info = crate::bundle::read(&path)?;
    Ok(AppIdentity {
        name: info.name,
        version: info.version,
        signer: verified_team(&path, &info.identifier),
        identifier: info.identifier,
        executable: info.executable,
        path,
        packaging: Packaging::MacBundle,
    })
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

pub fn managed_data_folder(adapter: &Adapter) -> Option<String> {
    let Mechanism::Browser { mac_policy, .. } = adapter.mechanism else {
        return None;
    };
    let base = Path::new("/Library/Managed Preferences");
    let user = std::env::var("USER").ok().filter(|u| !u.contains('/'));
    let mut files = vec![base.join(format!("{mac_policy}.plist"))];
    files.extend(user.map(|u| base.join(u).join(format!("{mac_policy}.plist"))));
    files.into_iter().find_map(|file| {
        let value = plist::Value::from_file(file).ok()?;
        value.as_dictionary()?.get("UserDataDir")?.as_string().map(str::to_owned)
    })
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
    let values = plan.env.iter().map(|(_, v)| text(v.as_os_str())).collect::<Result<Vec<_>>>()?;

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

pub fn focus(pid: u32) -> bool {
    running(pid).is_some_and(|app| app.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows))
}

pub fn ask_to_close(pid: u32) -> bool {
    running(pid).is_some_and(|app| app.terminate())
}

pub fn reduce_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// A tiny app in ~/Applications/RunApart that asks RunApart to open one profile.
pub fn create_shortcut(name: &str, program: &Path, profile: Uuid) -> Result<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let program = steady_path(program)?;
    let home = home().ok_or_else(|| Error::invalid("Your home folder was not found."))?;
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
    std::fs::write(&script, format!("#!/bin/sh\nexec '{quoted}' --open {profile}\n")).map_err(Error::io(&script))?;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).map_err(Error::io(&script))?;
    Ok(app)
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
    Some(home()?.join("Library/LaunchAgents").join(format!("{LOGIN_ITEM}.plist")))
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
