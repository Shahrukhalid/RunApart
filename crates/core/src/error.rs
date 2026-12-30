//! Errors are written for the person using the app: what happened and what to do next.

use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("{0} was not found.")]
    NotFound(String),
    #[error("{0}")]
    Blocked(String),
    /// The route is known, but nothing has shown yet that it keeps accounts apart on this build.
    #[error("{app} {version} has not been checked on this computer yet. Run the separation check first.")]
    CheckNeeded { adapter: String, app: String, version: String },
    #[error("{0} is already being opened. Wait a moment and try again.")]
    Busy(String),
    #[error("{0}")]
    Launch(String),
    /// The browser runs but did not answer in time. That says nothing about separation, so it is
    /// neither a pass nor a failure.
    #[error(
        "{0} is open but did not answer in time, so the check has no result. The computer may be busy. Try again in a moment."
    )]
    NoAnswer(String),
    #[error("RunApart's saved list could not be read: {0}")]
    Corrupt(String),
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

impl Error {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }
    pub fn blocked(message: impl Into<String>) -> Self {
        Self::Blocked(message.into())
    }
    pub fn launch(message: impl Into<String>) -> Self {
        Self::Launch(message.into())
    }
    pub fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Self {
        let path = path.into();
        move |source| Self::Io { path, source }
    }
}
