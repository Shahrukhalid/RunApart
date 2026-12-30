//! The signed file that tells RunApart about a new version, and the key it is signed with.
//! `update-key new <file>` is for the owner, on his own computer: the private half goes from that
//! file into the protected environment of the repository and nowhere else. See docs/UPDATES.md.

use std::fs;
use std::path::{Path, PathBuf};

use ed25519_dalek::SigningKey;
use runapart_update::keys::{self, Key};
use runapart_update::manifest::{CHANNEL, Envelope, FORMAT, Manifest, NAME, PRODUCT, Package};
use runapart_update::state;
use sha2::{Digest, Sha256};

use crate::{Result, version};

/// The first version that has an updater.
const FIRST: &str = "0.4.0";
/// Where the workflow puts the private half. Its name is the one in keys.txt.
const PRIVATE: &str = "RUNAPART_UPDATE_KEY";

pub fn key(what: &str, file: &str) -> Result<()> {
    match (what, file) {
        ("new", file) if !file.is_empty() => {
            let file = std::path::absolute(file)?;
            if file.starts_with(std::env::current_dir()?) {
                return Err("Choose a place outside this folder, so it can never be uploaded by mistake.".into());
            }
            let key = fresh()?;
            let name = format!("runapart-{}", state::now() / 86_400);
            private(&file, &format!("{name} {}\n", keys::text(&key.to_bytes())))?;
            println!("The private half is in {}. Nobody else may ever see it.", file.display());
            println!("This line is public and belongs in crates/update/keys.txt:\n\n{}", public(&name, &key));
            Ok(())
        }
        ("check", _) => {
            let (name, _) = from_environment()?;
            println!("The key {name} is one that RunApart trusts.");
            Ok(())
        }
        _ => Err("Choose one: update-key new <file>, or update-key check".into()),
    }
}

pub fn fresh() -> Result<SigningKey> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
    Ok(SigningKey::from_bytes(&bytes))
}

pub fn public(name: &str, key: &SigningKey) -> String {
    format!("{name} {}", keys::text(key.verifying_key().as_bytes()))
}

fn private(file: &Path, text: &str) -> Result<()> {
    use std::io::Write;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    Ok(options.open(file)?.write_all(text.as_bytes())?)
}

/// The key of the workflow, only if RunApart trusts it. A version nobody could update to is worse
/// than none.
fn from_environment() -> Result<(String, SigningKey)> {
    let text = std::env::var(PRIVATE).ok().filter(|t| !t.trim().is_empty());
    let text = text.ok_or_else(|| format!("{PRIVATE} is not set."))?;
    let (name, key) = text.trim().split_once(' ').ok_or("The key has no name.")?;
    let key = SigningKey::from_bytes(&keys::bytes(key.trim()).ok_or("That is not a key.")?);
    let same = |k: &Key| k.name == name && k.key == key.verifying_key();
    if !keys::ours().iter().any(same) {
        return Err(format!("{name} is not in crates/update/keys.txt.").into());
    }
    Ok((name.to_owned(), key))
}

/// Who signed what was packaged here, as the package jobs found it out on their own system.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Found {
    pub file: String,
    pub signer: String,
}

/// What an installed RunApart downloads, with system, processor and file.
pub fn packages(version: &str) -> [(&'static str, &'static str, String); 2] {
    [
        ("macos", "aarch64", format!("RunApart-{version}-macos-apple-silicon.dmg")),
        ("windows", "x86_64", format!("RunApart-{version}-windows-x64-setup.exe")),
    ]
}

pub fn package(os: &str, arch: &str, file: &Path, signer: Option<String>) -> Result<Package> {
    let bytes = fs::read(file)?;
    Ok(Package {
        os: os.into(),
        arch: arch.into(),
        name: file.file_name().ok_or("a file without a name")?.to_string_lossy().into_owned(),
        size: bytes.len() as u64,
        sha256: keys::text(&Sha256::digest(&bytes)),
        signer,
    })
}

pub fn manifest(version: &str, from: &str, notes: String, packages: Vec<Package>) -> Result<Manifest> {
    Ok(Manifest {
        format: FORMAT,
        product: PRODUCT.into(),
        channel: CHANNEL.into(),
        version: version.parse()?,
        published: state::now(),
        from: from.parse()?,
        notes,
        packages,
    })
}

/// Writes and signs the file for this version, and reads it back like RunApart will.
pub fn write(folder: &Path, notes: String) -> Result<PathBuf> {
    let (name, key) = from_environment()?;
    let version = version()?;
    let mut all = Vec::new();
    for (os, arch, file) in packages(&version) {
        all.push(package(os, arch, &folder.join(&file), Some(signer_of(folder, &file)?))?);
    }
    let manifest = manifest(&version, FIRST, notes, all)?;
    let bytes = serde_json::to_vec_pretty(&Envelope::sign(&manifest, &[(&name, &key)])?)?;
    if Envelope::open(&bytes, &keys::ours()).ok().as_ref() != Some(&manifest) {
        return Err("RunApart would not accept this file.".into());
    }
    let out = folder.join(NAME);
    fs::write(&out, bytes)?;
    Ok(out)
}

/// Fails for a package that no known developer has signed.
pub fn signer_of(folder: &Path, file: &str) -> Result<String> {
    let note = folder.join(format!("{file}.signer.json"));
    let none = || format!("{file} is not signed by a known developer.");
    let found: Found = serde_json::from_slice(&fs::read(note).map_err(|_| none())?)?;
    if found.file == file && !found.signer.is_empty() { Ok(found.signer) } else { Err(none().into()) }
}

/// On the system that can tell: who signed the package that was built here. Nothing is written for
/// one that is not signed.
pub fn note_signer() -> Result<()> {
    let version = version()?;
    let here = packages(&version).into_iter().find(|(os, ..)| *os == std::env::consts::OS);
    let (_, _, file) = here.ok_or("There is no package for this system.")?;
    let program = if cfg!(target_os = "macos") {
        PathBuf::from("dist/macos/RunApart.app")
    } else {
        Path::new("dist").join(&file)
    };
    match runapart_core::platform::signed_by(&program, runapart_update::install::IDENTIFIER) {
        Some(signer) => {
            println!("{file} is signed by {signer}.");
            let found = Found { file: file.clone(), signer };
            Ok(fs::write(Path::new("dist").join(format!("{file}.signer.json")), serde_json::to_vec(&found)?)?)
        }
        None => {
            println!("{file} is not signed by a known developer. It cannot be released.");
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_key_is_written_once_and_never_into_the_project() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("key.txt");
        let place = file.to_str().unwrap();
        key("new", place).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        let (name, secret) = text.trim().split_once(' ').unwrap();
        let secret = SigningKey::from_bytes(&keys::bytes(secret).unwrap());
        assert_eq!(keys::read(&public(name, &secret)).len(), 1);
        assert!(key("new", place).is_err(), "an old key is never overwritten");
        assert!(key("new", "key.txt").is_err() && !Path::new("key.txt").exists());
    }

    #[test]
    fn an_unsigned_package_is_never_announced() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(signer_of(tmp.path(), "a.dmg").is_err());
        for (note, good) in [
            (r#"{"file":"a.dmg","signer":"TEAM"}"#, true),
            (r#"{"file":"b.dmg","signer":"TEAM"}"#, false),
            (r#"{"file":"a.dmg","signer":""}"#, false),
        ] {
            fs::write(tmp.path().join("a.dmg.signer.json"), note).unwrap();
            assert_eq!(signer_of(tmp.path(), "a.dmg").is_ok(), good, "{note}");
        }
    }
}
