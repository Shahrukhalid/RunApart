//! The steps around a signature that a build machine needs. The certificate and its password come
//! from the workflow's secrets and are gone from the machine afterwards. See docs/SIGNING.md.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::{Result, capture, run};

fn temporary() -> Result<PathBuf> {
    Ok(std::env::var_os("RUNNER_TEMP").ok_or("Only for build machines: RUNNER_TEMP is not set.")?.into())
}

fn secret(name: &str) -> Result<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty()).ok_or_else(|| format!("{name} is not set.").into())
}

// ---- macOS: a keychain of its own for the certificate ----------------------------------------------

pub fn keychain(what: &str) -> Result<()> {
    let folder = temporary()?;
    let (keychain, certificate, key) =
        (folder.join("signing.keychain-db"), folder.join("certificate.p12"), folder.join("notary.p8"));
    match what {
        "add" => add(&keychain, &certificate, &key).inspect_err(|_| drop(fs::remove_file(&certificate))),
        "remove" => {
            // Also after a failure halfway, so nothing here has to be there.
            let _ = Command::new("security").arg("delete-keychain").arg(&keychain).stderr(Stdio::null()).status();
            for file in [certificate, key] {
                let _ = fs::remove_file(file);
            }
            Ok(())
        }
        _ => Err("Choose one: keychain add, keychain remove".into()),
    }
}

fn add(keychain: &Path, certificate: &Path, key: &Path) -> Result<()> {
    let (packed, password) = (secret("MACOS_CERTIFICATE")?, secret("MACOS_CERTIFICATE_PASSWORD")?);
    let lock = capture("uuidgen", [] as [&str; 0])?.trim().to_owned();
    private(certificate, &unpack(&packed)?)?;
    let chain = keychain.as_os_str();
    // The arguments hold secrets, so a failure only names the step.
    let step = |name: &str, words: &[&OsStr]| -> Result<()> {
        let done = Command::new("security").arg(name).args(words).stdout(Stdio::null()).status()?;
        if done.success() { Ok(()) } else { Err(format!("security {name} failed.").into()) }
    };
    let (lock, password) = (OsStr::new(&lock), OsStr::new(&password));
    let o = OsStr::new;
    step("create-keychain", &[o("-p"), lock, chain])?;
    step("set-keychain-settings", &[o("-lut"), o("7200"), chain])?;
    step("unlock-keychain", &[o("-p"), lock, chain])?;
    let codesign = o("/usr/bin/codesign");
    step("import", &[certificate.as_os_str(), o("-k"), chain, o("-P"), password, o("-T"), codesign])?;
    fs::remove_file(certificate)?;
    // Without this, codesign would open a window and wait for an answer.
    step("set-key-partition-list", &[o("-S"), o("apple-tool:,apple:"), o("-s"), o("-k"), lock, chain])?;
    let others = capture("security", ["list-keychains", "-d", "user"])?;
    let others: Vec<&str> = others.lines().map(|l| l.trim().trim_matches('"')).filter(|l| !l.is_empty()).collect();
    let mut list = vec![o("-d"), o("user"), o("-s"), chain];
    list.extend(others.iter().map(|l| OsStr::new(*l)));
    step("list-keychains", &list)?;
    let found = capture("security", [o("find-identity"), o("-p"), o("codesigning"), chain])?;
    let identity = identity(&found)
        .ok_or("The certificate is not a \"Developer ID Application\" one, or its private key is missing.")?;
    remember("SIGN_IDENTITY", &identity)?;
    if let Ok(packed) = secret("NOTARY_KEY") {
        private(key, &unpack(&packed)?)?;
        remember("NOTARY_KEY_FILE", &key.to_string_lossy())?;
    }
    println!("The signing certificate is ready.");
    Ok(())
}

/// The number of the first certificate for apps outside Apple's store.
fn identity(list: &str) -> Option<String> {
    let line = list.lines().find(|l| l.contains("\"Developer ID Application: "))?;
    line.split_whitespace().find(|w| w.len() == 40 && w.bytes().all(|b| b.is_ascii_hexdigit())).map(str::to_owned)
}

/// Only this user may read it.
fn private(file: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    Ok(options.open(file)?.write_all(bytes)?)
}

fn remember(name: &str, value: &str) -> Result<()> {
    use std::io::Write;
    let file = std::env::var_os("GITHUB_ENV").ok_or("Only for build machines: GITHUB_ENV is not set.")?;
    writeln!(fs::OpenOptions::new().append(true).create(true).open(file)?, "{name}={value}")?;
    Ok(())
}

/// Base64, with line breaks or without.
fn unpack(text: &str) -> Result<Vec<u8>> {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::with_capacity(text.len() * 3 / 4);
    let (mut held, mut bits) = (0_u32, 0);
    for letter in text.bytes().filter(|b| !b.is_ascii_whitespace() && *b != b'=') {
        let value = LETTERS.iter().position(|l| *l == letter).ok_or("The secret is not valid base64.")?;
        held = held << 6 | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    Ok(bytes)
}

// ---- Windows: files that go to the signing service and come back ---------------------------------------

/// `prepare` copies what is to be signed into a folder of its own, `collect` checks what came back
/// and puts it in place.
pub fn signed(what: &str) -> Result<()> {
    let (folder, unsigned) = (PathBuf::from(secret("FOLDER")?), temporary()?.join("unsigned"));
    match what {
        "prepare" => {
            if unsigned.exists() {
                fs::remove_dir_all(&unsigned)?;
            }
            fs::create_dir_all(&unsigned)?;
            let end = secret("FILES")?;
            let mut count = 0;
            for file in fs::read_dir(&folder)?.collect::<std::io::Result<Vec<_>>>()? {
                if file.path().is_file() && file.file_name().to_string_lossy().ends_with(&end) {
                    fs::copy(file.path(), unsigned.join(file.file_name()))?;
                    count += 1;
                }
            }
            if count == 0 { Err(format!("Nothing to sign: *{end} in {}", folder.display()).into()) } else { Ok(()) }
        }
        "collect" => {
            let (name, policy) = (secret("NAME")?, secret("POLICY")?);
            for file in fs::read_dir(&unsigned)?.collect::<std::io::Result<Vec<_>>>()? {
                let signed = temporary()?.join(format!("signed-{name}")).join(file.file_name());
                if !signed.is_file() {
                    return Err(format!("No signed {} came back.", file.file_name().to_string_lossy()).into());
                }
                // Windows does not trust the test certificate, so there only a changed file is asked for.
                if policy.starts_with("test") {
                    if fs::read(&signed)? == fs::read(file.path())? {
                        return Err(format!("{} came back unsigned.", signed.display()).into());
                    }
                } else {
                    trusted(&signed)?;
                }
                fs::copy(&signed, folder.join(file.file_name()))?;
                println!("Signed: {}", file.file_name().to_string_lossy());
            }
            Ok(())
        }
        _ => Err("Choose one: signed prepare, signed collect".into()),
    }
}

/// The same check that Windows makes before it opens a download, by the tool of its SDK.
fn trusted(file: &Path) -> Result<()> {
    run(signtool()?, ["verify".as_ref(), "/pa".as_ref(), file.as_os_str()], &[])
}

fn signtool() -> Result<PathBuf> {
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut tools: Vec<PathBuf> =
        fs::read_dir(kits)?.flatten().map(|d| d.path().join(r"x64\signtool.exe")).filter(|p| p.is_file()).collect();
    tools.sort();
    tools.pop().ok_or_else(|| "The Windows SDK has no signtool.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_unpacked_like_everywhere() {
        assert_eq!(unpack("UnVuQXBhcnQ=\n").unwrap(), b"RunApart");
        assert_eq!(unpack("AAEC\r\n/v8=").unwrap(), [0, 1, 2, 254, 255]);
        assert!(unpack("not base64!").is_err());
    }

    #[test]
    fn only_a_certificate_for_downloads_counts() {
        let list = "  1) 0123456789ABCDEF0123456789ABCDEF01234567 \"Apple Development: Someone (AAA)\"\n  2) ABCDEF0123456789ABCDEF0123456789ABCDEF01 \"Developer ID Application: Someone (BBB)\"\n     2 valid identities found\n";
        assert_eq!(identity(list).unwrap(), "ABCDEF0123456789ABCDEF0123456789ABCDEF01");
        assert_eq!(identity("  0 valid identities found"), None);
    }
}
