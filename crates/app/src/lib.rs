//! The RunApart window. A library, so tests can draw every screen without a display.

pub mod app;
pub mod glass;
pub mod icon;
pub mod jobs;
pub mod parts;
pub mod queue;
pub(crate) mod symbols;
pub mod theme;
#[cfg(any(target_os = "macos", windows))]
pub mod tray;
mod views;

pub use app::App;
