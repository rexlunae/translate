//! The error type every fallible call in this crate returns.

use std::fmt;
use std::path::PathBuf;

/// What went wrong, with enough context to say it in one sentence.
///
/// This crate never panics on input it was given: a file it cannot read, a
/// subtitle it cannot parse and a path it cannot open are all errors a caller
/// can report and go on from. The one thing it will not do is guess: a
/// language it cannot name is an error, not a default.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// A string was not a well-formed language tag.
    Language {
        /// What was given.
        given: String,
        /// What uast's tag parser said.
        reason: String,
    },
    /// A file could not be read or written.
    File {
        /// The path involved.
        path: PathBuf,
        /// The operating system's reason.
        reason: std::io::Error,
    },
    /// A container (an archive or a document package) could not be read.
    Container {
        /// A name for what was being read: a path, or a member inside one.
        what: String,
        /// The underlying reason, already described.
        reason: String,
    },
    /// A reader recognised the file's language but could not read it.
    Unreadable {
        /// The format's name.
        format: &'static str,
        /// Where reading stopped.
        reason: String,
    },
    /// A configured external translation engine failed.
    Engine {
        /// The engine executable or mode.
        what: String,
        /// The operating system or engine's reason.
        reason: String,
    },
}

impl Error {
    pub(crate) fn language(given: &str, reason: impl fmt::Display) -> Self {
        Self::Language {
            given: given.to_string(),
            reason: reason.to_string(),
        }
    }

    pub(crate) fn file(path: impl Into<PathBuf>, reason: std::io::Error) -> Self {
        Self::File {
            path: path.into(),
            reason,
        }
    }

    pub(crate) fn container(what: impl fmt::Display, reason: impl fmt::Display) -> Self {
        Self::Container {
            what: what.to_string(),
            reason: reason.to_string(),
        }
    }

    pub(crate) fn unreadable(format: &'static str, reason: impl fmt::Display) -> Self {
        Self::Unreadable {
            format,
            reason: reason.to_string(),
        }
    }

    pub(crate) fn engine(what: impl Into<String>, reason: impl fmt::Display) -> Self {
        Self::Engine {
            what: what.into(),
            reason: reason.to_string(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Language { given, reason } => {
                write!(formatter, "{given:?} is not a language tag: {reason}")
            }
            Self::File { path, reason } => write!(formatter, "{}: {reason}", path.display()),
            Self::Container { what, reason } | Self::Engine { what, reason } => {
                write!(formatter, "{what}: {reason}")
            }
            Self::Unreadable { format, reason } => {
                write!(formatter, "a {format} file was not read: {reason}")
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::File { reason, .. } => Some(reason),
            _ => None,
        }
    }
}
