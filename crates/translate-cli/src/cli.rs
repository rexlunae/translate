//! The command line: which bytes, and into which language.

use std::path::PathBuf;

use clap::{Parser, ValueEnum};
use translate::Language;

/// Translate the natural language inside any file `uast-grammar` understands,
/// and leave the structure of the file exactly as it was.
///
/// With no PATH, standard input is read and standard output written.
#[derive(Debug, Parser)]
#[command(name = "translate", version, about, long_about = None)]
pub struct Arguments {
    /// Translation backend. Apertium requires its executable and language
    /// pair data to be installed separately.
    #[arg(long, value_enum, default_value_t = Engine::Semantic)]
    pub engine: Engine,

    /// Apertium executable to use with `--engine apertium`.
    #[arg(long, value_name = "PATH")]
    pub apertium_bin: Option<PathBuf>,

    /// Language to translate into. Defaults to the configured language for the
    /// user: LC_ALL, then LC_CTYPE, then LANG.
    #[arg(long, value_name = "TAG")]
    pub lang: Option<Language>,

    /// Source language to use when uast's detector returns `und`. This is an
    /// explicit assertion by the caller; without it, ambiguous script evidence
    /// is never promoted to a language guess.
    #[arg(long, value_name = "TAG")]
    pub source: Option<Language>,

    /// Write the result here instead of beside the input. Only for one PATH
    /// that is a file.
    #[arg(short, long, value_name = "PATH")]
    pub output: Option<PathBuf>,

    /// Rewrite the files in place.
    #[arg(long, conflicts_with = "output")]
    pub in_place: bool,

    /// Succeed even when a file translated nothing (a binary, a format uast
    /// does not read, a file with no prose). Without it, such a file is
    /// reported and the command exits with status 3, so a pipeline never
    /// silently passes an untranslated file through.
    #[arg(long)]
    pub allow_unchanged: bool,

    /// Report what would be translated, and write nothing.
    #[arg(long)]
    pub dry_run: bool,

    /// Report every language decision and every run, not just the totals.
    #[arg(short, long)]
    pub verbose: bool,

    /// A file or directory to translate. With none, standard input.
    #[arg(value_name = "PATH")]
    pub paths: Vec<PathBuf>,
}

/// Translation engine selected for a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum Engine {
    /// Use the built-in uast semantic transfer.
    #[default]
    Semantic,
    /// Use locally installed Apertium rule-based language pairs.
    Apertium,
}

impl Arguments {
    /// The destination language: what was asked for, or what the environment
    /// says the user is configured for.
    pub fn target(&self, environment: &dyn Fn(&str) -> Option<String>) -> Option<Language> {
        self.lang.clone().or_else(|| {
            translate::detect::Detected::from_lookup(environment_lookup(environment))
                .ok()
                .flatten()
                .map(|detected| detected.language().clone())
        })
    }
}

/// The locale variables, read one at a time so a missing one is simply
/// absent.
pub fn environment_lookup(environment: &dyn Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    ["LC_ALL", "LC_CTYPE", "LANG"]
        .into_iter()
        .filter_map(|name| environment(name).map(|value| (name.to_string(), value)))
        .collect()
}
