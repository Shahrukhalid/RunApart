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
use std::sync::atomic::{AtomicBool, Ordering};

use runapart_core::{paths, store};
pub use semver::Version;
use sha2::{Digest, Sha256};

pub use fetch::Trouble;
pub use install::{Failed, Place, Unfit};
use keys::Key;
use manifest::{Envelope, Me};
pub use manifest::{Offer, Refused};
use state::{Found, Journal};
pub use state::{Memory, Outcome, Wishes};

/// How many lists of versions that were taken back are kept, each in a folder of its own.
const KEPT: usize = 10;

/// How often a new version may fail to show its window before the one from before comes back.
const TRIES: u32 = 3;

pub struct Updater {
    folder: PathBuf,
    list: PathBuf,
    list_lock: PathBuf,
    lock: PathBuf,
    /// Held for a moment while the memory on the disk is changed.
    memory_lock: PathBuf,
    /// Where the manifest is, and where the packages of a version are.
    feed: String,
    packages: String,
    trusted: Vec<Key>,
    me: Version,
    place: Result<Place, Unfit>,
    open: Box<fetch::Open>,
    memory: Mutex<Memory>,
    /// The last change could not be saved.
    unsaved: AtomicBool,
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
        if !is_released() || trusted.is_empty() {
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
        let memory = state::recall(&folder.join("state.json"));
        Some(Self {
            list: data.metadata_file(),
            list_lock: data.lock_file("metadata"),
            lock: data.lock_file("update"),
            memory_lock: data.lock_file("update-memory"),
            feed,
            packages,
            trusted,
            me: version(),
            place,
            open,
            memory: Mutex::new(memory),
            unsaved: AtomicBool::new(false),
            folder,
        })
    }

    pub fn memory(&self) -> Memory {
        self.memory.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// Changes what is remembered. Another RunApart may have changed something else since, so the
    /// change is made to what is on the disk now. What the person wants only counts once it is saved.
    /// The rest is known to this program all the same, so it does not ask GitHub again and again.
    pub fn remember(&self, change: impl FnOnce(&mut Memory)) -> std::io::Result<()> {
        let file = self.folder.join("state.json");
        let mut memory = self.memory.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let held = store::open_lock(&self.memory_lock).map_err(std::io::Error::other);
        let held = held.and_then(|lock| lock.lock().map(|()| lock));
        // What only this program knows, because it could not be saved, is not forgotten.
        let saved = if self.unsaved.load(Ordering::Relaxed) { memory.clone() } else { state::recall(&file) };
        let mut next = saved.clone();
        change(&mut next);
        let done = held.and_then(|_lock| state::keep(&file, &next));
        if done.is_err() {
            next.wishes = saved.wishes;
        }
        self.unsaved.store(done.is_err(), Ordering::Relaxed);
        *memory = next;
        done
    }

    /// What is on the disk now, before something is done without being asked.
    pub fn reread(&self) -> Memory {
        let mut memory = self.memory.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let now = state::recall(&self.folder.join("state.json"));
        if self.unsaved.load(Ordering::Relaxed) {
            memory.wishes = now.wishes;
        } else {
            *memory = now;
        }
        memory.clone()
    }

    /// Whether RunApart can replace itself where it is.
    pub fn place(&self) -> Result<(), Unfit> {
        self.place.as_ref().map(drop).map_err(|e| *e)
    }

    /// Asks for the newest version. Blocks, so it is called beside the window.
    pub fn check(&self) -> Checked {
        let now = state::now();
        let _ = self.remember(|m| m.tried = Some(now));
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
            let _ = self.remember(|m| {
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
                    let _ = self.remember(|m| m.ready = Some(offer.clone()));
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
            let _ = self.remember(|m| m.ready = None);
            return Err(Failed::NotGenuine);
        }
        // The new version may write the list in a way that this one cannot read.
        if self.list.exists() {
            let saved = fs::read(&self.list).and_then(|list| state::put(&self.saved_list(), &list));
            saved.map_err(|e| Failed::Step(e.to_string()))?;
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
                    let _ = self.remember(|m| m.ready = None);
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
        if self.go_back(journal) {
            let _ = std::process::Command::new(program).spawn();
        }
    }

    /// Brings the version from before back, and then its list. Answers whether the program is back.
    /// If the list is not, the note stays and the next start goes on from there.
    fn go_back(&self, mut journal: Journal) -> bool {
        if !journal.back {
            if install::go_back(&journal).is_err() {
                return false;
            }
            journal.back = true;
            let _ = state::write(&self.journal(), &journal);
        }
        if self.list_back(&journal).is_ok() {
            self.is_back(&journal);
        }
        true
    }

    fn list_is_newer(&self) -> bool {
        let schema = |file: &Path| state::read::<serde_json::Value>(file).map(|v| v["schema"].clone());
        schema(&self.saved_list()).is_some_and(|s| Some(s) != schema(&self.list))
    }

    /// A list that the new version has already changed over is put back as it was. First the newer one
    /// is kept, and only when that is certain the older one takes its place.
    fn list_back(&self, journal: &Journal) -> std::io::Result<()> {
        let lock = store::open_lock(&self.list_lock).map_err(std::io::Error::other)?;
        lock.lock()?;
        if !self.list_is_newer() {
            return Ok(());
        }
        let old = fs::read(self.saved_list())?;
        match fs::read(&self.list) {
            Ok(new) => self.keep_list(journal, &new, &old)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        state::put(&self.list, &old)
    }

    /// A folder for each time, so what was kept before is never written over. The newest ten stay.
    fn keep_list(&self, journal: &Journal, new: &[u8], old: &[u8]) -> std::io::Result<()> {
        let all = self.folder.join("taken-back");
        let place = all.join(format!("{:012}-{}", state::now(), paths::new_token()));
        fs::create_dir_all(&place)?;
        let (list, print) = (place.join("profiles.json"), |bytes: &[u8]| keys::text(&Sha256::digest(bytes)));
        state::put(&list, new)?;
        if fs::read(&list)? != new {
            return Err(std::io::Error::other("The list could not be kept."));
        }
        let about = serde_json::json!({
            "taken_back": journal.to, "brought_back": journal.from,
            "list_of_the_newer": print(new), "list_of_the_older": print(old),
        });
        state::write(&place.join("about.json"), &about)?;
        let mut kept: Vec<PathBuf> = fs::read_dir(&all)?.flatten().map(|e| e.path()).collect();
        kept.sort();
        for old in kept.iter().rev().skip(KEPT) {
            let _ = paths::remove_tree(old);
        }
        Ok(())
    }

    fn is_back(&self, journal: &Journal) {
        let _ = self.remember(|m| {
            m.ready = None;
            // Not offered by itself again. Asking for it still shows it.
            m.skipped = Some(journal.to.clone());
            m.outcome = Some(Outcome::WentBack { from: journal.to.clone() });
        });
        let _ = fs::remove_file(self.journal());
        self.clear(None);
        // The one that failed lies now where the one from before was.
        install::tidy(journal);
    }

    /// Before anything else at every start: a new version that never got to its window is given up
    /// after a few tries.
    pub fn begin(&self) -> Begin {
        let found = state::look::<Journal>(&self.journal());
        let Found::Whole(mut journal) = found else {
            // One that cannot be read says nothing any more, and would stop every update from now on.
            // This program runs, so it is the one that counts.
            if found == Found::Damaged && !self.is_busy() {
                let aside = self.folder.join(format!("journal-damaged-{}.json", paths::new_token()));
                let _ = fs::rename(self.journal(), aside);
            }
            // Windows cannot delete a program that still runs, so that was left for now.
            if let Ok(Place::Windows { folder, .. }) = &self.place {
                runapart_core::program::tidy(folder);
            }
            return Begin::Usual;
        };
        if journal.to != self.me {
            // The power went before the exchange, or this is the one from before. Unless another
            // RunApart is in the middle of it right now.
            if !self.is_busy() {
                if journal.from == self.me && (journal.back || self.list_is_newer()) {
                    // The program came back, and its list could not.
                    self.go_back(Journal { back: true, ..journal });
                } else {
                    install::tidy(&journal);
                    let _ = fs::remove_file(self.journal());
                }
            }
            return Begin::Usual;
        }
        if journal.starts >= TRIES {
            let program = journal.place.program();
            if self.go_back(journal.clone()) {
                return Begin::Start(program);
            }
        }
        journal.starts += 1;
        let _ = state::write(&self.journal(), &journal);
        Begin::Usual
    }

    /// Whether another RunApart is in the middle of a change right now.
    fn is_busy(&self) -> bool {
        !store::open_lock(&self.lock).is_ok_and(|lock| lock.try_lock().is_ok())
    }

    /// The window is there: the new version stays, and the one from before goes.
    pub fn arrived(&self) {
        let Some(journal) = state::read::<Journal>(&self.journal()).filter(|j| j.to == self.me) else { return };
        let _ = self.remember(|m| {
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
        let _ = self.remember(|m| m.outcome = None);
        Some(outcome)
    }
}

/// The new version is in place. Nobody else may change it until this is dropped.
pub struct Installed {
    pub journal: Journal,
    _lock: File,
}
