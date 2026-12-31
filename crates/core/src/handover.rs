//! A link that the browser sends to an app, for example at the end of a sign-in, and which of its
//! copies gets it.
//!
//! The system knows one receiver for each kind of link, and that would be whichever copy it finds
//! first. So as long as an app has copies, RunApart is the receiver. It asks the person, passes the
//! link on as it came, and forgets it. A link is never saved, logged or shown.

use std::fmt;
use std::path::PathBuf;

use uuid::Uuid;

use crate::adapter::{self, ADAPTERS, Adapter};
use crate::engine::{Engine, known, missing};
use crate::error::{Error, Result};
use crate::model::{Packaging, SignIn};
use crate::platform::{self, Taken};
use crate::process::RunState;

/// More than any sign-in needs, and less than a command line takes.
const LONGEST: usize = 16_000;

/// A link that belongs to one of the supported apps.
#[derive(Clone, PartialEq, Eq)]
pub struct Link {
    text: String,
    app: &'static str,
}

impl fmt::Debug for Link {
    /// It can hold the key to an account, so only its app is ever written anywhere.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Link({})", self.app)
    }
}

impl Link {
    /// Nothing but a plain address of a known kind gets through.
    pub fn read(text: &str) -> Option<Self> {
        let plain = |b: u8| b.is_ascii_graphic() && !matches!(b, b'"' | b'<' | b'>' | b'`' | b'\\');
        if text.len() > LONGEST || !text.bytes().all(plain) {
            return None;
        }
        Some(Self { text: text.to_owned(), app: adapter::of_link(text)?.id })
    }

    pub fn adapter(&self) -> Option<&'static Adapter> {
        adapter::get(self.app)
    }
}

/// Who could be meant.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Receivers {
    /// Open copies. Those that wait for a sign-in come first, then the one opened last.
    pub copies: Vec<Uuid>,
    /// Where the normal app is, if it is installed.
    pub normal: Option<PathBuf>,
}

impl Engine {
    pub fn receivers(&self, link: &Link) -> Result<Receivers> {
        let metadata = self.metadata()?;
        let states = self.states()?;
        let open = |id: &Uuid| matches!(states.get(id), Some(RunState::Running(_)));
        let mut copies: Vec<_> = metadata.profiles.iter().filter(|p| p.app == link.app && open(&p.id)).collect();
        copies.sort_by_key(|p| (p.sign_in == SignIn::Confirmed, std::cmp::Reverse(p.last_opened)));
        Ok(Receivers {
            copies: copies.into_iter().map(|p| p.id).collect(),
            normal: self.places(known(link.app)?).into_iter().next().map(|app| app.path),
        })
    }

    /// Passes a link on, to one open copy or to the normal app.
    pub fn pass_on(&self, link: &Link, to: Option<Uuid>) -> Result<()> {
        match to {
            Some(id) => self.pass_to_copy(link, id),
            None => self.pass_to_normal(link),
        }
    }

    fn pass_to_copy(&self, link: &Link, id: Uuid) -> Result<()> {
        let metadata = self.metadata()?;
        let profile = metadata.profile(id).ok_or_else(missing)?;
        if profile.app != link.app {
            return Err(Error::blocked("This link belongs to another app."));
        }
        // Without its window nothing waits for the link, and a sign-in cannot be finished later.
        let Some((proc, profile)) = self.running(id)? else {
            return Err(Error::blocked(format!(
                "{} is not open any more. Open it and sign in once more.",
                profile.label
            )));
        };
        self.hand(link, &profile, proc.pid)
    }

    #[cfg(target_os = "macos")]
    fn hand(&self, link: &Link, _profile: &crate::model::Profile, pid: u32) -> Result<()> {
        platform::send_link(pid, &link.text)?;
        platform::focus(pid);
        Ok(())
    }

    /// Started once more on the same folder, the app gives the link to the copy that is open there.
    #[cfg(not(target_os = "macos"))]
    fn hand(&self, link: &Link, profile: &crate::model::Profile, _pid: u32) -> Result<()> {
        use crate::process::{Asked, ask_again};
        let adapter = known(link.app)?;
        let dir = self.data().profile_dir(&profile.dir)?;
        let plan = adapter.plan(&self.find(adapter, Some(&dir))?, &dir)?;
        match ask_again(&adapter.with_link(plan, &link.text))? {
            Asked::HandedOver | Asked::Unclear => Ok(()),
            Asked::ClosedAgain => Err(Error::launch(format!(
                "{} did not take the link. Close it, open it again and sign in once more.",
                profile.label
            ))),
        }
    }

    fn pass_to_normal(&self, link: &Link) -> Result<()> {
        let adapter = known(link.app)?;
        // A Mac would give it to any open copy, so the normal app is started or found first.
        #[cfg(target_os = "macos")]
        {
            use crate::engine::Opened;
            let pid = match self.open_normal(adapter.id)? {
                Opened::Started(pid) => Some(pid),
                _ => match self.look()?.originals.get(adapter.id) {
                    Some(RunState::Running(pid)) => Some(*pid),
                    _ => None,
                },
            };
            let pid = pid.ok_or_else(|| Error::launch(format!("{} did not open.", adapter.name)))?;
            platform::send_link(pid, &link.text)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let plan = crate::adapter::LaunchPlan::normal(&self.find(adapter, None)?);
            platform::spawn(&adapter.with_link(plan, &link.text)).map(drop)
        }
    }

    /// Takes the links of apps that have copies, and gives back those of all others. Many apps take
    /// theirs again at every start, so this is looked at all the time.
    pub fn tend_links(&self) -> Result<()> {
        let Some(program) = self.asker() else { return Ok(()) };
        let metadata = self.metadata()?;
        let mut trouble = None;
        for adapter in ADAPTERS.iter().filter(|a| !a.links.is_empty()) {
            let wanted = metadata.settings.ask_links && metadata.profiles.iter().any(|p| p.app == adapter.id);
            let app = self.places(adapter).into_iter().next();
            for scheme in adapter.links {
                let result = match (platform::takes_links(scheme, program), &app, wanted) {
                    (Taken::Others, Some(app), true) => {
                        platform::take_links(scheme, program, app.packaging == Packaging::WindowsPackage)
                    }
                    (Taken::Ours | Taken::Asks, _, false) => {
                        let path: Option<PathBuf> = app.as_ref().map(|a| a.path.clone());
                        platform::return_links(scheme, path.as_deref())
                    }
                    _ => Ok(()),
                };
                trouble = trouble.or(result.err());
            }
        }
        trouble.map_or(Ok(()), Err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_links_of_known_apps_get_through() {
        assert_eq!(Link::read("claude://login/x?code=a%20b#c").unwrap().app, "claude-desktop");
        assert!(Link::read("Cursor://anysphere/x").is_some());
        for bad in [
            "https://claude.ai/",
            "claude://a b",
            "claude://a\nb",
            "claude://a\" --user-data-dir=/x",
            "claude://\u{202e}x",
            "file:///x",
            "--user-data-dir=/x",
            "",
        ] {
            assert!(Link::read(bad).is_none(), "{bad:?}");
        }
        assert!(Link::read(&format!("claude://{}", "a".repeat(LONGEST))).is_none());
    }

    #[test]
    fn a_link_is_never_written_out() {
        let link = Link::read("claude://login?code=secret").unwrap();
        assert!(!format!("{link:?}").contains("secret"));
    }
}
