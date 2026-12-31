//! The screens. They only draw what `App` knows and queue actions; nothing is decided here.

mod about;
mod dialogs;
mod drop;
mod first;
mod home;
mod list;
mod settings;
mod shell;
mod side;
mod update;

pub(crate) use shell::{Apps, Room};

use runapart_core::adapter;
use runapart_core::engine::Draft;
use runapart_core::model::Profile;

pub(crate) fn look(profile: &Profile) -> Draft {
    Draft { label: profile.label.clone(), color: profile.color, icon: profile.icon }
}

pub(crate) fn title_of(profile: &Profile) -> String {
    adapter::get(&profile.app).map_or_else(|| profile.label.clone(), |a| a.title(&profile.label))
}

pub(crate) fn app_name(profile: &Profile) -> &str {
    adapter::get(&profile.app).map_or(&profile.app, |a| a.name)
}

pub(crate) fn short_name(profile: &Profile) -> &str {
    adapter::get(&profile.app).map_or(&profile.app, |a| a.short_name())
}

/// "Claude, ChatGPT and VS Code".
pub(crate) fn list_of(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}
