//! The product catalog: names, links and research notes. Display and search only.
//!
//! Nothing in the catalog can start a program. A record's `enabled` flag is read so the format
//! stays strict, and then ignored: opening anything needs an adapter from `adapter.rs`.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde::Deserialize;

use crate::error::{Error, Result};
use crate::site::Site;
use crate::text::is_hidden;

const BUILT_IN: &str = include_str!("../data/catalog.json");
const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_ENTRIES: usize = 2_000;

/// Web presets whose address was reviewed. Everything else goes through "Add website", where the
/// person sees and confirms the host name.
pub const REVIEWED_WEB: &[&str] = &[
    "chatgpt",
    "claude",
    "cursor-cloud-agents",
    "deepseek-chat",
    "google-gemini",
    "grok",
    "kimi",
    "microsoft-copilot",
    "perplexity",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Surface {
    Web,
    Desktop,
    Cli,
    Extension,
    Browser,
    Local,
}

impl Surface {
    pub fn label(self) -> &'static str {
        match self {
            Self::Web => "Website",
            Self::Desktop => "Desktop app",
            Self::Cli => "Terminal tool",
            Self::Extension => "Extension",
            Self::Browser => "Browser",
            Self::Local => "Local service",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Priority {
    P0,
    P1,
    P2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Review {
    WebReview,
    CommunityLead,
    DocumentedSetting,
    InspectApp,
    InspectBrowser,
    InspectCli,
    InspectHost,
    InspectService,
    SharedLoginHold,
    LifecycleHold,
}

impl Review {
    /// Plain-language state shown in search results.
    pub fn summary(self) -> &'static str {
        match self {
            Self::WebReview => "Opens as a website in a separate browser profile.",
            Self::CommunityLead => "Others report a way to separate accounts. Not confirmed here.",
            Self::DocumentedSetting => "The maker documents a setting for a separate data folder.",
            Self::InspectApp | Self::InspectBrowser | Self::InspectCli => {
                "Not looked at yet. Ask for it with an app request."
            }
            Self::InspectHost => "Runs inside another app, so accounts depend on that app.",
            Self::InspectService => "A shared local service. Separate windows would use the same data.",
            Self::SharedLoginHold => "Its sign-in is shared across windows, so accounts cannot be kept apart.",
            Self::LifecycleHold => "The maker is ending or changing this product.",
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub surface: Surface,
    pub category: String,
    pub priority: Priority,
    pub review: Review,
    pub source: String,
    #[serde(default)]
    pub candidate_url: Option<String>,
    #[serde(default)]
    pub related_web_id: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// Never consulted. See the module notes.
    #[serde(rename = "enabled")]
    _enabled: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    schema_version: u32,
    as_of: String,
    project: String,
    #[serde(rename = "purpose")]
    _purpose: String,
    entries: Vec<Entry>,
}

#[derive(Debug)]
pub struct Catalog {
    pub as_of: String,
    pub entries: Vec<Entry>,
    by_id: HashMap<String, usize>,
}

impl Catalog {
    pub fn built_in() -> &'static Self {
        static CATALOG: OnceLock<Catalog> = OnceLock::new();
        // Checked by a unit test, so a bad edit cannot ship.
        CATALOG.get_or_init(|| Self::parse(BUILT_IN).expect("built-in catalog is valid"))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let bad = |why: String| Error::invalid(format!("The catalog is not valid: {why}"));
        if text.len() > MAX_BYTES {
            return Err(bad("it is too large".into()));
        }
        let doc: Document = serde_json::from_str(text).map_err(|e| bad(e.to_string()))?;
        if doc.schema_version != 1 || doc.project != "RunApart" {
            return Err(bad("unknown format".into()));
        }
        if doc.as_of.parse::<jiff::civil::Date>().is_err() {
            return Err(bad("the date is wrong".into()));
        }
        if doc.entries.is_empty() || doc.entries.len() > MAX_ENTRIES {
            return Err(bad("unexpected number of records".into()));
        }
        let mut by_id = HashMap::new();
        for (index, entry) in doc.entries.iter().enumerate() {
            validate(entry).map_err(|why| bad(format!("{}: {why}", entry.id.escape_debug())))?;
            if by_id.insert(entry.id.clone(), index).is_some() {
                return Err(bad(format!("{} appears twice", entry.id)));
            }
        }
        // One searchable name must not lead to two different products of the same kind.
        let mut names = HashSet::new();
        for entry in &doc.entries {
            for name in std::iter::once(&entry.name).chain(&entry.aliases) {
                if !names.insert((name.to_lowercase(), entry.surface)) {
                    return Err(bad(format!("the name {name} is used twice")));
                }
            }
            if let Some(related) = &entry.related_web_id {
                let target = by_id.get(related).map(|&i| &doc.entries[i]);
                if related == &entry.id || target.is_none_or(|t| t.surface != Surface::Web) {
                    return Err(bad(format!("{} points to a missing website", entry.id)));
                }
            }
        }
        Ok(Self { as_of: doc.as_of, entries: doc.entries, by_id })
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.by_id.get(id).map(|&i| &self.entries[i])
    }

    /// Name, former name or part of either. Best matches first, then by priority.
    pub fn search(&self, query: &str) -> Vec<&Entry> {
        let query = query.trim().to_lowercase();
        let mut hits: Vec<(u8, &Entry)> = self
            .entries
            .iter()
            .filter_map(|e| {
                let rank =
                    std::iter::once(&e.name).chain(&e.aliases).filter_map(|n| rank(&n.to_lowercase(), &query)).min()?;
                Some((rank, e))
            })
            .collect();
        hits.sort_by(|a, b| (a.0, a.1.priority, &a.1.name).cmp(&(b.0, b.1.priority, &b.1.name)));
        hits.into_iter().map(|(_, e)| e).collect()
    }
}

fn rank(name: &str, query: &str) -> Option<u8> {
    if name == query {
        Some(0)
    } else if name.starts_with(query) {
        Some(1)
    } else if name.split([' ', '-', '.']).any(|word| word.starts_with(query)) {
        Some(2)
    } else if name.contains(query) {
        Some(3)
    } else {
        None
    }
}

fn validate(entry: &Entry) -> std::result::Result<(), String> {
    let id_ok = (1..=64).contains(&entry.id.len())
        && entry.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !entry.id.starts_with('-')
        && !entry.id.ends_with('-');
    if !id_ok {
        return Err("bad identifier".into());
    }
    let text = |value: &str, max: usize| {
        !value.trim().is_empty() && value.chars().count() <= max && !value.chars().any(is_hidden)
    };
    if !text(&entry.name, 60) || !text(&entry.category, 40) {
        return Err("bad name or category".into());
    }
    if entry.aliases.len() > 8 || !entry.aliases.iter().all(|a| text(a, 60)) {
        return Err("bad former names".into());
    }
    if entry.note.as_deref().is_some_and(|n| !text(n, 400)) {
        return Err("bad note".into());
    }
    let source = url::Url::parse(&entry.source).map_err(|_| "bad source link")?;
    if source.scheme() != "https"
        || !source.username().is_empty()
        || source.password().is_some()
        || source.host_str().is_none()
        || entry.source.len() > 300
    {
        return Err("bad source link".into());
    }
    match (&entry.candidate_url, entry.surface) {
        (Some(url), Surface::Web) => {
            Site::parse(url).map_err(|e| e.to_string())?;
        }
        (None, Surface::Web) => return Err("a website needs an address".into()),
        (Some(_), _) => return Err("only websites have an address".into()),
        (None, _) => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_catalog_is_valid() {
        let catalog = Catalog::built_in();
        assert_eq!(catalog.entries.len(), 233);
        for id in REVIEWED_WEB {
            let entry = catalog.get(id).unwrap();
            assert_eq!(entry.surface, Surface::Web);
        }
    }

    #[test]
    fn finds_products_by_former_name() {
        let first = |q: &str| Catalog::built_in().search(q).first().map(|e| e.id.as_str());
        assert_eq!(first("notebooklm"), Some("gemini-notebook"));
        assert_eq!(first("Windsurf"), Some("devin-desktop"));
        assert_eq!(first("visual studio code"), Some("vs-code"));
        assert_eq!(first("Cursor"), Some("cursor"));
        assert_eq!(first("Grok Build"), Some("cursor"));
        assert_eq!(first("no such product"), None);
    }

    fn one(fields: &str) -> Result<Catalog> {
        Catalog::parse(&format!(
            r#"{{"schema_version":1,"as_of":"2026-12-29","project":"RunApart","purpose":"x","entries":[{{{fields}}}]}}"#
        ))
    }

    const GOOD: &str = r#""id":"a","name":"A","surface":"desktop","category":"desktop","priority":"P0","review":"inspect-app","source":"https://example.com""#;

    #[test]
    fn rejects_anything_that_looks_like_an_instruction() {
        assert!(one(&format!(r#"{GOOD},"enabled":false"#)).is_ok());
        for extra in [r#""command":"rm -rf""#, r#""args":["--x"]"#, r#""env":{"HOME":"/"}"#, r#""path":"/bin/sh""#] {
            assert!(one(&format!(r#"{GOOD},"enabled":false,{extra}"#)).is_err(), "{extra}");
        }
    }

    #[test]
    fn an_enabled_flag_grants_nothing() {
        let catalog = one(&format!(r#"{GOOD},"enabled":true"#)).unwrap();
        assert!(crate::adapter::for_catalog(&catalog.entries[0].id).is_none());
    }

    #[test]
    fn rejects_malformed_records() {
        for (from, to) in [
            (r#""id":"a""#, r#""id":"../a""#),
            (r#""name":"A""#, r#""name":"A\u202e""#),
            (r#""name":"A""#, r#""name":"""#),
            ("https://example.com", "http://example.com"),
            ("https://example.com", "javascript:alert(1)"),
            ("https://example.com", "https://user:pw@example.com"),
            (r#""surface":"desktop""#, r#""surface":"web""#),
            (r#""surface":"desktop""#, r#""related_web_id":"b","surface":"desktop""#),
        ] {
            let fields = GOOD.replace(from, to);
            assert!(one(&format!(r#"{fields},"enabled":false"#)).is_err(), "{to}");
        }
        assert!(Catalog::parse("[]").is_err());
        assert!(Catalog::parse(&" ".repeat(MAX_BYTES + 1)).is_err());
    }
}
