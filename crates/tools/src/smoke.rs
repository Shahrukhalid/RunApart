//! Starts what was packaged, the way somebody would who has just downloaded it, and looks whether
//! its window really shows something. `smoke` tries the packages, `smoke install` the Windows
//! installer with everything it changes. All data is made up and lies in a folder of its own.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use crate::{Result, run, version};

mod update;

/// A list as each earlier version wrote it, with two profiles that have to be there afterwards.
const LISTS: [(&str, &str); 3] = [
    ("1", include_str!("lists/schema-1.json")),
    ("2", include_str!("lists/schema-2.json")),
    ("3", include_str!("lists/schema-3.json")),
];

pub fn smoke(what: &str) -> Result<()> {
    let folder = std::env::temp_dir().join(format!("runapart smoke ü {}", std::process::id()));
    fs::create_dir_all(&folder)?;
    let result = match what {
        "" => packages(&folder),
        "update" => update::try_out(&folder),
        #[cfg(windows)]
        "install" => install::try_out(&folder),
        _ => Err("Choose one: smoke, smoke update, or smoke install on Windows".into()),
    };
    // Only this folder, which was made above.
    let _ = fs::remove_dir_all(&folder);
    result
}

fn packages(folder: &Path) -> Result<()> {
    try_program(&unpacked(folder)?, folder)
}

/// The program, taken out of what people download.
fn unpacked(folder: &Path) -> Result<PathBuf> {
    let version = version()?;
    if cfg!(target_os = "macos") {
        let label = if std::env::consts::ARCH == "aarch64" { "apple-silicon" } else { "intel" };
        from_image(&PathBuf::from(format!("dist/RunApart-{version}-macos-{label}.dmg")), folder)
    } else {
        from_zip(&PathBuf::from(format!("dist/RunApart-{version}-windows-x64-portable.zip")), folder)
    }
}

/// Copied out of the disk image into a folder, as people do.
fn from_image(image: &Path, folder: &Path) -> Result<PathBuf> {
    let (mount, applications) = (folder.join("image"), folder.join("Applications"));
    fs::create_dir_all(&applications)?;
    let words = ["attach".as_ref(), "-quiet".as_ref(), "-nobrowse".as_ref(), "-readonly".as_ref()];
    let place: [&std::ffi::OsStr; 3] = ["-mountpoint".as_ref(), mount.as_os_str(), image.as_os_str()];
    run("hdiutil", words.into_iter().chain(place), &[])?;
    let app = applications.join("RunApart.app");
    let copied = run("ditto", [mount.join("RunApart.app").as_os_str(), app.as_os_str()], &[]);
    let link = fs::read_link(mount.join("Applications"));
    run("hdiutil", ["detach".as_ref(), "-quiet".as_ref(), mount.as_os_str()], &[])?;
    copied?;
    if link? != Path::new("/Applications") {
        return Err("The disk image has no link to Applications.".into());
    }
    run("codesign", ["--verify".as_ref(), "--strict".as_ref(), "--deep".as_ref(), app.as_os_str()], &[])?;
    for file in ["Contents/Resources/LICENSE.txt", "Contents/Resources/THIRD-PARTY.txt", "Contents/MacOS/open-profile"]
    {
        if !app.join(file).is_file() {
            return Err(format!("The app has no {file}.").into());
        }
    }
    Ok(app.join("Contents/MacOS/runapart"))
}

fn from_zip(zip: &Path, folder: &Path) -> Result<PathBuf> {
    let mut zip = zip::ZipArchive::new(fs::File::open(zip)?)?;
    zip.extract(folder)?;
    let program = folder.join("RunApart");
    for file in ["LICENSE.txt", "THIRD-PARTY.txt"] {
        if !program.join(file).is_file() {
            return Err(format!("The zip has no {file}.").into());
        }
    }
    Ok(program.join("RunApart.exe"))
}

/// A first start, a start with the list of each earlier version, and one that is left open.
fn try_program(program: &Path, folder: &Path) -> Result<()> {
    fs::create_dir_all("dist")?;
    let data = folder.join("first data");
    let took = look(program, &data, "first")?;
    println!("First start: its window showed something after {took:.1?}.");
    for (schema, list) in LISTS {
        let data = folder.join(format!("data {schema}"));
        fs::create_dir_all(data.join("p"))?;
        fs::write(data.join("profiles.json"), list)?;
        look(program, &data, &format!("upgrade-{schema}"))?;
        // Only looking at a list changes nothing in it.
        if fs::read_to_string(data.join("profiles.json"))? != list {
            return Err(format!("The list of version {schema} was changed by a mere start.").into());
        }
        println!("Started with a list of format {schema}, which is unchanged.");
    }
    stay_open(program, &folder.join("open data"))?;
    #[cfg(target_os = "macos")]
    on_the_screen(program, &folder.join("screen data"))?;
    Ok(())
}

fn start(program: &Path, data: &Path) -> Command {
    let mut command = Command::new(program);
    command.env("RUNAPART_DATA_DIR", data);
    command
}

/// The program takes a picture of its own window, as the graphics card drew it, and closes.
fn look(program: &Path, data: &Path, name: &str) -> Result<Duration> {
    let picture = PathBuf::from(format!("dist/smoke-{name}.png"));
    let _ = fs::remove_file(&picture);
    let begin = Instant::now();
    let mut child = start(program, data).arg("--picture").arg(std::path::absolute(&picture)?).spawn()?;
    let code = wait(&mut child, Duration::from_secs(90))?;
    if code != Some(0) {
        return Err(format!("{name}: the program ended with {code:?}.").into());
    }
    judge(&picture).map_err(|e| format!("{name}: {e}"))?;
    Ok(begin.elapsed())
}

/// A window with words and buttons has many different colours. A black, white or empty one has not.
fn judge(picture: &Path) -> Result<()> {
    let mut reader = png::Decoder::new(std::io::BufReader::new(fs::File::open(picture)?)).read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("The picture is too large.")?];
    let info = reader.next_frame(&mut pixels)?;
    let colours: std::collections::HashSet<&[u8]> = pixels[..info.buffer_size()].chunks(4).collect();
    if info.width < 800 || info.height < 500 {
        return Err(format!("The window is only {} by {} dots.", info.width, info.height).into());
    }
    if colours.len() < 150 {
        return Err(format!("There is nothing in the window: only {} colours.", colours.len()).into());
    }
    Ok(())
}

/// What a person sees, with glass. The program's own picture only holds what it draws, not what the
/// system puts over it. Glass is off on build machines, so it is switched on there first.
#[cfg(target_os = "macos")]
fn on_the_screen(program: &Path, data: &Path) -> Result<()> {
    if std::env::var_os("CI").is_none() {
        println!("Not tried: the look on the screen. That changes a setting, so only build machines do it.");
        return Ok(());
    }
    let setting = ["write", "com.apple.universalaccess", "reduceTransparency", "-bool", "false"];
    run("sudo", ["defaults"].iter().chain(&setting), &[])?;
    run("defaults", setting, &[])?;
    fs::create_dir_all(data)?;
    // Without profiles there is a dark main button in any case, whether apps are installed or not.
    let list = r#"{"schema":3,"profiles":[],"set_aside":[],"settings":{"theme":"light"},"retired":[]}"#;
    fs::write(data.join("profiles.json"), list)?;
    let mut child = start(program, data).spawn()?;
    std::thread::sleep(Duration::from_secs(10));
    let picture = Path::new("dist/smoke-screen.png");
    let taken = run("screencapture", ["-x".as_ref(), picture.as_os_str()], &[]);
    child.kill()?;
    child.wait()?;
    taken?;
    let dots = accent_dots(picture)?;
    if dots < 1000 {
        return Err(format!("The main button is not to be seen on the screen, only {dots} dots of its colour.").into());
    }
    println!("On the screen, with glass, its main button is there: {dots} dots.");
    Ok(())
}

/// How many dots have the most frequent warm near-black, which is the main button in the light theme. A
/// plain button has thousands of the same. Black itself, as of an empty screen, does not count.
#[cfg(any(target_os = "macos", test))]
fn accent_dots(picture: &Path) -> Result<usize> {
    let mut decoder = png::Decoder::new(std::io::BufReader::new(fs::File::open(picture)?));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("The picture is too large.")?];
    let info = reader.next_frame(&mut pixels)?;
    let mut counts = std::collections::HashMap::<[u8; 3], usize>::new();
    for dot in pixels[..info.buffer_size()].chunks(info.color_type.samples()) {
        if let [r, g, b, ..] = *dot
            && (22..=52).contains(&r)
            && (22..=52).contains(&g)
            && (18..=48).contains(&b)
            && r.abs_diff(g) <= 6
            && r.abs_diff(b) <= 10
        {
            *counts.entry([r, g, b]).or_default() += 1;
        }
    }
    Ok(counts.into_values().max().unwrap_or(0))
}

/// Left alone it stays open, and it goes when it is asked to, like every other app.
fn stay_open(program: &Path, data: &Path) -> Result<()> {
    let mut child = start(program, data).spawn()?;
    std::thread::sleep(Duration::from_secs(12));
    if let Some(status) = child.try_wait()? {
        return Err(format!("The program closed by itself: {status}").into());
    }
    let asked = runapart_core::platform::ask_to_close(child.id());
    let code = wait(&mut child, Duration::from_secs(20))?;
    if !asked || code.is_none() {
        return Err("The program did not close when it was asked to.".into());
    }
    println!("It stayed open and closed when asked.");
    Ok(())
}

/// Waits for a program that was started here. One that takes too long is ended, and only that one.
fn wait(child: &mut Child, most: Duration) -> Result<Option<i32>> {
    let begin = Instant::now();
    while begin.elapsed() < most {
        if let Some(status) = child.try_wait()? {
            return Ok(status.code().or(Some(-1)));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    child.kill()?;
    child.wait()?;
    Ok(None)
}

/// Installs for real, so only on a build machine: first the last version with the installer of that
/// time, if it is given, then this one over it, and removes it again.
#[cfg(windows)]
mod install {
    use super::*;
    use runapart_setup::system;

    pub fn try_out(folder: &Path) -> Result<()> {
        if std::env::var_os("CI").is_none() {
            return Err("This installs and removes RunApart for real. It runs only on build machines.".into());
        }
        let setup = PathBuf::from(format!("dist/RunApart-{}-windows-x64-setup.exe", version()?));
        let setup = fs::canonicalize(setup)?;
        // Stands for the profiles of somebody who has used it for a while.
        let profiles = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA")?).join("RunApart");
        if profiles.exists() || system::installed().is_some() {
            return Err("RunApart is in use on this machine.".into());
        }
        fs::create_dir_all(profiles.join("p/keepthisxx"))?;
        fs::write(profiles.join("p/keepthisxx/login"), "made up")?;
        let result = steps(&setup, folder, &profiles);
        let _ = fs::remove_dir_all(&profiles);
        result
    }

    /// The installer of version 0.3.1, the last one of the kind before. With no access to it, only
    /// this version is tried, and that is said.
    fn download(folder: &Path) -> Result<Option<PathBuf>> {
        if std::env::var_os("GH_TOKEN").is_none() {
            println!("Not tried: the update from 0.3.1, because GH_TOKEN is not set.");
            return Ok(None);
        }
        let name = "RunApart-0.3.1-windows-x64-setup.exe";
        let words = ["release", "download", "v0.3.1", "--pattern", name, "--dir"].map(std::ffi::OsStr::new);
        run("gh", words.into_iter().chain([folder.as_os_str()]), &[])?;
        Ok(Some(folder.join(name)))
    }

    fn steps(setup: &Path, folder: &Path, profiles: &Path) -> Result<()> {
        let quiet = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"];
        let before = download(folder)?;
        if let Some(before) = &before {
            run(before, quiet.iter().copied().chain(["/TASKS=desktopicon"]), &[])?;
            let place = system::installed().ok_or("The version before is not in the list of apps.")?;
            if !place.join("unins000.exe").is_file() {
                return Err("The version before came with another installer than expected.".into());
            }
            println!("The version before is installed in {}.", place.display());
        }
        run(setup, quiet, &[])?;
        let place = system::installed().ok_or("RunApart is not in the list of apps.")?;
        let names: Vec<String> =
            fs::read_dir(&place)?.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
        let expected = ["LICENSE.txt", "RunApart.exe", "THIRD-PARTY.txt", "Uninstall.exe"];
        let mut sorted = names.clone();
        sorted.sort();
        if sorted != expected {
            return Err(format!("Not what should be installed: {sorted:?}").into());
        }
        if before.is_some() && !system::has_desktop_link() {
            return Err("The link on the desktop got lost in the update.".into());
        }
        let count = system::entries()?;
        if count != 1 {
            return Err(format!("RunApart is {count} times in the list of apps.").into());
        }
        println!("This version is installed over it, once in the list of apps.");
        super::look(&place.join("RunApart.exe"), &folder.join("installed data"), "installed")?;

        // Once more while it runs, as an update does.
        let mut child = super::start(&place.join("RunApart.exe"), &folder.join("running data")).spawn()?;
        std::thread::sleep(Duration::from_secs(8));
        run(setup, quiet, &[])?;
        if super::wait(&mut child, Duration::from_secs(5))?.is_none() {
            return Err("The running program was not closed for the update.".into());
        }
        println!("It was updated while it was open.");

        run(place.join("Uninstall.exe"), ["/SILENT"], &[])?;
        let begin = Instant::now();
        while place.exists() || system::installed().is_some() {
            if begin.elapsed() > Duration::from_secs(40) {
                return Err(format!("{} is still there.", place.display()).into());
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        if system::entries()? != 0 || system::has_desktop_link() {
            return Err("Something of it is left in the list of apps or on the desktop.".into());
        }
        if fs::read_to_string(profiles.join("p/keepthisxx/login"))? != "made up" {
            return Err("The profiles were touched.".into());
        }
        println!("It was removed completely, and the profiles are kept.");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_window_is_noticed() {
        let tmp = tempfile::tempdir().unwrap();
        let picture = |name: &str, dot: fn(u32, u32) -> [u8; 4]| {
            let path = tmp.path().join(name);
            let mut encoder = png::Encoder::new(fs::File::create(&path).unwrap(), 800, 500);
            encoder.set_color(png::ColorType::Rgba);
            let pixels: Vec<u8> = (0..500).flat_map(|y| (0..800).flat_map(move |x| dot(x, y))).collect();
            encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
            path
        };
        assert!(judge(&picture("black.png", |_, _| [0, 0, 0, 255])).is_err());
        assert!(judge(&picture("two.png", |x, _| [if x < 400 { 0 } else { 255 }, 0, 0, 255])).is_err());
        judge(&picture("full.png", |x, y| [(x % 256) as u8, (y % 256) as u8, 9, 255])).unwrap();
    }

    #[test]
    fn a_button_is_told_from_a_dark_picture() {
        let tmp = tempfile::tempdir().unwrap();
        let save = |name: &str, dot: fn(u32, u32) -> [u8; 3]| {
            let path = tmp.path().join(name);
            let mut encoder = png::Encoder::new(fs::File::create(&path).unwrap(), 400, 300);
            encoder.set_color(png::ColorType::Rgb);
            let pixels: Vec<u8> = (0..300).flat_map(|y| (0..400).flat_map(move |x| dot(x, y))).collect();
            encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
            accent_dots(&path).unwrap()
        };
        assert!(save("night.png", |x, y| [(x % 60) as u8, (y % 60) as u8, (x % 50) as u8]) < 100);
        assert_eq!(save("black.png", |_, _| [0; 3]), 0);
        assert_eq!(save("button.png", |x, y| if x < 100 && y < 30 { [35, 34, 31] } else { [240; 3] }), 3000);
    }

    /// What the packaged program is tried with is what the engine understands.
    #[test]
    fn the_lists_of_earlier_versions_are_read() {
        for (schema, list) in LISTS {
            let tmp = tempfile::tempdir().unwrap();
            let engine =
                runapart_core::Engine::new(runapart_core::paths::DataRoot::open(tmp.path().join("d")).unwrap());
            fs::write(engine.data().metadata_file(), list).unwrap();
            let list = engine.metadata().unwrap();
            let names: Vec<_> = list.profiles.iter().map(|p| p.label.as_str()).collect();
            assert_eq!(names, ["Work", "Personal"], "{schema}");
        }
    }
}
