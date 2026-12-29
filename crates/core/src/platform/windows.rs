use std::ffi::{OsStr, OsString, c_void};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use uuid::Uuid;
use windows::Win32::Foundation::{HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, WPARAM};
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
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
    IPersistFile, STGM_READ,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};
use windows::Win32::UI::Shell::{
    FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86,
    FOLDERID_Programs, FOLDERID_RoamingAppData, IShellLinkW, KF_FLAG_DEFAULT, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON,
    SHGetFileInfoW, SHGetKnownFolderPath, SLGP_RAWPATH, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumWindows, GetIconInfo, GetWindowThreadProcessId, HICON, ICONINFO, IsIconic, IsWindowVisible,
    PostMessageW, SPI_GETCLIENTAREAANIMATION, SW_RESTORE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetForegroundWindow,
    ShowWindow, SystemParametersInfoW, WM_CLOSE,
};
use windows::core::{BOOL, GUID, HSTRING, Interface, PCWSTR, w};

use super::InstalledApp;
use crate::adapter::{Adapter, KnownFolder, LaunchPlan, Mechanism};
use crate::error::{Error, Result};
use crate::model::{AppIdentity, Packaging};

fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: the returned string is copied and then freed exactly once.
    unsafe {
        let text = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let path = OsString::from_wide(text.as_wide());
        CoTaskMemFree(Some(text.as_ptr().cast::<c_void>()));
        Some(path.into())
    }
}

/// Local, not roaming: a profile must not follow the user to another computer.
pub fn local_data_dir() -> Option<PathBuf> {
    known_folder(&FOLDERID_LocalAppData)
}

pub fn normal_data_dir(adapter: &Adapter) -> Option<PathBuf> {
    if adapter.normal_data.1.is_empty() {
        return None;
    }
    Some(known_folder(&FOLDERID_RoamingAppData)?.join(adapter.normal_data.1))
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

pub fn find_installed(adapter: &Adapter) -> Option<PathBuf> {
    adapter.windows?.places.iter().find_map(|(folder, rest)| {
        let base = known_folder(match folder {
            KnownFolder::LocalAppData => &FOLDERID_LocalAppData,
            KnownFolder::ProgramFiles => &FOLDERID_ProgramFiles,
            KnownFolder::ProgramFilesX86 => &FOLDERID_ProgramFilesX86,
        })?;
        let usual = base.join(rest);
        newest_version(&usual).or(Some(usual)).filter(|p| p.is_file())
    })
}

/// Some installers keep each version in its own `app-1.2.3` folder next to a small starter
/// program. The newest one is the app that really runs, with the version that counts.
fn newest_version(starter: &Path) -> Option<PathBuf> {
    let (folder, file) = (starter.parent()?, starter.file_name()?);
    std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let version: Vec<u64> =
                name.strip_prefix("app-")?.split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
            Some((version, entry.path().join(file))).filter(|(_, p)| p.is_file())
        })
        .max()
        .map(|(_, path)| path)
}

pub fn installed_apps() -> Vec<InstalledApp> {
    let mut found: Vec<InstalledApp> = Vec::new();
    let mut folders: Vec<(PathBuf, u8)> = [&FOLDERID_CommonPrograms, &FOLDERID_Programs]
        .into_iter()
        .filter_map(|id| Some((known_folder(id)?, 0)))
        .collect();
    while let Some((folder, depth)) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if crate::paths::is_link(&meta) {
                continue;
            }
            if meta.is_dir() {
                if depth < 3 {
                    folders.push((path, depth + 1));
                }
            } else if extension_is(&path, "lnk") {
                let name = crate::bundle::file_label(&path);
                if name.to_lowercase().contains("uninstall") {
                    continue;
                }
                if let Ok(target) = shortcut_target(&path)
                    && !found.iter().any(|a| a.path == target)
                {
                    found.push(InstalledApp { name, path: target });
                }
            }
        }
    }
    found.sort_by_key(|a| a.name.to_lowercase());
    found
}

fn extension_is(path: &Path, want: &str) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(want))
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

/// Reads where a shortcut points without following or running it. Its arguments are ignored.
fn shortcut_target(link: &Path) -> Result<PathBuf> {
    let failed = |_| Error::invalid(format!("{} is not a shortcut to an app.", crate::bundle::file_label(link)));
    let _com = Com::start();
    let mut buffer = [0u16; 1024];
    // SAFETY: COM is initialised on this thread; the buffer outlives the call.
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(failed)?;
        let file: IPersistFile = shell.cast().map_err(failed)?;
        file.Load(&HSTRING::from(link), STGM_READ).map_err(failed)?;
        shell.GetPath(&mut buffer, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).map_err(failed)?;
    }
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    let raw = String::from_utf16_lossy(&buffer[..end]);
    if raw.is_empty() {
        return Err(Error::invalid("This shortcut does not point to a program file."));
    }
    let target = PathBuf::from(expand_known(&raw));
    check_program_path(&target)?;
    Ok(target)
}

/// Raw shortcut paths may start with one of these variables. Nothing else is expanded.
fn expand_known(raw: &str) -> String {
    for (name, id) in [
        ("%programfiles%", &FOLDERID_ProgramFiles),
        ("%programfiles(x86)%", &FOLDERID_ProgramFilesX86),
        ("%localappdata%", &FOLDERID_LocalAppData),
        ("%appdata%", &FOLDERID_RoamingAppData),
    ] {
        if raw.get(..name.len()).is_some_and(|start| start.eq_ignore_ascii_case(name))
            && let Some(base) = known_folder(id)
        {
            return format!("{}{}", base.display(), &raw[name.len()..]);
        }
    }
    raw.to_owned()
}

fn check_program_path(path: &Path) -> Result<()> {
    use std::path::{Component, Prefix};
    let local = matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)));
    if !local {
        return Err(Error::blocked("This points to another computer or an unusual place. RunApart will not use it."));
    }
    if !extension_is(path, "exe") {
        return Err(Error::blocked("Only .exe apps can be added. Scripts and documents are not supported."));
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    const HOSTS: [&str; 14] = [
        "cmd.exe",
        "powershell.exe",
        "pwsh.exe",
        "wscript.exe",
        "cscript.exe",
        "mshta.exe",
        "rundll32.exe",
        "regsvr32.exe",
        "msiexec.exe",
        "explorer.exe",
        "wsl.exe",
        "bash.exe",
        "conhost.exe",
        "wt.exe",
    ];
    if HOSTS.contains(&name.as_str()) {
        return Err(Error::blocked(format!("{name} runs other programs, so RunApart cannot tell which app this is.")));
    }
    Ok(())
}

pub fn inspect(path: &Path) -> Result<AppIdentity> {
    let target = if extension_is(path, "lnk") { shortcut_target(path)? } else { path.to_owned() };
    check_program_path(&target)?;
    let target = crate::paths::canonical(&target)?;
    check_program_path(&target)?;
    if !target.is_file() {
        return Err(Error::NotFound(target.display().to_string()));
    }
    let version = VersionInfo::read(&target);
    let packaged = target.components().any(|c| c.as_os_str().eq_ignore_ascii_case("WindowsApps"));
    let text = |key| version.as_ref().and_then(|v| v.text(key));
    Ok(AppIdentity {
        name: text("ProductName").unwrap_or_else(|| crate::bundle::file_label(&target)),
        version: text("ProductVersion").or_else(|| text("FileVersion")).unwrap_or_else(|| "unknown".into()),
        identifier: target.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        signer: verified_signer(&target),
        executable: target.clone(),
        path: target,
        packaging: if packaged { Packaging::WindowsStore } else { Packaging::WindowsExe },
    })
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
        if let Some((pointer, bytes)) = info.query(r"\VarFileInfo\Translation")
            && bytes >= 4
        {
            // SAFETY: at least four bytes were reported at this address inside `data`.
            info.language =
                unsafe { (pointer.cast::<u16>().read_unaligned(), pointer.cast::<u16>().add(1).read_unaligned()) };
        }
        Some(info)
    }

    fn query(&self, block: &str) -> Option<(*const c_void, u32)> {
        let mut pointer = std::ptr::null_mut();
        let mut size = 0;
        // SAFETY: `data` is a version block and both outputs are valid for writing.
        let found =
            unsafe { VerQueryValueW(self.data.as_ptr().cast(), &HSTRING::from(block), &mut pointer, &mut size) };
        (found.as_bool() && !pointer.is_null()).then_some((pointer.cast_const(), size))
    }

    fn text(&self, key: &str) -> Option<String> {
        let (language, page) = self.language;
        let (pointer, chars) = self.query(&format!(r"\StringFileInfo\{language:04x}{page:04x}\{key}"))?;
        // SAFETY: for strings the size is a count of UTF-16 units inside `data`.
        let units: Vec<u16> =
            (0..chars as usize).map(|i| unsafe { pointer.cast::<u16>().add(i).read_unaligned() }).collect();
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

pub fn managed_data_folder(adapter: &Adapter) -> Option<String> {
    let Mechanism::Browser { windows_policy, .. } = adapter.mechanism else {
        return None;
    };
    [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER]
        .into_iter()
        .find_map(|root| registry_text(root, windows_policy, "UserDataDir"))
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
    let mut command = Command::new(&plan.program);
    for (name, _) in std::env::vars_os() {
        if name.to_str().is_some_and(super::must_not_inherit) {
            command.env_remove(name);
        }
    }
    let child = command
        .args(&plan.args)
        .envs(plan.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()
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

pub fn focus(pid: u32) -> bool {
    let Some(window) = windows_of(pid).into_iter().next() else {
        return false;
    };
    // SAFETY: window calls accept stale handles and report failure.
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }
        SetForegroundWindow(window).as_bool()
    }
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

pub fn create_shortcut(name: &str, program: &Path, profile: Uuid) -> Result<PathBuf> {
    let desktop =
        known_folder(&FOLDERID_Desktop).ok_or_else(|| Error::invalid("Your desktop folder was not found."))?;
    let link = desktop.join(format!("{}.lnk", super::safe_file_name(name)));
    if super::exists(&link) {
        return Err(Error::invalid(format!("{} already exists.", link.display())));
    }
    let failed =
        |e: windows::core::Error| Error::launch(format!("Windows could not create the shortcut: {}", e.message()));
    let _com = Com::start();
    // SAFETY: COM is initialised on this thread and every string outlives its call.
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(failed)?;
        shell.SetPath(&HSTRING::from(program)).map_err(failed)?;
        shell.SetArguments(&HSTRING::from(format!("--open {profile}"))).map_err(failed)?;
        shell.SetDescription(w!("Opens one RunApart profile")).map_err(failed)?;
        shell.SetIconLocation(&HSTRING::from(program), 0).map_err(failed)?;
        let file: IPersistFile = shell.cast().map_err(failed)?;
        file.Save(&HSTRING::from(link.as_path()), true).map_err(failed)?;
    }
    Ok(link)
}

/// The icon Windows shows for a program, read without starting it.
pub fn app_icon(path: &Path) -> Option<crate::icon_file::Picture> {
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
    Some(registry_text(HKEY_CURRENT_USER, RUN_KEY, "RunApart").is_some())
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

    #[test]
    fn only_local_apps_are_accepted() {
        for bad in [
            r"\\server\share\app.exe",
            r"\\?\UNC\server\x\app.exe",
            r"C:\x\run.bat",
            r"C:\x\a.ps1",
            r"C:\Windows\System32\cmd.exe",
            r"C:\Windows\explorer.exe",
            r"app.exe",
            r"\\.\pipe\x.exe",
        ] {
            assert!(check_program_path(Path::new(bad)).is_err(), "{bad}");
        }
        assert!(check_program_path(Path::new(r"C:\Program Files\App ü\App.exe")).is_ok());
    }

    #[test]
    fn the_newest_version_folder_wins() {
        let tmp = tempfile::tempdir().unwrap();
        for name in ["app-1.9.0", "app-1.10.0", "app-1.10.0-old", "packages"] {
            std::fs::create_dir(tmp.path().join(name)).unwrap();
            std::fs::write(tmp.path().join(name).join("x.exe"), "").unwrap();
        }
        assert_eq!(newest_version(&tmp.path().join("x.exe")).unwrap(), tmp.path().join("app-1.10.0").join("x.exe"));
        assert_eq!(newest_version(&tmp.path().join("missing.exe")), None);
    }

    #[test]
    fn reads_a_signed_windows_program() {
        let edge = find_installed(crate::adapter::get("microsoft-edge").unwrap());
        let Some(edge) = edge else { return };
        let app = inspect(&edge).unwrap();
        assert_eq!(app.signer.as_deref(), Some("Microsoft Corporation"));
        assert!(app.version.starts_with(|c: char| c.is_ascii_digit()));
    }

    #[test]
    fn reads_a_program_icon() {
        let picture = app_icon(Path::new(r"C:\Windows\explorer.exe")).unwrap();
        assert_eq!(picture.rgba.len(), picture.width * picture.height * 4);
        assert!(picture.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 200));
    }

    #[test]
    fn writes_and_reads_a_shortcut() {
        let tmp = tempfile::tempdir().unwrap();
        let _com = Com::start();
        let link = tmp.path().join("ü test.lnk");
        // SAFETY: as in `create_shortcut`.
        unsafe {
            let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            shell.SetPath(w!(r"C:\Windows\notepad.exe")).unwrap();
            shell.SetArguments(w!("--danger")).unwrap();
            let file: IPersistFile = shell.cast().unwrap();
            file.Save(&HSTRING::from(link.as_path()), true).unwrap();
        }
        let target = shortcut_target(&link).unwrap();
        assert!(target.file_name().unwrap().eq_ignore_ascii_case("notepad.exe"));
    }
}
