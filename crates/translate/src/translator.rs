//! The transfer table: which lemmas change between source and target languages.
//!
//! Translation uses uast's dependency representation, not a model or
//! service. Its `Translator` moves a dependency tree into another language
//! and moves its lemmas by looking them up in a phrase table; this type holds
//! one such table per direction.
//!
//! The built-in tables cover a few demo directions. A caller can add lemma
//! mappings with [`Translator::seal`]. Unknown lemmas remain unchanged in the
//! analysis; if the target cannot realize the resulting structure, the run is
//! left intact.

use std::collections::BTreeMap;
use std::sync::Arc;

use uast_grammar::{Number, NumberFormat, PackStore};

use crate::Language;
use crate::ancestry::Seal;

/// What a translator can say in one direction.
#[derive(Debug, Clone)]
struct Direction {
    /// The source's number spelling, so `3,775.56` is read as the source
    /// wrote it and not as two numbers.
    numbers: NumberFormat,
    /// The target's, so `3,775.56` is written `3.775,56`.
    into_numbers: NumberFormat,
    /// Built-in demo phrases for this direction, by lowercased source spelling.
    builtin_words: BTreeMap<String, String>,
    /// Caller-sealed overrides for this direction, by lowercased source spelling.
    sealed_words: BTreeMap<String, String>,
}

/// Translates lemmas in uast's dependency representation, then lowers the
/// result with the target language's profile and lexicon.
///
/// ```
/// use translate::{Language, Translator, ancestry::Seal};
///
/// let en: Language = "en".parse().expect("a tag");
/// let es: Language = "es".parse().expect("a tag");
/// let translator = Translator::builtin()
///     .seal(Seal::of(en.clone(), es.clone(), [("house", "casa")]));
///
/// assert_eq!(translator.translate("house", &en, &es).as_deref(), Some("casa"));
/// assert_eq!(translator.translate("House", &en, &es).as_deref(), Some("Casa"));
/// assert_eq!(translator.translate("spaceship", &en, &es), None);
/// ```
#[derive(Debug, Clone, Default)]
pub struct Translator {
    directions: BTreeMap<String, Direction>,
    /// Whether this translator may resolve shared semantic concepts from
    /// uast's built-in catalogs without an explicit pairwise `Seal`.
    builtin_concepts: bool,
    /// Optional external language packs loaded at runtime.
    packs: Option<Arc<PackStore>>,
}

impl Translator {
    /// A translator backed by uast's shared concept layer and built-in table.
    pub fn builtin() -> Self {
        let mut translator = Self {
            directions: BTreeMap::new(),
            builtin_concepts: true,
            packs: None,
        };
        for (from, into, words) in uast_grammar::translation::BUILTIN_PHRASES {
            let source: Language = from.parse().expect("a language tag");
            let target: Language = into.parse().expect("a language tag");
            let key = format!("{}-{}", source.as_str(), target.as_str());
            let direction = translator
                .directions
                .entry(key)
                .or_insert_with(|| Direction::new(&source, &target));
            for &(from_word, into_word) in *words {
                direction
                    .builtin_words
                    .insert(from_word.to_lowercase(), into_word.to_string());
            }
        }
        translator
    }

    /// Attaches a [`PackStore`] of external language packs for analysis and
    /// realization across additional or extended languages.
    pub fn with_packs(mut self, packs: Arc<PackStore>) -> Self {
        self.packs = Some(packs);
        self
    }

    /// Seals words into the translator.
    ///
    /// Sealing a direction for the first time sets its number spelling from
    /// uast's profiles for the two languages, so a number crosses into the
    /// target's spelling even when the seal holds no numbers.
    pub fn seal(mut self, seal: Seal) -> Self {
        for (pair, words) in seal.into_pairs() {
            let direction = self
                .directions
                .entry(pair.key())
                .or_insert_with(|| Direction::new(&pair.from, &pair.into));
            for (source, target) in words {
                direction.sealed_words.insert(source.to_lowercase(), target);
            }
        }
        self
    }

    /// Whether there is a direction from `from` into `into`.
    pub fn speaks(&self, from: &Language, into: &Language) -> bool {
        self.direction(from, into).is_some()
            || self
                .packs
                .as_ref()
                .is_some_and(|packs| packs.supports_pair(from.tag(), into.tag()))
            || (self.builtin_concepts && crate::semantic::supports_pair(from, into))
    }

    /// Reads `text` into the dependency representation and realizes it in `into`.
    ///
    /// Unsupported text is left to the caller to report as untranslated; it
    /// is never rewritten by substituting surface tokens.
    pub(crate) fn realize(&self, text: &str, from: &Language, into: &Language) -> Option<String> {
        let sealed_words = self
            .direction(from, into)
            .map(Direction::sealed_pairs)
            .unwrap_or_default();
        let all_words = self
            .direction(from, into)
            .map(Direction::all_pairs)
            .unwrap_or_default();
        if let Some(packs) = &self.packs {
            // Resolve loaded pack vocabulary through the shared concept layer
            // with caller-sealed overrides first, falling back to built-in demo
            // phrases only when the concept path cannot realize the sentence.
            return packs
                .translate_sentence(text, from.tag(), into.tag(), &sealed_words)
                .or_else(|_| packs.translate_sentence(text, from.tag(), into.tag(), &all_words))
                .ok();
        }
        crate::semantic::realize(text, from, into, &all_words, self.builtin_concepts)
    }

    /// `word`, written in `from`, as `into` writes it; `None` when the table
    /// has no entry for it.
    ///
    /// A word is matched without regard to case and written back with the
    /// case its first letter had, so a word that began a sentence still does.
    pub fn translate(&self, word: &str, from: &Language, into: &Language) -> Option<String> {
        let direction = self.direction(from, into)?;
        let lower = word.to_lowercase();
        let written = direction
            .lookup(&lower)
            .or_else(|| crate::lemma::lemma(&lower).and_then(|lemma| direction.lookup(lemma)))?;
        Some(case_of(written, word))
    }

    /// `text` respelled the way `into` writes a number, when `text` is a
    /// number in `from`'s spelling: English `3,775.56` is Spanish
    /// `3.775,56`.
    ///
    /// A text that merely holds a digit — `365d`, `v2`, `a1` — is not a
    /// number and is not respelled.
    pub fn respell_number(&self, text: &str, from: &Language, into: &Language) -> Option<String> {
        let direction = self.direction(from, into)?;
        let number = Number::parse(text, &direction.numbers).ok()?;
        let written = number.write(&direction.into_numbers);
        (written != text).then_some(written)
    }

    /// The direction from `from` into `into`, matching a dialect against the
    /// bare language it may have been sealed under.
    fn direction(&self, from: &Language, into: &Language) -> Option<&Direction> {
        // `und` names no language; the file's profile is the answer, and a
        // profile that was never decided offers nothing.
        if from.as_str() == "und" || into.as_str() == "und" {
            return None;
        }
        let exact = format!("{}-{}", from.as_str(), into.as_str());
        self.directions.get(&exact).or_else(|| {
            let bare = format!("{}-{}", from.language().as_str(), into.language().as_str());
            self.directions.get(&bare)
        })
    }
}

impl Direction {
    /// A direction with no words yet, spelled as uast's profiles for the two
    /// languages spell numbers.
    fn new(from: &Language, into: &Language) -> Self {
        Self {
            numbers: crate::profiles::number_format(from),
            into_numbers: crate::profiles::number_format(into),
            builtin_words: BTreeMap::new(),
            sealed_words: BTreeMap::new(),
        }
    }

    fn lookup(&self, key: &str) -> Option<&String> {
        self.sealed_words
            .get(key)
            .or_else(|| self.builtin_words.get(key))
    }

    fn sealed_pairs(&self) -> Vec<(String, String)> {
        self.sealed_words
            .iter()
            .map(|(source, target)| (source.clone(), target.clone()))
            .collect()
    }

    fn all_pairs(&self) -> Vec<(String, String)> {
        let mut merged = self.builtin_words.clone();
        for (source, target) in &self.sealed_words {
            merged.insert(source.clone(), target.clone());
        }
        merged.into_iter().collect()
    }
}

/// `written` with the initial capital `source` had.
fn case_of(written: &str, source: &str) -> String {
    if !source.chars().next().is_some_and(char::is_uppercase) {
        return written.to_string();
    }
    let mut characters = written.chars();
    let Some(first) = characters.next() else {
        return written.to_string();
    };
    first.to_uppercase().collect::<String>() + characters.as_str()
}
