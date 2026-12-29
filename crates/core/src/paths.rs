//! Private folders. Every path RunApart writes to or removes is derived and checked here.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::platform;

const DIR_TOKEN_LEN: usize = 10;

#[derive(Clone, Debug)]
pub struct DataRoot {
    root: PathBuf,
}

impl DataRoot {
    /// The per-user location. `RUNAPART_DATA_DIR` overrides it, for tests and portable trials.
    pub fn default_location() -> Result<Self> {
        let root = match std::env::var_os("RUNAPART_DATA_DIR") {
            Some(dir) if !dir.is_empty() => PathBuf::from(dir),
            _ => platform::local_data_dir()
                .ok_or_else(|| Error::invalid("This user account has no application data folder."))?
                .join("RunApart"),
        };
        Self::open(root)
    }

    pub fn open(root: PathBuf) -> Result<Self> {
        if !root.is_absolute() {
            return Err(Error::invalid("The RunApart data folder must be a full path."));
        }
        create_private(&root)?;
        // Canonical once, so later containment checks compare like with like.
        let root = canonical(&root)?;
        for sub in ["p", "run", "locks", "check"] {
            create_private(&root.join(sub))?;
        }
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn metadata_file(&self) -> PathBuf {
        self.root.join("profiles.json")
    }
    pub fn lock_file(&self, name: &str) -> PathBuf {
        self.root.join("locks").join(format!("{name}.lock"))
    }
    pub fn run_file(&self, token: &str) -> PathBuf {
        self.root.join("run").join(format!("{token}.json"))
    }

    /// Resolves a profile folder and refuses anything that is not a plain folder directly inside
    /// the managed area, including links placed there by something else.
    pub fn profile_dir(&self, token: &str) -> Result<PathBuf> {
        if !valid_token(token) {
            return Err(Error::blocked("The profile's folder name is not one RunApart created."));
        }
        let parent = self.root.join("p");
        let dir = parent.join(token);
        for path in [&parent, &dir] {
            match fs::symlink_metadata(path) {
                Ok(meta) if is_link(&meta) => {
                    return Err(Error::blocked(format!(
                        "{} is a link to another place. RunApart will not use it.",
                        path.display()
                    )));
                }
                Ok(meta) if !meta.is_dir() => {
                    return Err(Error::blocked(format!("{} is not a folder.", path.display())));
                }
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(Error::io(path)(e)),
            }
        }
        if dir.exists() && canonical(&dir)?.parent() != Some(canonical(&parent)?.as_path()) {
            return Err(Error::blocked("The profile's folder is outside RunApart's data folder."));
        }
        Ok(dir)
    }

    pub fn create_profile_dir(&self, token: &str) -> Result<PathBuf> {
        let dir = self.profile_dir(token)?;
        create_private(&dir)?;
        self.profile_dir(token)
    }

    pub fn check_dir(&self) -> Result<PathBuf> {
        let dir = self.root.join("check").join(new_token());
        create_private(&dir)?;
        Ok(dir)
    }

    /// Clears folders left behind by an interrupted check. Only touches its own temp area.
    pub fn sweep_checks(&self) {
        let base = self.root.join("check");
        let Ok(entries) = fs::read_dir(&base) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 3600));
            if old && name.to_str().is_some_and(valid_token) {
                let _ = remove_tree(&entry.path());
            }
        }
    }
}

pub fn new_token() -> String {
    // 50 random bits from the OS generator. Short, because some apps put sockets inside the
    // folder and macOS limits those paths to about 100 bytes.
    let bits = uuid::Uuid::new_v4().as_u128();
    const ALPHABET: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
    (0..DIR_TOKEN_LEN).map(|i| ALPHABET[(bits >> (i * 5)) as usize & 31] as char).collect()
}

pub fn valid_token(token: &str) -> bool {
    token.len() == DIR_TOKEN_LEN && token.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

pub fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}

pub fn create_private(dir: &Path) -> Result<()> {
    if let Ok(meta) = fs::symlink_metadata(dir)
        && is_link(&meta)
    {
        return Err(Error::blocked(format!("{} is a link to another place.", dir.display())));
    }
    fs::create_dir_all(dir).map_err(Error::io(dir))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(Error::io(dir))?;
    }
    Ok(())
}

/// `canonicalize` without the `\\?\` prefix that many Windows apps cannot handle.
pub fn canonical(path: &Path) -> Result<PathBuf> {
    let full = fs::canonicalize(path).map_err(Error::io(path))?;
    #[cfg(windows)]
    if let Some(plain) = full.to_str().and_then(|s| s.strip_prefix(r"\\?\"))
        && !plain.starts_with("UNC\\")
    {
        return Ok(PathBuf::from(plain));
    }
    Ok(full)
}

/// Total size without following links.
pub fn tree_size(dir: &Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(next) = stack.pop() {
        let Ok(entries) = fs::read_dir(&next) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if is_link(&meta) {
                continue;
            }
            if meta.is_dir() {
                stack.push(entry.path());
            } else {
                total += meta.len();
            }
        }
    }
    total
}

/// Removes a folder tree; links inside are removed, never followed (`std` guarantees this).
/// Retries briefly because closing browsers release files late on Windows.
pub fn remove_tree(dir: &Path) -> std::io::Result<()> {
    let mut last = Ok(());
    for _ in 0..20 {
        last = fs::remove_dir_all(dir);
        match &last {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(250)),
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root() -> (tempfile::TempDir, DataRoot) {
        let tmp = tempfile::tempdir().unwrap();
        let root = DataRoot::open(tmp.path().join("RunApart data ü")).unwrap();
        (tmp, root)
    }

    #[test]
    fn tokens_are_random_and_valid() {
        let tokens: std::collections::HashSet<_> = (0..2000).map(|_| new_token()).collect();
        assert_eq!(tokens.len(), 2000);
        assert!(tokens.iter().all(|t| valid_token(t)));
    }

    #[test]
    fn rejects_traversal() {
        let (_tmp, root) = temp_root();
        for bad in ["..", "../../etc", "/etc/passw", "abc", "abcdefghi/", "ABCDEFGHIJ", "a\\b\\c\\d\\e\\", ""] {
            assert!(root.profile_dir(bad).is_err(), "{bad}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_links_and_keeps_folder_private() {
        use std::os::unix::fs::PermissionsExt;
        let (tmp, root) = temp_root();
        let outside = tmp.path().join("outside");
        fs::create_dir(&outside).unwrap();
        let token = new_token();
        std::os::unix::fs::symlink(&outside, root.root().join("p").join(&token)).unwrap();
        assert!(root.profile_dir(&token).is_err());
        assert!(root.create_profile_dir(&token).is_err());
        assert_eq!(fs::metadata(root.root()).unwrap().permissions().mode() & 0o777, 0o700);
    }

    #[cfg(unix)]
    #[test]
    fn removing_never_follows_links() {
        let (tmp, root) = temp_root();
        let precious = tmp.path().join("precious");
        fs::create_dir(&precious).unwrap();
        fs::write(precious.join("keep.txt"), "keep").unwrap();
        let dir = root.create_profile_dir(&new_token()).unwrap();
        std::os::unix::fs::symlink(&precious, dir.join("link")).unwrap();
        fs::write(dir.join("data"), vec![0; 1000]).unwrap();
        assert_eq!(tree_size(&dir), 1000);
        remove_tree(&dir).unwrap();
        assert!(!dir.exists());
        assert!(precious.join("keep.txt").exists());
    }
}
