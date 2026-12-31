//! Installing and removing RunApart. Everything is for the current user: no administrator rights,
//! no services, no file types. The profiles are in another folder and are never touched.

pub mod pack;
#[cfg(windows)]
pub mod system;
#[cfg(windows)]
pub mod talk;
#[cfg(windows)]
pub use runapart_core::program as files;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// What this installer brings.
pub const PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload"));

pub type Result<T> = std::result::Result<T, String>;

/// The same folder without doubled or trailing separators. The earlier installer wrote one at the
/// end, and with a second one the running program was not recognised any more.
pub fn plain(folder: &std::path::Path) -> std::path::PathBuf {
    folder.components().collect()
}

/// What was asked for on the command line. The words are those of the installer before 0.4, so
/// scripts and package managers go on working.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wishes {
    /// Ask nothing.
    pub silent: bool,
    pub folder: Option<std::path::PathBuf>,
    /// `None`: as it was before, and without one on a new computer.
    pub desktop: Option<bool>,
    /// Asked by RunApart itself. It goes on running from its old file, keeps the way back, and
    /// takes care of what comes after.
    pub update: bool,
    /// Only the files, for a RunApart that was never installed: no links and no entry in the list
    /// of apps.
    pub portable: bool,
}

impl Wishes {
    pub fn read(args: impl IntoIterator<Item = String>) -> Self {
        let mut wishes = Self::default();
        for arg in args {
            let upper = arg.to_uppercase();
            if matches!(upper.as_str(), "/SILENT" | "/VERYSILENT" | "/S" | "/Q") {
                wishes.silent = true;
            } else if upper == "/UPDATE" {
                (wishes.silent, wishes.update) = (true, true);
            } else if upper == "/PORTABLE" {
                wishes.portable = true;
            } else if upper.starts_with("/DIR=") {
                wishes.folder =
                    Some(plain(arg[5..].trim_matches('"').as_ref())).filter(|p: &std::path::PathBuf| p.is_absolute());
            } else if upper.starts_with("/TASKS=") {
                wishes.desktop = Some(upper.contains("DESKTOPICON"));
            }
        }
        wishes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_the_earlier_installer_still_work() {
        let read = |args: &[&str]| Wishes::read(args.iter().map(|a| (*a).to_owned()));
        assert_eq!(read(&[]), Wishes::default());
        assert!(read(&["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]).silent);
        let folder = if cfg!(windows) { r"C:\Some where\RunApart" } else { "/some where/RunApart" };
        let wishes = read(&["/silent", &format!("/dir=\"{folder}\""), "/TASKS=desktopicon"]);
        assert_eq!(
            wishes,
            Wishes { silent: true, folder: Some(folder.into()), desktop: Some(true), ..Default::default() }
        );
        assert_eq!(read(&["/TASKS="]).desktop, Some(false));
        assert_eq!(read(&["/DIR=relative"]).folder, None);
        let own = read(&["/UPDATE", "/PORTABLE"]);
        assert!(own.silent && own.update && own.portable);
    }

    #[test]
    fn folders_are_written_in_one_way() {
        let (odd, good) = if cfg!(windows) {
            (r"C:\Some where\\RunApart\\", r"C:\Some where\RunApart")
        } else {
            ("/some where//RunApart//", "/some where/RunApart")
        };
        assert_eq!(plain(odd.as_ref()).as_os_str(), good);
        assert_eq!(Wishes::read([format!("/DIR={odd}")]).folder.unwrap().as_os_str(), good);
    }

    #[test]
    fn packed_files_come_out_the_same() {
        let file = |name: &str, bytes: &[u8]| pack::File { name: name.into(), bytes: bytes.into() };
        let files = [file("RunApart.exe", &[7; 100_000]), file("LICENSE.txt", b"words"), file("empty", b"")];
        let packed = pack::pack(&files);
        assert!(packed.len() < 1000);
        assert_eq!(pack::unpack(&packed).unwrap(), files);
        for damaged in [&packed[..packed.len() - 4], &packed[1..], b""] {
            assert!(pack::unpack(damaged).is_err());
        }
        for name in ["../x", r"a\b", "C:x", ".hidden", ""] {
            assert!(pack::unpack(&pack::pack(&[file(name, b"x")])).is_err(), "{name}");
        }
    }
}
