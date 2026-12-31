//! Private folders. Every path RunApart writes to or removes is derived and checked here.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::platform;

const DIR_TOKEN_LEN: usize = 10;

#[derive(Clone, Debug)]
pub struct DataRoot {
    root: PathBuf,
    /// Where new accounts get their folder.
    homes: PathBuf,
}

impl DataRoot {
    /// The per-user location. `RUNAPART_DATA_DIR` overrides it, for tests and portable trials.
    pub fn default_location() -> Result<Self> {
        if let Some(dir) = std::env::var_os("RUNAPART_DATA_DIR").filter(|d| !d.is_empty()) {
            return Self::open(PathBuf::from(dir));
        }
        let base = platform::local_data_dir()
            .ok_or_else(|| Error::invalid("This user account has no application data folder."))?;
        let mut data = Self::open(base.join("RunApart"))?;
        if let Some(short) = platform::short_data_dir() {
            create_private(&short)?;
            data.homes = canonical(&short)?;
        }
        Ok(data)
    }

    pub fn open(root: PathBuf) -> Result<Self> {
        if !root.is_absolute() {
            return Err(Error::invalid("The RunApart data folder must be a full path."));
        }
        create_private(&root)?;
        // Canonical once, so later containment checks compare like with like.
        let root = canonical(&root)?;
        for sub in ["p", "run", "locks", "bin", "icons"] {
            create_private(&root.join(sub))?;
        }
        Ok(Self { homes: root.join("p"), root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn metadata_file(&self) -> PathBuf {
        self.root.join("profiles.json")
    }
    pub fn backup_file(&self) -> PathBuf {
        self.root.join("profiles.json.bak")
    }
    pub fn lock_file(&self, name: &str) -> PathBuf {
        self.root.join("locks").join(format!("{name}.lock"))
    }
    /// The icon of an app: its picture, or the file that its shortcuts show.
    pub fn icon_file(&self, app: &str, kind: &str) -> PathBuf {
        self.root.join("icons").join(format!("{app}.{kind}"))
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
        // Accounts from before keep the folder they have.
        let before = self.root.join("p");
        let parent = if platform::exists(&before.join(token)) { before } else { self.homes.clone() };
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

    /// Where a removed copy passes through on its way out. Named after its folder, so a removal
    /// that was interrupted can be undone.
    pub fn holding_dir(&self, token: &str) -> Result<PathBuf> {
        if !valid_token(token) {
            return Err(Error::blocked("The profile's folder name is not one RunApart created."));
        }
        let dir = self.holding_place(token);
        create_private(&dir)?;
        Ok(dir)
    }
    pub fn holding_place(&self, token: &str) -> PathBuf {
        self.root.join("bin").join(token)
    }

    /// Whether a path lies in the area where copies have their folders.
    pub fn holds(&self, path: &Path) -> bool {
        [self.root.join("p"), self.homes.clone()].iter().any(|area| {
            if cfg!(windows) {
                let fold = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
                fold(path).starts_with(&format!("{}\\", fold(area)))
            } else {
                path.starts_with(area)
            }
        })
    }

    /// Whether there is a folder of a copy with something in it.
    pub fn has_copies(&self) -> bool {
        [self.root.join("p"), self.homes.clone()].iter().any(|area| {
            fs::read_dir(area).into_iter().flatten().flatten().any(|e| {
                e.file_name().to_str().is_some_and(valid_token)
                    && fs::read_dir(e.path()).is_ok_and(|mut inside| inside.next().is_some())
            })
        })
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

/// A link to a folder of the system, unless something is there already. Never goes through another
/// link on the way, so it always ends up where it is meant to.
pub fn make_link(target: &Path, link: &Path) -> Result<()> {
    if fs::symlink_metadata(link).is_ok() || !target.is_dir() {
        return Ok(());
    }
    if let Some(folder) = link.parent() {
        create_private(folder)?;
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).map_err(Error::io(link))?;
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
        let store = dir.join("h/Library/Keychains");
        make_link(&precious, &store).unwrap();
        make_link(tmp.path(), &store).unwrap();
        assert_eq!(fs::read_link(&store).unwrap(), precious, "what is there stays");
        assert_eq!(tree_size(&dir), 1000);
        remove_tree(&dir).unwrap();
        assert!(!dir.exists());
        assert!(precious.join("keep.txt").exists());
    }
}
