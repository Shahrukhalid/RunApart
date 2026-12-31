//! The RunApart window. A library, so tests can draw every screen without a display.

pub mod app;
pub mod glass;
pub mod icon;
pub mod jobs;
#[cfg(target_os = "macos")]
pub mod menu;
pub mod news;
pub mod parts;
pub mod queue;
pub mod setup;
pub(crate) mod symbols;
pub mod theme;
#[cfg(any(target_os = "macos", windows))]
pub mod tray;
mod views;

pub use app::App;
pub use views::LinkDialog;
