//! The transfer table: which lemmas change between source and target languages.
//!
//! The default engine uses uast's dependency representation, not a model or
//! service. Its `Translator` moves a dependency tree into another language
//! and moves its lemmas by looking them up in a phrase table; this type holds
//! one such table per direction. An optional Apertium engine uses locally
//! installed rule-based pairs instead.
//!
//! The built-in tables cover a few demo directions. A caller can add lemma
//! mappings with [`Translator::seal`]. Unknown lemmas remain unchanged in the
//! analysis; if the target cannot realize the resulting structure, the run is
//! left intact.

use std::collections::BTreeMap;

use uast_grammar::{Number, NumberFormat};

use crate::ancestry::Seal;
use crate::apertium::Apertium;
use crate::{Error, Language};

/// What a translator can say in one direction.
#[derive(Debug, Clone)]
struct Direction {
    /// The source's number spelling, so `3,775.56` is read as the source
    /// wrote it and not as two numbers.
    numbers: NumberFormat,
    /// The target's, so `3,775.56` is written `3.775,56`.
    into_numbers: NumberFormat,
    /// The words sealed for this direction, by lowercased source spelling.
    words: BTreeMap<String, String>,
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
    apertium: Option<Apertium>,
}

impl Translator {
    /// A translator whose lemma mappings are the built-in table.
    pub fn builtin() -> Self {
        let mut translator = Self::default();
        for (from, into, words) in uast_grammar::translation::BUILTIN_PHRASES {
            let source: Language = from.parse().expect("a language tag");
            let target: Language = into.parse().expect("a language tag");
            translator = translator.seal(Seal::of(source, target, words.iter().copied()));
        }
        translator
    }

    /// A translator using the installed Apertium rule-based language pairs.
    ///
    /// Apertium and at least one pair package must be installed separately.
    pub fn apertium() -> Result<Self, Error> {
        Self::default().with_apertium()
    }

    /// Uses Apertium with the default executable name on `PATH`.
    pub fn with_apertium(mut self) -> Result<Self, Error> {
        self.apertium =
            Some(Apertium::discover().map_err(|error| Error::engine("Apertium", error))?);
        Ok(self)
    }

    /// Uses Apertium from `program` instead of looking it up on `PATH`.
    pub fn with_apertium_program(
        mut self,
        program: impl AsRef<std::ffi::OsStr>,
    ) -> Result<Self, Error> {
        self.apertium = Some(
            Apertium::with_program(program).map_err(|error| Error::engine("Apertium", error))?,
        );
        Ok(self)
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
                direction.words.insert(source.to_lowercase(), target);
            }
        }
        self
    }

    /// Whether there is a direction from `from` into `into`.
    pub fn speaks(&self, from: &Language, into: &Language) -> bool {
        if let Some(apertium) = &self.apertium {
            apertium.supports(from.tag(), into.tag())
        } else {
            self.direction(from, into).is_some() || crate::semantic::supports_pair(from, into)
        }
    }

    /// Translates `text` from `from` to `into` with the selected engine.
    ///
    /// Unsupported text is left to the caller to report as untranslated; it
    /// is never rewritten by substituting surface tokens.
    pub(crate) fn realize(
        &self,
        text: &str,
        from: &Language,
        into: &Language,
    ) -> Result<Option<String>, Error> {
        if let Some(apertium) = &self.apertium {
            return apertium
                .translate(text, from.tag(), into.tag())
                .map_err(|error| Error::engine("Apertium", error));
        }
        let words = self
            .direction(from, into)
            .map(|direction| {
                direction
                    .words
                    .iter()
                    .map(|(source, target)| (source.clone(), target.clone()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Ok(crate::semantic::realize(text, from, into, &words))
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
            .words
            .get(&lower)
            .or_else(|| crate::lemma::lemma(&lower).and_then(|lemma| direction.words.get(lemma)))?;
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
            words: BTreeMap::new(),
        }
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
