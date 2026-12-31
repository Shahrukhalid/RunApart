//! Builds what people download. `package macos` makes the app and its disk image, `package windows`
//! the program, the portable zip and the installer. Each on its own system.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::{Result, capture, run, version};

const RIGHTS: &str = "packaging/macos/entitlements.plist";
const PLIST: &str = include_str!("../../../packaging/macos/Info.plist");

/// `parts`: everything, or one of the two steps between which the Windows program can be signed.
pub fn package(system: &str, part: &str) -> Result<()> {
    match (system, part, std::env::consts::OS) {
        ("macos", "", "macos") => build(false),
        ("windows", "", "windows") => build(false),
        ("windows", "program", "windows") => windows_program(false),
        ("windows", "pack", "windows") => windows_pack(),
        ("macos" | "windows", "" | "program" | "pack", here) => {
            Err(format!("Packages for {system} are built on {system}. This is {here}.").into())
        }
        _ => Err("Say which: package macos, or package windows [program|pack]".into()),
    }
}

/// The same packages, but of a program that takes its updates from this computer. See smoke/update.rs.
/// They lie where the real ones would, so this is never run where those are built.
pub fn for_trial() -> Result<()> {
    if Path::new("dist").exists() {
        return Err("There are packages in dist already. A trial would replace them.".into());
    }
    build(true)
}

fn build(trial: bool) -> Result<()> {
    if cfg!(target_os = "macos") { macos(trial) } else { windows_program(trial).and_then(|()| windows_pack()) }
}

/// How the program is built. Only the release workflow names the channel, and only a program with a
/// channel ever looks for updates.
fn cargo(trial: bool) -> Vec<&'static str> {
    let mut words = vec!["build", "--release", "--locked", "-p", "runapart"];
    if trial {
        words.extend(["--features", "trial-updates"]);
    }
    words
}

/// What people download stays small. A new library that breaks this is looked at before it goes in.
const MOST: [(&str, u64); 4] =
    [(".dmg", 4_600_000), ("-setup.exe", 5_000_000), ("-portable.zip", 4_800_000), ("RunApart.exe", 9_000_000)];

fn is_small(file: &Path) -> Result<()> {
    let name = file.to_string_lossy();
    let size = fs::metadata(file)?.len();
    println!("{name}: {size} bytes");
    match MOST.iter().find(|(end, most)| name.ends_with(end) && size > *most) {
        Some((_, most)) => Err(format!("{name} has {size} bytes, more than {most}. See MOST in package.rs.").into()),
        None => Ok(()),
    }
}

/// The licences of everything inside, as one text.
fn papers(folder: &Path) -> Result<()> {
    fs::copy("LICENSE", folder.join("LICENSE.txt"))?;
    fs::write(folder.join("THIRD-PARTY.txt"), crate::notices::text()?)?;
    Ok(())
}

fn fresh(folder: &Path) -> Result<()> {
    if folder.exists() {
        fs::remove_dir_all(folder)?;
    }
    Ok(fs::create_dir_all(folder)?)
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

// ---- macOS ---------------------------------------------------------------------------------------

/// How the app is signed. Only with an identity from Apple does it open everywhere without a
/// question, and only once Apple has looked at it.
enum Signature {
    /// Good enough for this Mac, and after "Open Anyway" elsewhere.
    AdHoc,
    Developer(String),
}

/// The key for Apple's check. See docs/SIGNING.md.
struct Notary([String; 6]);

fn macos(trial: bool) -> Result<()> {
    let (version, label) = (version()?, if std::env::consts::ARCH == "aarch64" { "apple-silicon" } else { "intel" });
    run("cargo", cargo(trial), &[("MACOSX_DEPLOYMENT_TARGET", "12.0")])?;
    let out = Path::new("dist/macos");
    fresh(out)?;
    let app = out.join("RunApart.app");
    let (bin, resources) = (app.join("Contents/MacOS"), app.join("Contents/Resources"));
    fs::create_dir_all(&bin)?;
    fs::create_dir_all(&resources)?;
    // The second one is what a shortcut to a profile is made of.
    for name in ["runapart", "open-profile"] {
        fs::copy(Path::new("target/release").join(name), bin.join(name))?;
    }
    fs::copy("packaging/macos/RunApart.icns", resources.join("RunApart.icns"))?;
    papers(&resources)?;
    fs::write(app.join("Contents/Info.plist"), PLIST.replace("@VERSION@", &version))?;
    run("plutil", ["-lint".as_ref(), app.join("Contents/Info.plist").as_os_str()], &[])?;
    let built = capture("lipo", ["-archs".as_ref(), bin.join("runapart").as_os_str()])?;
    let wanted = if label == "intel" { "x86_64" } else { "arm64" };
    if built.trim() != wanted {
        return Err(format!("The program is for {}, not for {wanted}.", built.trim()).into());
    }

    let signature = env("SIGN_IDENTITY").map_or(Signature::AdHoc, Signature::Developer);
    let notary = match (env("NOTARY_KEY_FILE"), env("NOTARY_KEY_ID"), env("NOTARY_ISSUER")) {
        (Some(file), Some(id), Some(issuer)) => {
            Some(Notary(["--key".into(), file, "--key-id".into(), id, "--issuer".into(), issuer]))
        }
        (None, None, None) => None,
        _ => return Err("Apple's check needs NOTARY_KEY_FILE, NOTARY_KEY_ID and NOTARY_ISSUER, all three.".into()),
    };
    // From the inside out: a bundle vouches for what is in it.
    sign(&bin.join("open-profile"), &signature, true)?;
    sign(&app, &signature, true)?;
    run("codesign", ["--verify".as_ref(), "--strict".as_ref(), "--deep".as_ref(), app.as_os_str()], &[])?;
    if let Some(notary) = &notary {
        // The app carries its own ticket, so it also opens without a network after it was copied.
        let zip = out.join("notarize.zip");
        run("ditto", ["-c".as_ref(), "-k".as_ref(), "--keepParent".as_ref(), app.as_os_str(), zip.as_os_str()], &[])?;
        notarize(&zip, notary)?;
        fs::remove_file(&zip)?;
        run("xcrun", ["stapler".as_ref(), "staple".as_ref(), app.as_os_str()], &[])?;
    }

    let image = PathBuf::from(format!("dist/RunApart-{version}-macos-{label}.dmg"));
    disk_image(&app, &image)?;
    sign_image(&image, &signature)?;
    if let Some(notary) = &notary {
        notarize(&image, notary)?;
        run("xcrun", ["stapler".as_ref(), "staple".as_ref(), image.as_os_str()], &[])?;
        // What a Mac asks before it opens a download.
        let asks = |kind: &[&str], file: &Path| {
            let mut words: Vec<&std::ffi::OsStr> = vec!["--assess".as_ref(), "--type".as_ref()];
            words.extend(kind.iter().map(|k| std::ffi::OsStr::new(*k)));
            words.push(file.as_os_str());
            run("spctl", words, &[])
        };
        asks(&["execute"], &app)?;
        asks(&["open", "--context", "context:primary-signature"], &image)?;
    }
    let kind = match (&signature, &notary) {
        (Signature::AdHoc, _) => "signed for this Mac only, not by a known developer",
        (_, None) => "signed with a Developer ID, not checked by Apple",
        _ => "signed with a Developer ID and checked by Apple",
    };
    println!("{} ({kind})", image.display());
    is_small(&image)
}

fn sign(path: &Path, signature: &Signature, runtime: bool) -> Result<()> {
    let mut words: Vec<&std::ffi::OsStr> = vec!["--force".as_ref()];
    match signature {
        Signature::AdHoc => words.extend(["--sign".as_ref(), "-".as_ref()] as [&std::ffi::OsStr; 2]),
        Signature::Developer(identity) => {
            if runtime {
                words.extend(["--options".as_ref(), "runtime".as_ref()] as [&std::ffi::OsStr; 2]);
                words.extend(["--entitlements".as_ref(), RIGHTS.as_ref()] as [&std::ffi::OsStr; 2]);
            }
            words.extend(["--timestamp".as_ref(), "--sign".as_ref(), identity.as_ref()] as [&std::ffi::OsStr; 3]);
        }
    }
    words.push(path.as_os_str());
    run("codesign", words, &[])
}

fn sign_image(image: &Path, signature: &Signature) -> Result<()> {
    // Without a known developer a signature on the image says nothing.
    if matches!(signature, Signature::AdHoc) { Ok(()) } else { sign(image, signature, false) }
}

fn disk_image(app: &Path, image: &Path) -> Result<()> {
    let staging = Path::new("dist/macos/image");
    fresh(staging)?;
    run("ditto", [app.as_os_str(), staging.join("RunApart.app").as_os_str()], &[])?;
    #[cfg(unix)]
    std::os::unix::fs::symlink("/Applications", staging.join("Applications"))?;
    if image.exists() {
        fs::remove_file(image)?;
    }
    // It sometimes says "Resource busy" on shared machines. A little later it works.
    for attempt in 1.. {
        let words: [&std::ffi::OsStr; 9] = [
            "create".as_ref(),
            "-quiet".as_ref(),
            "-volname".as_ref(),
            "RunApart".as_ref(),
            "-srcfolder".as_ref(),
            staging.as_os_str(),
            "-format".as_ref(),
            "UDZO".as_ref(),
            image.as_os_str(),
        ];
        match run("hdiutil", words, &[]) {
            Ok(()) => break,
            Err(e) if attempt == 5 => return Err(e),
            Err(_) => std::thread::sleep(Duration::from_secs(attempt * 4)),
        }
    }
    fs::remove_dir_all(staging)?;
    Ok(())
}

/// Sends a file to Apple and waits. Apple's reasons are printed if it says no.
fn notarize(file: &Path, notary: &Notary) -> Result<()> {
    let access: Vec<&std::ffi::OsStr> = notary.0.iter().map(AsRef::as_ref).collect();
    let mut words: Vec<&std::ffi::OsStr> = vec!["notarytool".as_ref(), "submit".as_ref(), file.as_os_str()];
    words.extend(&access);
    words.extend(["--wait", "--timeout", "45m", "--output-format", "json"].map(std::ffi::OsStr::new));
    let answer = std::process::Command::new("xcrun").args(words).output()?;
    let answer: serde_json::Value = serde_json::from_slice(&answer.stdout).unwrap_or_default();
    if answer["status"] == "Accepted" {
        return Ok(());
    }
    if let Some(id) = answer["id"].as_str() {
        let mut words: Vec<&std::ffi::OsStr> = vec!["notarytool".as_ref(), "log".as_ref(), id.as_ref()];
        words.extend(&access);
        println!("{}", capture("xcrun", words).unwrap_or_default());
    }
    Err(format!("Apple did not accept {}: {answer}", file.display()).into())
}

// ---- Windows -------------------------------------------------------------------------------------

const PROGRAM: &str = "dist/windows/RunApart";
/// The C runtime is linked in, so nothing else has to be installed.
const STATIC: (&str, &str) = ("RUSTFLAGS", "-C target-feature=+crt-static");

fn windows_program(trial: bool) -> Result<()> {
    run("cargo", cargo(trial), &[STATIC])?;
    run("cargo", ["build", "--release", "--locked", "-p", "runapart-setup", "--bin", "uninstall"], &[STATIC])?;
    fresh(Path::new("dist"))?;
    let out = Path::new(PROGRAM);
    fs::create_dir_all(out)?;
    fs::copy("target/release/runapart.exe", out.join("RunApart.exe"))?;
    fs::copy("target/release/uninstall.exe", out.join("Uninstall.exe"))?;
    papers(out)
}

fn windows_pack() -> Result<()> {
    let version = version()?;
    let program = fs::canonicalize(PROGRAM)?;
    let zip = format!("dist/RunApart-{version}-windows-x64-portable.zip");
    // Nothing is installed from the zip, so there is nothing to uninstall.
    write_zip(Path::new(&zip), Path::new(PROGRAM), "RunApart", &["Uninstall.exe"])?;
    let payload = program.to_string_lossy().into_owned();
    let words = ["build", "--release", "--locked", "-p", "runapart-setup", "--bin", "setup"];
    run("cargo", words, &[STATIC, ("RUNAPART_PAYLOAD", &payload)])?;
    let setup = format!("dist/RunApart-{version}-windows-x64-setup.exe");
    fs::copy("target/release/setup.exe", &setup)?;
    [&zip, &setup].into_iter().try_for_each(|file| is_small(Path::new(file)))?;
    is_small(&program.join("RunApart.exe"))
}

fn write_zip(zip: &Path, folder: &Path, inside: &str, without: &[&str]) -> Result<()> {
    use std::io::Write;
    let mut out = zip::ZipWriter::new(fs::File::create(zip)?);
    let how = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut files: Vec<_> = fs::read_dir(folder)?.collect::<std::io::Result<_>>()?;
    files.sort_by_key(fs::DirEntry::file_name);
    for file in files {
        let name = file.file_name().to_string_lossy().into_owned();
        if !without.contains(&name.as_str()) {
            out.start_file(format!("{inside}/{name}"), how)?;
            out.write_all(&fs::read(file.path())?)?;
        }
    }
    out.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zip_has_one_folder_with_the_program() {
        let tmp = tempfile::tempdir().unwrap();
        let from = tmp.path().join("from");
        fs::create_dir(&from).unwrap();
        for name in ["RunApart.exe", "LICENSE.txt", "Uninstall.exe"] {
            fs::write(from.join(name), name).unwrap();
        }
        let path = tmp.path().join("x.zip");
        write_zip(&path, &from, "RunApart", &["Uninstall.exe"]).unwrap();
        let mut zip = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
        let names: Vec<String> =
            (0..zip.len()).map(|n| zip.by_index(n).unwrap().name().unwrap().into_owned()).collect();
        assert_eq!(names, ["RunApart/LICENSE.txt", "RunApart/RunApart.exe"]);
    }

    #[test]
    fn the_app_keeps_its_name_and_oldest_system() {
        for words in [
            "<key>CFBundleIdentifier</key><string>com.nexonictechnologies.runapart</string>",
            "<key>LSMinimumSystemVersion</key><string>12.0</string>",
            "<key>CFBundleShortVersionString</key><string>@VERSION@</string>",
        ] {
            assert!(PLIST.contains(words), "{words}");
        }
    }
    /// macOS only offers RunApart the kinds of links that are named here.
    #[test]
    fn the_app_names_every_kind_of_link() {
        let links = runapart_core::adapter::ADAPTERS.iter().flat_map(|a| a.links);
        for link in links {
            assert!(PLIST.contains(&format!("        <string>{link}</string>")), "{link}");
        }
    }
}
