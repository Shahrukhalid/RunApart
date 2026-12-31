//! Getting files over HTTPS: new versions only from GitHub, and the icon of an app only from where its
//! maker has it.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::keys;
use crate::manifest::Package;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The server cannot be reached.
    Offline,
    /// It answered, but not with the file.
    Server(u16),
    /// It wanted to send us somewhere we do not go.
    Elsewhere,
    /// The connection ended before the file did.
    CutOff,
    /// The person asked to stop.
    Stopped,
    /// What arrived is not what was announced.
    Changed,
    /// No room, or no right to write.
    Disk(String),
}

pub type Opened = Result<Box<dyn Read + Send>, Trouble>;
/// Opens an address for reading. Trials put something else here.
pub type Open = dyn Fn(&str) -> Opened + Send + Sync;

/// Where a file may come from. GitHub keeps its downloads under other names and leads there.
fn allowed(url: &str) -> bool {
    #[cfg(feature = "trial")]
    if url.starts_with("http://127.0.0.1:") {
        return true;
    }
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // No user, no port: `https://github.com@elsewhere/` is not GitHub.
    host == "github.com"
        || host
            .strip_suffix(".githubusercontent.com")
            .is_some_and(|h| !h.is_empty() && h.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
}

/// Over the network, for a new version.
pub fn online(url: &str) -> Opened {
    // A whole package over a slow line.
    from(url, &allowed, 3600)
}

fn host(url: &str) -> Option<&str> {
    url.strip_prefix("https://")?.split(['/', '?', '#']).next()
}

/// The icon of an app from its maker's page, or from the service that has the icons of all pages. No
/// other place is asked, wherever it leads, and nothing that says who asks is sent along.
pub fn icon(url: &str) -> Option<Vec<u8>> {
    let place = host(url)?.to_owned();
    let allowed = |url: &str| host(url).is_some_and(|h| h == place || h == "t2.gstatic.com");
    small(&|url: &str| from(url, &allowed, 20), url, 400_000).ok()
}

/// It follows the way it is led, one step at a time, and looks at each.
fn from(url: &str, allowed: &dyn Fn(&str) -> bool, seconds: u64) -> Opened {
    use std::time::Duration;
    let config = ureq::Agent::config_builder()
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(Duration::from_secs(seconds)))
        .user_agent(concat!("RunApart/", env!("CARGO_PKG_VERSION")));
    // The system's own TLS, and the certificates that it trusts. Elsewhere there is none, and
    // RunApart is not released there.
    #[cfg(any(windows, target_os = "macos"))]
    let config = config.tls_config(
        ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::NativeTls)
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build(),
    );
    let agent = ureq::Agent::from(config.build());
    let mut url = url.to_owned();
    for _ in 0..6 {
        if !allowed(&url) {
            return Err(Trouble::Elsewhere);
        }
        let answer = agent.get(&url).header("Cache-Control", "no-cache").call().map_err(|_| Trouble::Offline)?;
        match answer.status().as_u16() {
            200 => return Ok(Box::new(answer.into_body().into_reader())),
            301 | 302 | 303 | 307 | 308 => {
                let next = answer.headers().get("location").and_then(|l| l.to_str().ok()).unwrap_or_default();
                url = if next.starts_with('/') {
                    let host = url.match_indices('/').nth(2).map_or(url.len(), |(at, _)| at);
                    format!("{}{next}", &url[..host])
                } else {
                    next.to_owned()
                };
            }
            status => return Err(Trouble::Server(status)),
        }
    }
    Err(Trouble::Elsewhere)
}

/// A small file, whole or not at all.
pub fn small(open: &dyn Fn(&str) -> Opened, url: &str, most: u64) -> Result<Vec<u8>, Trouble> {
    let mut bytes = Vec::new();
    open(url)?.take(most + 1).read_to_end(&mut bytes).map_err(|_| Trouble::CutOff)?;
    if bytes.len() as u64 > most { Err(Trouble::Changed) } else { Ok(bytes) }
}

/// Downloads a package next to its place and moves it there only when it is exactly what was
/// announced. `go_on` hears how much is there and says whether to continue.
pub fn package(open: &Open, url: &str, what: &Package, to: &Path, go_on: &dyn Fn(u64) -> bool) -> Result<(), Trouble> {
    if is_there(what, to) {
        return Ok(());
    }
    let part = to.with_extension("part");
    let _ = fs::remove_file(&part);
    let done = write(open, url, what, &part, go_on).and_then(|()| fs::rename(&part, to).map_err(disk));
    if done.is_err() {
        let _ = fs::remove_file(&part);
    }
    done
}

fn write(open: &Open, url: &str, what: &Package, part: &Path, go_on: &dyn Fn(u64) -> bool) -> Result<(), Trouble> {
    // Asked for first, so an answer that never comes leaves nothing behind.
    let mut from = open(url)?;
    let mut options = OpenOptions::new();
    // Never into something that was put there meanwhile.
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(part).map_err(disk)?;
    let (mut sum, mut have, mut buffer) = (Sha256::new(), 0_u64, vec![0; 64 * 1024]);
    loop {
        if !go_on(have) {
            return Err(Trouble::Stopped);
        }
        let n = match from.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return Err(Trouble::CutOff),
        };
        have += n as u64;
        if have > what.size {
            return Err(Trouble::Changed);
        }
        sum.update(&buffer[..n]);
        file.write_all(&buffer[..n]).map_err(disk)?;
    }
    if have < what.size {
        return Err(Trouble::CutOff);
    }
    if keys::text(&sum.finalize()) != what.sha256.to_ascii_lowercase() {
        return Err(Trouble::Changed);
    }
    file.sync_all().map_err(disk)
}

/// Whether this very package lies there. Read again each time: it may have been changed since.
pub fn is_there(what: &Package, file: &Path) -> bool {
    let read = || -> std::io::Result<String> {
        if !fs::symlink_metadata(file)?.is_file() || fs::metadata(file)?.len() != what.size {
            return Ok(String::new());
        }
        let (mut from, mut sum, mut buffer) = (File::open(file)?, Sha256::new(), vec![0; 64 * 1024]);
        loop {
            match from.read(&mut buffer)? {
                0 => break Ok(keys::text(&sum.finalize())),
                n => sum.update(&buffer[..n]),
            }
        }
    };
    read().is_ok_and(|sum| sum == what.sha256.to_ascii_lowercase())
}

#[allow(clippy::needless_pass_by_value)]
fn disk(e: std::io::Error) -> Trouble {
    Trouble::Disk(match e.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "There is not enough free space on this disk.".into(),
        ErrorKind::PermissionDenied => "RunApart may not write into its own data folder.".into(),
        _ => e.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    fn what(bytes: &[u8]) -> Package {
        Package {
            os: "macos".into(),
            arch: "aarch64".into(),
            name: "RunApart-1.dmg".into(),
            size: bytes.len() as u64,
            sha256: keys::text(&Sha256::digest(bytes)).to_uppercase(),
            signer: None,
        }
    }
    fn gives(bytes: &'static [u8]) -> impl Fn(&str) -> Opened {
        move |_| Ok(Box::new(bytes) as Box<dyn Read + Send>)
    }

    #[test]
    fn only_github_over_https() {
        for good in [
            "https://github.com/a/b/releases/latest/download/x",
            "https://release-assets.githubusercontent.com/x?y=https://z",
            "https://objects.githubusercontent.com/x",
        ] {
            assert!(allowed(good), "{good}");
        }
        for bad in [
            "http://github.com/x",
            "https://github.com.example/x",
            "https://github.com@example.org/x",
            "https://github.com:8443/x",
            "https://example.org/github.com",
            "https://.githubusercontent.com/",
            "https://evil.example/.githubusercontent.com",
            "https://a@b.githubusercontent.com/",
            "file:///etc/passwd",
            "",
        ] {
            assert!(!allowed(bad), "{bad}");
        }
    }

    #[test]
    fn a_package_arrives_whole_or_not_at_all() {
        let tmp = tempfile::tempdir().unwrap();
        let to = tmp.path().join("RunApart-1.dmg");
        let empty = || std::fs::read_dir(tmp.path()).unwrap().count() == 0;
        let try_it = |from: &Open| package(from, "x", &what(b"the package"), &to, &|_| true);
        assert_eq!(try_it(&gives(b"the packagE")), Err(Trouble::Changed), "one letter is different");
        assert_eq!(try_it(&gives(b"the package and more")), Err(Trouble::Changed));
        assert_eq!(try_it(&gives(b"the pack")), Err(Trouble::CutOff));
        assert_eq!(try_it(&|_| Err(Trouble::Offline)), Err(Trouble::Offline));
        assert_eq!(package(&gives(b"the package"), "x", &what(b"the package"), &to, &|_| false), Err(Trouble::Stopped));
        assert!(empty(), "nothing of a failure stays");

        try_it(&gives(b"the package")).unwrap();
        assert!(is_there(&what(b"the package"), &to));
        // It is not fetched twice, and one that was changed on the disk is fetched again.
        try_it(&|_| panic!("it is there already")).unwrap();
        std::fs::write(&to, "the packagE").unwrap();
        assert!(!is_there(&what(b"the package"), &to));
        try_it(&gives(b"the package")).unwrap();
        assert!(is_there(&what(b"the package"), &to));
    }

    #[test]
    fn progress_is_told() {
        let tmp = tempfile::tempdir().unwrap();
        let bytes: &'static [u8] = vec![7; 300_000].leak();
        let most = AtomicU64::new(0);
        let told = |n: u64| {
            assert!(n >= most.swap(n, Ordering::Relaxed));
            true
        };
        package(&gives(bytes), "x", &what(bytes), &tmp.path().join("a.dmg"), &told).unwrap();
        assert_eq!(most.load(Ordering::Relaxed), 300_000);
    }

    #[test]
    fn a_small_file_stays_small() {
        assert_eq!(small(&gives(b"1234"), "x", 4).unwrap(), b"1234");
        assert_eq!(small(&gives(b"12345"), "x", 4), Err(Trouble::Changed));
    }
}
