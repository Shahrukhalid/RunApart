//! Changing the installed files as one step: afterwards all of them are new, or all are as before.

use std::fs;
use std::path::{Path, PathBuf};

use crate::Result;
use crate::pack::File;

pub const PROGRAM: &str = "RunApart.exe";
pub const UNINSTALL: &str = "Uninstall.exe";
/// Everything that any version put into its folder. Only these are ever removed.
pub const OURS: [&str; 8] = [
    PROGRAM,
    UNINSTALL,
    "LICENSE.txt",
    "THIRD-PARTY.txt",
    // From the installer before 0.4, and from versions before 0.3.
    "unins000.exe",
    "unins000.dat",
    "unins000.msg",
    "runapart-cli.exe",
];
const NEW: &str = "new";
const OLD: &str = "old";

fn with(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(end);
    name.into()
}

fn failed(path: &Path) -> impl FnOnce(std::io::Error) -> String {
    let path = path.display().to_string();
    move |e| format!("{path}: {e}")
}

/// Puts the files into the folder. A program that is running can be renamed on Windows but not
/// overwritten, so the old ones are moved aside first and deleted at the end.
pub fn install(folder: &Path, files: &[File]) -> Result<()> {
    fs::create_dir_all(folder).map_err(failed(folder))?;
    tidy(folder);
    let places: Vec<PathBuf> = files.iter().map(|f| folder.join(&f.name)).collect();
    let written = places.iter().zip(files).try_for_each(|(place, file)| {
        let new = with(place, NEW);
        fs::write(&new, &file.bytes).map_err(failed(&new))
    });
    if let Err(e) = written {
        places.iter().for_each(|p| drop(fs::remove_file(with(p, NEW))));
        return Err(e);
    }
    // Noted as it happens, because what lies around may be from another time.
    let (mut aside, mut placed) = (Vec::new(), Vec::new());
    let moved = places.iter().try_for_each(|place| {
        if place.exists() {
            fs::rename(place, with(place, OLD)).map_err(failed(place))?;
            aside.push(place);
        }
        fs::rename(with(place, NEW), place).map_err(failed(place))?;
        placed.push(place);
        Ok(())
    });
    if let Err(e) = moved {
        placed.iter().for_each(|p| drop(fs::remove_file(p)));
        aside.iter().for_each(|p| drop(fs::rename(with(p, OLD), p)));
        places.iter().for_each(|p| drop(fs::remove_file(with(p, NEW))));
        return Err(e);
    }
    let kept: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
    for name in OURS.iter().filter(|name| !kept.contains(name)) {
        let _ = fs::remove_file(folder.join(name));
    }
    tidy(folder);
    Ok(())
}

/// What an earlier change could not delete, because it was still running then.
fn tidy(folder: &Path) {
    for name in OURS {
        for end in [OLD, NEW] {
            let _ = fs::remove_file(with(&folder.join(name), end));
        }
    }
}

/// Removes RunApart's own files, and the folder if nothing else is in it.
pub fn remove(folder: &Path) -> Result<()> {
    tidy(folder);
    let mut trouble = None;
    for path in OURS.map(|name| folder.join(name)).iter().filter(|p| p.exists()) {
        if let Err(e) = fs::remove_file(path) {
            trouble = trouble.or(Some(failed(path)(e)));
        }
    }
    let _ = fs::remove_dir(folder);
    trouble.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, text: &str) -> File {
        File { name: name.into(), bytes: text.into() }
    }
    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> =
            fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    #[test]
    fn an_upgrade_replaces_ours_and_leaves_the_rest() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("Program ü");
        install(&folder, &[file(PROGRAM, "1"), file("LICENSE.txt", "1")]).unwrap();
        for name in ["unins000.exe", "unins000.dat", "runapart-cli.exe", "my notes.txt"] {
            fs::write(folder.join(name), "before").unwrap();
        }
        install(&folder, &[file(PROGRAM, "2"), file(UNINSTALL, "2")]).unwrap();
        assert_eq!(names(&folder), [PROGRAM, UNINSTALL, "my notes.txt"]);
        assert_eq!(fs::read_to_string(folder.join(PROGRAM)).unwrap(), "2");
        remove(&folder).unwrap();
        assert_eq!(names(&folder), ["my notes.txt"], "only what is ours goes");
        fs::remove_file(folder.join("my notes.txt")).unwrap();
        remove(&folder).unwrap();
        assert!(!folder.exists());
    }

    /// One file cannot be replaced: then none is.
    #[test]
    fn a_failure_leaves_the_version_before() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path();
        install(folder, &[file("LICENSE.txt", "1"), file(PROGRAM, "1")]).unwrap();
        // Something that cannot be moved out of the way stands where the old program would go.
        fs::create_dir_all(with(&folder.join(PROGRAM), OLD).join("x")).unwrap();
        let new = [file("LICENSE.txt", "2"), file(PROGRAM, "2"), file(UNINSTALL, "2")];
        assert!(install(folder, &new).is_err());
        assert_eq!(fs::read_to_string(folder.join("LICENSE.txt")).unwrap(), "1");
        assert_eq!(fs::read_to_string(folder.join(PROGRAM)).unwrap(), "1");
        assert!(!folder.join(UNINSTALL).exists());
        assert!(!names(folder).iter().any(|n| n.ends_with(".new")));
    }
}
