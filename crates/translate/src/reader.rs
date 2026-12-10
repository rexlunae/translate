//! Reading a run of prose: which language it is in, and what it looks like as
//! a tree.
//!
//! Both questions are uast's. [`NaturalLanguageParser`] names the language
//! with its own catalog and evidence rules, and [`DiscourseParser`] segments
//! the text by UAX #29 and builds the `Discourse › Paragraph › Sentence ›
//! Token` tree this crate rewrites. Nothing here re-implements either: the
//! reader exists so the rest of the crate can ask for both through one type.

use std::sync::Arc;

use uast_grammar::{DiscourseParser, PackStore, Tree};

use crate::Error;
use crate::Language;

/// Reads prose the way uast does.
///
/// ```
/// use translate::ProseReader;
///
/// let reader = ProseReader::new();
/// assert_eq!(reader.detect("The colour was learnt quickly.").map(|l| l.to_string()), Some("en".to_string()));
/// ```
#[derive(Debug, Default, Clone)]
pub struct ProseReader {
    packs: Option<Arc<PackStore>>,
}

impl ProseReader {
    /// A reader that detects and segments with uast's built-in catalog.
    pub const fn new() -> Self {
        Self { packs: None }
    }

    /// A reader backed by loaded external language packs in addition to any
    /// built-ins configured on `packs`.
    pub fn with_packs(packs: Arc<PackStore>) -> Self {
        Self { packs: Some(packs) }
    }

    /// The language `text` is written in, when uast's detector decides.
    pub fn detect(&self, text: &str) -> Option<Language> {
        if let Some(packs) = &self.packs {
            return packs.detect_language(text).map(Language::from);
        }
        crate::walk::detected_language(text)
    }

    /// The language `value` is in, decided on `value`'s own words or, when
    /// those are too few for uast's lexicon, on them together with the
    /// already-detected `context` of the file they were found in.
    pub fn detect_in(&self, value: &str, context: &str) -> Option<Language> {
        if self.packs.is_none() {
            return crate::walk::detected_language_with(value, context);
        }
        if let Some(detected) = self.detect(value) {
            return Some(detected);
        }
        if context.trim().is_empty() {
            return None;
        }
        let whole = format!("{context} {value}");
        self.detect(&whole)
    }

    /// `text` read as `language` into uast's own discourse tree.
    pub fn read(&self, text: &str, language: &Language) -> Result<Tree, Error> {
        let tree = DiscourseParser::parse(text, language.tag())
            .map_err(|error| Error::unreadable("text", error))?;
        Ok(crate::prose::relabel(&tree, text, language)?)
    }

    /// `text` read in the language uast's detector names for it, or as
    /// `und` when it names none.
    ///
    /// The tree's `Root` says the language it was read as. uast names the
    /// language it was *given* and leaves its own verdict to
    /// [`ProseReader::detect`], so this restates the root as `und` when the
    /// detector decided nothing, and the walk then falls back to the
    /// configured source. A tree never claims a language its text was not
    /// found to be in.
    pub fn read_detected(&self, text: &str) -> Result<Tree, Error> {
        let language = self.detect(text).unwrap_or_else(undetermined);
        let tree = DiscourseParser::parse(text, language.tag())
            .map_err(|error| Error::unreadable("text", error))?;
        Ok(crate::prose::relabel(&tree, text, &language)?)
    }

    /// Whether `language`'s script writes capitals. A translated sentence
    /// whose source was capitalised is capitalised too, except in a script
    /// that has no capitals to give.
    pub fn capitalizes(&self, language: &Language) -> bool {
        !matches!(
            language.language().as_str(),
            "ja" | "zh" | "yue" | "ko" | "th" | "lo" | "km" | "my" | "bo" | "jv"
        )
    }
}

/// The language a detector that decided nothing names.
fn undetermined() -> Language {
    Language::from(uast_grammar::LanguageTag::undetermined())
}
