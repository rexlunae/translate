//! Translation through uast's shared sentence APIs.

use crate::Language;

pub(crate) fn detected_language(text: &str) -> Option<Language> {
    uast_grammar::translation::detected_language(text).map(Language::from)
}

pub(crate) fn realize(
    text: &str,
    from: &Language,
    into: &Language,
    words: &[(String, String)],
    use_concepts: bool,
) -> Option<String> {
    if (!use_concepts || !supports_pair(from, into)) && words.is_empty() {
        return None;
    }
    uast_grammar::translation::translate_sentence(text, from.tag(), into.tag(), words)
}

pub(crate) fn supports_pair(from: &Language, into: &Language) -> bool {
    uast_grammar::translation::supports_pair(from.tag(), into.tag())
}
