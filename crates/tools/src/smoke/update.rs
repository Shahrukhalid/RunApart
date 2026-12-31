//! RunApart updates itself, for real: a copy that believes to be an older version finds, downloads
//! and installs the package that was built here, from a server on this computer. Then the same with
//! a new version that does not start, and with a package that somebody has changed.
//!
//! The program is built for this with other addresses and keys (`trial-updates`), which a program
//! for people never has.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use runapart_core::process::Table;
use runapart_update::manifest::{Envelope, NAME};

use crate::{Result, capture, package, update, version};

const BEFORE: &str = "0.4.0-trial";

/// Answers with the files it has, and with nothing else.
struct Server {
    address: String,
}

impl Server {
    fn start(pages: HashMap<String, Vec<u8>>) -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = format!("http://{}", listener.local_addr()?);
        let pages = Arc::new(pages);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let pages = pages.clone();
                std::thread::spawn(move || {
                    let mut stream = stream;
                    let mut first = String::new();
                    let mut reader = BufReader::new(&stream);
                    let _ = reader.read_line(&mut first);
                    let mut line = String::new();
                    while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                        line.clear();
                    }
                    let name = first.split(' ').nth(1).unwrap_or_default().trim_start_matches('/').to_owned();
                    println!("  asked for {name}");
                    let (status, body) = pages.get(&name).map_or(("404 Not Found", &[][..]), |b| ("200 OK", b));
                    let head =
                        format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body));
                });
            }
        });
        Ok(Self { address })
    }
}

pub fn try_out(folder: &Path) -> Result<()> {
    if std::env::var_os("CI").is_none() {
        return Err("This installs RunApart for real. It runs only on build machines.".into());
    }
    package::for_trial()?;
    let version = version()?;
    let here = update::packages(&version).into_iter().find(|(os, ..)| *os == std::env::consts::OS);
    let (os, arch, name) = here.ok_or("There is no package for this system.")?;
    let file = Path::new("dist").join(&name);
    let key = update::fresh()?;
    let notes = "Made for a trial.".to_owned();
    let manifest = update::manifest(&version, BEFORE, notes, vec![update::package(os, arch, &file, None)?])?;
    let signed = serde_json::to_vec(&Envelope::sign(&manifest, &[("trial", &key)])?)?;
    let good = fs::read(&file)?;
    let mut bad = good.clone();
    let middle = bad.len() / 2;
    bad[middle] ^= 1;
    let served = |package: &[u8]| {
        Server::start(HashMap::from([(NAME.to_owned(), signed.clone()), (name.clone(), package.to_vec())]))
    };
    let trial = Trial { key: update::public("trial", &key), version, folder: folder.to_owned() };

    println!("A good one:");
    trial.run("good", &served(&good)?, false, true)?;
    println!("One that does not start:");
    trial.run("broken", &served(&good)?, true, false)?;
    println!("One that was changed on its way:");
    trial.run("changed", &served(&bad)?, false, false)?;
    #[cfg(windows)]
    {
        println!("A good one, for an installed RunApart:");
        trial.installed(&file, &served(&good)?)?;
    }
    Ok(())
}

struct Trial {
    key: String,
    version: String,
    folder: PathBuf,
}

impl Trial {
    /// `broken`: the new version ends before it shows its window. `changes`: whether the new one
    /// should be there at the end.
    fn run(&self, name: &str, server: &Server, broken: bool, changes: bool) -> Result<()> {
        let folder = self.folder.join(name);
        fs::create_dir_all(&folder)?;
        let program = super::unpacked(&folder)?;
        // Tells the two apart, since they are the same program.
        let mark = if cfg!(target_os = "macos") {
            program.parent().and_then(Path::parent).ok_or("no app")?.join("Resources/LICENSE.txt")
        } else {
            program.with_file_name("LICENSE.txt")
        };
        fs::write(&mark, "before")?;
        let data = self.folder.join(format!("{name} data"));
        self.start(&program, &data, server, broken)?;
        let is_new = || fs::read_to_string(&mark).is_ok_and(|t| t != "before");
        let done = self.wait(&program, &data, changes || broken, || is_new() == changes);
        stop(&program)?;
        done?;
        if is_new() != changes {
            return Err(format!("The {} version is there.", if changes { "old" } else { "new" }).into());
        }
        let says = capture(&program, ["--version"])?;
        if says.trim() != self.version {
            return Err(format!("The program says it is {says}.").into());
        }
        let list = fs::read_to_string(data.join("profiles.json"))?;
        if !list.contains("Work") {
            return Err("The list of profiles was changed.".into());
        }
        let left: Vec<_> =
            fs::read_dir(program.ancestors().nth(if cfg!(windows) { 1 } else { 4 }).ok_or("no folder")?)?
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with(".RunApart-"))
                .collect();
        if !left.is_empty() {
            return Err(format!("This was left behind: {left:?}").into());
        }
        println!("  as it should be: {}", if changes { "the new version runs" } else { "the version before runs" });
        Ok(())
    }

    fn start(&self, program: &Path, data: &Path, server: &Server, broken: bool) -> Result<()> {
        fs::create_dir_all(data.join("p"))?;
        fs::write(data.join("profiles.json"), super::LISTS[2].1)?;
        let mut command = Command::new(program);
        command
            .env("RUNAPART_DATA_DIR", data)
            .env("RUNAPART_TRIAL_VERSION", BEFORE)
            .env("RUNAPART_TRIAL_FEED", format!("{}/{NAME}", server.address))
            .env("RUNAPART_TRIAL_KEY", &self.key)
            .env("RUNAPART_TRIAL_GO", "1");
        if broken {
            command.env("RUNAPART_TRIAL_BROKEN", "1");
        }
        command.spawn()?;
        Ok(())
    }

    /// Until the change is over, one RunApart runs and the note about the change is gone.
    fn wait(&self, program: &Path, data: &Path, changes: bool, good: impl Fn() -> bool) -> Result<()> {
        let begin = Instant::now();
        let first = pids(program)?;
        let journal = data.join("update/journal.json");
        let mut seen = false;
        while begin.elapsed() < Duration::from_secs(240) {
            std::thread::sleep(Duration::from_millis(50));
            seen |= journal.exists();
            if !changes {
                // Nothing may happen, so it gets the time in which it would.
                if begin.elapsed() > Duration::from_secs(40) {
                    return if seen { Err("It was installed.".into()) } else { Ok(()) };
                }
                continue;
            }
            if seen && !journal.exists() && good() {
                let now = pids(program)?;
                if !now.is_empty() && now.iter().all(|p| !first.contains(p)) {
                    println!("  took {:.0?}", begin.elapsed());
                    // The old program leaves, and what it could not delete before goes.
                    std::thread::sleep(Duration::from_secs(3));
                    return Ok(());
                }
            }
        }
        let state = fs::read_to_string(data.join("update/state.json")).unwrap_or_default();
        Err(format!("It did not get there. Note seen: {seen}. {state}").into())
    }

    #[cfg(windows)]
    fn installed(&self, setup: &Path, server: &Server) -> Result<()> {
        use runapart_core::platform;
        use runapart_setup::system;
        if system::installed().is_some() {
            return Err("RunApart is in use on this machine.".into());
        }
        crate::run(setup, ["/SILENT"], &[])?;
        let place = system::installed().ok_or("RunApart is not in the list of apps.")?;
        let program = place.join("RunApart.exe");
        platform::note_version(BEFORE);
        for name in ["LICENSE.txt", "Uninstall.exe"] {
            fs::write(place.join(name), "before")?;
        }
        let data = self.folder.join("installed data");
        self.start(&program, &data, server, false)?;
        let is_new = || fs::metadata(place.join("Uninstall.exe")).is_ok_and(|m| m.len() > 10_000);
        let done = self.wait(&program, &data, true, is_new);
        stop(&program)?;
        done?;
        let listed = system::listed_version();
        if listed.as_deref() != Some(self.version.as_str()) || system::entries()? != 1 {
            return Err(format!("The list of apps shows {listed:?}.").into());
        }
        crate::run(place.join("Uninstall.exe"), ["/SILENT"], &[])?;
        println!("  as it should be: the new version runs, once in the list of apps");
        Ok(())
    }
}

/// The programs that were started from exactly this file, which lies in a folder made for the trial.
/// On Windows the one from before goes on under another name until it ends.
fn pids(program: &Path) -> Result<Vec<u32>> {
    let program = runapart_core::paths::canonical(program).unwrap_or_else(|_| program.to_owned());
    Ok(Table::scan().map_err(|e| e.to_string())?.of_app(&program).iter().map(|p| p.pid).collect())
}

fn stop(program: &Path) -> Result<()> {
    for pid in pids(program)? {
        runapart_core::platform::ask_to_close(pid);
    }
    let begin = Instant::now();
    while !pids(program)?.is_empty() {
        if begin.elapsed() > Duration::from_secs(20) {
            return Err("RunApart did not close when it was asked to.".into());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}
