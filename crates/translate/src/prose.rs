//! Reading a run of prose, restating the language it was read as, and
//! splicing a translated run back into the text it came from.

use uast_grammar::{AttributeValue, DiscourseParser, LanguageBearing, LanguageTag, Tree};

use crate::Language;
use crate::Error;

/// The language a detector that decided nothing names.
pub(crate) fn undetermined() -> Language {
    Language::from(LanguageTag::undetermined())
}

/// `text` read into uast's discourse tree, in the language uast's detector
/// names for it, or as `und` when it names none.
pub(crate) fn discourse(text: &str) -> Result<Tree, Error> {
    let language = crate::walk::detected_language(text).unwrap_or_else(undetermined);
    let tree = DiscourseParser::parse(text, language.tag())
        .map_err(|error| Error::unreadable("text", error))?;
    relabel(&tree, text, &language)
}

/// `tree`, read from `text`, with its `Root` restated as `language`.
///
/// uast's `DiscourseParser` names the language it was *given* and reports its
/// own verdict separately, so a tree built with a guess carries the guess. A
/// tree that is about to be handed to a translator must say where its text
/// really is, or nothing downstream can tell a decision from a default: this
/// rebuilds the root's `language` attribute as `language` and leaves every
/// other byte and attribute alone.
pub(crate) fn relabel(tree: &Tree, text: &str, language: &Language) -> Result<Tree, Error> {
    let current = tree.natural_language().ok().flatten();
    if current.as_ref() == Some(language.tag()) {
        return Ok(tree.clone());
    }
    let root = tree.node(tree.root());
    let span = if root.span.is_empty() {
        uast_grammar::Span::new(0, text.len() as u64).unwrap_or(uast_grammar::Span::EMPTY)
    } else {
        root.span
    };
    let mut attributes: Vec<(String, AttributeValue)> = root
        .attributes
        .iter()
        .filter(|(key, _)| key != "language")
        .cloned()
        .collect();
    attributes.push((
        "language".to_string(),
        AttributeValue::Text(language.as_str().to_string()),
    ));
    let mut builder = uast_grammar::TreeBuilder::new();
    let Some(body) = tree.body() else {
        return Err(Error::unreadable("text", "a prose tree with no body"));
    };
    let body = builder
        .graft(tree, body, 0, Vec::new())
        .map_err(|error| Error::unreadable("text", error))?;
    let root = builder
        .push(uast_grammar::NodeType::ROOT, span, attributes, &[body])
        .map_err(|error| Error::unreadable("text", error))?;
    let tree = builder
        .finish(root)
        .map_err(|error| Error::unreadable("text", error))?;
    tree.check()
        .map_err(|error| Error::unreadable("text", error))?;
    Ok(tree)
}

#[cfg(test)]
mod tests {
    use super::{discourse, relabel};
    use crate::Language;
    use uast_grammar::LanguageBearing;

    #[test]
    fn a_relabelled_tree_says_what_it_was_told() {
        let text = "Hello world.";
        let tree = discourse(text).expect("reads");
        assert_eq!(
            tree.natural_language().ok().flatten().map(|tag| tag.to_string()),
            Some("und".to_string()),
            "the detector decides nothing about this text"
        );
        let spanish: Language = "es".parse().expect("a tag");
        let tree = relabel(&tree, text, &spanish).expect("relabelled");
        assert_eq!(
            tree.natural_language().ok().flatten().map(|tag| tag.to_string()),
            Some("es".to_string())
        );
        assert_eq!(uast_grammar::leaf_text(&tree, text), text, "every byte is kept");
    }
}
