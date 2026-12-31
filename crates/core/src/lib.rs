//! RunApart core: several copies of one desktop app, each with its own folder and login.

pub mod adapter;
pub mod added;
pub mod bundle;
pub mod engine;
pub mod error;
pub mod handover;
pub mod icon_file;
pub mod links;
pub mod model;
pub mod paths;
pub mod platform;
pub mod process;
pub mod program;
pub mod store;
pub mod text;

pub use engine::Engine;
pub use error::{Error, Result};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
