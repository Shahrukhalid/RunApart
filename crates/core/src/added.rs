//! Apps that the person added, and websites from before 0.8. They are started like the supported ones, each copy with a
//! folder of its own, and the same check says whether the app keeps to it.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::adapter::{self, ADAPTERS, Adapter, MacMatch, Place, WindowsMatch};
use crate::error::Result;
use crate::text::{MAX_LABEL_CHARS, clean_label};

/// More than anybody needs, and few enough to look for all of them quickly.
pub const MOST: usize = 60;
const START: &str = "own-";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Added {
    pub id: String,
    pub name: String,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum What {
    /// Only from version 0.7. No new ones are added.
    Site { address: String },
    MacApp {
        bundle: String,
        /// Who signed it when it was added. Nobody else may take its place later.
        team: String,
        #[serde(default)]
        editor: bool,
    },
    WindowsApp {
        program: PathBuf,
        /// `None`: it had no signature when it was added.
        signer: Option<String>,
        #[serde(default)]
        editor: bool,
    },
}

/// The description of each added app stays for as long as RunApart runs, like those that are built in.
static MADE: Mutex<BTreeMap<String, &'static Adapter>> = Mutex::new(BTreeMap::new());

pub fn get(id: &str) -> Option<&'static Adapter> {
    MADE.lock().unwrap_or_else(PoisonError::into_inner).get(id).copied()
}

pub fn is_added(id: &str) -> bool {
    id.starts_with(START)
}

fn keep(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

const NOT_TRIED: &str = "You added this app yourself. RunApart looks whether each copy keeps to its own folder, but nobody has tried it with several accounts. Look at the account in each window.";
const ITS_SIGN_IN: &str = "If it signs in through your browser, the answer can reach your normal app instead of this copy. Then use a code or the login inside the window, if it has one.";

impl Added {
    pub fn new(name: &str, what: What) -> Result<Self> {
        let name: String = name.trim().chars().take(MAX_LABEL_CHARS).collect();
        Ok(Self { id: format!("{START}{}", Uuid::new_v4().simple()), name: clean_label(&name)?, what })
    }

    pub fn adapter(&self) -> &'static Adapter {
        let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
        made.entry(self.id.clone()).or_insert_with(|| Box::leak(Box::new(self.describe())))
    }

    fn describe(&self) -> Adapter {
        let (id, name) = (keep(&self.id), keep(&self.name));
        let app = |mac, windows, editor| Adapter {
            id,
            name,
            mac,
            windows,
            linux: &[],
            extensions: editor,
            revision: 1,
            accounts_tried: None,
            web: None,
            own_home: false,
            fixed_folder: None,
            links: &[],
            before_link: &[],
            hands_over: false,
            renames_itself: false,
            env: &[],
            proof: &["d"],
            website: "",
            sign_in: ITS_SIGN_IN,
            shared: NOT_TRIED,
        };
        match &self.what {
            What::Site { address } => {
                let sum = address.bytes().fold(7_usize, |sum, b| (sum * 31 + usize::from(b)) % 9973);
                let letters: String = self.name.chars().filter(|c| c.is_alphanumeric()).take(2).collect();
                adapter::web(id, name, keep(address), keep(&letters.to_uppercase()), COLOURS[sum % COLOURS.len()])
            }
            What::MacApp { bundle, team, editor } => {
                let place = MacMatch { bundle: keep(bundle), team: keep(team) };
                app(Box::leak(Box::new([place])), &[], *editor)
            }
            What::WindowsApp { program, signer, editor } => {
                let places = Box::leak(Box::new([Place::Exact(keep(&program.to_string_lossy()))]));
                let place = WindowsMatch { signer: signer.as_deref().map(keep), places };
                app(&[], Box::leak(Box::new([place])), *editor)
            }
        }
    }
}

const COLOURS: [[u8; 3]; 6] = [
    [0x1F, 0x5F, 0xA8],
    [0x2A, 0x6B, 0x4A],
    [0xA8, 0x32, 0x5A],
    [0x6A, 0x45, 0xA6],
    [0x9A, 0x4B, 0x12],
    [0x33, 0x4A, 0x5E],
];

/// Whether RunApart supports it already, by what its maker calls it.
pub fn is_supported(what: &What) -> bool {
    match what {
        What::Site { .. } => false,
        What::MacApp { bundle, .. } => ADAPTERS.iter().flat_map(|a| a.mac).any(|m| m.bundle == bundle),
        What::WindowsApp { program, .. } => {
            let own = program.file_name().unwrap_or_default().to_string_lossy();
            let mut names = ADAPTERS.iter().flat_map(|a| a.windows).flat_map(|w| w.places);
            names.any(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(&own)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site() -> Added {
        Added::new("Example", What::Site { address: "https://chat.example.com/".into() }).unwrap()
    }

    #[test]
    fn an_added_app_is_started_like_the_others() {
        let site = site();
        let adapter = site.adapter();
        assert!(std::ptr::eq(adapter, site.adapter()), "made once");
        assert_eq!(adapter::get(&site.id).unwrap().name, "Example");
        assert_eq!(adapter.web.unwrap().address, "https://chat.example.com/");
        let app =
            Added::new("Some App", What::MacApp { bundle: "a.b".into(), team: "T".into(), editor: true }).unwrap();
        assert!(app.adapter().extensions && app.adapter().mac[0].bundle == "a.b");
        assert!(is_added(&app.id) && ADAPTERS.iter().all(|a| !is_added(a.id)));
        assert!(Added::new("  ", What::Site { address: String::new() }).is_err());
    }

    #[test]
    fn what_is_supported_is_not_offered_again() {
        let mac = |bundle: &str| What::MacApp { bundle: bundle.into(), team: "T".into(), editor: false };
        assert!(is_supported(&mac("com.anthropic.claudefordesktop")) && !is_supported(&mac("a.b")));
    }

    #[test]
    fn it_is_kept_in_the_list() {
        let app = site();
        let text = serde_json::to_string(&app).unwrap();
        assert!(text.contains(r#""kind":"site""#));
        assert_eq!(serde_json::from_str::<Added>(&text).unwrap(), app);
    }
}
