//! What is said about a new version, and whether it may be believed.

use ed25519_dalek::{Signature, Signer, SigningKey};
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::keys::{self, Key};

pub const PRODUCT: &str = "RunApart";
pub const CHANNEL: &str = "stable";
pub const FORMAT: u32 = 1;
/// The name of the file that is published with every version.
pub const NAME: &str = "RunApart-update.json";
/// More than this is never read.
pub const MOST: u64 = 256 * 1024;
/// So a signature for something else can never be used here.
const PURPOSE: &[u8] = b"RunApart update manifest 1\n";

/// The file as it is published. What is signed is text in here, exactly as it was signed.
#[derive(Debug, Serialize, Deserialize)]
pub struct Envelope {
    pub signed: String,
    pub signatures: Vec<Signed>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Signed {
    pub key: String,
    pub signature: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub product: String,
    pub channel: String,
    pub version: Version,
    /// Seconds since 1970.
    pub published: u64,
    /// The first version that can be updated by itself to this one. Older ones are sent to the page.
    pub from: Version,
    pub notes: String,
    pub packages: Vec<Package>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Package {
    /// `macos` or `windows`.
    pub os: String,
    /// `aarch64` or `x86_64`.
    pub arch: String,
    pub name: String,
    pub size: u64,
    pub sha256: String,
    /// Who signed the program: the team on macOS, the name on the certificate on Windows.
    pub signer: Option<String>,
}

/// A new version for this computer that may be installed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub version: Version,
    pub published: u64,
    pub notes: String,
    pub package: Package,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Not what was expected, or not readable.
    Malformed,
    /// No key that RunApart trusts has signed it.
    Untrusted,
    /// For another product, channel, or made for a later updater.
    NotForUs,
    /// Older than what was seen before: somebody plays back an old answer.
    Replayed,
    /// Nothing in it for this system and processor.
    NoPackage,
    /// This version is too old to update by itself.
    TooOld,
}

/// What this program is, and what it has seen.
#[derive(Clone, Debug)]
pub struct Me<'a> {
    pub version: &'a Version,
    pub os: &'a str,
    pub arch: &'a str,
    /// The newest version and the latest date that a trusted manifest ever named.
    pub seen: Option<&'a (Version, u64)>,
}

impl Envelope {
    pub fn sign(manifest: &Manifest, keys: &[(&str, &SigningKey)]) -> serde_json::Result<Self> {
        let signed = serde_json::to_string(manifest)?;
        let message = message(&signed);
        let signatures = keys
            .iter()
            .map(|(name, key)| Signed {
                key: (*name).to_owned(),
                signature: keys::text(&key.sign(&message).to_bytes()),
            })
            .collect();
        Ok(Self { signed, signatures })
    }

    /// The words inside, only if one of these keys signed them. Nothing in them is looked at before.
    pub fn open(bytes: &[u8], trusted: &[Key]) -> Result<Manifest, Refused> {
        if bytes.len() as u64 > MOST {
            return Err(Refused::Malformed);
        }
        let envelope: Self = serde_json::from_slice(bytes).map_err(|_| Refused::Malformed)?;
        let message = message(&envelope.signed);
        let good = envelope.signatures.iter().take(8).any(|s| {
            keys::bytes::<64>(&s.signature).map(|b| Signature::from_bytes(&b)).is_some_and(|signature| {
                trusted.iter().any(|t| t.name == s.key && t.key.verify_strict(&message, &signature).is_ok())
            })
        });
        if !good {
            return Err(Refused::Untrusted);
        }
        // A later format may have other fields, so its number is read by itself first.
        #[derive(Deserialize)]
        struct Number {
            format: u32,
        }
        let Number { format } = serde_json::from_str(&envelope.signed).map_err(|_| Refused::Malformed)?;
        if format != FORMAT {
            return Err(Refused::NotForUs);
        }
        serde_json::from_str(&envelope.signed).map_err(|_| Refused::Malformed)
    }
}

fn message(signed: &str) -> Vec<u8> {
    [PURPOSE, signed.as_bytes()].concat()
}

impl Manifest {
    /// `None` when this version is the newest one.
    pub fn offer(self, me: &Me) -> Result<Option<Offer>, Refused> {
        if self.product != PRODUCT || self.channel != CHANNEL || !self.version.pre.is_empty() {
            return Err(Refused::NotForUs);
        }
        if me.seen.is_some_and(|(version, published)| self.version < *version || self.published < *published) {
            return Err(Refused::Replayed);
        }
        if self.version <= *me.version {
            return Ok(None);
        }
        if *me.version < self.from {
            return Err(Refused::TooOld);
        }
        let mut fitting = self.packages.into_iter().filter(|p| p.os == me.os && p.arch == me.arch);
        let (Some(package), None) = (fitting.next(), fitting.next()) else { return Err(Refused::NoPackage) };
        if !package.is_sound() {
            return Err(Refused::Malformed);
        }
        Ok(Some(Offer { version: self.version, published: self.published, notes: self.notes, package }))
    }
}

impl Package {
    /// The name becomes part of an address and of a path, so it is only ever a plain file name.
    fn is_sound(&self) -> bool {
        let end = if self.os == "windows" { "-setup.exe" } else { ".dmg" };
        self.name.starts_with("RunApart-")
            && self.name.ends_with(end)
            && self.name.len() < 100
            && !self.name.contains("..")
            && self.name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'))
            && (1..=500_000_000).contains(&self.size)
            && keys::bytes::<32>(&self.sha256).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u8) -> (SigningKey, Key) {
        let private = SigningKey::from_bytes(&[n; 32]);
        let key = Key { name: format!("key-{n}"), key: private.verifying_key() };
        (private, key)
    }
    fn v(text: &str) -> Version {
        text.parse().unwrap()
    }
    fn package(os: &str, arch: &str) -> Package {
        let end = if os == "windows" { "windows-x64-setup.exe" } else { "macos-apple-silicon.dmg" };
        Package {
            os: os.into(),
            arch: arch.into(),
            name: format!("RunApart-0.5.0-{end}"),
            size: 6_000_000,
            sha256: "ab".repeat(32),
            signer: Some("TEAM".into()),
        }
    }
    fn manifest(version: &str) -> Manifest {
        Manifest {
            format: FORMAT,
            product: PRODUCT.into(),
            channel: CHANNEL.into(),
            version: v(version),
            published: 1000,
            from: v("0.4.0"),
            notes: "New.".into(),
            packages: vec![package("macos", "aarch64"), package("windows", "x86_64")],
        }
    }
    fn signed(manifest: &Manifest, keys: &[u8]) -> Vec<u8> {
        let keys: Vec<_> = keys.iter().map(|n| key(*n)).collect();
        let keys: Vec<_> = keys.iter().map(|(private, k)| (k.name.as_str(), private)).collect();
        serde_json::to_vec(&Envelope::sign(manifest, &keys).unwrap()).unwrap()
    }
    fn offer(manifest: Manifest, version: &str, seen: Option<(&str, u64)>) -> Result<Option<String>, Refused> {
        let seen = seen.map(|(version, at)| (v(version), at));
        let me = Me { version: &v(version), os: "macos", arch: "aarch64", seen: seen.as_ref() };
        manifest.offer(&me).map(|o| o.map(|o| o.version.to_string()))
    }

    #[test]
    fn only_a_trusted_key_counts() {
        let bytes = signed(&manifest("0.5.0"), &[1]);
        assert_eq!(Envelope::open(&bytes, &[key(1).1]).unwrap(), manifest("0.5.0"));
        assert_eq!(Envelope::open(&bytes, &[key(2).1]), Err(Refused::Untrusted));
        assert_eq!(Envelope::open(&bytes, &[]), Err(Refused::Untrusted), "without a key nothing is believed");
        // A name alone is not enough: the key behind it has to fit.
        let liar = Key { name: "key-1".into(), key: key(2).1.key };
        assert_eq!(Envelope::open(&bytes, &[liar]), Err(Refused::Untrusted));
    }

    /// The new key is added to the program one version before the old one goes.
    #[test]
    fn a_key_can_be_replaced() {
        let both = signed(&manifest("0.5.0"), &[1, 2]);
        for trusted in [vec![key(1).1], vec![key(1).1, key(2).1], vec![key(2).1]] {
            assert!(Envelope::open(&both, &trusted).is_ok());
        }
        assert_eq!(Envelope::open(&signed(&manifest("0.5.0"), &[1]), &[key(2).1]), Err(Refused::Untrusted), "retired");
    }

    #[test]
    fn every_changed_byte_is_noticed() {
        let good = signed(&manifest("0.5.0"), &[1]);
        for at in 0..good.len() {
            let mut bad = good.clone();
            bad[at] ^= 1;
            // Only a change that means the same, such as the case of a digit, may pass.
            if let Ok(read) = Envelope::open(&bad, &[key(1).1]) {
                assert_eq!(read, manifest("0.5.0"), "byte {at}");
            }
        }
        for short in [&good[..good.len() / 2], b"", b"{}", b"[]", b"<html>404</html>"] {
            assert_eq!(Envelope::open(short, &[key(1).1]), Err(Refused::Malformed));
        }
        assert_eq!(Envelope::open(&vec![b' '; MOST as usize + 1], &[key(1).1]), Err(Refused::Malformed));
    }

    #[test]
    fn a_signature_for_something_else_is_none() {
        let words = serde_json::to_string(&manifest("0.5.0")).unwrap();
        let signature = keys::text(&key(1).0.sign(words.as_bytes()).to_bytes());
        let envelope = Envelope { signed: words, signatures: vec![Signed { key: "key-1".into(), signature }] };
        let bytes = serde_json::to_vec(&envelope).unwrap();
        assert_eq!(Envelope::open(&bytes, &[key(1).1]), Err(Refused::Untrusted));
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        assert_eq!(offer(manifest("0.10.0"), "0.9.9", None).unwrap().unwrap(), "0.10.0");
        assert_eq!(offer(manifest("0.5.0"), "0.5.0", None), Ok(None));
        assert_eq!(offer(manifest("0.5.0"), "0.6.0", None), Ok(None), "never back");
        assert_eq!(offer(manifest("0.5.0"), "0.5.0-rc.1", None).unwrap().unwrap(), "0.5.0");
        assert_eq!(offer(manifest("0.6.0-rc.1"), "0.5.0", None), Err(Refused::NotForUs), "only finished versions");
    }

    #[test]
    fn an_old_answer_is_not_played_back() {
        assert_eq!(offer(manifest("0.5.0"), "0.4.0", Some(("0.6.0", 900))), Err(Refused::Replayed));
        assert_eq!(offer(manifest("0.5.0"), "0.4.0", Some(("0.5.0", 2000))), Err(Refused::Replayed));
        assert!(offer(manifest("0.5.0"), "0.4.0", Some(("0.5.0", 1000))).unwrap().is_some(), "the same one again");
    }

    #[test]
    fn only_what_is_for_this_program_and_computer() {
        let change = |f: &dyn Fn(&mut Manifest)| {
            let mut m = manifest("0.5.0");
            f(&mut m);
            offer(m, "0.4.0", None)
        };
        assert_eq!(change(&|m| m.product = "Other".into()), Err(Refused::NotForUs));
        assert_eq!(change(&|m| m.channel = "beta".into()), Err(Refused::NotForUs));
        assert_eq!(change(&|m| m.from = v("0.4.5")), Err(Refused::TooOld));
        assert_eq!(change(&|m| m.packages.retain(|p| p.os == "windows")), Err(Refused::NoPackage));
        assert_eq!(change(&|m| m.packages[0].arch = "x86_64".into()), Err(Refused::NoPackage));
        assert_eq!(change(&|m| m.packages.push(package("macos", "aarch64"))), Err(Refused::NoPackage), "which one?");
        for name in ["../RunApart-1.dmg", "RunApart-/../x.dmg", "RunApart-1.dmg?x", "RunApart-1.zip", "x.dmg", ""] {
            assert_eq!(change(&|m| m.packages[0].name = name.into()), Err(Refused::Malformed), "{name}");
        }
        assert_eq!(change(&|m| m.packages[0].size = 0), Err(Refused::Malformed));
        assert_eq!(change(&|m| m.packages[0].sha256 = "ab".into()), Err(Refused::Malformed));
    }

    #[test]
    fn a_later_format_is_left_alone() {
        let mut m = manifest("0.5.0");
        m.format = 2;
        assert_eq!(Envelope::open(&signed(&m, &[1]), &[key(1).1]), Err(Refused::NotForUs));
    }
}
