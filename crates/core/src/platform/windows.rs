mod links;
pub use links::{choose_for_links, return_all_links, return_links, take_links, takes_links, tell_windows};

use std::ffi::{OsStr, OsString, c_void};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use uuid::Uuid;
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, ReleaseDC,
};
use windows::Win32::Security::Cryptography::CertGetNameStringW;
use windows::Win32::Security::WinTrust::{
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
    WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY,
    WTD_UI_NONE, WTHelperGetProvCertFromChain, WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData,
    WinVerifyTrust,
};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAGS_AND_ATTRIBUTES, GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::Storage::Packaging::Appx::{
    GetCurrentPackageFullName, GetPackagePathByFullName, GetPackagesByPackageFamily,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
    IPersistFile,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Profile, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86,
    IShellLinkW, KF_FLAG_DEFAULT, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW, SHGetKnownFolderPath,
    ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumWindows, FlashWindow, GetIconInfo, GetWindowThreadProcessId, HICON, ICONINFO, IsIconic,
    IsWindowVisible, PostMessageW, PrivateExtractIconsW, SPI_GETCLIENTAREAANIMATION, SW_RESTORE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetForegroundWindow, ShowWindow, SystemParametersInfoW, WM_CLOSE,
};
use windows::core::{BOOL, GUID, HSTRING, Interface, PCWSTR, PWSTR};

use crate::adapter::{Adapter, LaunchPlan, Place};
use crate::added::{Added, What};
use crate::error::{Error, Result};
use crate::model::{AppIdentity, Packaging};

pub fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: the returned string is copied and then freed exactly once.
    unsafe {
        let text = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let path = OsString::from_wide(text.as_wide());
        CoTaskMemFree(Some(text.as_ptr().cast::<c_void>()));
        Some(path.into())
    }
}

/// Whether this program was started from a package, as the one from the Microsoft Store is.
pub fn is_from_store() -> bool {
    static ANSWER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ANSWER.get_or_init(|| {
        let mut length = 0;
        // SAFETY: without a buffer it only asks for the size.
        unsafe { GetCurrentPackageFullName(&mut length, None) == ERROR_INSUFFICIENT_BUFFER }
    })
}

/// A package has a new folder with every version. Its alias stays where it is.
pub fn own_program() -> std::io::Result<PathBuf> {
    let alias = || Some(known_folder(&FOLDERID_LocalAppData)?.join(r"Microsoft\WindowsApps\RunApart.exe"));
    match alias().filter(|_| is_from_store()) {
        Some(alias) => Ok(alias),
        None => std::env::current_exe(),
    }
}

/// Local, not roaming: an account's folder must not follow the user to another computer.
pub fn local_data_dir() -> Option<PathBuf> {
    known_folder(&FOLDERID_LocalAppData)
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

pub fn home_dir() -> Option<PathBuf> {
    known_folder(&FOLDERID_Profile)
}

/// Windows has no short limit for these paths.
/// Outside AppData: Windows moves what packaged apps write there into the package's own folder,
/// which other programs do not see and which goes away when the app is uninstalled.
pub fn short_data_dir() -> Option<PathBuf> {
    Some(home_dir()?.join(".runapart"))
}

/// Looks for the app in its usual places and reads what it is. Never runs it. A service on the web
/// can have several browsers, best one first.
pub fn locate(adapter: &Adapter) -> Vec<AppIdentity> {
    adapter.windows.iter().filter_map(|w| find(w.places)).collect()
}

fn find(places: &[Place]) -> Option<AppIdentity> {
    let (program, starter, packaging, version) = places.iter().find_map(|place| {
        let file = |folder: &GUID, rest: &str| {
            let usual = known_folder(folder)?.join(rest);
            let program = newest_version(&usual).unwrap_or(usual);
            program.is_file().then(|| (program.clone(), program, Packaging::WindowsExe, None))
        };
        match place {
            Place::LocalAppData(rest) => file(&FOLDERID_LocalAppData, rest),
            Place::ProgramFiles(rest) => file(&FOLDERID_ProgramFiles, rest),
            Place::ProgramFilesX86(rest) => file(&FOLDERID_ProgramFilesX86, rest),
            Place::Exact(path) => {
                let usual = PathBuf::from(path);
                let program = newest_version(&usual).unwrap_or(usual);
                program.is_file().then(|| (program.clone(), program, Packaging::WindowsExe, None))
            }
            Place::Package { family, program, alias } => {
                let (folder, version) = package(family)?;
                // Started through its alias, the copy stays a full Store app.
                let starter = known_folder(&FOLDERID_LocalAppData)?.join(r"Microsoft\WindowsApps").join(alias);
                let ready = super::exists(&starter);
                ready.then(|| (folder.join(program), starter, Packaging::WindowsPackage, Some(version)))
            }
        }
    })?;
    let info = VersionInfo::read(&program);
    let text = |key| info.as_ref().and_then(|v| v.text(key));
    Some(AppIdentity {
        version: version
            .or_else(|| text("ProductVersion"))
            .or_else(|| text("FileVersion"))
            .unwrap_or_else(|| "unknown".into()),
        identifier: program.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        signer: None,
        path: program.clone(),
        executable: program,
        starter,
        packaging,
    })
}

/// Every app here that a person could add: those built on Electron, in the places where installers
/// put them.
pub fn others() -> Vec<Added> {
    let local = known_folder(&FOLDERID_LocalAppData);
    let mut roots = vec![known_folder(&FOLDERID_ProgramFiles), local.as_ref().map(|l| l.join("Programs")), local];
    let folders = roots.drain(..).flatten().flat_map(|r| std::fs::read_dir(r).into_iter().flatten().flatten());
    folders.filter_map(|f| other_in(&f.path())).collect()
}

/// The same for one app, from its program.
pub fn other_at(program: &Path) -> Option<Added> {
    let folder = program.parent()?;
    let version = folder.file_name().is_some_and(|n| n.to_string_lossy().starts_with("app-"));
    other_in(if version { folder.parent()? } else { folder })
}

/// The program is the large one. Beside it are only helpers and what uninstalls it.
fn other_in(folder: &Path) -> Option<Added> {
    let is_app = |f: &Path| {
        let resources = f.join("resources");
        resources.join("app.asar").is_file() || resources.join("app").join("package.json").is_file()
    };
    let inside = || {
        let all = std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path());
        all.filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("app-")) && is_app(p)).max()
    };
    let at = if is_app(folder) { folder.to_owned() } else { inside()? };
    let programs = std::fs::read_dir(&at).ok()?.flatten().filter(|e| {
        let name = e.file_name().to_string_lossy().to_lowercase();
        name.ends_with(".exe") && !name.contains("uninstall") && !name.contains("update")
    });
    let (size, found) = programs.filter_map(|e| Some((e.metadata().ok()?.len(), e.path()))).max()?;
    if size < 40_000_000 {
        return None;
    }
    let info = VersionInfo::read(&found);
    let name = info.as_ref().and_then(|v| v.text("ProductName")).filter(|n| !n.trim().is_empty());
    let name = name.unwrap_or_else(|| found.file_stem().unwrap_or_default().to_string_lossy().into_owned());
    // Beside the folders of its versions, where it stays after an update.
    let program = folder.join(found.file_name()?);
    let identity = AppIdentity {
        version: String::new(),
        identifier: String::new(),
        signer: None,
        path: found.clone(),
        executable: found.clone(),
        starter: found.clone(),
        packaging: Packaging::WindowsExe,
    };
    let editor = at.join("resources").join("app").join("product.json").is_file();
    Added::new(&name, What::WindowsApp { program, signer: signer(&identity), editor }).ok()
}

/// Folder and version of an installed Store app.
fn package(family: &str) -> Option<(PathBuf, String)> {
    let family = HSTRING::from(family);
    let (mut count, mut length) = (0, 0);
    // SAFETY: the first call only asks for sizes; the second gets buffers of exactly those sizes.
    let name = unsafe {
        let _ = GetPackagesByPackageFamily(&family, &mut count, None, &mut length, None);
        if count == 0 || length == 0 || length > 1 << 16 {
            return None;
        }
        let mut names = vec![PWSTR::null(); count as usize];
        let mut buffer = vec![0u16; length as usize];
        GetPackagesByPackageFamily(
            &family,
            &mut count,
            Some(names.as_mut_ptr()),
            &mut length,
            Some(PWSTR(buffer.as_mut_ptr())),
        )
        .ok()
        .ok()?;
        names.first()?.to_string().ok()?
    };
    // SAFETY: as above.
    let folder = unsafe {
        let full = HSTRING::from(name.as_str());
        let mut length = 0;
        let _ = GetPackagePathByFullName(&full, &mut length, None);
        if length == 0 || length > 1 << 15 {
            return None;
        }
        let mut buffer = vec![0u16; length as usize];
        GetPackagePathByFullName(&full, &mut length, Some(PWSTR(buffer.as_mut_ptr()))).ok().ok()?;
        PWSTR(buffer.as_mut_ptr()).to_string().ok()?
    };
    // "OpenAI.Codex_26.1218.14179.0_x64__2p2nqsd0c76g0"
    let version = name.split('_').nth(1)?.to_owned();
    Some((folder.into(), version))
}

/// Some installers keep each version in its own `app-1.2.3` folder next to a small starter
/// program. The newest one is the app that really runs, with the version that counts. A folder that
/// an interrupted update left unfinished is skipped: it has the program, but not yet the app in it.
fn newest_version(starter: &Path) -> Option<PathBuf> {
    let (folder, file) = (starter.parent()?, starter.file_name()?);
    std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let version: Vec<u64> =
                name.strip_prefix("app-")?.split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
            Some((version, entry.path().join(file)))
                .filter(|(_, p)| p.is_file() && p.with_file_name("resources").join("app.asar").is_file())
        })
        .max()
        .map(|(_, path)| path)
}

struct Com(bool);
impl Com {
    fn start() -> Self {
        // SAFETY: paired with CoUninitialize in Drop when this call took a reference.
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: balances the successful CoInitializeEx above, on the same thread.
            unsafe { CoUninitialize() }
        }
    }
}

struct VersionInfo {
    data: Vec<u8>,
    language: (u16, u16),
}

impl VersionInfo {
    fn read(path: &Path) -> Option<Self> {
        let name = HSTRING::from(path);
        // SAFETY: the buffer has exactly the size the system asked for.
        let data = unsafe {
            let size = GetFileVersionInfoSizeW(&name, None);
            if size == 0 || size > 1 << 20 {
                return None;
            }
            let mut data = vec![0u8; size as usize];
            GetFileVersionInfoW(&name, None, size, data.as_mut_ptr().cast()).ok()?;
            data
        };
        let mut info = Self { data, language: (0x0409, 0x04B0) };
        if let Some(&[a, b, c, d, ..]) = info.query(r"\VarFileInfo\Translation", 1) {
            info.language = (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
        }
        Some(info)
    }

    /// The bytes of one entry. Windows answers with an address and a length in units of `unit`
    /// bytes. Both come from a file somebody else made, so they are only used as a range that has
    /// to lie inside `data`.
    fn query(&self, block: &str, unit: usize) -> Option<&[u8]> {
        let mut pointer = std::ptr::null_mut();
        let mut size = 0;
        // SAFETY: `data` is a version block and both outputs are valid for writing.
        let found =
            unsafe { VerQueryValueW(self.data.as_ptr().cast(), &HSTRING::from(block), &mut pointer, &mut size) };
        if !found.as_bool() {
            return None;
        }
        let start = pointer.addr().checked_sub(self.data.as_ptr().addr())?;
        let end = start.checked_add((size as usize).checked_mul(unit)?)?;
        self.data.get(start..end)
    }

    fn text(&self, key: &str) -> Option<String> {
        let (language, page) = self.language;
        let bytes = self.query(&format!(r"\StringFileInfo\{language:04x}{page:04x}\{key}"), 2)?;
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
        let text = String::from_utf16_lossy(&units);
        let text = text.trim_matches(['\0', ' ']);
        (!text.is_empty() && text.len() <= 200 && !text.chars().any(crate::text::is_hidden)).then(|| text.to_owned())
    }
}

/// Organisation on the signing certificate, only if Windows trusts the signature.
fn verified_signer(path: &Path) -> Option<String> {
    let name = wide(path.as_os_str());
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(name.as_ptr()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let window = HWND(INVALID_HANDLE_VALUE.0);
    // SAFETY: all structures live until the closing call; provider pointers are only read between
    // the two calls and checked for null.
    unsafe {
        let status = WinVerifyTrust(window, &mut action, (&raw mut data).cast());
        let signer = if status == 0 { signer_name(data.hWVTStateData) } else { None };
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(window, &mut action, (&raw mut data).cast());
        signer
    }
}

/// # Safety
/// `state` must come from a successful verification that has not been closed.
unsafe fn signer_name(state: HANDLE) -> Option<String> {
    const CERT_NAME_ATTR_TYPE: u32 = 3;
    // SAFETY: guaranteed by the caller; every pointer is checked before use.
    unsafe {
        let provider = WTHelperProvDataFromStateData(state);
        if provider.is_null() {
            return None;
        }
        let signer = WTHelperGetProvSignerFromChain(provider, 0, false, 0);
        if signer.is_null() {
            return None;
        }
        let cert = WTHelperGetProvCertFromChain(signer, 0).as_ref()?.pCert;
        if cert.is_null() {
            return None;
        }
        let organisation = c"2.5.4.10";
        let mut buffer = [0u16; 256];
        let length =
            CertGetNameStringW(cert, CERT_NAME_ATTR_TYPE, 0, Some(organisation.as_ptr().cast()), Some(&mut buffer))
                as usize;
        let text = String::from_utf16_lossy(buffer.get(..length.saturating_sub(1))?);
        (!text.is_empty()).then_some(text)
    }
}

fn registry_text(root: HKEY, key: &str, value: &str) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut bytes = size_of_val(&buffer) as u32;
    // SAFETY: the buffer and its size in bytes match.
    let status = unsafe {
        RegGetValueW(
            root,
            &HSTRING::from(key),
            &HSTRING::from(value),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    status.is_ok().then(|| {
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        String::from_utf16_lossy(&buffer[..end])
    })
}

pub fn spawn(plan: &LaunchPlan) -> Result<Option<u32>> {
    const DETACHED_PROCESS: u32 = 0x8;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    let mut command = Command::new(&plan.program);
    for (name, _) in std::env::vars_os() {
        if name.to_str().is_some_and(super::must_not_inherit) {
            command.env_remove(name);
        }
    }
    // The app has to outlive RunApart, also when RunApart was started by something that ends all it
    // started. Not every such group lets go of its members, so the second try does without.
    let child = command
        .args(&plan.args)
        .envs(plan.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_BREAKAWAY_FROM_JOB)
        .spawn()
        .or_else(|_| command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP).spawn())
        .map_err(Error::io(&plan.program))?;
    Ok(Some(child.id()))
}

fn windows_of(pid: u32) -> Vec<HWND> {
    struct Search {
        pid: u32,
        found: Vec<HWND>,
    }
    unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the address of the `Search` below, alive during the enumeration.
        unsafe {
            let search = &mut *(data.0 as *mut Search);
            let mut owner = 0;
            GetWindowThreadProcessId(window, Some(&mut owner));
            if owner == search.pid && IsWindowVisible(window).as_bool() {
                search.found.push(window);
            }
        }
        true.into()
    }
    let mut search = Search { pid, found: Vec::new() };
    // SAFETY: the callback only runs during this call.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM((&raw mut search) as isize)) };
    search.found
}

pub fn focus(pid: u32) -> super::Focus {
    let Some(window) = windows_of(pid).into_iter().next() else {
        return super::Focus::NoWindow;
    };
    // SAFETY: window calls accept stale handles and report failure.
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }
        if SetForegroundWindow(window).as_bool() {
            return super::Focus::Shown;
        }
        // Windows lets only the program in front do this. A blinking taskbar button shows where it is.
        let _ = FlashWindow(window, true);
    }
    super::Focus::Refused
}

/// Shows a folder in the Explorer. Its exit code says nothing, so only the start is checked.
pub fn reveal(folder: &Path) -> Result<()> {
    Command::new("explorer.exe").arg(folder).spawn().map(drop).map_err(Error::io(folder))
}

/// Who signed a program, only if Windows trusts the signature.
pub fn signed_by(program: &Path, _identifier: &str) -> Option<String> {
    verified_signer(program)
}

/// RunApart's place in the list of installed apps. The same as of the installer before 0.4, so
/// Windows keeps one entry through every update.
pub const INSTALLED_ENTRY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{6E1B3B1E-6B0A-4B4E-9E57-2C7E5B0D9A41}_is1";

/// Whether the installer put RunApart into this folder.
pub fn is_installed_in(folder: &Path) -> bool {
    registry_text(HKEY_CURRENT_USER, INSTALLED_ENTRY, "InstallLocation").is_some_and(|there| {
        let there: PathBuf = Path::new(there.trim_matches('"')).components().collect();
        crate::paths::canonical(&there).is_ok_and(|there| crate::process::same_path(&there, folder))
    })
}

/// Which version the list of installed apps shows, after the one before was brought back.
pub fn note_version(version: &str) {
    let wide: Vec<u8> = version.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    // SAFETY: the texts and the bytes live through the call, and the number of bytes is given.
    let _ = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(INSTALLED_ENTRY),
            &HSTRING::from("DisplayVersion"),
            REG_SZ.0,
            Some(wide.as_ptr().cast()),
            wide.len() as u32,
        )
    };
}

/// Windows vouches for a package by its name, so only plain programs are looked at.
pub fn signer(app: &AppIdentity) -> Option<String> {
    (app.packaging == Packaging::WindowsExe).then(|| verified_signer(&app.executable))?
}

/// The same request as clicking the close button.
pub fn ask_to_close(pid: u32) -> bool {
    let windows = windows_of(pid);
    for window in &windows {
        // SAFETY: posting a message to a stale handle fails without effect.
        let _ = unsafe { PostMessageW(Some(*window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    !windows.is_empty()
}

pub fn shows_window(pid: u32) -> bool {
    has_window(pid)
}

/// An app that keeps running in the notification area has none.
pub fn has_window(pid: u32) -> bool {
    !windows_of(pid).is_empty()
}

pub fn reduce_motion() -> bool {
    let mut animations = BOOL(1);
    // SAFETY: this query writes one BOOL.
    let asked = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut animations).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    asked.is_ok() && !animations.as_bool()
}

/// Gives the title bar of a window a colour, and one for the words on it. Windows 10 keeps its own.
pub fn colour_title(window: isize, ground: [u8; 3], words: [u8; 3]) {
    use windows::Win32::Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DwmSetWindowAttribute};
    for (what, [r, g, b]) in [(DWMWA_CAPTION_COLOR, ground), (DWMWA_TEXT_COLOR, words)] {
        let colour = u32::from_le_bytes([r, g, b, 0]);
        // SAFETY: the window belongs to this program, and the value is one number that is there during
        // the call.
        let _ = unsafe {
            DwmSetWindowAttribute(HWND(window as *mut _), what, (&raw const colour).cast(), size_of::<u32>() as u32)
        };
    }
}

/// The number behind the name: 19045 is Windows 10 22H2, 22621 is Windows 11 22H2.
pub fn windows_build() -> u32 {
    sysinfo::System::kernel_version().ok().and_then(|v| v.rsplit('.').next()?.parse().ok()).unwrap_or(0)
}

/// A link on the desktop that wears the icon of the app it opens.
pub fn create_shortcut(name: &str, program: &Path, profile: Uuid, icon: Option<&Path>) -> Result<PathBuf> {
    let desktop =
        known_folder(&FOLDERID_Desktop).ok_or_else(|| Error::invalid("Your desktop folder was not found."))?;
    let link = desktop.join(format!("{}.lnk", super::safe_file_name(name)));
    if super::exists(&link) {
        return Err(Error::invalid(format!("{} already exists.", link.display())));
    }
    write_link(&link, program, &format!("--open {profile}"), "Opens one copy with RunApart", icon)?;
    Ok(link)
}

/// Writes a link to a program. One that is there already is replaced. The desktop may be reading that
/// one just now, for its icon, so it is tried for a moment.
pub fn write_link(link: &Path, program: &Path, arguments: &str, words: &str, icon: Option<&Path>) -> Result<()> {
    let mut left = 12;
    loop {
        match save_link(link, program, arguments, words, icon) {
            Err(_) if left > 0 => left -= 1,
            result => return result,
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

fn save_link(link: &Path, program: &Path, arguments: &str, words: &str, icon: Option<&Path>) -> Result<()> {
    let failed =
        |e: windows::core::Error| Error::launch(format!("Windows could not create the shortcut: {}", e.message()));
    let _com = Com::start();
    // SAFETY: COM is initialised on this thread and every string outlives its call.
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(failed)?;
        shell.SetPath(&HSTRING::from(program)).map_err(failed)?;
        shell.SetArguments(&HSTRING::from(arguments)).map_err(failed)?;
        shell.SetDescription(&HSTRING::from(words)).map_err(failed)?;
        shell.SetIconLocation(&HSTRING::from(icon.unwrap_or(program)), 0).map_err(failed)?;
        let file: IPersistFile = shell.cast().map_err(failed)?;
        file.Save(&HSTRING::from(link), true).map_err(failed)
    }
}

/// Links from earlier versions show RunApart's own icon. In a link the place of the icon is plain text.
pub fn is_old_shortcut(link: &Path) -> bool {
    let needle: Vec<u8> = ".ico".encode_utf16().flat_map(u16::to_le_bytes).collect();
    std::fs::read(link).is_ok_and(|bytes| !bytes.windows(needle.len()).any(|w| w == needle))
}

/// Keeps the app's own icon, with all its sizes, for shortcuts. Not the program itself: some move with
/// every update.
pub fn save_app_icon(app: &Path, to: &Path) -> Option<()> {
    let all: Vec<_> = [16, 24, 32, 48, 64, 256].into_iter().filter_map(|edge| extract(app, edge)).collect();
    let all = if all.is_empty() { vec![app_icon(app)?] } else { all };
    std::fs::write(to, crate::icon_file::ico(&all)?).ok()
}

/// The first icon in a program at a size, as its maker drew it for that.
fn extract(program: &Path, edge: i32) -> Option<crate::icon_file::Picture> {
    let mut path = [0_u16; 260];
    let text: Vec<u16> = program.as_os_str().encode_wide().collect();
    path.get_mut(..text.len()).filter(|_| text.len() < 260)?.copy_from_slice(&text);
    let mut icon = [HICON::default()];
    // SAFETY: the path ends with a nought, and the one icon that is received is released once.
    unsafe {
        let found = PrivateExtractIconsW(&path, 0, edge, edge, Some(&mut icon), None, 0);
        if found != 1 || icon[0].is_invalid() {
            return None;
        }
        let picture = icon_pixels(icon[0]);
        let _ = DestroyIcon(icon[0]);
        picture
    }
}

/// The icon of a program, read without starting it. Large, if it has one that is large.
pub fn app_icon(path: &Path) -> Option<crate::icon_file::Picture> {
    if let Some(picture) = extract(path, 128) {
        return Some(picture);
    }
    let mut info = SHFILEINFOW::default();
    let _com = Com::start();
    // SAFETY: every handle that is received is released once, and buffers have the sizes given.
    unsafe {
        SHGetFileInfoW(
            &HSTRING::from(path),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if info.hIcon.is_invalid() {
            return None;
        }
        let picture = icon_pixels(info.hIcon);
        let _ = DestroyIcon(info.hIcon);
        picture
    }
}

/// # Safety
/// `icon` must be a valid icon handle.
unsafe fn icon_pixels(icon: HICON) -> Option<crate::icon_file::Picture> {
    // SAFETY: guaranteed by the caller; bitmaps and the device context are released below.
    unsafe {
        let mut parts = ICONINFO::default();
        GetIconInfo(icon, &mut parts).ok()?;
        let screen = GetDC(None);
        let mut header = BITMAPINFO::default();
        header.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        let known = GetDIBits(screen, parts.hbmColor, 0, 0, None, &mut header, DIB_RGB_COLORS) != 0;
        let (width, height) = (header.bmiHeader.biWidth, header.bmiHeader.biHeight.abs());
        let mut pixels = Vec::new();
        if known && (1..=512).contains(&width) && (1..=512).contains(&height) {
            pixels = vec![0u8; (width * height * 4) as usize];
            header.bmiHeader.biHeight = -height; // Top row first.
            header.bmiHeader.biBitCount = 32;
            header.bmiHeader.biCompression = BI_RGB.0;
            let rows = GetDIBits(
                screen,
                parts.hbmColor,
                0,
                height as u32,
                Some(pixels.as_mut_ptr().cast()),
                &mut header,
                DIB_RGB_COLORS,
            );
            if rows != height {
                pixels.clear();
            }
        }
        ReleaseDC(None, screen);
        let _ = DeleteObject(parts.hbmColor.into());
        let _ = DeleteObject(parts.hbmMask.into());
        let (dots, _) = pixels.as_chunks_mut::<4>();
        // Very old icons have no transparency values; a neutral letter looks better than a black box.
        if dots.iter().all(|p| p[3] == 0) {
            return None;
        }
        dots.iter_mut().for_each(|p| p.swap(0, 2));
        Some(crate::icon_file::Picture { width: width as usize, height: height as usize, rgba: pixels })
    }
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn opens_at_login() -> Option<bool> {
    // What a package writes there is seen by nobody else.
    (!is_from_store()).then(|| registry_text(HKEY_CURRENT_USER, RUN_KEY, "RunApart").is_some())
}

/// The per-user list of programs that Windows starts after signing in.
pub fn set_open_at_login(program: &Path, on: bool) -> Result<()> {
    let (key, name) = (HSTRING::from(RUN_KEY), HSTRING::from("RunApart"));
    if !on && opens_at_login() != Some(true) {
        return Ok(());
    }
    // SAFETY: the text buffer lives through the call and its size is given in bytes.
    let status = unsafe {
        if on {
            let mut quoted = OsString::from("\"");
            quoted.push(program);
            quoted.push("\"");
            let value = wide(&quoted);
            let bytes = size_of_val(value.as_slice()) as u32;
            RegSetKeyValueW(HKEY_CURRENT_USER, &key, &name, REG_SZ.0, Some(value.as_ptr().cast()), bytes)
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, &name)
        }
    };
    if status.is_ok() { Ok(()) } else { Err(Error::launch("Windows did not save the setting.")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Shell::FOLDERID_ProgramFilesX86;

    #[test]
    fn the_newest_version_folder_wins() {
        let tmp = tempfile::tempdir().unwrap();
        for name in ["app-1.9.0", "app-1.10.0", "app-1.10.0-old", "packages"] {
            std::fs::create_dir(tmp.path().join(name)).unwrap();
            std::fs::write(tmp.path().join(name).join("x.exe"), "").unwrap();
            std::fs::create_dir(tmp.path().join(name).join("resources")).unwrap();
            std::fs::write(tmp.path().join(name).join("resources").join("app.asar"), "").unwrap();
        }
        // An update that was interrupted.
        std::fs::create_dir(tmp.path().join("app-2.0.0")).unwrap();
        std::fs::write(tmp.path().join("app-2.0.0").join("x.exe"), "").unwrap();
        assert_eq!(newest_version(&tmp.path().join("x.exe")).unwrap(), tmp.path().join("app-1.10.0").join("x.exe"));
        assert_eq!(newest_version(&tmp.path().join("missing.exe")), None);
    }

    #[test]
    fn reads_who_signed_a_program() {
        let edge = known_folder(&FOLDERID_ProgramFilesX86).unwrap().join(r"Microsoft\Edge\Application\msedge.exe");
        if !edge.is_file() {
            return;
        }
        assert_eq!(verified_signer(&edge).as_deref(), Some("Microsoft Corporation"));
        assert!(VersionInfo::read(&edge).unwrap().text("ProductVersion").is_some());
        assert_eq!(verified_signer(&std::env::current_exe().unwrap()), None);
    }

    #[test]
    fn a_missing_store_app_is_simply_not_there() {
        assert!(package("RunApart.NotThere_2p2nqsd0c76g0").is_none());
    }

    #[test]
    fn a_shortcut_wears_the_icon_of_its_app() {
        let tmp = tempfile::tempdir().unwrap();
        let (icon, link) = (tmp.path().join("app.ico"), tmp.path().join("Work.lnk"));
        let program = Path::new(r"C:\Windows\explorer.exe");
        assert!(save_app_icon(program, &icon).is_some());
        let bytes = std::fs::read(&icon).unwrap();
        assert!(bytes.starts_with(&[0, 0, 1, 0]) && bytes[4] >= 4, "several sizes");
        write_link(&link, program, "", "", None).map(|()| assert!(is_old_shortcut(&link))).unwrap();
        write_link(&link, program, "", "", Some(&icon)).map(|()| assert!(!is_old_shortcut(&link))).unwrap();
    }

    #[test]
    fn reads_a_program_icon() {
        let picture = app_icon(Path::new(r"C:\Windows\explorer.exe")).unwrap();
        assert_eq!(picture.rgba.len(), picture.width * picture.height * 4);
        assert!(picture.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 200));
    }
}
