//! What one file's translation did.
//!
//! An [`Outcome`] is the result for one path: the bytes to write, the prose
//! runs that were translated on the way, and a [`Verdict`] saying *why* the
//! file came back as it did.
//!
//! The verdict exists because "changed nothing" has several causes, and a file
//! that silently comes back byte for byte is the one case a user will not
//! notice until much later.

use std::path::{Path, PathBuf};

/// One file's translation: where it came from, and what came out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The path the content came from: the file itself, or
    /// `archive.zip!member.txt` for something inside a container.
    pub path: PathBuf,
    /// The bytes to write: the source with its prose translated.
    pub output: Vec<u8>,
    /// One entry per run of prose that was read.
    pub runs: Vec<Run>,
    /// Why the file came back as it did.
    pub verdict: Verdict,
}

/// What happened to one file, in one word.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Verdict {
    /// Prose was read, and every run was rewritten.
    Translated,
    /// Prose was read, and at least one run was left as it was: the run was
    /// in a language uast's detector did not settle, or in one the word table
    /// does not reach.
    Partly,
    /// The file was read and holds no prose: a source file without comments
    /// or string literals, an empty document.
    NoProse,
    /// Prose was read, but no bytes could be changed with the words and
    /// translation table currently available.
    Untranslated,
    /// The bytes are not text and were copied through untouched.
    Binary,
    /// The bytes are a container no uast reader reads. Copied through and
    /// named, so the answer is "nobody reads this yet" rather than "no prose".
    Unsupported(crate::format::Unsupported),
    /// The bytes are a container family this tool does not walk (for example
    /// TAR). Copied through unchanged.
    UnsupportedContainer,
    /// The reader for this format rejected the file; it was copied through
    /// unchanged rather than guessed at.
    Unreadable(String),
}

impl Verdict {
    /// Whether a translation was made: every run rewritten, or some of them.
    pub const fn translated(&self) -> bool {
        matches!(self, Self::Translated | Self::Partly)
    }

    /// A sentence a person can read, or `None` when the file translated.
    pub fn reason(&self) -> Option<String> {
        match self {
            Self::Translated | Self::Partly => None,
            Self::NoProse => Some("no prose in this file".to_string()),
            Self::Untranslated => {
                Some("prose found, but no sentence could be translated".to_string())
            }
            Self::Binary => Some("binary file; nothing to translate".to_string()),
            Self::Unsupported(format) => Some(format!(
                "unsupported format: {} is not read by uast yet \
                 (see https://github.com/rexlunae/uast/issues/384)",
                format.name()
            )),
            Self::UnsupportedContainer => {
                Some("unsupported container: this build reads ZIP containers only".to_string())
            }
            Self::Unreadable(why) => Some(format!("the reader rejected this file: {why}")),
        }
    }
}

/// One prose run's fate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// Where in the file the run sits, as a human would find it.
    pub at: String,
    /// The language it was read as, and the language it was written in, when
    /// the run was read at all.
    pub crossed: Option<(crate::Language, crate::Language)>,
    /// Whether any byte of the run changed.
    pub rewrote: bool,
}

impl Outcome {
    /// The path this came from.
    pub fn name(&self) -> &Path {
        &self.path
    }

    /// The bytes to write.
    pub fn bytes(&self) -> &[u8] {
        &self.output
    }

    /// Why the file came back as it did.
    pub fn verdict(&self) -> &Verdict {
        &self.verdict
    }

    /// Whether any run of prose was actually rewritten.
    pub fn changed(&self) -> bool {
        self.runs.iter().any(|run| run.rewrote)
    }
}
