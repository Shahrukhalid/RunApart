//! What a release is made of. `release new` says whether this version still has to be released,
//! `release publish` makes it. The second runs only in the workflow, after every check.

use std::fs;
use std::path::Path;

use runapart_update::Version;
use sha2::{Digest, Sha256};

use crate::{Result, capture, run, version};

pub fn release(what: &str) -> Result<()> {
    match what {
        "new" => is_new(),
        "notes" => version().and_then(|v| notes(&v)).map(|n| println!("{n}")),
        "publish" => publish(),
        _ => Err("Choose one: release new, release notes, release publish".into()),
    }
}

/// Tells the workflow the tag of this version, and whether it is to be released now: only on the
/// main branch, only when there is no such release yet, and only when everything is there that a
/// release needs. What is missing is said, and nothing is published.
fn is_new() -> Result<()> {
    let tag = format!("v{}", version()?);
    let main = std::env::var("GITHUB_REF").is_ok_and(|r| r == "refs/heads/main")
        && std::env::var("GITHUB_EVENT_NAME").is_ok_and(|e| e == "push");
    let new = main && !exists(&tag)?;
    let missing = missing(|name| match name {
        "TRIED" => std::env::var("TRIED_VERSION").is_ok_and(|v| is_tried(&v, tag.trim_start_matches('v'))),
        name => std::env::var(name).is_ok_and(|v| v == "true"),
    });
    if new && !missing.is_empty() {
        println!("::notice title={tag} is held back::Still missing: {}. See docs/RELEASING.md.", missing.join(", "));
    }
    tell("tag", &tag)?;
    tell("new", if new && missing.is_empty() { "yes" } else { "no" })
}

/// Whether the owner tried this version with real accounts, or one before it that already had the
/// window and the profiles of today.
fn is_tried(tried: &str, version: &str) -> bool {
    let read = |v: &str| v.trim().parse::<Version>().ok();
    let (tried, version, first) = (read(tried), read(version), read(crate::update::FIRST));
    tried.is_some() && first <= tried && tried <= version
}

/// What a release needs and this repository does not have yet.
fn missing(there: impl Fn(&str) -> bool) -> Vec<&'static str> {
    let mut missing = Vec::new();
    if !there("TRIED") {
        missing.push("the trial with real accounts, confirmed by the owner");
    }
    // Without a certificate the packages are not signed. With half of what Apple wants they would be
    // signed and still be blocked.
    match (there("CAN_SIGN_MAC"), there("CAN_NOTARIZE")) {
        (true, false) => missing.push("the key for Apple's check"),
        (false, true) => missing.push("the Apple certificate"),
        _ => {}
    }
    if runapart_update::keys::ours().is_empty() {
        missing.push("a key for updates");
    }
    missing
}

/// Not being able to look is an error. It never counts as "there is none".
fn exists(tag: &str) -> Result<bool> {
    let releases = capture("gh", ["release", "list", "--limit", "200", "--json", "tagName"])?;
    let releases: serde_json::Value = serde_json::from_str(&releases)?;
    Ok(releases.as_array().ok_or("No list of releases")?.iter().any(|r| r["tagName"] == tag))
}

fn tell(name: &str, value: &str) -> Result<()> {
    use std::io::Write;
    println!("{name}={value}");
    if let Some(file) = std::env::var_os("GITHUB_OUTPUT") {
        writeln!(fs::OpenOptions::new().append(true).create(true).open(file)?, "{name}={value}")?;
    }
    Ok(())
}

/// The part of the change log about one version.
fn notes(version: &str) -> Result<String> {
    let log = fs::read_to_string("CHANGELOG.md")?;
    part_of(&log, version).ok_or_else(|| format!("CHANGELOG.md says nothing about {version}.").into())
}

fn part_of(log: &str, version: &str) -> Option<String> {
    let named = |line: &str| {
        line.strip_prefix("## ")
            .and_then(|l| l.strip_prefix(version))
            .is_some_and(|l| l.is_empty() || l.starts_with(' '))
    };
    let part: Vec<&str> = log.lines().skip_while(|l| !named(l)).skip(1).take_while(|l| !l.starts_with("## ")).collect();
    let part = part.join("\n").trim().to_owned();
    (!part.is_empty()).then_some(part)
}

/// One line per file, as `sha256sum` writes and reads them.
pub fn sums(files: &[std::path::PathBuf]) -> Result<String> {
    let mut lines = String::new();
    for file in files {
        let sum: String = Sha256::digest(fs::read(file)?).iter().map(|b| format!("{b:02x}")).collect();
        let name = file.file_name().ok_or("A file without a name")?.to_string_lossy();
        lines.push_str(&format!("{sum}  {name}\n"));
    }
    Ok(lines)
}

/// Every download that people expect, and none more than once.
fn downloads(folder: &Path, version: &str) -> Result<Vec<std::path::PathBuf>> {
    let names = [
        format!("RunApart-{version}-macos-apple-silicon.dmg"),
        format!("RunApart-{version}-windows-x64-setup.exe"),
        format!("RunApart-{version}-windows-x64-portable.zip"),
    ];
    let files: Vec<_> = names.iter().map(|n| folder.join(n)).collect();
    match files.iter().find(|f| fs::metadata(f).map_or(0, |m| m.len()) < 1_000_000) {
        Some(missing) => Err(format!("{} is missing or far too small.", missing.display()).into()),
        None => Ok(files),
    }
}

/// The same files under names without a version, so a link to the newest download never breaks.
fn steady_name(file: &str, version: &str) -> String {
    file.replace(&format!("-{version}"), "")
}

fn publish() -> Result<()> {
    if std::env::var("GITHUB_REF").as_deref() != Ok("refs/heads/main") {
        return Err("Releases are only made by the workflow on the main branch.".into());
    }
    let version = version()?;
    let tag = format!("v{version}");
    if exists(&tag)? {
        return Err(format!("{tag} is there already. A release is never replaced.").into());
    }
    let folder = Path::new("files");
    let mut files = downloads(folder, &version)?;
    for file in files.clone() {
        let name = file.file_name().ok_or("A file without a name")?.to_string_lossy().into_owned();
        let steady = folder.join(steady_name(&name, &version));
        fs::copy(&file, &steady)?;
        files.push(steady);
    }
    // Signed, with the packages it names, and accepted by this very version. Fails for a package that
    // no known developer signed.
    files.push(crate::update::write(folder, notes(&version)?)?);
    let list = folder.join("SHA256SUMS.txt");
    fs::write(&list, sums(&files)?)?;
    print!("{}", fs::read_to_string(&list)?);
    files.push(list);
    fs::write("notes.md", notes(&version)?)?;
    let commit = std::env::var("GITHUB_SHA")?;
    let mut words: Vec<String> = vec!["release".into(), "create".into(), tag.clone()];
    words.extend(files.iter().map(|f| f.display().to_string()));
    words.extend(["--target".into(), commit, "--title".into(), format!("RunApart {tag}")]);
    words.extend(["--notes-file".into(), "notes.md".into()]);
    run("gh", words, &[])
}

/// Everything about a release that can be known before it is made.
pub fn check() -> Result<()> {
    let version = version()?;
    notes(&version)?;
    println!("The change log tells about {version}.");
    let lock = fs::read_to_string("Cargo.lock")?;
    if !lock.contains(&format!("name = \"runapart\"\nversion = \"{version}\"")) {
        return Err("Cargo.lock belongs to another version.".into());
    }
    let readme = fs::read_to_string("README.md")?;
    for name in ["RunApart-macos-apple-silicon.dmg", "RunApart-windows-x64-setup.exe"] {
        if !readme.contains(&format!("releases/latest/download/{name}")) {
            return Err(format!("The README does not link to {name}.").into());
        }
    }
    println!("The README links to the newest downloads.");
    if Path::new("dist").is_dir() {
        for file in fs::read_dir("dist")?.collect::<std::io::Result<Vec<_>>>()?.iter().filter(|f| f.path().is_file()) {
            if file.file_name().to_string_lossy().starts_with("RunApart-") {
                print!("{}", sums(&[file.path()])?);
            }
        }
    }
    crate::inventory::check()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_those_of_one_version() {
        let log = "# Changes\n\n## 0.4.0 (2027-01-02)\n\nNew.\n\n- One\n\n## 0.4.0-rc\n\nNo.\n\n## 0.3.1\n\nOld.\n";
        assert_eq!(part_of(log, "0.4.0").unwrap(), "New.\n\n- One");
        assert_eq!(part_of(log, "0.3.1").unwrap(), "Old.");
        assert_eq!(part_of(log, "0.4"), None);
        assert_eq!(part_of("## 1.0.0\n\n## 0.9", "1.0.0"), None, "nothing said is an error too");
    }

    #[test]
    fn a_release_waits_for_everything() {
        let all = missing(|_| true);
        assert_eq!(all.is_empty(), !runapart_update::keys::ours().is_empty());
        for name in ["CAN_SIGN_MAC", "CAN_NOTARIZE", "TRIED"] {
            assert_eq!(missing(|n| n != name).len(), all.len() + 1, "{name}");
        }
        assert_eq!(missing(|n| n == "TRIED"), all, "certificates can come later");
        assert_eq!(missing(|_| false).len(), all.len() + 1, "the trial cannot");
    }

    #[test]
    fn a_trial_counts_for_this_version_and_the_later_ones() {
        for (tried, version, good) in [
            ("0.4.0", "0.4.0", true),
            ("0.4.0", "0.4.1", true),
            ("0.4.0", "0.10.0", true),
            ("0.5.0", "0.4.1", false),
            ("0.3.1", "0.4.0", false),
            ("", "0.4.0", false),
            ("yes", "0.4.0", false),
        ] {
            assert_eq!(is_tried(tried, version), good, "{tried} for {version}");
        }
    }

    #[test]
    fn sums_are_what_the_usual_tool_writes() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("a b.txt");
        fs::write(&file, "abc").unwrap();
        let known = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  a b.txt\n";
        assert_eq!(sums(&[file]).unwrap(), known);
    }

    #[test]
    fn downloads_have_a_name_that_stays() {
        assert_eq!(steady_name("RunApart-0.4.0-windows-x64-setup.exe", "0.4.0"), "RunApart-windows-x64-setup.exe");
        assert_eq!(steady_name("RunApart-0.4.0-macos-apple-silicon.dmg", "0.4.0"), "RunApart-macos-apple-silicon.dmg");
        let tmp = tempfile::tempdir().unwrap();
        assert!(downloads(tmp.path(), "0.4.0").is_err(), "a release without its files is not made");
    }
}
