//! Every message here is written for the person using the app.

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
    #[error("{0} is being opened or changed already. Wait a moment and try again.")]
    Busy(String),
    #[error("{0}")]
    Launch(String),
    /// The app did not use the folder it was given.
    #[error("{0}")]
    NotSeparate(String),
    /// The system's bin did not take a folder. Nothing was deleted.
    #[error("{0}")]
    Bin(String),
    /// Not started together with others, and why.
    #[error("Not opened with the others. {0}")]
    Skipped(String),
    /// The files changed after a question was asked, so the answer no longer fits.
    #[error("The list changed since you were asked. Look at it again.")]
    Outdated,
    #[error("The folder of {0} is missing, and with it its login and chats. RunApart did not make a new one.")]
    FolderMissing(String),
    #[error("RunApart's saved list could not be read: {0}")]
    Corrupt(String),
    /// The list is gone or damaged, and the person has to choose what happens.
    #[error("RunApart's list of copies {}.", if .0.damaged { "is damaged" } else { "is missing" })]
    Recover(Recovery),
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// What is there to go on with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recovery {
    pub damaged: bool,
    /// A complete list that was saved earlier: when, and how many copies it has.
    pub backup: Option<(i64, usize)>,
    /// Stands for the exact contents of both files, so an answer only counts for what was shown.
    pub stamp: u64,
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
