//! The file layer: a path or a byte string in, the translated bytes out.
//!
//! [`File::translate`] is the one call most callers need. It reads the file,
//! [decides what it is](crate::format::shape) — binary, text uast reads, or a
//! zip container — translates what can be translated, and hands back the
//! bytes with a report of the prose it crossed.
//!
//! [`tree`] walks a path that may be a directory, so a project can be
//! translated in one call.

use std::path::{Path, PathBuf};

use crate::Error;
use crate::Language;
use crate::ProseReader;
use crate::Translator;
use crate::format::{Shape, shape};
use crate::outcome::{Outcome, Run, Verdict};
use crate::text::translate_text_with_source_fallback;
use crate::walk::Walk;

/// One file, as it was given to be translated.
#[derive(Debug, Clone, Copy)]
pub struct File;

impl File {
    /// `path`, translated into `target`.
    ///
    /// A binary file comes back byte for byte. A text file comes back with
    /// its prose translated and every other byte as it was. An archive comes
    /// back with each member translated in turn.
    pub fn translate(
        path: impl AsRef<Path>,
        reader: &ProseReader,
        translator: &Translator,
        target: &Language,
    ) -> Result<Outcome, Error> {
        Self::translate_with_source(path, reader, translator, None, target)
    }

    /// `path`, translated into `target`. If uast cannot decide the source for
    /// a prose run, `source` is the caller's explicit assertion about its
    /// language. Without one, the run is left untouched rather than guessed.
    pub fn translate_with_source(
        path: impl AsRef<Path>,
        reader: &ProseReader,
        translator: &Translator,
        source: Option<&Language>,
        target: &Language,
    ) -> Result<Outcome, Error> {
        let path = path.as_ref();
        let bytes = std::fs::read(path).map_err(|error| Error::file(path, error))?;
        File::translate_bytes_with_source(path, &bytes, reader, translator, source, target)
    }

    /// `bytes`, which came from `path`, translated into `target`.
    ///
    /// The path is used for its name and extension only, which is how a pipe
    /// can name the format of what it carries. The file's own language is
    /// the one uast's detector names for it, and the walk is made with that
    /// language, not with `target`: a file is translated *from* where it is.
    pub fn translate_bytes(
        path: impl AsRef<Path>,
        bytes: &[u8],
        reader: &ProseReader,
        translator: &Translator,
        target: &Language,
    ) -> Result<Outcome, Error> {
        Self::translate_bytes_with_source(path, bytes, reader, translator, None, target)
    }

    /// `bytes` from `path`, translated into `target`, with an optional source
    /// language the caller explicitly supplied for uast-undecided prose.
    pub fn translate_bytes_with_source(
        path: impl AsRef<Path>,
        bytes: &[u8],
        reader: &ProseReader,
        translator: &Translator,
        explicit_source: Option<&Language>,
        target: &Language,
    ) -> Result<Outcome, Error> {
        Self::translate_named_bytes(path, bytes, reader, translator, explicit_source, target)
    }

    /// `bytes` named `name` (for example, `stdin`) translated into `target`.
    /// This constructs the same full [`Outcome`] as the path-based methods,
    /// including the verdict used to report an unchanged result.
    pub fn translate_named_bytes(
        name: impl AsRef<Path>,
        bytes: &[u8],
        reader: &ProseReader,
        translator: &Translator,
        explicit_source: Option<&Language>,
        target: &Language,
    ) -> Result<Outcome, Error> {
        let path = name.as_ref().to_path_buf();
        let name = path.to_string_lossy().into_owned();
        let (output, runs, verdict) =
            translate_bytes(&name, bytes, reader, translator, explicit_source, target)?;
        Ok(Outcome {
            path,
            output,
            runs,
            verdict,
        })
    }
}

/// `bytes`, named `name`, translated into `target`; the bytes, the runs, and
/// the verdict.
///
/// This is the one implementation: a path is a name and its bytes, and
/// standard input is a name and its bytes, so both go through here.
pub fn translate_bytes(
    name: &str,
    bytes: &[u8],
    reader: &ProseReader,
    translator: &Translator,
    explicit_source: Option<&Language>,
    target: &Language,
) -> Result<(Vec<u8>, Vec<Run>, Verdict), Error> {
    // The shape first: a container nobody reads is answered before anything
    // reads its bytes as text, and before its own header's zeros make it look
    // like a binary.
    match shape(name, bytes) {
        Shape::Unsupported(format) => {
            return Ok((bytes.to_vec(), Vec::new(), Verdict::Unsupported(format)));
        }
        Shape::OtherContainer => {
            return Ok((bytes.to_vec(), Vec::new(), Verdict::UnsupportedContainer));
        }
        Shape::Binary => return Ok((bytes.to_vec(), Vec::new(), Verdict::Binary)),
        _ => {}
    }
    let source = explicit_source
        .cloned()
        .unwrap_or_else(|| profile(name, bytes, reader));
    let explicit_source_was_set = explicit_source.is_some();
    let mut walk = Walk::new(reader, translator, target, &source);
    if explicit_source_was_set {
        walk = walk.with_explicit_source();
    }
    translate_file(name, bytes, &mut walk, explicit_source_was_set)
}

/// `bytes` from `name`, translated with `walk`: the bytes, the runs, and the
/// verdict.
fn translate_file(
    name: &str,
    bytes: &[u8],
    walk: &mut Walk<'_>,
    explicit_source_was_set: bool,
) -> Result<(Vec<u8>, Vec<Run>, Verdict), Error> {
    match shape(name, bytes) {
        // Both were answered before a walk was made.
        Shape::Unsupported(format) => {
            Ok((bytes.to_vec(), Vec::new(), Verdict::Unsupported(format)))
        }
        Shape::Binary => Ok((bytes.to_vec(), Vec::new(), Verdict::Binary)),
        Shape::OtherContainer => Ok((bytes.to_vec(), Vec::new(), Verdict::UnsupportedContainer)),
        Shape::Container => {
            #[cfg(feature = "zip")]
            {
                let translated = crate::container::translate_zip(bytes, walk)?;
                let changed = translated.translated_members > 0;
                let runs = if translated.prose_members > 0 {
                    vec![Run {
                        at: name.to_string(),
                        crossed: Some((walk.source().clone(), walk.target().clone())),
                        rewrote: changed,
                    }]
                } else {
                    Vec::new()
                };
                let verdict = if translated.prose_members == 0 {
                    Verdict::NoProse
                } else if changed && translated.untranslated_members == 0 {
                    Verdict::Translated
                } else if changed {
                    Verdict::Partly
                } else {
                    Verdict::Untranslated
                };
                Ok((translated.bytes, runs, verdict))
            }
            #[cfg(not(feature = "zip"))]
            {
                let _ = walk;
                Err(Error::container(name, "this build has no zip support"))
            }
        }
        Shape::Text(format) => {
            let Ok(text) = std::str::from_utf8(bytes) else {
                return Ok((bytes.to_vec(), Vec::new(), Verdict::Binary));
            };
            let rendered =
                translate_text_with_source_fallback(text, format, walk, explicit_source_was_set)?;
            let runs: Vec<Run> = rendered
                .label
                .iter()
                .map(|label| Run {
                    at: name.to_string(),
                    crossed: Some((label.from.clone(), label.into.clone())),
                    rewrote: rendered.rewritten > 0,
                })
                .collect();
            let rewritten = runs.iter().filter(|run| run.rewrote).count();
            let verdict = if rewritten == 0 {
                if runs.is_empty() {
                    Verdict::NoProse
                } else {
                    Verdict::Untranslated
                }
            } else if rewritten == runs.len() {
                Verdict::Translated
            } else {
                Verdict::Partly
            };
            Ok((rendered.text.into_bytes(), runs, verdict))
        }
    }
}

/// The language uast's detector decides for a file, from a sample of its
/// text, or `und` when uast does not decide.
///
/// Only uast decides. A file is sampled so that the detector sees a
/// document's words and not only its first line, but nothing here ranks
/// languages: a file uast leaves undecided is translated only where a run's
/// own prose is decided on its own.
pub fn profile(name: &str, bytes: &[u8], reader: &ProseReader) -> Language {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return crate::prose::undetermined();
    };
    reader
        .detect(&words(&sample(name, text)))
        .unwrap_or_else(crate::prose::undetermined)
}

/// The words of `text` alone: what a person would read, without the
/// punctuation, markup, brackets and numbers around them.
///
/// uast's detector reads a text with its syntax in it as syntax; a comment's
/// markers, a JSON document's braces and a source file's symbols are
/// characters it counts against a sentence. A sentence's own full stop
/// stays, because it is where the sentence ends. This is also the sample a
/// file's own prose is put to, so that a short comment can be read beside it.
pub(crate) fn words(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_alphabetic() || character.is_whitespace() || character == '.' {
                character
            } else {
                ' '
            }
        })
        .collect()
}

/// A sample of a text's prose: the start of the file, which in a source file
/// is its doc comments and in a document its first words.
///
/// The name is not part of the sample: a file's extension says its format,
/// and its prose says its language. It stays in the signature because the
/// callers have one and a future sample may weigh it.
fn sample(_name: &str, text: &str) -> String {
    text.chars().take(4000).collect()
}

/// `path` translated, following it if it is a directory.
///
/// Every file a directory holds is translated, whatever its depth. Returns an
/// error if any file cannot be processed; use [`tree_results_with_source`] to
/// retain successful outcomes when individual files fail.
pub fn tree(
    path: impl AsRef<Path>,
    reader: &ProseReader,
    translator: &Translator,
    target: &Language,
) -> Result<Vec<Outcome>, Error> {
    tree_with_source(path, reader, translator, None, target)
}

/// `path` translated, following it if it is a directory, using `source` only
/// for runs uast's detector leaves undecided. The source is an explicit caller
/// assertion, never an inferred language.
pub fn tree_with_source(
    path: impl AsRef<Path>,
    reader: &ProseReader,
    translator: &Translator,
    source: Option<&Language>,
    target: &Language,
) -> Result<Vec<Outcome>, Error> {
    tree_results_with_source(path, reader, translator, source, target)?
        .into_iter()
        .map(|(_, result)| result)
        .collect()
}

/// Translate every file, retaining each path and its individual result.
///
/// Errors while enumerating the directory are returned directly. File errors
/// are included alongside successful outcomes in the returned vector.
pub fn tree_results_with_source(
    path: impl AsRef<Path>,
    reader: &ProseReader,
    translator: &Translator,
    source: Option<&Language>,
    target: &Language,
) -> Result<Vec<(PathBuf, Result<Outcome, Error>)>, Error> {
    let path = path.as_ref();
    let mut files = Vec::new();
    if path.is_file() {
        files.push(path.to_path_buf());
    } else {
        collect(path, &mut files)?;
    }
    files.sort();
    Ok(files
        .into_iter()
        .map(|file| {
            let result = File::translate_with_source(&file, reader, translator, source, target);
            (file, result)
        })
        .collect())
}

/// Every file under `path`, in order.
fn collect(path: &Path, files: &mut Vec<PathBuf>) -> Result<(), Error> {
    let entries = std::fs::read_dir(path).map_err(|error| Error::file(path, error))?;
    for entry in entries {
        let entry = entry.map_err(|error| Error::file(path, error))?;
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}
