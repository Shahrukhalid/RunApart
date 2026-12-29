//! RunApart core: named profiles for apps and websites, each with its own folder.
//!
//! The window app and the command line both go through [`engine::Engine`], so the same checks
//! apply everywhere.

pub mod adapter;
pub mod bundle;
pub mod catalog;
pub mod engine;
pub mod error;
pub mod fixture;
pub mod icon_file;
pub mod model;
pub mod paths;
pub mod platform;
pub mod process;
pub mod separation;
pub mod site;
pub mod store;
pub mod text;

pub use engine::Engine;
pub use error::{Error, Result};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
