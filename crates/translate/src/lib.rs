//! Translate the natural language inside any file uast understands, and leave
//! the structure of the file exactly as it was.
//!
//! A file is not prose or code; it is usually both. A Word document is XML
//! inside a zip, a Rust file is code with prose in its comments and string
//! literals, a spreadsheet is shared strings and numbers, and a tar archive
//! is a tree of all three. [`uast-grammar`](https://crates.io/crates/uast-grammar)
//! reads every one of them into the same lossless tree: a node is a byte span
//! and a type, and the leaves in order are the file again, byte for byte.
//!
//! The default engine uses that. It walks a tree, finds prose — uast's own
//! `Discourse › Paragraph › Sentence › Token` subtrees — reads supported
//! sentences into `DependencyAnalysis`, transfers them, and realizes them
//! using the target language's profile and lexicon. Everything outside a
//! rewritten sentence is a byte the walk copies from the source:
//! tags, keys, identifiers, syntax, whitespace, line endings. A translation
//! that cannot be made leaves the run as it was, so the worst case is a file
//! whose prose is still in the source language, never one that does not open.
//!
//! ```
//! use translate::{Language, ProseReader, Translator, Walk};
//!
//! let en: Language = "en".parse()?;
//! let es: Language = "es".parse()?;
//! let reader = ProseReader::new();
//! let translator = Translator::builtin();
//! let text = "Your report is not ready. Another odd sentence.";
//!
//! let mut walk = Walk::new(&reader, &translator, &es, &en);
//! let tree = walk.discourse(text)?;
//! let out = walk.render(&tree, text)?;
//! assert!(!out.text.is_empty());
//! # Ok::<(), translate::Error>(())
//! ```
//!
//! An optional Apertium adapter uses locally installed rule-based language
//! pairs. What is *not* here is an LLM or a general-purpose parser. Lemma
//! mappings for the default engine come from uast's phrase table, and a caller
//! can add them with [`ancestry::Seal`]. Unsupported sentences remain unchanged.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod ancestry;
pub mod apertium;
mod builtin;
#[cfg(feature = "zip")]
pub mod container;
pub mod detect;
mod error;
mod file;
pub mod format;
mod language;
mod lemma;
mod outcome;
pub mod profiles;
mod prose;
mod reader;
mod semantic;
mod text;
mod translator;
mod walk;

pub use error::Error;
pub use file::{File, profile, translate_bytes, tree, tree_results_with_source, tree_with_source};
pub use language::Language;
pub use outcome::{Outcome, Run, Verdict};
pub use reader::ProseReader;
pub use translator::Translator;
pub use walk::{Label, Rendered, Walk, detected_language};

// The README's examples are compiled and run as doctests, as in uast itself:
// a claim in the README that stops being true fails the build.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme {}
