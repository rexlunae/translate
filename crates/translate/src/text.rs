//! Translating one text file, whichever reader uast says it needs.
//!
//! Each branch hands the text to a uast reader and then asks the same
//! question of the tree it got back: where are its prose runs, and what does
//! each one become? The answer is applied by splicing — copying every byte
//! outside a prose run straight from the source — so the structure the reader
//! found is not rebuilt but *preserved*, and a reader that is confused about
//! a file costs nothing more than an untranslated run.

use uast_grammar::{
    ContentParser, DiscourseParser, JsonParser, LanguageBearing, NodeType, RustKindMapper,
    SourceLanguage, Tree, Uast, XmlParser, YamlKindMapper, yaml_language,
};

use crate::Language;
use crate::format::{Format, Markup, Source};
use crate::walk::{Rendered, Walk, span_text};

/// `text`, read as `format`, with its prose translated into `walk`'s target.
///
/// A text that does not read is returned unchanged, with no claim made about
/// it: a broken file is still a file to copy, not a reason to fail.
pub fn translate_text(text: &str, format: Format, walk: &mut Walk<'_>) -> Rendered {
    match format {
        Format::Source(Source::Rust) => {
            let parsed = uast_grammar::parse_with_contents(
                uast_grammar::rust_language(),
                &SourceLanguage::RUST,
                &RustKindMapper,
                &ContentParser,
                text,
            );
            parsed.map_or_else(|_| unchanged(text), |tree| source(&tree, text, walk))
        }
        Format::Source(Source::Yaml) => {
            let parsed = uast_grammar::parse_with_contents(
                yaml_language(),
                &SourceLanguage::YAML,
                &YamlKindMapper,
                &ContentParser,
                text,
            );
            parsed.map_or_else(|_| unchanged(text), |tree| source(&tree, text, walk))
        }
        Format::Markup(Markup::Json) => markup(text, walk, Reader::Json),
        Format::Markup(Markup::Xml) => markup(text, walk, Reader::Xml),
        Format::Text => prose(text, walk),
    }
}

/// A whole plain text: one discourse tree over every byte.
fn prose(text: &str, walk: &mut Walk<'_>) -> Rendered {
    if text.trim().is_empty() {
        return unchanged(text);
    }
    let source = walk.source().clone();
    let Ok(tree) = walk.reader().read(text, &source) else {
        return unchanged(text);
    };
    eprintln!("DBG prose source={source}");
    walk.render_run(&tree, text)
}

/// The result for a text that was not changed: the text, and nothing claimed.
fn unchanged(text: &str) -> Rendered {
    Rendered {
        text: text.to_string(),
        label: Vec::new(),
        rewritten: 0,
    }
}

/// A markup reader.
#[derive(Debug, Clone, Copy)]
enum Reader {
    Json,
    Xml,
}

impl Reader {
    /// `text` read into uast's tree for this markup.
    fn read(self, text: &str) -> Result<Tree, String> {
        match self {
            Self::Json => match JsonParser::parse(text) {
                Ok(Uast::Tree(tree)) => Ok(tree),
                Ok(_) => Err("not a document".to_string()),
                Err(error) => Err(error.to_string()),
            },
            Self::Xml => XmlParser::parse_tree(text).map_err(|error| error.to_string()),
        }
    }

    /// The leaves that may hold prose, in source order, each with its
    /// displayed value when it holds one: a JSON string's value, an XML
    /// element's character data. A JSON member's key is a string and not
    /// prose, so the member's first string is skipped.
    fn leaves(self, text: &str, tree: &Tree) -> Vec<(uast_grammar::Span, Option<String>)> {
        let mut leaves = Vec::new();
        for id in tree.pre_order_ids() {
            let node = tree.node(id);
            if !node.is_leaf() || node.span.is_empty() {
                continue;
            }
            let Some(raw) = span_text(text, node.span) else {
                continue;
            };
            let value = match self {
                Self::Json => {
                    if !is_json_string(tree, id) || is_json_key(tree, id) {
                        None
                    } else {
                        // A string leaf spans its quotes too; the value is
                        // what lies between them, so the quote is a byte the
                        // splice never touches.
                        let body = node.span.start + 1..node.span.end.saturating_sub(1);
                        json_string(raw).map(|value| {
                            leaves.push((
                                uast_grammar::Span::new(body.start, body.end)
                                    .unwrap_or(uast_grammar::Span::EMPTY),
                                Some(value),
                            ));
                        });
                        continue;
                    }
                }
                Self::Xml => match uast_grammar::XmlNode::from_type(node.node_type) {
                    Some(uast_grammar::XmlNode::Text) => Some(xml_text(raw)),
                    Some(uast_grammar::XmlNode::CData) => Some(
                        raw.trim_start_matches("<![CDATA[")
                            .trim_end_matches("]]>")
                            .to_string(),
                    ),
                    _ => None,
                },
            };
            leaves.push((node.span, value));
        }
        leaves
    }
}

/// Whether the node at `id` is a JSON string: uast's reader gives every
/// string the core `String` type.
fn is_json_string(tree: &Tree, id: uast_grammar::NodeId) -> bool {
    tree.node(id).node_type == NodeType::STRING
}

/// Whether the node at `id` is a JSON member's key: the first structure child
/// of a `Member`, which uast's reader makes a string.
fn is_json_key(tree: &Tree, id: uast_grammar::NodeId) -> bool {
    let Some(parent) = tree.parent_of(id) else {
        return false;
    };
    tree.node(parent).node_type == NodeType::MEMBER
        && tree
            .node(parent)
            .children
            .iter()
            .find(|&&child| tree.node(child).node_type != NodeType::TOKEN)
            == Some(&id)
}

/// The subtree at `id`, moved so its own start is zero: a run of prose taken
/// out of a larger file, with the spans that address it in that run.
pub(crate) fn subtree(tree: &Tree, id: uast_grammar::NodeId) -> Tree {
    let offset = tree.node(id).span.start;
    let span = tree.node(id).span;
    let mut builder = uast_grammar::TreeBuilder::new();
    // A tree that starts at zero is its own body; one taken from a file is
    // moved so that its first byte is zero, because `render_as` addresses
    // the run from its own start.
    if offset != 0 {
        let Ok(body) = builder.graft(tree, id, 0u64.wrapping_sub(offset), Vec::new()) else {
            return tree.clone();
        };
        let Ok(root) = builder.push(
            uast_grammar::NodeType::ROOT,
            uast_grammar::Span::new(0, span.len()).expect("a span of its own length"),
            Vec::new(),
            &[body],
        ) else {
            return tree.clone();
        };
        return builder.finish(root).unwrap_or_else(|_| tree.clone());
    }
    tree.clone()
}

/// A tree from a whole source file: every discourse subtree is a prose run,
/// and the tree says which language each one is in.
fn source(tree: &Tree, text: &str, walk: &mut Walk<'_>) -> Rendered {
    let mut runs = unchanged(text);
    let mut pieces = String::with_capacity(text.len());
    let mut cursor = 0usize;
    let mut changed = 0usize;
    // The file's own prose, for a run whose words are too few for uast's
    // lexicon to decide on their own: a comment of three words is not a file,
    // but the file it sits in is. A plain English document written for another
    // language is read only if the file itself is more than one of uast's
    // words — and the run then has to be decided from the file.
    let context = crate::file::words(text);
    let _ = walk.reader().detect(&context);
    for id in tree.pre_order_ids() {
        let node = tree.node(id);
        let (Ok(start), Ok(end)) = (
            usize::try_from(node.span.start),
            usize::try_from(node.span.end),
        ) else {
            continue;
        };
        let (Some(run), true) = (
            span_text(text, node.span),
            node.node_type == NodeType::DISCOURSE && !node.span.is_empty(),
        ) else {
            continue;
        };
        if start < cursor {
            continue;
        }
        // The tree says which language the run is in; `und` is the reader's
        // way of saying it did not decide, and the file's own profile answers
        // in its place — saying that uast itself did not, so a report never
        // claims a decision that was not made.
        eprintln!("DBG run={run:?} span={:?} body={:?}", node.span, subtree(tree, id).body().map(|b| subtree(&tree.clone(), id).node(b).span));
        let rendered = match walk.reader().detect_in(run, &context) {
            Some(from) => walk.render_decided(&subtree(tree, id), run, &from, true),
            None => Rendered::unchanged(run),
        };
        pieces.push_str(&text[cursor..start]);
        pieces.push_str(&rendered.text);
        cursor = end;
        if let Some(label) = rendered.label.first().cloned() {
            changed += 1;
            runs.label.push(label);
        }
    }
    if changed == 0 {
        return runs;
    }
    pieces.push_str(&text[cursor..]);
    runs.text = pieces;
    runs.rewritten = changed;
    runs
}

/// JSON and XML hold their prose in text leaves: a string literal's value, an
/// element's character data. Each leaf is offered to the prose reader on its
/// own; one that reads as prose is translated and one that does not — a key,
/// an identifier, a path — is copied.
fn markup(text: &str, walk: &mut Walk<'_>, reader: Reader) -> Rendered {
    let Ok(tree) = reader.read(text) else {
        return unchanged(text);
    };
    let mut runs = unchanged(text);
    let mut pieces = String::with_capacity(text.len());
    let mut cursor = 0usize;
    let mut changed = 0usize;
    for (span, raw) in reader.leaves(text, &tree) {
        let (Ok(start), Ok(end)) = (usize::try_from(span.start), usize::try_from(span.end)) else {
            continue;
        };
        if start < cursor || end > text.len() {
            continue;
        }
        let (rendered, label) = match raw {
            Some(value) => render_value(&value, walk),
            None => (text[start..end].to_string(), None),
        };
        pieces.push_str(&text[cursor..start]);
        pieces.push_str(&rendered);
        cursor = end;
        if let Some(label) = label {
            changed += 1;
            runs.label.push(label);
        }
    }
    if changed == 0 {
        return runs;
    }
    pieces.push_str(&text[cursor..]);
    runs.text = pieces;
    runs.rewritten = changed;
    runs
}

/// A string or text-node value as prose, or unchanged when it is not prose.
fn render_value(value: &str, walk: &mut Walk<'_>) -> (String, Option<crate::walk::Label>) {
    if value.trim().is_empty() {
        return (value.to_string(), None);
    }
    let Ok(tree) = walk.reader().read_detected(value) else {
        return (value.to_string(), None);
    };
    let rendered = walk.render_run(&tree, value);
    let label = rendered.label.first().cloned();
    (rendered.text, label)
}
/// A JSON string literal's value, with its quotes and escapes taken off.
fn json_string(raw: &str) -> Option<String> {
    let body = raw.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(body.len());
    let mut characters = body.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        match characters.next()? {
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            '/' => out.push('/'),
            'b' => out.push('\u{8}'),
            'f' => out.push('\u{c}'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'u' => {
                let digits: String = characters.by_ref().take(4).collect();
                let scalar = u32::from_str_radix(&digits, 16).ok()?;
                out.push(char::from_u32(scalar)?);
            }
            _ => return None,
        }
    }
    Some(out)
}

/// An XML text node's displayed value: its references resolved, its line ends
/// normalized as XML normalizes them.
fn xml_text(raw: &str) -> String {
    raw.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}


