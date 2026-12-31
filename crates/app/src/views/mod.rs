//! The screens. They only draw what `App` knows and queue actions; nothing is decided here.

mod about;
mod ask;
mod bar;
mod cards;
mod dialogs;
mod drop;
mod first;
mod home;
mod list;
mod settings;
mod shell;
mod side;
mod update;

pub use ask::LinkDialog;
pub(crate) use settings::setting;
pub(crate) use shell::Room;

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
