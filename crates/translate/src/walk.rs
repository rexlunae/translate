//! Rewriting a prose tree leaf by leaf.
//!
//! The unit of translation is a prose tree — what [`DiscourseParser`] reads:
//! `Discourse › Paragraph › Sentence › Token` — and this walk turns one into
//! the text of its translation without touching anything but its leaves.
//!
//! That is the whole of the structural guarantee. A leaf's span is where its
//! text sits in the source, so replacing a leaf's text replaces exactly that
//! run and nothing else: the `Root` attribute, the comment markers, the
//! quotation marks, the whitespace between sentences and the structure that
//! holds them are copied from the source as they stand. A translation that
//! cannot be made leaves every byte where it was.
//!
//! [`DiscourseParser`]: uast_grammar::DiscourseParser

use uast_grammar::{
    AttributeValue, LanguageBearing, NaturalLanguageParser, NodeId, NodeType, TokenKind, Tree,
};

use crate::Language;
use crate::reader::ProseReader;
use crate::translator::Translator;

/// One run of prose that was translated, and the languages it crossed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// The language the run was read as.
    pub from: Language,
    /// The language it was written in.
    pub into: Language,
    /// Whether `from` came from the tree's own analysis rather than from the
    /// configured source language. A tree the detector left `und` is read as
    /// the configured source, and says so.
    pub detected: bool,
}

/// A prose tree rendered as text, and what happened to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    /// The text: the source, with each translated run in place of its
    /// original.
    pub text: String,
    /// One entry per prose run that changed, in order.
    pub label: Vec<Label>,
    /// How many runs changed. A run counts once however many words it holds.
    pub rewritten: usize,
}

impl Rendered {
    /// `text` as it stands, with nothing claimed about it.
    pub(crate) fn unchanged(text: &str) -> Self {
        Self {
            text: text.to_string(),
            label: Vec::new(),
            rewritten: 0,
        }
    }
}

/// The state a walk carries between prose subtrees: what to translate with,
/// into what, and what to call a tree that does not say.
///
/// One walk is meant for one document and is reused for every prose subtree
/// it finds, so a setting made once — the configured source language, the
/// translator — applies throughout a file.
#[derive(Debug)]
pub struct Walk<'a> {
    reader: &'a ProseReader,
    translator: &'a Translator,
    target: &'a Language,
    source: &'a Language,
    /// Whether `source` is what uast's detector decided for the file rather
    /// than a default. A file's verdict is a real one, and a run whose tree
    /// says `und` is translated from it; a default is not, and is never
    /// used to translate.
    source_is_detected: bool,
    /// An explicit source asserted for this walk. Unlike the configured
    /// default, this may resolve a run uast itself left `und`.
    explicit_source: bool,
}

impl<'a> Walk<'a> {
    /// A walk that reads with `reader` and translates into `target`, taking a
    /// tree whose language uast did not decide to be in `source`.
    pub fn new(
        reader: &'a ProseReader,
        translator: &'a Translator,
        target: &'a Language,
        source: &'a Language,
    ) -> Self {
        Self {
            reader,
            translator,
            target,
            source,
            source_is_detected: true,
            explicit_source: false,
        }
    }

    /// Marks the source supplied to [`Walk::new`] as an explicit assertion
    /// rather than a locale/default profile.
    pub fn with_explicit_source(mut self) -> Self {
        self.explicit_source = true;
        self
    }

    /// The walk with `source` marked as a default rather than a decision: a
    /// file whose language uast did not decide is translated from `source`
    /// only for the runs whose own prose confirms it.
    pub fn with_default_source(mut self) -> Self {
        self.source_is_detected = false;
        self
    }

    /// The reader every prose run is read with.
    pub fn reader(&self) -> &ProseReader {
        self.reader
    }

    /// The language this walk translates into.
    pub fn target(&self) -> &Language {
        self.target
    }

    /// The language a tree that says `und` is read as.
    pub fn source(&self) -> &Language {
        self.source
    }

    /// Reads `text` as prose, in the language uast's detector decides.
    ///
    /// `text` must be a run in which every prose subtree is contiguous and in
    /// order, which is what every reader in uast produces: a comment's decoded
    /// body, a string's value, an XML text node, a whole plain-text file.
    pub fn discourse(&self, text: &str) -> Result<Tree, crate::Error> {
        self.reader.read_detected(text)
    }

    /// Whether `source` is the destination: the run is already in the
    /// language the user asked for, so it is left exactly as it is.
    pub fn is_identity(&self, source: &Language) -> bool {
        source == self.target
    }

    /// The file's own language, for roots the tree did not settle.
    fn language_of(&self, tree: &Tree) -> (Language, bool) {
        match tree.natural_language() {
            Ok(Some(tag)) if !tag.is_undetermined() => (Language::from(tag), true),
            _ => (self.source.clone(), self.source_is_detected),
        }
    }

    /// `tree`, a prose tree read from `text`, as the text of its translation.
    ///
    /// A tree that already is in the target language comes back unchanged. A
    /// tree written in a language the translator has no words for comes back
    /// unchanged too, with nothing claimed: silence is the report that
    /// nothing was translated.
    ///
    /// This is for a run read on its own, which is how a text's prose is
    /// put to the reader inside a file: nothing in the run says where it is,
    /// so this asks uast's detector itself. A run read as part of a larger
    /// file carries the file's verdict in its tree, and goes through
    /// [`Walk::render_as`] with it.
    pub fn render(&mut self, tree: &Tree, text: &str) -> Rendered {
        if let Some(from) = self.reader.detect(text) {
            return self.render_as(tree, text, &from, true);
        }
        let (from, detected) = self.language_of(tree);
        let translated =
            detected && !self.is_identity(&from) && self.translator.speaks(&from, self.target);
        if !translated {
            return Rendered::unchanged(text);
        }
        // A tree read whole ends its root with the same byte its prose body
        // starts at, and the root's tokens sit outside it; the run is the
        // body.
        let body = crate::walk::first(tree, NodeType::DISCOURSE).unwrap_or(tree.root());
        let mut run = tree.clone();
        if tree.node(body).span.start != tree.node(body).span.end && tree.node(body).span.start != 0
        {
            run = crate::text::subtree(tree, body);
        }
        self.render_words(&run, text, &from, detected)
    }

    /// `tree`, read from `text`, as the text of its translation, with the
    /// language it is written in stated by the caller, and spans addressed
    /// from the run's own first byte.
    ///
    /// A run taken out of a larger file carries the file's spans; its
    /// subtree has been moved to start at zero before it arrives here.
    /// `tree`, a prose run read from `text`, as the text of its translation.
    ///
    /// The run's own words come first: uast's detector is asked about them,
    /// exactly as it would be for a text on its own, and a run it decides is
    /// translated from what it decided. A run it leaves undecided is
    /// read from a language tagged on the tree, then from an explicit source
    /// fallback if it is untagged, or otherwise from the file's profile.
    ///
    /// `tree`'s spans address `text` from its own first byte, so both a bare
    /// run and a subtree moved out of a file can be passed here.
    pub fn render_run(&mut self, tree: &Tree, text: &str) -> Rendered {
        self.render_run_with_source_fallback(tree, text, self.explicit_source)
    }

    pub(crate) fn render_run_with_source_fallback(
        &mut self,
        tree: &Tree,
        text: &str,
        explicit_source: bool,
    ) -> Rendered {
        match self.reader.detect(text) {
            Some(from) => self.render_observed(tree, text, &from, true),
            None if matches!(tree.natural_language(), Ok(Some(ref tag)) if !tag.is_undetermined()) =>
            {
                let (from, detected) = self.language_of(tree);
                self.render_observed(tree, text, &from, detected)
            }
            None if explicit_source => {
                let source = self.source.clone();
                self.render_with_explicit_source(tree, text, &source)
            }
            None => {
                let (from, detected) = self.language_of(tree);
                self.render_observed(tree, text, &from, detected)
            }
        }
    }

    /// `tree`, read from `text`, as the text of its translation, with the
    /// language it is written in stated by the caller, and spans addressed
    /// from the run's own first byte.
    pub fn render_as(
        &mut self,
        tree: &Tree,
        text: &str,
        from: &Language,
        detected: bool,
    ) -> Rendered {
        let (from, detected) = if from.as_str() == "und" {
            match self.reader.detect(text) {
                Some(detected) => (detected, true),
                None if self.explicit_source => {
                    let source = self.source.clone();
                    return self.render_with_explicit_source(tree, text, &source);
                }
                None => return Rendered::unchanged(text),
            }
        } else {
            (from.clone(), detected)
        };
        self.render_decided(tree, text, &from, detected)
    }

    /// `tree`, read from `text`, as the text of its translation, with the
    /// language stated and already decided; no detection is attempted.
    pub fn render_decided(
        &mut self,
        tree: &Tree,
        text: &str,
        from: &Language,
        detected: bool,
    ) -> Rendered {
        let translated = !self.is_identity(&from) && self.translator.speaks(&from, self.target);
        if !translated {
            return Rendered::unchanged(text);
        }
        self.render_observed(tree, text, &from, detected)
    }

    /// Records a run whose source language is known, even when this translator
    /// has no direction for it. In that case its text stays byte-for-byte the
    /// same and the file verdict is `Untranslated`, not `NoProse`.
    pub fn render_observed(
        &mut self,
        tree: &Tree,
        text: &str,
        from: &Language,
        detected: bool,
    ) -> Rendered {
        let translated = !self.is_identity(from) && self.translator.speaks(from, self.target);
        let mut out = if translated {
            self.render_words(tree, text, from, detected)
        } else {
            Rendered::unchanged(text)
        };
        // A label describes a recognized prose run, even when its words do
        // not occur in the table. `rewritten` separately says whether bytes
        // actually changed.
        if out.label.is_empty() && !self.is_identity(from) {
            out.label.push(Label {
                from: from.clone(),
                into: self.target.clone(),
                detected,
            });
        }
        out
    }

    /// Renders a run whose source was explicitly asserted by the caller.
    /// Unlike automatic detection, an unchanged run is still a recognized
    /// prose run, so its file verdict is `Untranslated`, not `NoProse`.
    pub fn render_with_explicit_source(
        &mut self,
        tree: &Tree,
        text: &str,
        from: &Language,
    ) -> Rendered {
        self.render_observed(tree, text, from, false)
    }

    /// The leaves of `tree` with each word replaced, and the rest copied.
    fn render_words(
        &mut self,
        tree: &Tree,
        text: &str,
        from: &Language,
        detected: bool,
    ) -> Rendered {
        let mut out = Rendered {
            text: String::with_capacity(text.len()),
            label: Vec::new(),
            rewritten: 0,
        };
        let mut changed = false;
        for id in tree.pre_order_ids() {
            let node = tree.node(id);
            if !node.is_leaf() {
                continue;
            }
            let Some(slice) = span_text(text, node.span) else {
                continue;
            };
            let replacement = is_word(node).and_then(|()| {
                self.translator
                    .translate(slice, from, self.target)
                    .filter(|written| written != slice)
            });
            match replacement {
                Some(written) => {
                    out.text.push_str(&written);
                    changed = true;
                }
                None => out.text.push_str(slice),
            }
        }
        if changed {
            out.rewritten = 1;
            out.label.push(Label {
                from: from.clone(),
                into: self.target.clone(),
                detected,
            });
        }
        out
    }
}

/// Whether `node` is a word: a token of the prose reader's word class.
/// Only words are replaced. Punctuation and whitespace are leaves too, and
/// they are copied from the source exactly, which is how the full stop a
/// translation did not mention keeps its place.
fn is_word(node: &uast_grammar::Node) -> Option<()> {
    (node.is_leaf()
        && node.node_type == NodeType::TOKEN
        && node.attribute("kind").and_then(AttributeValue::as_text)
            == Some(TokenKind::Word.as_str()))
    .then_some(())
}

/// The bytes `span` covers in `text`, when they are inside it.
pub(crate) fn span_text<'t>(text: &'t str, span: uast_grammar::Span) -> Option<&'t str> {
    let start = usize::try_from(span.start).ok()?;
    let end = usize::try_from(span.end).ok()?;
    text.get(start..end)
}

/// The language uast's detector decides, and nothing else.
///
/// uast names a language only when its own evidence — its lexicon's words
/// and its scripts — settles it, and reports `und` otherwise. This crate
/// does not second-guess that with a list of its own: a text uast leaves
/// undecided stays undecided, wherever it is found.
pub fn detected_language(text: &str) -> Option<Language> {
    let analysis = NaturalLanguageParser::parse(text);
    if !analysis.is_decided() {
        return None;
    }
    analysis
        .best()
        .map(|best| Language::from(best.tag().clone()))
}

/// The language uast's detector decides for `text`, given the words a file
/// is already known to contain.
///
/// A comment of three words is often too little for uast's lexicon to
/// decide on its own — `The colour is big.` names one of its words, and one
/// word is not a decision — while the same three words in a file whose prose
/// is written in the same language are not in doubt. `context` is that
/// file's own detected prose: analysed, its words don't have to be the
/// deciding ones. It only ever adds evidence; a run uast decides on its own
/// keeps that decision.
pub fn detected_language_with(text: &str, context: &str) -> Option<Language> {
    if let Some(detected) = detected_language(text) {
        return Some(detected);
    }
    if context.trim().is_empty() {
        return None;
    }
    let whole = format!("{context} {text}");
    detected_language(&whole)
}

/// The first node of `kind` under `tree`, if there is one.
pub(crate) fn first(tree: &Tree, kind: NodeType) -> Option<NodeId> {
    tree.pre_order_ids()
        .into_iter()
        .find(|&id| tree.node(id).node_type == kind)
}
