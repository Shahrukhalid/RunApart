//! Links from the browser, such as the one at the end of a sign-in. Windows gives them to one
//! program for each kind of link. While there are copies of an app, RunApart is that one and asks
//! which copy a link is for. It passes the link on unread and keeps nothing of it.
//!
//! A plain program is noted in the user's part of the registry. What was there before is kept
//! beside it and put back. An app from a package has a place of its own that nobody else can write
//! to. For those RunApart registers as another app that can open the link, and Windows asks once.
//!
//! The edition from the Microsoft Store writes nothing here. Its package names the links, and Windows
//! asks for all of them.

use std::path::Path;

use windows::Win32::Storage::Packaging::Appx::GetCurrentApplicationUserModelId;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegDeleteTreeW, RegSetKeyValueW,
};
use windows::Win32::UI::Shell::{
    ASSOCF_IS_PROTOCOL, ASSOCSTR_APPID, AssocQueryStringW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify,
    ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PWSTR};

use super::super::Taken;
use super::{is_from_store, registry_text};
use crate::error::{Error, Result};

const CLASSES: &str = r"Software\Classes";
const COMMAND: &str = r"shell\open\command";
/// What the kind of link led to before, and whether its entry was made here.
const BEFORE: &str = "RunApart.before";
const MADE: &str = "RunApart.made";
/// RunApart as an app that Windows can offer.
const KIND: &str = "RunApart.link";
const ABILITIES: &str = r"Software\Nexonic Technologies\RunApart\Capabilities";
const OFFERED: &str = r"Software\RegisteredApplications";
const CHOICES: &str = r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations";

fn read(key: &str, name: &str) -> Option<String> {
    registry_text(HKEY_CURRENT_USER, key, name)
}

fn write(key: &str, name: &str, value: &str) -> Result<()> {
    let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
    // SAFETY: the texts live through the call, and the size is given in bytes.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            REG_SZ.0,
            Some(wide.as_ptr().cast()),
            size_of_val(wide.as_slice()) as u32,
        )
    };
    if status.is_ok() { Ok(()) } else { Err(Error::launch("Windows did not save who opens these links.")) }
}

fn forget(key: &str, name: &str) {
    // SAFETY: both texts live through the call.
    let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name)) };
}

fn clear(key: &str) {
    // SAFETY: the text lives through the call. All callers name a key below `Software`.
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key)) };
}

/// Windows looks again at who opens what, and at the icons of programs.
pub fn tell_windows() {
    // SAFETY: this message has no data.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

fn command(program: &Path) -> String {
    format!("\"{}\" --link \"%1\"", program.display())
}

/// A command of RunApart, also of one that was somewhere else.
fn is_ours(command: &str) -> bool {
    command.to_ascii_lowercase().ends_with("runapart.exe\" --link \"%1\"")
}

fn chosen(scheme: &str) -> bool {
    read(&format!(r"{CHOICES}\{scheme}\UserChoice"), "ProgId").is_some_and(|id| id == KIND)
}

pub fn takes_links(scheme: &str, program: &Path) -> Taken {
    if is_from_store() {
        return if opens_with_us(scheme) { Taken::Ours } else { Taken::Others };
    }
    let direct = read(&format!(r"{CLASSES}\{scheme}\{COMMAND}"), "");
    if chosen(scheme) || direct.is_some_and(|c| c.eq_ignore_ascii_case(&command(program))) {
        Taken::Ours
    } else if read(&format!(r"{ABILITIES}\URLAssociations"), scheme).is_some() {
        Taken::Asks
    } else {
        Taken::Others
    }
}

/// Whether Windows gives a kind of link to this package. Only the person can choose that, on a page of
/// the Windows settings.
fn opens_with_us(scheme: &str) -> bool {
    let mut text = [0_u16; 300];
    let mut size = text.len() as u32;
    // SAFETY: the texts live through the call, and the buffer is given with its size.
    let found = unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL,
            ASSOCSTR_APPID,
            &HSTRING::from(scheme),
            None,
            Some(PWSTR(text.as_mut_ptr())),
            &mut size,
        )
    };
    let id = String::from_utf16_lossy(&text[..(size as usize).saturating_sub(1).min(text.len())]);
    found.is_ok() && own_id().is_some_and(|own| own == id)
}

/// What Windows calls this package's app.
fn own_id() -> Option<String> {
    let mut size = 0;
    // SAFETY: the first call only asks for the size, the second gets a buffer of that size.
    unsafe {
        let _ = GetCurrentApplicationUserModelId(&mut size, None);
        if size == 0 || size > 1000 {
            return None;
        }
        let mut text = vec![0_u16; size as usize];
        GetCurrentApplicationUserModelId(&mut size, Some(PWSTR(text.as_mut_ptr()))).ok().ok()?;
        String::from_utf16(&text[..(size as usize).saturating_sub(1)]).ok()
    }
}

/// Opens the page of the Windows settings where links are given to RunApart.
pub fn choose_for_links() -> Result<()> {
    let id = own_id().ok_or_else(|| Error::blocked("Only the edition from the Microsoft Store has this page."))?;
    let page = HSTRING::from(format!("ms-settings:defaultapps?registeredAUMID={id}"));
    // SAFETY: the texts live through the call. The Explorer would take the address for a folder.
    let done = unsafe { ShellExecuteW(None, None, &page, None, None, SW_SHOWNORMAL) };
    // Above 32 it worked. It is no real handle.
    if done.0 as usize > 32 { Ok(()) } else { Err(Error::launch("Windows did not open its settings.")) }
}

pub fn take_links(scheme: &str, program: &Path, packaged: bool) -> Result<()> {
    if is_from_store() {
        return Ok(());
    }
    if packaged {
        write(&format!(r"{CLASSES}\{KIND}"), "", "Link for a profile")?;
        write(&format!(r"{CLASSES}\{KIND}"), "URL Protocol", "")?;
        write(&format!(r"{CLASSES}\{KIND}\DefaultIcon"), "", &format!("\"{}\",0", program.display()))?;
        write(&format!(r"{CLASSES}\{KIND}\{COMMAND}"), "", &command(program))?;
        write(ABILITIES, "ApplicationName", "RunApart")?;
        write(ABILITIES, "ApplicationDescription", "Asks which of your profiles a link is for")?;
        write(&format!(r"{ABILITIES}\URLAssociations"), scheme, KIND)?;
        write(OFFERED, "RunApart", ABILITIES)?;
    } else {
        let key = format!(r"{CLASSES}\{scheme}");
        let now = read(&format!(r"{key}\{COMMAND}"), "");
        match &now {
            Some(now) if !is_ours(now) => write(&key, BEFORE, now)?,
            None if read(&key, "URL Protocol").is_none() => write(&key, MADE, "1")?,
            _ => {}
        }
        write(&key, "URL Protocol", "")?;
        write(&format!(r"{key}\{COMMAND}"), "", &command(program))?;
    }
    tell_windows();
    Ok(())
}

/// Puts back what was there before. `_normal` only matters on a Mac.
pub fn return_links(scheme: &str, _normal: Option<&Path>) -> Result<()> {
    if is_from_store() {
        return Ok(());
    }
    let key = format!(r"{CLASSES}\{scheme}");
    let ours = read(&format!(r"{key}\{COMMAND}"), "").is_some_and(|c| is_ours(&c));
    let before = read(&key, BEFORE);
    if ours {
        match &before {
            Some(before) => write(&format!(r"{key}\{COMMAND}"), "", before)?,
            None if read(&key, MADE).is_some() => clear(&key),
            None => clear(&format!(r"{key}\shell")),
        }
    }
    if before.is_some() {
        forget(&key, BEFORE);
    }
    let offered = format!(r"{ABILITIES}\URLAssociations");
    let was_offered = read(&offered, scheme).is_some();
    if was_offered {
        forget(&offered, scheme);
        let others = crate::adapter::ADAPTERS.iter().flat_map(|a| a.links).any(|l| read(&offered, l).is_some());
        if !others {
            forget(OFFERED, "RunApart");
            clear(ABILITIES);
            clear(&format!(r"{CLASSES}\{KIND}"));
        }
    }
    if ours || was_offered {
        tell_windows();
    }
    Ok(())
}

/// All kinds at once, when RunApart is removed from the computer.
pub fn return_all_links() {
    for scheme in crate::adapter::ADAPTERS.iter().flat_map(|a| a.links) {
        let _ = return_links(scheme, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With kinds of links that no app has, because the tests run in the real registry.
    #[test]
    fn what_was_there_before_comes_back() {
        let own = Path::new(r"C:\Some where\RunApart.exe");
        let kind = format!("runapart-trial-{}", std::process::id());
        let key = format!(r"{CLASSES}\{kind}");
        let now = || read(&format!(r"{key}\{COMMAND}"), "");
        // Nobody had it.
        assert_eq!(takes_links(&kind, own), Taken::Others);
        take_links(&kind, own, false).unwrap();
        assert_eq!(takes_links(&kind, own), Taken::Ours);
        assert_eq!(takes_links(&kind, Path::new(r"D:\RunApart.exe")), Taken::Others, "moved since");
        return_links(&kind, None).unwrap();
        assert_eq!((now(), read(&key, "URL Protocol")), (None, None), "nothing is left");
        // Somebody had it, and takes it again in between like some apps do at every start.
        for theirs in [r#""C:\a\app-1\x.exe" -- "%1""#, r#""C:\a\app-2\x.exe" -- "%1""#] {
            write(&key, "URL Protocol", "").unwrap();
            write(&format!(r"{key}\{COMMAND}"), "", theirs).unwrap();
            take_links(&kind, own, false).unwrap();
            take_links(&kind, own, false).unwrap();
            assert_eq!(read(&key, BEFORE).as_deref(), Some(theirs));
        }
        return_links(&kind, None).unwrap();
        assert_eq!(now().as_deref(), Some(r#""C:\a\app-2\x.exe" -- "%1""#));
        assert_eq!(read(&key, BEFORE), None);
        return_links(&kind, None).unwrap();
        assert!(now().is_some(), "what is not ours stays");
        clear(&key);
    }
}
