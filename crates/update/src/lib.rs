//! New versions of RunApart: finding them, checking them, and putting them in place so that a
//! failure at any point leaves a RunApart that works. Without a key in `keys.txt` nothing here is
//! ever active. How it works, and why: docs/UPDATES.md

pub mod fetch;
pub mod install;
pub mod keys;
pub mod manifest;
pub mod state;

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use runapart_core::{paths, store};
pub use semver::Version;

pub use fetch::Trouble;
pub use install::{Failed, Place, Unfit};
use keys::Key;
use manifest::{Envelope, Me};
pub use manifest::{Offer, Refused};
use state::Journal;
pub use state::{Memory, Outcome, Wishes};

/// How often a new version may fail to show its window before the one from before comes back.
const TRIES: u32 = 3;

pub struct Updater {
    folder: PathBuf,
    list: PathBuf,
    lock: PathBuf,
    /// Where the manifest is, and where the packages of a version are.
    feed: String,
    packages: String,
    trusted: Vec<Key>,
    me: Version,
    place: Result<Place, Unfit>,
    open: Box<fetch::Open>,
    memory: Mutex<Memory>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Checked {
    Newest,
    New(Offer),
    /// There is something, but RunApart cannot get or install it by itself.
    Refused(Refused),
    Trouble(Trouble),
}

/// What `begin` found at the start of the program.
#[derive(Debug, PartialEq, Eq)]
pub enum Begin {
    Usual,
    /// The version from before was brought back: start this and end.
    Start(PathBuf),
}

pub fn version() -> Version {
    #[cfg(feature = "trial")]
    if let Some(version) = std::env::var("RUNAPART_TRIAL_VERSION").ok().and_then(|v| v.parse().ok()) {
        return version;
    }
    runapart_core::VERSION.parse().expect("the version of the workspace is one")
}

/// Whether this program looks for new versions of itself: only one that was built by the release
/// workflow, and only once there is a key. Programs for development and tests never do.
fn is_released() -> bool {
    option_env!("RUNAPART_CHANNEL") == Some(manifest::CHANNEL) && !cfg!(debug_assertions)
}

impl Updater {
    /// `None` when this program does not update itself.
    pub fn ours(data: &paths::DataRoot, program: &Path) -> Option<Self> {
        #[cfg(feature = "trial")]
        if let (Ok(feed), Ok(key)) = (std::env::var("RUNAPART_TRIAL_FEED"), std::env::var("RUNAPART_TRIAL_KEY")) {
            let packages = feed.rsplit_once('/').map(|(start, _)| start.to_owned()).unwrap_or_default();
            return Self::new(data, (feed, packages), keys::read(&key), Place::of(program), Box::new(fetch::online));
        }
        let trusted = keys::ours();
        if !is_released() || trusted.is_empty() || runapart_core::platform::is_from_store() {
            return None;
        }
        let releases = runapart_core::links::RELEASES;
        let feed = format!("{releases}/latest/download/{}", manifest::NAME);
        let addresses = (feed, format!("{releases}/download/v{{version}}"));
        Self::new(data, addresses, trusted, Place::of(program), Box::new(fetch::online))
    }

    pub fn new(
        data: &paths::DataRoot,
        (feed, packages): (String, String),
        trusted: Vec<Key>,
        place: Result<Place, Unfit>,
        open: Box<fetch::Open>,
    ) -> Option<Self> {
        let folder = data.root().join("update");
        paths::create_private(&folder).ok()?;
        let memory = state::read(&folder.join("state.json")).unwrap_or_default();
        Some(Self {
            list: data.metadata_file(),
            lock: data.lock_file("update"),
            feed,
            packages,
            trusted,
            me: version(),
            place,
            open,
            memory: Mutex::new(memory),
            folder,
        })
    }

    pub fn memory(&self) -> Memory {
        self.memory.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// Changes what is remembered. That it could not be saved only means that it is asked again.
    pub fn remember(&self, change: impl FnOnce(&mut Memory)) {
        let mut memory = self.memory.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        change(&mut memory);
        let _ = state::write(&self.folder.join("state.json"), &*memory);
    }

    /// Whether RunApart can replace itself where it is.
    pub fn place(&self) -> Result<(), Unfit> {
        self.place.as_ref().map(drop).map_err(|e| *e)
    }

    /// Asks for the newest version. Blocks, so it is called beside the window.
    pub fn check(&self) -> Checked {
        let now = state::now();
        self.remember(|m| m.tried = Some(now));
        let bytes = match fetch::small(&*self.open, &self.feed, manifest::MOST) {
            Ok(bytes) => bytes,
            Err(e) => return Checked::Trouble(e),
        };
        let manifest = match Envelope::open(&bytes, &self.trusted) {
            Ok(manifest) => manifest,
            Err(e) => return Checked::Refused(e),
        };
        let announced = (manifest.version.clone(), manifest.published);
        let seen = self.memory().seen;
        let (os, arch) = runapart_core::platform::os_and_arch();
        let me = Me { version: &self.me, os, arch, seen: seen.as_ref() };
        let offer = manifest.offer(&me);
        if !matches!(offer, Err(Refused::NotForUs | Refused::Replayed)) {
            self.remember(|m| {
                m.checked = Some(now);
                m.seen = Some(announced);
                m.ready = m.ready.take().filter(|r| offer.as_ref().is_ok_and(|o| o.as_ref() == Some(r)));
            });
        }
        match offer {
            Ok(None) => Checked::Newest,
            Ok(Some(offer)) => Checked::New(offer),
            Err(e) => Checked::Refused(e),
        }
    }

    fn file(&self, offer: &Offer) -> PathBuf {
        self.folder.join(&offer.package.name)
    }

    /// Gets the package. It is tried again after a line that broke, and never after a wrong file.
    pub fn download(&self, offer: &Offer, go_on: &dyn Fn(u64) -> bool) -> Result<(), Trouble> {
        self.clear(Some(&offer.package.name));
        let folder = self.packages.replace("{version}", &offer.version.to_string());
        let url = format!("{folder}/{}", offer.package.name);
        let mut left = 3;
        loop {
            left -= 1;
            match fetch::package(&*self.open, &url, &offer.package, &self.file(offer), go_on) {
                Err(Trouble::CutOff | Trouble::Offline) if left > 0 => {
                    // Listening to the person meanwhile.
                    for _ in 0..20 {
                        if !go_on(0) {
                            return Err(Trouble::Stopped);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                }
                Ok(()) => {
                    self.remember(|m| m.ready = Some(offer.clone()));
                    return Ok(());
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// Whether this one is downloaded and still whole.
    pub fn is_ready(&self, offer: &Offer) -> bool {
        fetch::is_there(&offer.package, &self.file(offer))
    }

    /// Removes packages that are not needed any more.
    fn clear(&self, except: Option<&str>) {
        for entry in fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("RunApart-") && except != Some(&*name) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    fn journal(&self) -> PathBuf {
        self.folder.join("journal.json")
    }

    /// Exchanges this version for the new one. This program goes on running from its old file.
    pub fn install(&self, offer: &Offer) -> Result<Installed, Failed> {
        let place = self.place.clone().map_err(Failed::Unfit)?;
        let lock = store::open_lock(&self.lock).map_err(|e| Failed::Step(e.to_string()))?;
        lock.try_lock().map_err(|_| Failed::Busy)?;
        if offer.version <= self.me || self.journal().exists() {
            return Err(Failed::Busy);
        }
        if !self.is_ready(offer) {
            self.remember(|m| m.ready = None);
            return Err(Failed::NotGenuine);
        }
        // The new version may write the list in a way that this one cannot read.
        if self.list.exists() {
            fs::copy(&self.list, self.saved_list()).map_err(|e| Failed::Step(e.to_string()))?;
        }
        let note = |journal: &Journal| state::write(&self.journal(), journal);
        let done = install::install(
            &place,
            &offer.package,
            &self.file(offer),
            (&self.me, &offer.version),
            &self.folder,
            &note,
        );
        match done {
            Ok(journal) => Ok(Installed { journal, _lock: lock }),
            Err(e) => {
                let _ = fs::remove_file(self.journal());
                if e == Failed::NotGenuine {
                    self.remember(|m| m.ready = None);
                    self.clear(None);
                }
                Err(e)
            }
        }
    }

    fn saved_list(&self) -> PathBuf {
        self.folder.join("profiles-before.json")
    }

    /// Starts the new version after the window of this one is closed. If it does not come up, the
    /// one from before is brought back and started.
    pub fn hand_over(&self, installed: Installed) {
        let Installed { journal, _lock: lock } = installed;
        let program = journal.place.program();
        if install::starts_well(&program, &self.journal()) {
            return;
        }
        drop(lock);
        if self.go_back(&journal) {
            let _ = std::process::Command::new(program).spawn();
        }
    }

    fn go_back(&self, journal: &Journal) -> bool {
        if install::go_back(journal).is_err() {
            return false;
        }
        // A list that the new version has already changed over is put back as it was.
        let schema = |file: &Path| state::read::<serde_json::Value>(file).map(|v| v["schema"].clone());
        let saved = self.saved_list();
        if schema(&saved).is_some_and(|s| Some(s) != schema(&self.list)) {
            let _ = fs::copy(&self.list, self.folder.join("profiles-of-the-new-version.json"));
            let _ = fs::copy(&saved, &self.list);
        }
        self.remember(|m| {
            m.ready = None;
            // Not offered by itself again. Asking for it still shows it.
            m.skipped = Some(journal.to.clone());
            m.outcome = Some(Outcome::WentBack { from: journal.to.clone() });
        });
        let _ = fs::remove_file(self.journal());
        self.clear(None);
        // The one that failed lies now where the one from before was.
        install::tidy(journal);
        true
    }

    /// Before anything else at every start: a new version that never got to its window is given up
    /// after a few tries.
    pub fn begin(&self) -> Begin {
        let Some(mut journal) = state::read::<Journal>(&self.journal()) else {
            // Windows cannot delete a program that still runs, so that was left for now.
            if let Ok(Place::Windows { folder, .. }) = &self.place {
                runapart_core::program::tidy(folder);
            }
            return Begin::Usual;
        };
        if journal.to != self.me {
            // The power went before the exchange, or this is the one from before. Unless another
            // RunApart is in the middle of it right now.
            if store::open_lock(&self.lock).is_ok_and(|lock| lock.try_lock().is_ok()) {
                install::tidy(&journal);
                let _ = fs::remove_file(self.journal());
            }
            return Begin::Usual;
        }
        if journal.starts >= TRIES && self.go_back(&journal) {
            return Begin::Start(journal.place.program());
        }
        journal.starts += 1;
        let _ = state::write(&self.journal(), &journal);
        Begin::Usual
    }

    /// The window is there: the new version stays, and the one from before goes.
    pub fn arrived(&self) {
        let Some(journal) = state::read::<Journal>(&self.journal()).filter(|j| j.to == self.me) else { return };
        self.remember(|m| {
            (m.ready, m.later) = (None, None);
            m.outcome = Some(Outcome::Updated { from: journal.from.clone() });
        });
        let _ = fs::remove_file(self.journal());
        let _ = fs::remove_file(self.saved_list());
        self.clear(None);
        install::tidy(&journal);
    }

    /// Something to tell the person once.
    pub fn outcome(&self) -> Option<Outcome> {
        let outcome = self.memory().outcome?;
        self.remember(|m| m.outcome = None);
        Some(outcome)
    }
}

/// The new version is in place. Nobody else may change it until this is dropped.
pub struct Installed {
    pub journal: Journal,
    _lock: File,
}
