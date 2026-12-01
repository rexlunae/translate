//! What one file's translation did.
//!
//! An [`Outcome`] is the result for one path: the bytes to write, and the
//! prose runs that were translated on the way. A caller that only wants the
//! bytes takes [`Outcome::bytes`]; a caller that wants to report takes the
//! labels, and still gets the bytes.

use std::path::{Path, PathBuf};

/// One file's translation: where it came from, and what came out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The path the content came from: the file itself, or
    /// `archive.zip!member.txt` for something inside a container.
    pub path: PathBuf,
    /// The bytes to write: the source with its prose translated.
    pub output: Vec<u8>,
    /// Which runs of prose were translated, and which were left because they
    /// could not be.
    pub runs: Vec<Run>,
}

/// One prose run's fate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// Where in the file the run sits, as a human would find it: a line
    /// number, or a member's name.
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

    /// Whether anything changed.
    pub fn changed(&self) -> bool {
        self.runs.iter().any(|run| run.crossed.is_some())
    }
}
