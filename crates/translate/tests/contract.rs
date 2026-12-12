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

const ENGLISH: &str = "The house is big.";

/// `ENGLISH` translated through uast's dependency representation and realized
/// with Spanish agreement and word order.
const SPANISH: &str = "La casa es grande.";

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
        [
            ("the", "el"),
            ("house", "casa"),
            ("be", "ser"),
            ("big", "grande"),
        ],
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
    let out = layer
        .render_as(&tree, ENGLISH, &english, true)
        .expect("render succeeds");
    assert_eq!(out.text, SPANISH, "leaves trace");
    assert_eq!(out.rewritten, 1, "one translated run");
    assert_eq!(out.label.len(), 1, "one prose run, labelled");
    assert_eq!(out.label[0].from, english);
    assert_eq!(out.label[0].into, spanish);
}

#[test]
fn render_run_uses_uast_detection_before_any_file_source_fallback() {
    let (reader, translator, spanish, english) = (reader(), translator(), spanish(), english());
    let mut layer = Walk::new(&reader, &translator, &spanish, &english);
    let text = "The colour was learnt quickly.";
    let tree = layer.discourse(text).expect("the text reads");
    let out = layer.render_run(&tree, text).expect("render succeeds");

    assert_eq!(out.label[0].from, english, "uast's positive detection wins");
    assert!(out.label[0].detected);
}

#[test]
fn a_decided_run_uses_uast_language_even_when_walk_source_differs() {
    let (reader, translator, spanish) = (reader(), translator(), spanish());
    let russian: Language = "ru".parse().expect("Russian is registered");
    let mut layer = Walk::new(&reader, &translator, &spanish, &russian);
    let text = "The colour was learnt quickly.";
    let tree = layer.discourse(text).expect("the text reads");
    let out = layer.render_run(&tree, text).expect("render succeeds");

    assert_eq!(out.label[0].from.as_str(), "en");
    assert!(out.label[0].detected);
}

#[test]
fn an_explicitly_tagged_tree_precedes_an_explicit_source_fallback() {
    let (reader, translator, spanish, english) = (reader(), translator(), spanish(), english());
    let russian: Language = "ru".parse().expect("Russian is registered");
    let text = "house";
    assert_eq!(reader.detect(text), Some(english.clone()));
    let tree = reader.read(text, &english).expect("the tagged text reads");
    let mut walk = Walk::new(&reader, &translator, &spanish, &russian).with_explicit_source();

    let output = walk.render_run(&tree, text).expect("render succeeds");
    assert_eq!(output.text, "Casa");
    assert_eq!(output.label[0].from, english);
}

#[test]
fn an_explicit_russian_source_translates_a_supported_single_word() {
    let (reader, spanish) = (reader(), spanish());
    let russian: Language = "ru".parse().expect("Russian is registered");
    let translator = Translator::builtin().seal(Seal::of(
        russian.clone(),
        spanish.clone(),
        [("дом", "casa")],
    ));
    let text = "Дом.";
    // "Дом." is shared identically by Russian and Belarusian, so detection
    // keeps uncertainty explicit and relies on the caller's explicit `--from ru`.
    assert!(reader.detect(text).is_none());
    let output = translate::File::translate_named_bytes(
        "notes.txt",
        text.as_bytes(),
        &reader,
        &translator,
        Some(&russian),
        &spanish,
    )
    .expect("the text reads");
    assert_eq!(output.bytes(), b"Casa.");
    assert_eq!(output.runs[0].crossed, Some((russian, spanish)));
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
    assert!(translator.speaks(&russian, &spanish));
    let text = "Дом.";
    let tree = reader.read(text, &russian).expect("the Russian run reads");
    let mut walk = Walk::new(&reader, &translator, &spanish, &russian);
    let out = walk
        .render_decided(&tree, text, &russian, false)
        .expect("render succeeds");

    assert_eq!(out.text, "Casa.");
    assert_eq!(out.label[0].from, russian);
    assert!(!out.label[0].detected, "the caller supplied the language");
}

#[test]
fn builtin_russian_to_english_translates_the_company_name() {
    let reader = reader();
    let translator = Translator::builtin();
    let russian: Language = "ru".parse().expect("Russian is registered");
    let english = english();
    let source = "Общество с ограниченной ответственностью «ИБС Экспертиза»";
    let outcome = translate::File::translate_named_bytes(
        "stdin",
        source.as_bytes(),
        &reader,
        &translator,
        Some(&russian),
        &english,
    )
    .expect("the text reads");

    assert_eq!(
        outcome.bytes(),
        "Company with limited liability «IBS Expertise»".as_bytes()
    );
    assert!(outcome.changed());
    assert!(translator.speaks(&russian, &english));
}

#[test]
fn semantic_company_translation_preserves_terminal_punctuation() {
    let source = "Общество с ограниченной ответственностью «ИБС Экспертиза».";
    let russian: Language = "ru".parse().expect("Russian is registered");
    let outcome = translate::File::translate_named_bytes(
        "stdin",
        source.as_bytes(),
        &reader(),
        &Translator::builtin(),
        Some(&russian),
        &english(),
    )
    .expect("the text reads");
    assert_eq!(
        outcome.bytes(),
        "Company with limited liability «IBS Expertise».".as_bytes()
    );
}

#[test]
fn the_semantic_company_phrase_lowers_through_each_builtin_target_profile() {
    let reader = reader();
    let translator = Translator::builtin();
    let russian: Language = "ru".parse().expect("Russian is registered");
    let source = "Общество с ограниченной ответственностью «ИБС Экспертиза»";

    for tag in ["en", "es", "de", "ja", "zh", "ko", "id", "sw", "ar"] {
        let target: Language = tag.parse().expect("a profiled target");
        let outcome = translate::File::translate_named_bytes(
            "stdin",
            source.as_bytes(),
            &reader,
            &translator,
            Some(&russian),
            &target,
        )
        .expect("the semantic phrase is realized");
        assert!(outcome.changed(), "target language {tag}");
        assert_ne!(outcome.bytes(), source.as_bytes(), "target language {tag}");
    }
}

#[test]
fn shared_concepts_translate_pairs_without_pairwise_phrase_tables() {
    let reader = reader();
    let translator = Translator::builtin();
    let german: Language = "de".parse().expect("German is registered");
    let outcome = translate::File::translate_named_bytes(
        "stdin",
        SPANISH.as_bytes(),
        &reader,
        &translator,
        None,
        &german,
    )
    .expect("Spanish to German translates through shared concepts");
    assert_eq!(outcome.bytes(), "Das Haus ist groß.".as_bytes());
    assert!(outcome.changed());

    let russian: Language = "ru".parse().expect("Russian is registered");
    for (target_tag, expected) in [("es", "Casa."), ("de", "Haus."), ("ja", "家.")] {
        let target: Language = target_tag.parse().expect("target tag");
        let outcome = translate::File::translate_named_bytes(
            "stdin",
            "Дом.".as_bytes(),
            &reader,
            &translator,
            Some(&russian),
            &target,
        )
        .expect("Russian word translates via shared concept");
        assert_eq!(
            std::str::from_utf8(outcome.bytes()).unwrap(),
            expected,
            "ru -> {target_tag}"
        );
    }
}

#[test]
fn a_tree_whose_language_is_und_is_not_translated() {
    // uast leaves a text it cannot place `und`, and a run of prose with no
    // position in a file cannot be placed either. Nothing is guessed at: the
    // text comes back as it was, and nothing is claimed about it.
    let (reader, translator, spanish, english) = (reader(), translator(), spanish(), english());
    let mut layer = Walk::new(&reader, &translator, &spanish, &english);
    let tree = layer.discourse("Hello world.").expect("reads");
    let out = layer
        .render(&tree, "Hello world.")
        .expect("render succeeds");

    assert_eq!(out.text, "Hello world.");
    assert_eq!(out.rewritten, 0);
    assert!(
        out.label.is_empty(),
        "nothing is claimed about an undecided run"
    );
}

#[test]
fn the_user_cyrillic_sample_is_detected_as_russian_from_lexicon_evidence() {
    let reader = reader();
    let source = "Общество с ограниченной ответственностью «ИБС Экспертиза»";
    let tree = reader.read_detected(source).expect("the text parses");

    assert_eq!(
        tree.natural_language()
            .expect("the root has a language")
            .map(|tag| tag.as_str().to_string()),
        Some("ru".to_string()),
        "the source lexicon resolves Russian despite shared Cyrillic script evidence"
    );
}

#[test]
fn explicit_source_translates_the_russian_company_phrase_into_spanish() {
    let reader = reader();
    let translator = translator();
    let russian: Language = "ru".parse().expect("Russian is registered");
    let spanish = spanish();
    let text = "Общество с ограниченной ответственностью «ИБС Экспертиза»";
    let outcome = translate::File::translate_named_bytes(
        "stdin",
        text.as_bytes(),
        &reader,
        &translator,
        Some(&russian),
        &spanish,
    )
    .expect("the named input is processed");

    assert_eq!(
        outcome.bytes(),
        "Sociedad de responsabilidad limitada «IBS Expertise»".as_bytes()
    );
    assert!(outcome.changed());
    assert_eq!(outcome.verdict, translate::Verdict::Translated);
    assert_eq!(outcome.runs[0].crossed, Some((russian, spanish)));
}

#[test]
fn an_explicit_source_is_only_a_fallback_for_plain_text_and_json() {
    let (reader, translator, russian, spanish) = (
        reader(),
        translator(),
        "ru".parse::<Language>().expect("Russian is registered"),
        spanish(),
    );
    for (name, source, expected) in [
        ("stdin", ENGLISH.to_string(), SPANISH.to_string()),
        (
            "stdin.json",
            format!(r#"{{"message":"{ENGLISH}"}}"#),
            format!(r#"{{"message":"{SPANISH}"}}"#),
        ),
    ] {
        let outcome = translate::File::translate_named_bytes(
            name,
            source.as_bytes(),
            &reader,
            &translator,
            Some(&russian),
            &spanish,
        )
        .expect("the named input is processed");
        assert_eq!(
            outcome.bytes(),
            expected.as_bytes(),
            "uast's positive English detection takes precedence for {name}"
        );
        assert_eq!(outcome.runs.len(), 1, "one detected prose run for {name}");
        assert_eq!(outcome.runs[0].crossed, Some((english(), spanish.clone())));
    }
}

#[test]
fn an_unparseable_sentence_is_left_whole_instead_of_partially_substituted() {
    let (reader, translator, spanish, english) = (reader(), translator(), spanish(), english());
    let mut layer = Walk::new(&reader, &translator, &spanish, &english);
    let source = "The colour is learnt. the house is big.";
    let tree = layer.discourse(source).expect("reads");
    let out = layer.render_run(&tree, source).expect("render succeeds");

    assert_eq!(out.text, source);
    assert_eq!(out.rewritten, 0);
    assert_eq!(out.label[0].from, english);
}

#[test]
fn a_target_that_is_the_source_is_a_no_op() {
    let (reader, translator, english) = (reader(), translator(), english());
    let mut layer = Walk::new(&reader, &translator, &english, &english);
    let tree = layer.discourse(ENGLISH).expect("reads");
    let out = layer.render(&tree, ENGLISH).expect("render succeeds");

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
        "//! {ENGLISH}\n\
         fn main() {{\n    // {ENGLISH}\n    let s = \"{ENGLISH}\";\n    print(s);\n}}\n"
    )
}

#[test]
fn a_rust_file_has_its_comments_and_strings_translated_and_its_code_kept() {
    let fixture = Fixture::text("main.rs", &rust_fixture());
    let out = fixture.translate();

    let expected = format!(
        "//! {SPANISH}\n\
         fn main() {{\n    // {SPANISH}\n    let s = \"{SPANISH}\";\n    print(s);\n}}\n"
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

#[test]
fn markup_reports_only_the_prose_value_not_a_synthetic_file_run() {
    let source = format!(r#"{{"message":"{ENGLISH}"}}"#);
    let out = Fixture::text("single.json", &source).translate();

    assert_eq!(text_of(&out), format!(r#"{{"message":"{SPANISH}"}}"#));
    assert_eq!(out.runs.len(), 1, "the one text leaf is reported once");
}

#[test]
fn escaped_json_values_remain_valid_when_another_value_is_translated() {
    let source =
        r#"{"message":"The house is big.","escaped":"line one\nline two","quote":"say \"hi\""}"#;
    let out = Fixture::text("escaped.json", source).translate();
    let translated = text_of(&out);
    assert_eq!(
        translated,
        r#"{"message":"La casa es grande.","escaped":"line one\nline two","quote":"say \"hi\""}"#
    );
    assert!(uast_grammar::JsonParser::parse(translated).is_ok());
}

#[test]
fn a_detected_json_value_with_no_dictionary_match_is_reported_untranslated() {
    let source = json(ENGLISH);
    let fixture = Fixture::text("unmatched.json", &source);
    assert_eq!(
        translate::format::shape("unmatched.json", source.as_bytes()),
        translate::format::Shape::Text(translate::format::Format::Markup(
            translate::format::Markup::Json
        ))
    );
    let (reader, translator, target) = (reader(), Translator::default(), spanish());
    let source_language = english();
    let out = translate::File::translate_with_source(
        fixture.path(),
        &reader,
        &translator,
        Some(&source_language),
        &target,
    )
    .expect("the JSON file reads");
    assert_eq!(out.bytes(), source.as_bytes());
    assert!(!out.changed());
    assert_eq!(out.verdict, translate::Verdict::Untranslated);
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
fn archive_comments_and_symlinks_survive_zip_translation() {
    use std::io::{Cursor, Read as _, Write as _};

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer.set_comment("keep this archive comment");
    writer
        .add_symlink(
            "docs/current",
            "../readme.txt",
            zip::write::SimpleFileOptions::default().unix_permissions(0o120777),
        )
        .expect("a symlink member");
    writer
        .start_file("images/pixel.png", zip::write::SimpleFileOptions::default())
        .expect("a binary member");
    writer
        .write_all(b"not actually png bytes")
        .expect("its bytes");
    let input = writer.finish().expect("the archive").into_inner();
    let out = Fixture::binary("preserve.zip", &input).translate();

    let mut archive = zip::ZipArchive::new(Cursor::new(out.bytes())).expect("valid output zip");
    assert_eq!(archive.comment(), b"keep this archive comment");
    let mut target = String::new();
    let mut link = archive.by_name("docs/current").expect("the link remains");
    assert_eq!(link.unix_mode().unwrap_or_default() & 0o170000, 0o120000);
    link.read_to_string(&mut target)
        .expect("the link target reads");
    assert_eq!(target, "../readme.txt");
}

#[test]
fn a_zip_member_does_not_preallocate_its_untrusted_declared_length() {
    use std::io::{Cursor, Write as _};

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .start_file(
            "notes.txt",
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )
        .expect("the text member");
    writer
        .write_all(ENGLISH.as_bytes())
        .expect("the member content");
    let mut bytes = writer.finish().expect("the archive").into_inner();

    let local = bytes
        .windows(4)
        .position(|window| window == b"PK\x03\x04")
        .expect("local file header");
    bytes[local + 22..local + 26].copy_from_slice(&u32::MAX.to_le_bytes());
    let central = bytes
        .windows(4)
        .position(|window| window == b"PK\x01\x02")
        .expect("central directory entry");
    bytes[central + 24..central + 28].copy_from_slice(&u32::MAX.to_le_bytes());

    let (reader, translator, target) = (reader(), translator(), spanish());
    let source = english();
    let mut walk = Walk::new(&reader, &translator, &target, &source);
    let result = translate::container::translate_zip(&bytes, &mut walk)
        .expect("reading a small member must not reserve its declared size");
    assert_eq!(result.translated_members, 1);
    assert_eq!(unzip(&result.bytes)[0].1, SPANISH);
}

#[test]
fn repacking_a_zip_fails_instead_of_corrupting_non_utf8_symlink_targets() {
    use std::io::{Cursor, Write as _};

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .add_symlink(
            "docs/current",
            "target",
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored)
                .unix_permissions(0o120777),
        )
        .expect("a symlink member");
    writer
        .start_file("notes.txt", zip::write::SimpleFileOptions::default())
        .expect("a text member");
    writer
        .write_all(ENGLISH.as_bytes())
        .expect("the text member contents");
    let mut input = writer.finish().expect("the archive").into_inner();

    let local = input
        .windows(4)
        .position(|window| window == b"PK\x03\x04")
        .expect("a local file header");
    let name_length = u16::from_le_bytes([input[local + 26], input[local + 27]]) as usize;
    let extra_length = u16::from_le_bytes([input[local + 28], input[local + 29]]) as usize;
    let data = local + 30 + name_length + extra_length;
    input[data + 5] = 0xe9;
    let checksum = crc32(&input[data..data + 6]);
    input[local + 14..local + 18].copy_from_slice(&checksum.to_le_bytes());

    let central = input
        .windows(4)
        .position(|window| window == b"PK\x01\x02")
        .expect("a central directory entry");
    input[central + 16..central + 20].copy_from_slice(&checksum.to_le_bytes());

    let (reader, translator, target) = (reader(), translator(), spanish());
    let source = english();
    let mut walk = Walk::new(&reader, &translator, &target, &source);
    let result = translate::container::translate_zip(&input, &mut walk);

    assert!(
        result.is_err(),
        "the translated archive must not contain a rewritten symlink target"
    );
}

#[test]
fn an_image_only_zip_is_unchanged_even_when_compression_metadata_differs() {
    use std::io::{Cursor, Write as _};

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer.set_comment("archive comment must survive");
    writer
        .start_file(
            "pixel.png",
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )
        .expect("the entry");
    writer
        .write_all(b"not-a-real-image-but-binary-by-name")
        .expect("the payload");
    let bytes = writer.finish().expect("the archive").into_inner();
    let (reader, translator, target) = (reader(), translator(), spanish());
    let source = english();
    let mut walk = translate::Walk::new(&reader, &translator, &target, &source);
    let out = translate::container::translate_zip(&bytes, &mut walk).expect("valid zip");
    assert_eq!(
        out.bytes, bytes,
        "an image-only archive keeps its comment and stored-compression bytes"
    );
    assert_eq!(out.translated_members, 0);
}

#[test]
fn a_tar_is_reported_as_an_unsupported_container_not_sent_to_the_zip_reader() {
    // The format registry sees TAR's `ustar` signature at the POSIX header's
    // fixed offset; it must not dispatch it to ZipArchive.
    let mut tar = vec![0u8; 512];
    tar[257..263].copy_from_slice(b"ustar\0");
    assert_eq!(
        translate::format::shape("backup.tar", &tar),
        translate::format::Shape::OtherContainer
    );
}

#[test]
fn an_archive_inside_an_archive_is_translated_too() {
    let inner = zip_bytes(&[("notes.txt", format!("{ENGLISH}\n"))]);
    let outer = zip_bytes_bytes(&[("inner.zip", inner)]);
    let fixture = Fixture::binary("outer.zip", &outer);
    let out = fixture.translate();

    let outer_again = unzip_bytes(out.bytes());
    let inner_again = outer_again
        .iter()
        .find(|(name, _)| name == "inner.zip")
        .map(|(_, body)| body.clone())
        .expect("the inner archive is in the outer one");
    let deepest = unzip_bytes(&inner_again);
    assert_eq!(deepest[0].1, format!("{SPANISH}\n").into_bytes());
}

#[test]
fn russian_copular_clauses_and_negation_lower_through_the_semantic_layer() {
    let reader = ProseReader::new();
    let translator = Translator::builtin();
    let ru: Language = "ru".parse().expect("ru");
    let en: Language = "en".parse().expect("en");
    let es: Language = "es".parse().expect("es");
    let de: Language = "de".parse().expect("de");
    let ko: Language = "ko".parse().expect("ko");

    let run = |text: &str, source: &Language, target: &Language| -> String {
        let (bytes, _, _) = translate::translate_bytes(
            "notes.txt",
            text.as_bytes(),
            &reader,
            &translator,
            Some(source),
            target,
        )
        .expect("translates through semantic layer");
        String::from_utf8(bytes).expect("utf-8 output")
    };

    // English -> Russian drops the definite article and present copula while
    // agreeing the predicate adjective with the Russian noun's grammatical gender.
    assert_eq!(run("The house is big.", &en, &ru), "Дом большой.");
    assert_eq!(run("The book is big.", &en, &ru), "Книга большая.");

    // Russian bare predicate -> verbal-predicate targets inserts the present copula.
    assert_eq!(run("Дом большой.", &ru, &en), "House is big.");
    assert_eq!(run("Дом большой.", &ru, &es), "Casa es grande.");
    assert_eq!(run("Дом большой.", &ru, &de), "Haus ist groß.");

    // Negation lowers cleanly across English, Spanish, German, and Russian.
    assert_eq!(
        run("The house is not big.", &en, &es),
        "La casa no es grande."
    );
    assert_eq!(
        run("The house is not big.", &en, &de),
        "Das Haus ist nicht groß."
    );
    assert_eq!(run("The house is not big.", &en, &ru), "Дом не большой.");
    assert_eq!(run("Дом не большой.", &ru, &en), "House is not big.");

    // Attached Korean josa splits with batchim checking and lowers SOV -> SVO.
    assert_eq!(run("아이가 책을 읽는다.", &ko, &en), "Child reads book.");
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
    zip_bytes_bytes(
        &members
            .iter()
            .map(|(name, body)| (*name, body.as_bytes().to_vec()))
            .collect::<Vec<_>>(),
    )
}

fn zip_bytes_bytes(members: &[(&str, Vec<u8>)]) -> Vec<u8> {
    use std::io::Write as _;
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, body) in members {
        writer.start_file(*name, options).expect("an entry");
        writer.write_all(body).expect("its bytes");
    }
    writer.finish().expect("a complete archive").into_inner()
}

fn unzip(bytes: &[u8]) -> Vec<(String, String)> {
    unzip_bytes(bytes)
        .into_iter()
        .map(|(name, body)| (name, String::from_utf8_lossy(&body).into_owned()))
        .collect()
}

fn unzip_bytes(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    use std::io::Read as _;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).expect("a zip");
    let mut out = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).expect("an entry");
        let name = entry.name().to_string();
        let mut body = Vec::new();
        entry.read_to_end(&mut body).expect("the entry reads");
        out.push((name, body));
    }

    out
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}
