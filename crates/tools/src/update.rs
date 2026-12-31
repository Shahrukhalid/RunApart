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
pub const FIRST: &str = "0.4.0";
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
    /// `None` as long as there is no certificate for this system.
    pub signer: Option<String>,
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
        all.push(package(os, arch, &folder.join(&file), signer_of(folder, &file)?)?);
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

/// What the package job found out. Fails when it did not say: "nobody signed it" has to be an answer
/// and never a guess.
pub fn signer_of(folder: &Path, file: &str) -> Result<Option<String>> {
    let note = folder.join(format!("{file}.signer.json"));
    let none = || format!("Nobody looked who signed {file}.");
    let found: Found = serde_json::from_slice(&fs::read(note).map_err(|_| none())?)?;
    let said = found.file == file && found.signer.as_ref().is_none_or(|s| !s.is_empty());
    if said { Ok(found.signer) } else { Err(none().into()) }
}

/// On the system that can tell: who signed the package that was built here. An unsigned one is fine
/// as long as there is no certificate. With one it is an error, so a failed signature is never
/// published as "not signed".
pub fn note_signer() -> Result<()> {
    let version = version()?;
    let here = packages(&version).into_iter().find(|(os, ..)| *os == std::env::consts::OS);
    let (_, _, file) = here.ok_or("There is no package for this system.")?;
    let program = if cfg!(target_os = "macos") {
        PathBuf::from("dist/macos/RunApart.app")
    } else {
        Path::new("dist").join(&file)
    };
    let signer = runapart_core::platform::signed_by(&program, runapart_update::install::IDENTIFIER);
    let wanted = if cfg!(target_os = "macos") { "SIGN_MAC" } else { "SIGN_WINDOWS" };
    let found = found(file, signer, std::env::var(wanted).is_ok_and(|v| v == "true"))?;
    match &found.signer {
        Some(signer) => println!("{} is signed by {signer}.", found.file),
        None => println!("{} is not signed by a known developer. There is no certificate yet.", found.file),
    }
    Ok(fs::write(Path::new("dist").join(format!("{}.signer.json", found.file)), serde_json::to_vec(&found)?)?)
}

fn found(file: String, signer: Option<String>, wanted: bool) -> Result<Found> {
    if wanted && signer.is_none() {
        return Err(format!("{file} should be signed, but it is not.").into());
    }
    Ok(Found { file, signer })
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
    fn who_signed_a_package_is_said_and_never_guessed() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(signer_of(tmp.path(), "a.dmg").is_err());
        for (note, said) in [
            (r#"{"file":"a.dmg","signer":"TEAM"}"#, Some(Some("TEAM"))),
            (r#"{"file":"a.dmg","signer":null}"#, Some(None)),
            (r#"{"file":"b.dmg","signer":"TEAM"}"#, None),
            (r#"{"file":"b.dmg","signer":null}"#, None),
            (r#"{"file":"a.dmg","signer":""}"#, None),
        ] {
            fs::write(tmp.path().join("a.dmg.signer.json"), note).unwrap();
            let answer = signer_of(tmp.path(), "a.dmg").ok();
            assert_eq!(answer.as_ref().map(Option::as_deref), said, "{note}");
        }
    }

    #[test]
    fn a_signature_that_failed_is_never_published_as_unsigned() {
        assert!(found("a.dmg".into(), None, true).is_err());
        assert_eq!(found("a.dmg".into(), None, false).unwrap().signer, None);
        assert_eq!(found("a.dmg".into(), Some("TEAM".into()), true).unwrap().signer.as_deref(), Some("TEAM"));
    }
}
