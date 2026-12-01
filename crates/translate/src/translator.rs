//! The word layer: what one word is in another language.
//!
//! Translation in this crate is done by uast, not by a model and not by a
//! service. uast's `Translator` moves a dependency tree into another language
//! and moves the *words* on it by looking each lemma up in a phrase table it
//! was given; this type holds one such table per direction of travel, in
//! uast's own vocabulary, and answers the one question a tree walk has: what
//! is this word in that language.
//!
//! The built-in tables are the words uast's own translation examples use. A
//! caller with more words seals them with [`Translator::seal`]. A word
//! neither knows is left exactly as it was, which is the right answer for a
//! name, an identifier, or a word the table has no opinion about.

use std::collections::BTreeMap;

use uast_grammar::{Number, NumberFormat};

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
    /// The words sealed for this direction, by lowercased source spelling.
    words: BTreeMap<String, String>,
}

/// Translates words.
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
}

impl Translator {
    /// A translator whose words are the built-in table.
    pub fn builtin() -> Self {
        let mut translator = Self::default();
        for (from, into, words) in crate::builtin::WORDS {
            let source: Language = from.parse().expect("a language tag");
            let target: Language = into.parse().expect("a language tag");
            translator = translator.seal(Seal::of(source, target, words.iter().copied()));
        }
        translator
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
        self.direction(from, into).is_some()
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


