//! The whole way of a new version, with a server that is only pretended. Replacing the real program
//! is tried with real packages by `runapart-tools smoke update`.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ed25519_dalek::SigningKey;
use runapart_core::paths::DataRoot;
use runapart_core::platform::os_and_arch;
use runapart_core::program;
use runapart_update::install::{self, Place};
use runapart_update::keys::{self, Key};
use runapart_update::manifest::{CHANNEL, Envelope, FORMAT, Manifest, PRODUCT, Package};
use runapart_update::state::{self, Journal};
use runapart_update::{Begin, Checked, Failed, Offer, Outcome, Refused, Trouble, Unfit, Updater};
use semver::Version;
use sha2::{Digest, Sha256};

type Pages = Arc<Mutex<HashMap<String, Vec<u8>>>>;

struct Desk {
    data: DataRoot,
    pages: Pages,
    _tmp: tempfile::TempDir,
}

const GOODS: &[u8] = b"a new version of the program";

fn next() -> Version {
    let mut version = runapart_update::version();
    version.minor += 1;
    version
}

fn manifest(version: Version, published: u64) -> Manifest {
    let (os, arch) = os_and_arch();
    let end = if os == "windows" { "x-setup.exe" } else { "x.dmg" };
    Manifest {
        format: FORMAT,
        product: PRODUCT.into(),
        channel: CHANNEL.into(),
        packages: vec![Package {
            os: os.into(),
            arch: arch.into(),
            name: format!("RunApart-{version}-{end}"),
            size: GOODS.len() as u64,
            sha256: keys::text(&Sha256::digest(GOODS)),
            signer: None,
        }],
        version,
        published,
        from: "0.1.0".parse().unwrap(),
        notes: "Better.".into(),
    }
}

impl Desk {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let data = DataRoot::open(tmp.path().join("data")).unwrap();
        Self { data, pages: Arc::default(), _tmp: tmp }
    }
    fn updater(&self, place: Result<Place, Unfit>) -> Updater {
        let key = Key { name: "one".into(), key: SigningKey::from_bytes(&[1; 32]).verifying_key() };
        let pages = self.pages.clone();
        let open = move |url: &str| match pages.lock().unwrap().get(url) {
            Some(bytes) => Ok(Box::new(std::io::Cursor::new(bytes.clone())) as Box<dyn Read + Send>),
            None => Err(Trouble::Server(404)),
        };
        let addresses = ("feed".into(), "v{version}".into());
        Updater::new(&self.data, addresses, vec![key], place, Box::new(open)).unwrap()
    }
    fn publish(&self, manifest: &Manifest, key: u8) {
        let bytes =
            serde_json::to_vec(&Envelope::sign(manifest, &[("one", &SigningKey::from_bytes(&[key; 32]))]).unwrap());
        let mut pages = self.pages.lock().unwrap();
        pages.insert("feed".into(), bytes.unwrap());
        pages.insert(format!("v{}/{}", manifest.version, manifest.packages[0].name), GOODS.into());
    }
    fn folder(&self) -> PathBuf {
        self.data.root().join("update")
    }
}

fn found(checked: Checked) -> Offer {
    match checked {
        Checked::New(offer) => offer,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_program_for_development_never_looks() {
    let desk = Desk::new();
    assert!(Updater::ours(&desk.data, &std::env::current_exe().unwrap()).is_none());
    assert!(!desk.folder().exists());
}

#[test]
fn a_new_version_is_found_downloaded_and_remembered() {
    let desk = Desk::new();
    let updater = desk.updater(Err(Unfit::Unknown));
    assert_eq!(updater.check(), Checked::Trouble(Trouble::Server(404)));
    assert_eq!(updater.memory().checked, None, "a failure is not a check");

    desk.publish(&manifest(runapart_update::version(), 50), 1);
    assert_eq!(updater.check(), Checked::Newest);
    assert!(updater.memory().checked.is_some());

    desk.publish(&manifest(next(), 100), 1);
    let offer = found(updater.check());
    assert!(offer.version == next() && offer.notes == "Better." && !updater.is_ready(&offer));
    updater.download(&offer, &|_| true).unwrap();
    assert!(updater.is_ready(&offer));
    // Another start knows it too.
    let later = desk.updater(Err(Unfit::Unknown));
    assert_eq!(later.memory().ready.as_ref(), Some(&offer));
    assert_eq!(found(later.check()), offer);
    assert!(later.memory().ready.is_some());

    // A newer one takes its place, and the package of the first goes.
    let mut newer = next();
    newer.patch = 7;
    desk.publish(&manifest(newer, 200), 1);
    let second = found(later.check());
    assert_eq!(later.memory().ready, None);
    later.download(&second, &|_| true).unwrap();
    assert!(!later.is_ready(&offer) && later.is_ready(&second));
}

#[test]
fn a_false_or_old_answer_changes_nothing() {
    let desk = Desk::new();
    let updater = desk.updater(Err(Unfit::Unknown));
    desk.publish(&manifest(next(), 100), 2);
    assert_eq!(updater.check(), Checked::Refused(Refused::Untrusted));
    assert!(updater.memory().checked.is_none() && updater.memory().seen.is_none());

    desk.publish(&manifest(next(), 100), 1);
    found(updater.check());
    // The answer from before the last one, played back to keep somebody on an old version.
    desk.publish(&manifest(runapart_update::version(), 50), 1);
    assert_eq!(updater.check(), Checked::Refused(Refused::Replayed));
    assert_eq!(desk.updater(Err(Unfit::Unknown)).check(), Checked::Refused(Refused::Replayed), "also after a restart");
}

#[test]
fn a_changed_package_is_not_installed() {
    let desk = Desk::new();
    let place = Place::Windows { folder: desk.data.root().join("program"), installed: false };
    let updater = desk.updater(Ok(place));
    desk.publish(&manifest(next(), 100), 1);
    let offer = found(updater.check());
    updater.download(&offer, &|_| true).unwrap();
    // Changed after it was downloaded and checked.
    fs::write(desk.folder().join(&offer.package.name), "something of the same length").unwrap();
    assert_eq!(updater.install(&offer).err(), Some(Failed::NotGenuine));
    assert!(updater.memory().ready.is_none() && !desk.folder().join("journal.json").exists());

    // The same, but the server has another file than the one that was announced.
    desk.pages.lock().unwrap().insert(format!("v{}/{}", offer.version, offer.package.name), b"other".into());
    assert_eq!(updater.download(&offer, &|_| true), Err(Trouble::CutOff));
    // One that cannot replace itself says so before anything happens.
    assert_eq!(desk.updater(Err(Unfit::NoRight)).install(&offer).err(), Some(Failed::Unfit(Unfit::NoRight)));
}

/// A program folder in the state right after the exchange, and the note about it.
fn exchanged(desk: &Desk, from: Version, to: Version) -> (PathBuf, Place) {
    let folder = desk.data.root().join("program");
    program::install(&folder, &[(program::PROGRAM, b"old")]).unwrap();
    program::put(&folder, &[(program::PROGRAM, b"new")]).unwrap();
    let place = Place::Windows { folder: folder.clone(), installed: false };
    fs::create_dir_all(desk.folder()).unwrap();
    let journal = Journal { from, to, place: place.clone(), before: None, starts: 0 };
    state::write(&desk.folder().join("journal.json"), &journal).unwrap();
    (folder.join(program::PROGRAM), place)
}

#[test]
fn a_version_that_never_shows_its_window_is_given_up() {
    let desk = Desk::new();
    let (before, me) = ("0.1.0".parse::<Version>().unwrap(), runapart_update::version());
    let (file, place) = exchanged(&desk, before, me.clone());
    // What the list looked like before, and what the new version made of it.
    fs::write(desk.folder().join("profiles-before.json"), r#"{"schema":3,"profiles":[]}"#).unwrap();
    fs::write(desk.data.metadata_file(), r#"{"schema":9,"profiles":[]}"#).unwrap();
    for _ in 0..3 {
        assert_eq!(desk.updater(Ok(place.clone())).begin(), Begin::Usual);
        assert_eq!(fs::read(&file).unwrap(), b"new");
    }
    let updater = desk.updater(Ok(place));
    assert_eq!(updater.begin(), Begin::Start(file.clone()));
    assert_eq!(fs::read(&file).unwrap(), b"old");
    assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1, "nothing of the one that failed is left");
    assert_eq!(updater.outcome(), Some(Outcome::WentBack { from: me.clone() }));
    assert_eq!(updater.outcome(), None, "told once");
    assert!(!updater.memory().may_tell(&me, 0), "and not offered by itself again");
    assert!(fs::read_to_string(desk.data.metadata_file()).unwrap().contains("\"schema\":3"));
    assert_eq!(updater.begin(), Begin::Usual);
}

#[test]
fn a_version_that_shows_its_window_stays() {
    let desk = Desk::new();
    let before: Version = "0.1.0".parse().unwrap();
    let (file, place) = exchanged(&desk, before.clone(), runapart_update::version());
    let updater = desk.updater(Ok(place));
    assert_eq!(updater.begin(), Begin::Usual);
    updater.arrived();
    assert_eq!(fs::read(&file).unwrap(), b"new");
    assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1, "the one from before is gone");
    assert!(!desk.folder().join("journal.json").exists());
    assert_eq!(updater.outcome(), Some(Outcome::Updated { from: before }));
    assert_eq!(updater.begin(), Begin::Usual);
}

/// The power went after the note was written and before the exchange.
#[test]
fn a_change_that_never_happened_is_forgotten() {
    let desk = Desk::new();
    let (file, place) = exchanged(&desk, runapart_update::version(), next());
    install::go_back(&state::read(&desk.folder().join("journal.json")).unwrap()).unwrap();
    let updater = desk.updater(Ok(place));
    assert_eq!(updater.begin(), Begin::Usual);
    assert!(!desk.folder().join("journal.json").exists());
    assert_eq!(fs::read(&file).unwrap(), b"old");
}
