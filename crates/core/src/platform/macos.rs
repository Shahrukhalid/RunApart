mod links;
pub use links::{on_links, return_links, send_link, take_links, takes_links};

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, mpsc};
use std::time::Duration;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplicationActivationOptions, NSRunningApplication, NSView, NSWorkspace, NSWorkspaceOpenConfiguration,
};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSString, NSURL};
use uuid::Uuid;

use crate::adapter::{Adapter, LaunchPlan};
use crate::added::{Added, What};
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
fn all_apps() -> Apps {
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
/// What the folders held a moment ago. One search serves every app that is asked for right after it,
/// so apps that are not here do not cost a search each.
static SEEN: Mutex<Seen> = Mutex::new(Seen(None));

type Apps = Vec<(PathBuf, crate::bundle::BundleInfo)>;
struct Seen(Option<(std::time::Instant, Apps)>);

impl Seen {
    fn apps(&mut self, search: impl FnOnce() -> Apps) -> &Apps {
        if self.0.as_ref().is_none_or(|(at, _)| at.elapsed() >= Duration::from_secs(2)) {
            self.0 = None;
        }
        &self
            .0
            .get_or_insert_with(|| {
                let apps = search();
                (std::time::Instant::now(), apps)
            })
            .1
    }

    /// What was seen a moment ago is looked at once more before it counts.
    fn find(&mut self, want: &str, search: impl Fn() -> Apps) -> Option<(PathBuf, crate::bundle::BundleInfo)> {
        for _ in 0..2 {
            let path = self.apps(&search).iter().find(|(_, info)| info.identifier == want)?.0.clone();
            if let Some(found) = still_there(path, want) {
                return Some(found);
            }
            self.0 = None;
        }
        None
    }
}

fn still_there(path: PathBuf, want: &str) -> Option<(PathBuf, crate::bundle::BundleInfo)> {
    let info = crate::bundle::read(&path).ok().filter(|info| info.identifier == want)?;
    Some((path, info))
}

/// Looks for the app in the Applications folders and reads what it is. Never runs it. A service on
/// the web can have several browsers, best one first.
pub fn locate(adapter: &Adapter) -> Vec<AppIdentity> {
    adapter.mac.iter().filter_map(|m| find(m.bundle)).collect()
}

fn find(want: &'static str) -> Option<AppIdentity> {
    let mut places = PLACES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let known = places.get(want).cloned();
    let moved = known.is_some();
    let there = known.and_then(|p| still_there(p, want));
    let (path, info) = match there {
        Some(found) => found,
        None => {
            places.remove(want);
            let mut seen = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if moved {
                // It was there, so what the folders held a moment ago is not true any more.
                *seen = Seen(None);
            }
            let found = seen.find(want, all_apps)?;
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

/// Every app here that a person could add. Reading the signatures takes a moment.
pub fn others() -> Vec<Added> {
    all_apps().iter().filter_map(|(path, info)| other(path, info)).collect()
}

/// The same for one app, wherever it is.
pub fn other_at(app: &Path) -> Option<Added> {
    other(app, &crate::bundle::read(app).ok()?)
}

/// Only apps that are built on Electron can be told to use another folder. One from the App Store is
/// shut in by the system and could not reach it.
fn other(app: &Path, info: &crate::bundle::BundleInfo) -> Option<Added> {
    let contents = app.join("Contents");
    let fits = contents.join("Frameworks/Electron Framework.framework").is_dir()
        && !contents.join("_MASReceipt").exists()
        && !info.identifier.starts_with("com.nexonic");
    if !fits {
        return None;
    }
    let team = verified_team(app, &info.identifier)?;
    let editor = contents.join("Resources/app/product.json").is_file();
    Added::new(&info.name, What::MacApp { bundle: info.identifier.clone(), team, editor }).ok()
}

pub fn signer(app: &AppIdentity) -> Option<String> {
    verified_team(&app.path, &app.identifier)
}

/// Who signed an app, only if every file in it is as it was signed.
pub fn signed_by(app: &Path, identifier: &str) -> Option<String> {
    let whole = Command::new("/usr/bin/codesign").args(["--verify", "--deep", "--strict"]).arg(app).output().ok()?;
    whole.status.success().then(|| verified_team(app, identifier))?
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

/// Whether macOS still has to ask about an app that was downloaded, which it does the first time
/// somebody opens it. The answer is a mark in a note that the system keeps at the app.
pub fn is_unopened(app: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    const APPROVED: u32 = 0x40;
    let Ok(path) = std::ffi::CString::new(app.as_os_str().as_bytes()) else { return false };
    let mut note = [0_u8; 128];
    // SAFETY: both texts end with a zero, and the buffer is given with its size.
    let size = unsafe {
        libc::getxattr(path.as_ptr(), c"com.apple.quarantine".as_ptr(), note.as_mut_ptr().cast(), note.len(), 0, 0)
    };
    let Ok(size) = usize::try_from(size) else { return false };
    let text = String::from_utf8_lossy(&note[..size.min(note.len())]).into_owned();
    text.split(';').next().and_then(|flags| u32::from_str_radix(flags, 16).ok()).is_some_and(|f| f & APPROVED == 0)
}

/// Shows a folder in the Finder.
pub fn reveal(folder: &Path) -> Result<()> {
    let shown = Command::new("/usr/bin/open").arg("-R").arg(folder).status().map_err(Error::io(folder))?;
    if shown.success() { Ok(()) } else { Err(Error::launch("The Finder did not open the folder.")) }
}

/// Whether a program shows a window anywhere, also on another desktop. The list says nothing about
/// what is in them, so macOS asks for no permission.
pub fn shows_window(pid: u32) -> bool {
    use objc2_core_foundation::{CFDictionary, CFNumber, CFString};
    use objc2_core_graphics::{CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowLayer, kCGWindowOwnerPID};
    let Some(all) = CGWindowListCopyWindowInfo(CGWindowListOption::ExcludeDesktopElements, 0) else { return true };
    // SAFETY: the system documents this list as dictionaries with texts as keys.
    let all = unsafe { all.cast_unchecked::<CFDictionary<CFString, objc2_core_foundation::CFType>>() };
    all.iter().any(|window| {
        let number = |key: &CFString| window.get(key).and_then(|v| v.downcast::<CFNumber>().ok()?.as_i64());
        // SAFETY: both are constants of the system.
        let (owner, layer) = unsafe { (kCGWindowOwnerPID, kCGWindowLayer) };
        number(owner) == Some(i64::from(pid)) && number(layer) == Some(0)
    })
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

/// The view that holds the content of a window. What is put into it at the bottom lies behind
/// everything the window shows. Inside the content view it would lie on top: what RunApart draws
/// there is a layer under all views.
pub fn behind_content(view: std::ptr::NonNull<std::ffi::c_void>) -> Option<std::ptr::NonNull<std::ffi::c_void>> {
    MainThreadMarker::new()?;
    // SAFETY: the caller has the view from its own window, which is there, and this is the main thread.
    let outer = unsafe { view.cast::<NSView>().as_ref().superview() }?;
    std::ptr::NonNull::new(Retained::as_ptr(&outer).cast_mut().cast())
}

pub fn reduce_transparency() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency()
}

/// The program inside a shortcut. It lies next to RunApart's own.
const LAUNCHER: &str = "open-profile";
const PROFILE_KEY: &str = "RunApartProfile";
const PROGRAM_KEY: &str = "RunApartProgram";
const BUNDLE: &str = "com.nexonictechnologies.runapart";

/// The present form of a shortcut. The first was a script, the second had no icon.
const FORM: &str = "3";
const ICON: &str = "icon.icns";

/// A tiny app in ~/Applications/RunApart that asks RunApart to open one account, and a link to it on
/// the desktop. Which account, and where RunApart is, are entries in its information file, never part
/// of a command. It wears the icon of the app that it opens.
pub fn create_shortcut(name: &str, program: &Path, profile: Uuid, icon: Option<&Path>) -> Result<PathBuf> {
    let home = home_dir().ok_or_else(|| Error::invalid("Your home folder was not found."))?;
    let app = create_shortcut_in(&home.join("Applications/RunApart"), name, program, profile, icon)?;
    // The system may ask first whether RunApart may use the desktop. After a no the app is still there.
    if let Some(link) = on_desktop(&app) {
        let ours = std::fs::read_link(&link).is_ok_and(|to| to == app);
        if ours || !super::exists(&link) {
            let _ = std::fs::remove_file(&link);
            let _ = std::os::unix::fs::symlink(&app, &link);
        }
    }
    Ok(app)
}

/// Where the desktop shows a shortcut.
fn on_desktop(app: &Path) -> Option<PathBuf> {
    // The name without ".app", as the Finder shows it.
    Some(home_dir()?.join("Desktop").join(app.file_stem()?))
}

/// Takes the link to a shortcut from the desktop, if it is the one made for it.
pub fn clear_desktop(app: &Path) {
    if let Some(link) = on_desktop(app).filter(|l| std::fs::read_link(l).is_ok_and(|to| to == app)) {
        let _ = std::fs::remove_file(link);
    }
}

fn create_shortcut_in(
    folder: &Path,
    name: &str,
    program: &Path,
    profile: Uuid,
    icon: Option<&Path>,
) -> Result<PathBuf> {
    let program_text = steady_path(program)?;
    // Beside the program, or one folder up for a test program.
    let launcher = [program.parent(), program.parent().and_then(Path::parent)]
        .into_iter()
        .flatten()
        .map(|dir| dir.join(LAUNCHER))
        .find(|file| file.is_file())
        .ok_or_else(|| Error::blocked("A part of RunApart is missing. Download RunApart again."))?;
    let app = folder.join(format!("{}.app", super::safe_file_name(name)));
    if super::exists(&app) {
        return Err(Error::invalid(format!("{} already exists.", app.display())));
    }
    let made = (|| {
        let bin = app.join("Contents/MacOS");
        std::fs::create_dir_all(&bin).map_err(Error::io(&bin))?;
        let mut info = plist::Dictionary::new();
        for (key, value) in [
            ("CFBundleIdentifier", format!("{BUNDLE}.shortcut.{}", profile.simple())),
            ("CFBundleName", name.to_owned()),
            ("CFBundleExecutable", LAUNCHER.to_owned()),
            ("CFBundlePackageType", "APPL".to_owned()),
            ("CFBundleShortVersionString", FORM.to_owned()),
            (PROFILE_KEY, profile.to_string()),
            (PROGRAM_KEY, program_text.to_owned()),
        ] {
            info.insert(key.to_owned(), value.into());
        }
        info.insert("LSUIElement".to_owned(), true.into());
        // RunApart's own is better than none.
        let own = program.parent().map(|dir| dir.join("../Resources/RunApart.icns"));
        if let Some(icon) = icon.map(Path::to_owned).or(own).filter(|i| i.is_file()) {
            let resources = app.join("Contents/Resources");
            std::fs::create_dir_all(&resources).map_err(Error::io(&resources))?;
            std::fs::copy(&icon, resources.join(ICON)).map_err(Error::io(&icon))?;
            info.insert("CFBundleIconFile".to_owned(), ICON.into());
        }
        let file = app.join("Contents/Info.plist");
        plist::Value::Dictionary(info).to_file_xml(&file).map_err(|e| Error::launch(e.to_string()))?;
        let to = bin.join(LAUNCHER);
        std::fs::copy(&launcher, &to).map(drop).map_err(Error::io(&to))
    })();
    if let Err(e) = made {
        let _ = crate::paths::remove_tree(&app);
        return Err(e);
    }
    // Signed for this Mac as one bundle, like every app made on it. It works without, too.
    let _ = Command::new("/usr/bin/codesign").args(["--force", "--sign", "-"]).arg(&app).output();
    Ok(app)
}

/// Which profile a shortcut stands for, if RunApart made it: the entry in its information file, or
/// the one line that versions up to 0.3.1 wrote.
pub fn profile_of_shortcut(app: &Path) -> Option<Uuid> {
    let info = plist::Value::from_file(app.join("Contents/Info.plist")).ok()?;
    let info = info.as_dictionary()?;
    let text = |key: &str| info.get(key).and_then(plist::Value::as_string);
    let owner = text("CFBundleIdentifier")?.strip_prefix(BUNDLE)?.strip_prefix(".shortcut.")?.parse::<Uuid>().ok()?;
    let named: Uuid = match text(PROFILE_KEY) {
        Some(id) => id.parse().ok()?,
        None => {
            let script = std::fs::read_to_string(app.join("Contents/MacOS").join(LAUNCHER)).ok()?;
            let last = script.starts_with("#!/bin/sh\n").then(|| script.trim_end().rsplit(" --open ").next())??;
            last.parse().ok()?
        }
    };
    (owner == named).then_some(owner)
}

/// Whether a shortcut still has the form that an earlier version gave it.
pub fn is_old_shortcut(app: &Path) -> bool {
    let info = plist::Value::from_file(app.join("Contents/Info.plist")).ok();
    let form = info.as_ref().and_then(|i| i.as_dictionary()?.get("CFBundleShortVersionString")?.as_string());
    form != Some(FORM)
}

/// For the program inside a shortcut: RunApart and the profile that its own bundle names. When
/// RunApart was moved after the shortcut was made, the system knows where it is now.
pub fn shortcut_target() -> Option<(PathBuf, Uuid)> {
    let own = std::env::current_exe().ok()?;
    let app = own.ancestors().find(|p| p.extension().is_some_and(|e| e == "app"))?;
    let id = profile_of_shortcut(app)?;
    let info = plist::Value::from_file(app.join("Contents/Info.plist")).ok()?;
    let noted = info.as_dictionary()?.get(PROGRAM_KEY).and_then(plist::Value::as_string).map(PathBuf::from);
    if let Some(program) = noted.filter(|p| p.is_absolute() && p.is_file()) {
        return Some((program, id));
    }
    let place = NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(&NSString::from_str(BUNDLE))?;
    let program = PathBuf::from(place.path()?.to_string()).join("Contents/MacOS/runapart");
    program.is_file().then_some((program, id))
}

/// The app's own icon file, read as data. Nothing is started.
pub fn app_icon(app: &Path) -> Option<crate::icon_file::Picture> {
    crate::icon_file::from_icns(&icon_of(app)?)
}

/// Keeps the app's own icon, with all its sizes, for shortcuts.
pub fn save_app_icon(app: &Path, to: &Path) -> Option<()> {
    std::fs::copy(icon_of(app)?, to).ok().map(drop)
}

fn icon_of(app: &Path) -> Option<PathBuf> {
    let value = plist::Value::from_file(app.join("Contents/Info.plist")).ok()?;
    let name = value.as_dictionary()?.get("CFBundleIconFile")?.as_string()?;
    if name.contains('/') {
        return None;
    }
    let name = if name.ends_with(".icns") { name.to_owned() } else { format!("{name}.icns") };
    Some(app.join("Contents/Resources").join(name)).filter(|file| file.is_file())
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn program(dir: &Path) -> PathBuf {
        let program = dir.join("Run Apart's folder ü").join("runapart");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        for file in [&program, &program.with_file_name(LAUNCHER)] {
            std::fs::write(file, "a program").unwrap();
            std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        program
    }

    /// With twenty apps in the list and few of them here, a search for each took seconds.
    #[test]
    fn one_search_serves_every_app() {
        let (mut seen, mut searches) = (Seen(None), 0);
        for _ in 0..50 {
            seen.apps(|| {
                searches += 1;
                Vec::new()
            });
        }
        assert_eq!(searches, 1);
        let old = std::time::Instant::now().checked_sub(Duration::from_secs(3)).unwrap();
        seen.0 = Some((old, Vec::new()));
        seen.apps(|| {
            searches += 1;
            Vec::new()
        });
        assert_eq!(searches, 2, "an app that was just installed is found soon");
    }

    /// From the audit of 0.8.1: for two seconds a removed app was still found.
    #[test]
    fn an_app_that_is_gone_is_not_found_any_more() {
        let tmp = tempfile::tempdir().unwrap();
        let app = tmp.path().join("Trial.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(app.join("Contents/MacOS/trial"), "").unwrap();
        let words = "<key>CFBundleIdentifier</key><string>com.example.trial</string><key>CFBundleExecutable</key><string>trial</string><key>CFBundleShortVersionString</key><string>1.0</string>";
        let plist = format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>{words}</dict></plist>");
        std::fs::write(app.join("Contents/Info.plist"), plist).unwrap();
        let searches = std::cell::Cell::new(0);
        let search = || {
            searches.set(searches.get() + 1);
            crate::bundle::read(&app).map(|info| vec![(app.clone(), info)]).unwrap_or_default()
        };
        let mut seen = Seen(None);
        for _ in 0..3 {
            assert!(seen.find("com.example.trial", search).is_some());
        }
        assert_eq!(searches.get(), 1);
        std::fs::remove_dir_all(&app).unwrap();
        assert!(seen.find("com.example.trial", search).is_none());
        assert_eq!(searches.get(), 2, "the folders are looked at once more");
    }

    #[test]
    fn a_shortcut_names_its_profile_as_data() {
        let tmp = tempfile::tempdir().unwrap();
        let (program, id) = (program(tmp.path()), Uuid::new_v4());
        let icon = tmp.path().join("app.icns");
        std::fs::write(&icon, "an icon").unwrap();
        for name in ["Claude, Work", "کام $(id) \"quoted\" 'x'"] {
            let app = create_shortcut_in(&tmp.path().join("made"), name, &program, id, Some(&icon)).unwrap();
            assert_eq!(profile_of_shortcut(&app), Some(id));
            assert!(!is_old_shortcut(&app));
            assert_eq!(icon_of(&app).and_then(|i| std::fs::read(i).ok()).as_deref(), Some(&b"an icon"[..]));
            let again = create_shortcut_in(&tmp.path().join("made"), name, &program, id, None);
            assert!(again.is_err(), "nothing is replaced");
        }
        // Without its launcher nothing half made stays behind.
        std::fs::remove_file(program.with_file_name(LAUNCHER)).unwrap();
        assert!(create_shortcut_in(&tmp.path().join("other"), "X", &program, id, None).is_err());
        assert!(!tmp.path().join("other/X.app").exists());
    }

    #[test]
    fn a_new_download_is_known_until_it_was_opened() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(!is_unopened(tmp.path()) && !is_unopened(&tmp.path().join("missing")));
        for (note, new) in [("0083;65a0;Browser;x", true), ("01c3;65a0;Browser;x", false)] {
            let done =
                Command::new("/usr/bin/xattr").args(["-w", "com.apple.quarantine", note]).arg(tmp.path()).status();
            assert!(done.unwrap().success());
            assert_eq!(is_unopened(tmp.path()), new, "{note}");
        }
    }

    /// Those of versions up to 0.3.1, and apps that only look alike.
    #[test]
    fn old_shortcuts_are_known_and_strangers_are_not() {
        let tmp = tempfile::tempdir().unwrap();
        let id = Uuid::new_v4();
        let make = |name: &str, bundle: &str, script: &str| {
            let app = tmp.path().join(name);
            std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
            let mut info = plist::Dictionary::new();
            info.insert("CFBundleIdentifier".into(), bundle.into());
            plist::Value::Dictionary(info).to_file_xml(app.join("Contents/Info.plist")).unwrap();
            std::fs::write(app.join("Contents/MacOS").join(LAUNCHER), script).unwrap();
            app
        };
        let ours = format!("{BUNDLE}.shortcut.{}", id.simple());
        let script = format!(
            "#!/bin/sh\n[ -x '/Applications/RunApart.app/x' ] && exec '/x' --open {id}\nexec /usr/bin/open -n -b {BUNDLE} --args --open {id}\n"
        );
        let old = make("old.app", &ours, &script);
        assert_eq!(profile_of_shortcut(&old), Some(id));
        assert!(is_old_shortcut(&old));
        let other = Uuid::new_v4();
        assert_eq!(
            profile_of_shortcut(&make("a.app", &ours, &script.replace(&id.to_string(), &other.to_string()))),
            None
        );
        assert_eq!(profile_of_shortcut(&make("b.app", "com.example.app", &script)), None);
        assert_eq!(profile_of_shortcut(&make("c.app", &ours, "something else")), None);
        assert_eq!(profile_of_shortcut(tmp.path()), None);
    }
}
