//! The contract the crate keeps, written before the code that keeps it.
//!
//! Every test states a requirement from the brief in the terms the crate can be
//! held to: bytes in, bytes out, and a report saying what was translated and
//! what was left alone. In every case that goes through a format it asserts
//!
//! - the **structure** is unchanged: bytes outside a translated run are where
//!   they were, and a source file still parses and reconstructs from its own
//!   tree after translation (spec 0001 INV-2);
//! - the **prose** inside the structure is translated;
//! - prose that cannot be translated is **left as it was**.

use std::path::PathBuf;

use translate::{
    Language, Outcome, ProseReader, Translator, Walk, ancestry::Seal, detect::Detected,
};
use uast_grammar::LanguageBearing;

const ENGLISH: &str = "The colour is big.";

/// `ENGLISH` translated: the words the table has are the table's; the
/// article is the source's, because a word-level layer cannot agree an
/// article with a noun — uast's realizer does that from a clause's
/// structure, which is the step this walk does not build.
const SPANISH: &str = "The colour ser grande.";

fn english() -> Language {
    "en".parse().expect("a language tag")
}

fn spanish() -> Language {
    "es".parse().expect("a language tag")
}

/// A translator that knows the words of `ENGLISH` and nothing else, so a test
/// that expects a translation can only get it if the layer translated them.
///
/// The keys are lemmas, as uast's `Translator` looks them up: `be` is the
/// lemma of `is`, and an inflection listed here would never be matched.
fn translator() -> Translator {
    Translator::builtin().seal(Seal::of(
        english(),
        spanish(),
        [("house", "casa"), ("be", "ser"), ("big", "grande")],
    ))
}

fn reader() -> ProseReader {
    ProseReader::new()
}

// --- the unit: a prose tree becomes a prose tree -----------------------------

#[test]
fn a_detected_sentence_translates_into_the_target_language() {
    let (reader, translator, spanish, english) = (reader(), translator(), spanish(), english());
    let mut layer = Walk::new(&reader, &translator, &spanish, &english);
    let tree = layer.discourse(ENGLISH).expect("the sentence reads");
    let out = layer.render_as(&tree, ENGLISH, &english, true);
    assert_eq!(out.text, SPANISH, "leaves trace");
    assert_eq!(out.rewritten, 1, "one translated run");
    assert_eq!(out.label.len(), 1, "one prose run, labelled");
    assert_eq!(out.label[0].from, english);
    assert_eq!(out.label[0].into, spanish);
}

#[test]
fn the_russian_profile_is_available_from_uast_011() {
    let russian: Language = "ru".parse().expect("Russian is a registered language");
    let english: Language = "en".parse().expect("English is a registered language");
    let translator = Translator::builtin().seal(Seal::of(
        russian.clone(),
        english.clone(),
        [("дом", "house"), ("большой", "big")],
    ));

    assert_eq!(
        translator.translate("дом", &russian, &english).as_deref(),
        Some("house")
    );
    assert!(translate::profiles::of(&russian).is_some());
}

#[test]
fn an_explicit_russian_source_translates_the_cyrillic_word_in_a_run() {
    let (reader, spanish) = (reader(), spanish());
    let russian: Language = "ru".parse().expect("Russian is registered");
    let translator = Translator::builtin().seal(Seal::of(
        russian.clone(),
        spanish.clone(),
        [("дом", "casa")],
    ));
    let text = "Дом.";
    let tree = reader.read(text, &russian).expect("the Russian run reads");
    let mut walk = Walk::new(&reader, &translator, &spanish, &russian);
    let out = walk.render_decided(&tree, text, &russian, false);

    assert_eq!(out.text, "Casa.");
    assert_eq!(out.label[0].from, russian);
    assert!(!out.label[0].detected, "the caller supplied the language");
}

#[test]
fn a_tree_whose_language_is_und_is_not_translated() {
    // uast leaves a text it cannot place `und`, and a run of prose with no
    // position in a file cannot be placed either. Nothing is guessed at: the
    // text comes back as it was, and nothing is claimed about it.
    let (reader, translator, spanish, english) = (reader(), translator(), spanish(), english());
    let mut layer = Walk::new(&reader, &translator, &spanish, &english);
    let tree = layer.discourse("Hello world.").expect("reads");
    let out = layer.render(&tree, "Hello world.");

    assert_eq!(out.text, "Hello world.");
    assert_eq!(out.rewritten, 0);
    assert!(
        out.label.is_empty(),
        "nothing is claimed about an undecided run"
    );
}

#[test]
fn the_user_cyrillic_sample_remains_undetermined_without_a_signal() {
    let reader = reader();
    let source = "Общество с ограниченной ответственностью «ИБС Экспертиза»";
    let tree = reader.read_detected(source).expect("the text parses");

    assert_eq!(
        tree.natural_language()
            .expect("the root has a language")
            .map(|tag| tag.as_str().to_string()),
        Some("und".to_string()),
        "0.1.1 offers competing Cyrillic script candidates, but no evidence to choose Russian"
    );
}

#[test]
fn prose_with_no_translation_is_left_untouched() {
    let (reader, translator, spanish, english) = (reader(), translator(), spanish(), english());
    let mut layer = Walk::new(&reader, &translator, &spanish, &english);
    let source = "The colour is learnt. the house is big.";
    let tree = layer.discourse(source).expect("reads");
    let out = layer.render_run(&tree, source);

    assert_eq!(
        out.text, "The colour ser learnt. the casa ser grande.",
        "the words the table has are translated; the words it lacks keep every byte"
    );
    assert_eq!(out.rewritten, 1);
    assert_eq!(out.label[0].from, english);
}

#[test]
fn a_target_that_is_the_source_is_a_no_op() {
    let (reader, translator, english) = (reader(), translator(), english());
    let mut layer = Walk::new(&reader, &translator, &english, &english);
    let tree = layer.discourse(ENGLISH).expect("reads");
    let out = layer.render(&tree, ENGLISH);

    assert_eq!(out.text, ENGLISH);
    assert_eq!(out.rewritten, 0);
}

// --- detection and the configured language -----------------------------------

#[test]
fn the_configured_language_comes_from_the_locale_environment() {
    // LC_ALL wins over LC_CTYPE, which wins over LANG; the `.UTF-8` modifier
    // and the `_` separator are not part of the tag.
    for (name, value, expected) in [
        ("LC_ALL", "es_ES.UTF-8", Some("es-ES")),
        ("LC_CTYPE", "de_DE.UTF-8", Some("de-DE")),
        ("LANG", "ja_JP.UTF-8", Some("ja-JP")),
        ("LC_ALL", "C", None),
        ("LC_ALL", "", None),
    ] {
        let detected =
            Detected::from_lookup(["LC_ALL", "LC_CTYPE", "LANG"].into_iter().map(|key| {
                let value = if key == name {
                    value.to_string()
                } else {
                    String::new()
                };
                (key.to_string(), value)
            }))
            .expect("no error");
        assert_eq!(
            detected.map(|detected| detected.language().as_str().to_string()),
            expected.map(String::from),
            "{name}={value}"
        );
    }
}

#[test]
fn a_dialect_tag_keeps_its_region_and_matches_a_bare_language() {
    let configured: Language = "pt-BR".parse().expect("a tag");
    assert_eq!(configured.as_str(), "pt-BR");
    let bare: Language = "pt".parse().expect("a tag");
    assert!(bare.covers(&configured), "pt covers pt-BR");
    assert!(!configured.covers(&bare), "pt-BR does not cover pt");
    assert!(
        bare.covers(&"pt-PT".parse::<Language>().expect("a tag")),
        "pt covers pt-PT"
    );
    assert!(
        !configured.covers(&"pt-PT".parse::<Language>().expect("a tag")),
        "pt-BR is not pt-PT"
    );
}

// --- formats, through a file on disk ----------------------------------------

fn rust_fixture() -> String {
    format!(
        "//! The module of the {ENGLISH}.\n\
         fn main() {{\n    // {ENGLISH}.\n    let s = \"{ENGLISH}\";\n    print(s);\n}}\n"
    )
}

#[test]
fn a_rust_file_has_its_comments_and_strings_translated_and_its_code_kept() {
    let fixture = Fixture::text("main.rs", &rust_fixture());
    let out = fixture.translate();

    let expected = format!(
        "//! The module of the {SPANISH}.\n\
         fn main() {{\n    // {SPANISH}.\n    let s = \"{SPANISH}\";\n    print(s);\n}}\n"
    );
    let text = text_of(&out);
    assert_eq!(
        text, expected,
        "the code is byte-identical around the prose"
    );
    assert!(
        parses_and_reconstructs(text, "main.rs"),
        "the output is still a Rust file"
    );
}

#[test]
fn a_json_file_has_its_string_values_translated_and_its_keys_and_layout_kept() {
    let out = Fixture::text("config.json", &json(ENGLISH)).translate();
    assert_eq!(text_of(&out), json(SPANISH));
}

/// A JSON document with a prose value, an identifier value and a number, laid
/// out as a person writes it, so a layout that moved would show.
fn json(value: &str) -> String {
    format!("{{\n  \"message\": \"{value}\",\n  \"id\": \"synthetic-nonprose\",\n  \"n\": 3\n}}\n")
}

#[test]
fn an_xml_file_has_its_text_translated_and_its_tags_kept() {
    let out = Fixture::text("doc.xml", &xml(ENGLISH)).translate();
    assert_eq!(text_of(&out), xml(SPANISH));
}

/// An XML document whose title is prose and whose id is not.
fn xml(title: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<doc>\n  <title>{title}</title>\n  <id>synthetic-nonprose</id>\n</doc>\n"
    )
}

#[test]
fn a_plain_text_file_keeps_its_line_endings() {
    let out = Fixture::text("notes.txt", &format!("{ENGLISH}\r\n{ENGLISH}\r\n")).translate();
    assert_eq!(text_of(&out), format!("{SPANISH}\r\n{SPANISH}\r\n"));
}

#[test]
fn a_binary_file_is_byte_identical() {
    let source = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01".to_vec();
    let out = Fixture::binary("pixel.png", &source).translate();
    assert_eq!(out.bytes(), source, "a binary is carried through");
}

#[test]
fn a_directory_is_walked_and_each_file_reports_its_result() {
    let fixture = Fixture::text("a.txt", ENGLISH);
    fixture.write_text("b.txt", &format!("{ENGLISH}\n"));
    fixture.write_text("sub/c.rs", &rust_fixture());

    let out = fixture.translate_tree();
    let mut names: Vec<String> = out
        .iter()
        .map(|outcome| outcome.name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert!(names[0].ends_with("a.txt"), "{names:?}");
    assert!(names[1].ends_with("b.txt"), "{names:?}");
    assert!(names[2].ends_with("c.rs"), "{names:?}");
    assert!(
        out.iter()
            .all(|outcome| !text_of(outcome).contains(ENGLISH))
    );
}

// --- archives ----------------------------------------------------------------

#[test]
fn a_zip_archive_is_translated_without_being_extracted() {
    let archive = zip_bytes(&[
        ("word/document.xml", document_xml(ENGLISH)),
        ("src/main.rs", rust_fixture()),
        ("media/pixel.bin", "\u{0}\u{1}\u{2}PNG".to_string()),
    ]);
    let out = Fixture::binary("report.docx", &archive).translate();

    let read = unzip(out.bytes());
    let member = |name: &str| {
        read.iter()
            .find(|(member, _)| member == name)
            .map(|(_, body)| body.clone())
            .unwrap_or_else(|| panic!("{name} is in the archive: {read:?}"))
    };
    assert!(
        member("word/document.xml").contains(SPANISH),
        "{}",
        member("word/document.xml")
    );
    assert!(member("src/main.rs").contains(SPANISH));
    assert_eq!(member("media/pixel.bin"), "\u{0}\u{1}\u{2}PNG");
}

#[test]
fn an_archive_inside_an_archive_is_translated_too() {
    let inner = zip_bytes(&[("notes.txt", format!("{ENGLISH}\n"))]);
    let outer = zip_bytes(&[("inner.zip", String::from_utf8_lossy(&inner).into_owned())]);
    let out = Fixture::binary("outer.zip", &outer).translate();

    let outer_again = unzip(out.bytes());
    let inner_body = outer_again
        .iter()
        .find(|(name, _)| name == "inner.zip")
        .map(|(_, body)| body.as_bytes().to_vec())
        .expect("the inner archive is there");
    let deepest = unzip(&inner_body);
    assert_eq!(deepest[0].1, format!("{SPANISH}\n"));
}

// --- helpers -----------------------------------------------------------------

/// A file laid on disk, or a tree of them.
struct Fixture {
    root: tempfile::TempDir,
    name: String,
}

impl Fixture {
    fn text(name: &str, source: &str) -> Self {
        Self::binary(name, source.as_bytes())
    }

    fn binary(name: &str, source: &[u8]) -> Self {
        let fixture = Self {
            root: tempfile::tempdir().expect("a temporary directory"),
            name: name.to_string(),
        };
        fixture.write_bytes(name, source);
        fixture
    }

    fn write_text(&self, name: &str, source: &str) {
        self.write_bytes(name, source.as_bytes());
    }

    fn write_bytes(&self, name: &str, source: &[u8]) {
        let path = self.root.path().join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("a parent directory");
        }
        std::fs::write(path, source).expect("the fixture is written");
    }

    fn path(&self) -> PathBuf {
        self.root.path().join(&self.name)
    }

    /// The file translated English into Spanish, with the words sealed above.
    fn translate(&self) -> Outcome {
        let (reader, translator, target) = (reader(), translator(), spanish());
        translate::File::translate(self.path(), &reader, &translator, &target)
            .expect("the file reads")
    }

    fn translate_tree(&self) -> Vec<Outcome> {
        let (reader, translator, target) = (reader(), translator(), spanish());
        translate::tree(self.root.path(), &reader, &translator, &target).expect("the tree walks")
    }
}

fn text_of(outcome: &Outcome) -> &str {
    std::str::from_utf8(outcome.bytes()).expect("the output is text")
}

/// Whether `text` parses as the file its name says and reconstructs from it.
fn parses_and_reconstructs(text: &str, name: &str) -> bool {
    if name.ends_with(".rs") {
        return uast_grammar::parse_with_contents(
            uast_grammar::rust_language(),
            &uast_grammar::SourceLanguage::RUST,
            &uast_grammar::RustKindMapper,
            &uast_grammar::ContentParser,
            text,
        )
        .is_ok_and(|tree| uast_grammar::leaf_text(&tree, text) == text);
    }
    let Ok(window) = translate::ProseReader::new().read_detected(text) else {
        return false;
    };
    uast_grammar::leaf_text(&window, text) == text
}

/// The XML a Word document keeps its text in.
fn document_xml(sentence: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body><w:p><w:r><w:t>{sentence}</w:t></w:r></w:p></w:body></w:document>"
    )
}

fn zip_bytes(members: &[(&str, String)]) -> Vec<u8> {
    use std::io::Write as _;
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, body) in members {
        writer.start_file(*name, options).expect("an entry");
        writer.write_all(body.as_bytes()).expect("its bytes");
    }
    writer.finish().expect("a complete archive").into_inner()
}

fn unzip(bytes: &[u8]) -> Vec<(String, String)> {
    use std::io::Read as _;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).expect("a zip");
    let mut out = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).expect("an entry");
        let name = entry.name().to_string();
        let mut body = Vec::new();
        entry.read_to_end(&mut body).expect("the entry reads");
        out.push((name, String::from_utf8_lossy(&body).into_owned()));
    }
    out
}
