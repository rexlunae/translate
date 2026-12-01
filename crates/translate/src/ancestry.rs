//! Sealing words into a translator, in uast's own vocabulary.
//!
//! A seal is the part of translation uast cannot derive: the words. uast's
//! `Translator` moves a tree into another language and asks a phrase table
//! what each lemma becomes there; a seal is such a table, given by a caller
//! that knows more words than the built-in table does.
//!
//! A seal is named for the pair it speaks in — the source and the target —
//! because a word's meaning is a property of the pair and not of either
//! language alone: *is* is *ser* into Spanish and *sein* into German, and a
//! table for one says nothing about the other.
//!
//! ```
//! use translate::{Language, Translator, ancestry::Seal};
//!
//! let en: Language = "en".parse().expect("a tag");
//! let es: Language = "es".parse().expect("a tag");
//! let translator = Translator::builtin().seal(Seal::of(en.clone(), es.clone(), [("cat", "gato")]));
//!
//! assert_eq!(translator.translate("Cat", &en, &es).as_deref(), Some("Gato"));
//! assert_eq!(translator.translate("dog", &en, &es), None, "unsealed words stay");
//! ```

use std::collections::BTreeMap;

use crate::Language;

/// A pair of languages a seal speaks in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pair {
    /// The language the sealed words are written in.
    pub from: Language,
    /// The language they become.
    pub into: Language,
}

impl Pair {
    /// The pair's key, `en>es`.
    pub fn key(&self) -> String {
        format!("{}-{}", self.from.as_str(), self.into.as_str())
    }
}

/// Words sealed into a translator: one pair, and the words in it.
#[derive(Debug, Clone)]
pub struct Seal {
    pairs: BTreeMap<Pair, BTreeMap<String, String>>,
}

impl Seal {
    /// A seal of one pair.
    pub fn of(
        from: Language,
        into: Language,
        words: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) -> Self {
        let mut seal = Self {
            pairs: BTreeMap::new(),
        };
        seal.add(Pair { from, into }, words);
        seal
    }

    /// The seal with another pair's words in it.
    pub fn and(
        mut self,
        from: Language,
        into: Language,
        words: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) -> Self {
        self.add(Pair { from, into }, words);
        self
    }

    /// The pairs and their words, in order.
    pub(crate) fn into_pairs(self) -> impl Iterator<Item = (Pair, BTreeMap<String, String>)> {
        self.pairs.into_iter()
    }

    /// Whether the seal speaks in this pair.
    pub fn speaks(&self, pair: &Pair) -> bool {
        self.pairs.contains_key(pair)
    }

    fn add(
        &mut self,
        pair: Pair,
        words: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) {
        let table = self.pairs.entry(pair).or_default();
        for (word, into) in words {
            table.insert(word.into(), into.into());
        }
    }
}
