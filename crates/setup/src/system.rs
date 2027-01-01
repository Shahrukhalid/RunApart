//! What Windows has to know about an installed program: the entry in its list of apps, and the links
//! in the Start menu and on the desktop.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use runapart_core::platform;
use runapart_core::process::Table;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW,
    RegSetKeyValueW,
};
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs};
use windows::core::{GUID, HSTRING};

use crate::files::{self, PROGRAM, UNINSTALL};
use crate::pack::File;
use crate::{Result, VERSION, Wishes};

const ENTRY: &str = platform::INSTALLED_ENTRY;
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn folder(id: &GUID) -> Result<PathBuf> {
    platform::known_folder(id).ok_or_else(|| "A Windows folder of this user was not found.".to_owned())
}

/// Where it is installed now, if it is.
pub fn installed() -> Option<PathBuf> {
    let folder = crate::plain(Path::new(text(ENTRY, "InstallLocation")?.trim_matches('"')));
    folder.join(PROGRAM).is_file().then_some(folder)
}

/// How often RunApart is in this user's list of apps. For the trial of the installer.
pub fn entries() -> Result<usize> {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY, KEY_READ, RegCloseKey, RegEnumKeyExW, RegOpenKeyExW};
    use windows::core::PWSTR;
    const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    let mut names = Vec::new();
    // SAFETY: the key is closed once, and each buffer is given with its size.
    unsafe {
        let mut key = HKEY::default();
        let opened = RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(LIST), Some(0), KEY_READ, &mut key);
        if opened.is_err() {
            return Ok(0);
        }
        for n in 0.. {
            let mut name = [0_u16; 256];
            let mut size = name.len() as u32;
            let found = RegEnumKeyExW(key, n, Some(PWSTR(name.as_mut_ptr())), &mut size, None, None, None, None);
            if found != ERROR_SUCCESS {
                break;
            }
            names.push(String::from_utf16_lossy(&name[..size as usize]));
        }
        let _ = RegCloseKey(key);
    }
    let ours =
        |name: &&String| text(&format!(r"{LIST}\{name}"), "DisplayName").is_some_and(|n| n.starts_with("RunApart"));
    Ok(names.iter().filter(ours).count())
}

/// The version that the list of apps shows. For the trial of the updater.
pub fn listed_version() -> Option<String> {
    text(ENTRY, "DisplayVersion")
}

pub fn usual_folder() -> Result<PathBuf> {
    Ok(folder(&FOLDERID_LocalAppData)?.join(r"Programs\RunApart"))
}

fn start_link() -> Result<PathBuf> {
    Ok(folder(&FOLDERID_Programs)?.join(r"RunApart\RunApart.lnk"))
}

fn desktop_link() -> Result<PathBuf> {
    Ok(folder(&FOLDERID_Desktop)?.join("RunApart.lnk"))
}

pub fn has_desktop_link() -> bool {
    desktop_link().is_ok_and(|link| link.is_file())
}

/// Why this computer cannot run it, if it cannot.
pub fn unfit() -> Option<&'static str> {
    (platform::windows_build() < 19045).then_some("RunApart needs Windows 10 version 22H2 or a later one.")
}

/// Installs, or updates what is there. Answers where.
pub fn install(wishes: &Wishes, files: &[File]) -> Result<PathBuf> {
    let these: Vec<files::File> = files.iter().map(|f| (f.name.as_str(), f.bytes.as_slice())).collect();
    if wishes.update {
        let place = wishes.folder.clone().filter(|p| p.join(PROGRAM).is_file());
        let place = place.ok_or("There is no RunApart in that folder.")?;
        if wishes.portable {
            let only: Vec<_> = these.into_iter().filter(|(name, _)| *name != UNINSTALL).collect();
            files::put(&place, &only)?;
        } else {
            files::put(&place, &these)?;
            register(&place, files)?;
        }
        return Ok(place);
    }
    let before = installed();
    let place = match wishes.folder.clone().or_else(|| before.clone()) {
        Some(place) => place,
        None => usual_folder()?,
    };
    let profiles = folder(&FOLDERID_LocalAppData)?.join("RunApart");
    if place.starts_with(&profiles) || profiles.starts_with(&place) {
        return Err("Choose another folder. That one holds your profiles.".into());
    }
    for old in before.iter().chain([&place]) {
        // Written like the system writes it, so a program that runs from there is recognised.
        let program = old.join(PROGRAM);
        close(&runapart_core::paths::canonical(&program).unwrap_or(program))?;
    }
    // On a new computer there is one, unless somebody said no.
    let desktop = wishes.desktop.unwrap_or_else(|| before.is_none() || has_desktop_link());
    files::install(&place, &these)?;
    // Somebody chose another folder this time, so the one from before is not left behind.
    if let Some(before) = before.filter(|b| *b != place) {
        let _ = files::remove(&before);
    }
    let program = place.join(PROGRAM);
    let start = start_link()?;
    if let Some(parent) = start.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    link(&start, &program)?;
    if desktop {
        link(&desktop_link()?, &program)?;
    } else if desktop_link().is_ok_and(|link| links_to(&link, &program)) {
        let _ = desktop_link().map(std::fs::remove_file);
    }
    register(&place, files)?;
    Ok(place)
}

fn link(place: &Path, program: &Path) -> Result<()> {
    // One that leads there already stays as it is.
    if links_to(place, program) {
        return Ok(());
    }
    platform::write_link(place, program, "", "Several copies of one app, each with its own data folder", None)
        .map_err(|e| e.to_string())
}

fn register(place: &Path, files: &[File]) -> Result<()> {
    // Values of the earlier installer that no longer hold go with the whole entry.
    // SAFETY: the text lives through the call.
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(ENTRY)) };
    let uninstall = format!("\"{}\"", place.join(UNINSTALL).display());
    let size = files.iter().map(|f| f.bytes.len()).sum::<usize>() / 1024;
    for (name, value) in [
        ("DisplayName", "RunApart".to_owned()),
        ("DisplayVersion", VERSION.to_owned()),
        ("DisplayIcon", place.join(PROGRAM).display().to_string()),
        ("Publisher", "Nexonic Technologies".to_owned()),
        ("URLInfoAbout", runapart_core::links::PROJECT.to_owned()),
        ("InstallLocation", format!("{}\\", place.display())),
        ("UninstallString", uninstall.clone()),
        ("QuietUninstallString", format!("{uninstall} /SILENT")),
    ] {
        set_text(ENTRY, name, &value)?;
    }
    // The desktop keeps pictures of icons, and a new version may have another one.
    platform::tell_windows();
    for (name, value) in [("EstimatedSize", size as u32), ("NoModify", 1), ("NoRepair", 1)] {
        set(ENTRY, name, REG_DWORD.0, &value.to_le_bytes())?;
    }
    Ok(())
}

/// Removes the program and everything Windows knows about it. The profiles stay.
pub fn uninstall(place: &Path) -> Result<()> {
    let program = place.join(PROGRAM);
    close(&runapart_core::paths::canonical(&program).unwrap_or_else(|_| program.clone()))?;
    for path in [start_link()?, desktop_link()?] {
        if links_to(&path, &program) {
            let _ = std::fs::remove_file(&path);
            // The folder in the Start menu, if nothing else is in it.
            if path.parent().is_some_and(|p| p.ends_with("RunApart")) {
                let _ = path.parent().map(std::fs::remove_dir);
            }
        }
    }
    if text(RUN, "RunApart").is_some_and(|line| line.trim_matches('"').eq_ignore_ascii_case(&program.to_string_lossy()))
    {
        // SAFETY: both texts live through the call.
        let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN), &HSTRING::from("RunApart")) };
    }
    // Links from the browser go to the apps themselves again.
    platform::return_all_links();
    files::remove(place)?;
    // SAFETY: the text lives through the call.
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(ENTRY)) };
    Ok(())
}

/// Whether a link leads to this program. Someone else's with the same name is left alone.
fn links_to(link: &Path, program: &Path) -> bool {
    let words: Vec<u8> = program.as_os_str().encode_wide().flat_map(u16::to_le_bytes).collect();
    std::fs::read(link).is_ok_and(|bytes| bytes.windows(words.len()).any(|w| w == words))
}

/// Asks a running RunApart to close, like its own menu does. It opens nothing and holds no unsaved
/// work, and the copies it opened go on running.
fn close(program: &Path) -> Result<()> {
    let begin = Instant::now();
    loop {
        let table = Table::scan().map_err(|e| e.to_string())?;
        let running: Vec<u32> = table.of_app(program).iter().map(|p| p.pid).collect();
        if running.is_empty() {
            return Ok(());
        }
        if begin.elapsed() > Duration::from_secs(15) {
            return Err("RunApart is still open. Close it from its icon in the notification area and try again.".into());
        }
        for pid in running {
            let _ = platform::ask_to_close(pid);
        }
        std::thread::sleep(Duration::from_millis(400));
    }
}

fn text(key: &str, name: &str) -> Option<String> {
    let mut buffer = [0_u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    // SAFETY: the buffer and its size in bytes belong together.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    let length = (size as usize / 2).saturating_sub(1);
    status.is_ok().then(|| String::from_utf16_lossy(&buffer[..length.min(buffer.len())]))
}

fn set_text(key: &str, name: &str, value: &str) -> Result<()> {
    let wide: Vec<u8> = OsStr::new(value).encode_wide().chain([0]).flat_map(u16::to_le_bytes).collect();
    set(key, name, REG_SZ.0, &wide)
}

fn set(key: &str, name: &str, kind: u32, bytes: &[u8]) -> Result<()> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    // SAFETY: the bytes live through the call, and their number is given.
    let status = unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, &key, &name, kind, Some(bytes.as_ptr().cast()), bytes.len() as u32)
    };
    if status.is_ok() { Ok(()) } else { Err("Windows did not save the entry in its list of apps.".into()) }
}
