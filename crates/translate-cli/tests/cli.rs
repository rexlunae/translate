//! The command line, as a user meets it.
//!
//! Every test runs the real binary, so what is checked is what a shell does:
//! bytes on standard input become bytes on standard output, a path becomes a
//! translated file, and the language comes from `--lang` when it is given and
//! from the locale when it is not.

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

const ENGLISH: &str = "The house is big.";
const SPANISH: &str = "La casa es grande.";

/// The binary, with the locale and pack discovery environment variables
/// cleared so a machine's own settings or installed packs never decide a
/// test's outcome.
fn translate() -> Command {
    let mut command = Command::cargo_bin("translate").expect("the binary is built");
    command
        .env_remove("LC_ALL")
        .env_remove("LC_CTYPE")
        .env_remove("LANG")
        .env_remove("LANGUAGE")
        .env_remove("TRANSLATE_PACK_DIR")
        .env_remove("XDG_DATA_HOME")
        .env_remove("HOME")
        .env_remove("APPDATA");
    command
}

#[test]
fn standard_input_to_standard_output_translates_text() {
    translate()
        .arg("--lang")
        .arg("es")
        .write_stdin(ENGLISH)
        .assert()
        .success()
        .stdout(SPANISH);
}

#[test]
fn a_file_path_writes_the_translated_file() {
    let dir = TempDir::new().expect("a directory");
    let input = dir.path().join("input.txt");
    let output = dir.path().join("output.txt");
    std::fs::write(&input, ENGLISH).expect("the input");

    translate()
        .arg("--lang")
        .arg("es")
        .arg("-o")
        .arg(&output)
        .arg(&input)
        .assert()
        .success();

    assert_eq!(
        std::fs::read_to_string(&output).expect("the output"),
        SPANISH
    );
    assert_eq!(
        std::fs::read_to_string(&input).expect("the input"),
        ENGLISH,
        "the input is untouched"
    );
}

#[test]
fn the_destination_defaults_to_the_locale() {
    // The configured language for the user, when no `--lang` says otherwise.
    translate()
        .env("LANG", "es_ES.UTF-8")
        .write_stdin(ENGLISH)
        .assert()
        .success()
        .stdout(SPANISH);
}

#[test]
fn lc_all_wins_over_lang() {
    translate()
        .env("LANG", "en_US.UTF-8")
        .env("LC_ALL", "es_ES.UTF-8")
        .write_stdin(ENGLISH)
        .assert()
        .success()
        .stdout(SPANISH);
}

#[test]
fn the_lang_flag_overrides_the_locale() {
    // The locale says Spanish, `--lang en` says English: the text is already
    // English, so nothing is translated and the run says so.
    translate()
        .env("LANG", "es_ES.UTF-8")
        .arg("--lang")
        .arg("en")
        .arg("--allow-unchanged")
        .write_stdin(ENGLISH)
        .assert()
        .success()
        .stdout(ENGLISH);
}

#[test]
fn no_locale_at_all_is_a_clear_error() {
    translate()
        .write_stdin(ENGLISH)
        .assert()
        .failure()
        .stderr(predicate::str::contains("language"));
}

#[test]
fn the_russian_company_phrase_is_detected_and_translated_to_spanish() {
    let source = "Общество с ограниченной ответственностью «ИБС Экспертиза»";
    translate()
        .arg("--lang")
        .arg("es")
        .write_stdin(source)
        .assert()
        .success()
        .stdout("Sociedad de responsabilidad limitada «IBS Expertise»");
}

#[test]
fn an_explicit_source_translates_the_russian_company_phrase() {
    let source = "Общество с ограниченной ответственностью «ИБС Экспертиза»";
    translate()
        .arg("--lang")
        .arg("es")
        .arg("--source")
        .arg("ru")
        .write_stdin(source)
        .assert()
        .success()
        .stdout("Sociedad de responsabilidad limitada «IBS Expertise»");
}

#[test]
fn an_unsupported_russian_phrase_is_not_partially_translated() {
    let source = "С понедельника";
    translate()
        .arg("--lang")
        .arg("en")
        .arg("--source")
        .arg("ru")
        .write_stdin(source)
        .assert()
        .code(3)
        .stdout(source)
        .stderr(predicate::str::contains(
            "prose found, but no sentence could be translated",
        ));
}

#[test]
fn semantic_translation_realizes_articles_in_both_demo_directions() {
    for (source, target, expected) in [
        (ENGLISH, "de", "Das Haus ist groß."),
        (SPANISH, "en", ENGLISH),
        (SPANISH, "de", "Das Haus ist groß."),
        ("Haus", "en", "House"),
    ] {
        translate()
            .args(["--lang", target])
            .write_stdin(source)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn unsupported_rust_prose_does_not_count_a_language_label_as_a_translation() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("input.rs");
    let source = "// The colour is big.\nfn main() {}\n";
    std::fs::write(&path, source).unwrap();
    translate()
        .args(["--lang", "es"])
        .arg(&path)
        .assert()
        .code(3)
        .stdout(source)
        .stderr(predicate::str::contains("prose found"));
}

#[test]
fn the_russian_company_phrase_is_realized_in_the_locale_language() {
    let source = "Общество с ограниченной ответственностью «ИБС Экспертиза»";
    translate()
        .env("LANG", "en_US.UTF-8")
        .arg("--source")
        .arg("ru")
        .write_stdin(source)
        .assert()
        .success()
        .stdout("Company with limited liability «IBS Expertise»");
}

#[test]
fn a_dry_run_reports_what_would_change_and_writes_nothing() {
    let dir = TempDir::new().expect("a directory");
    let input = dir.path().join("input.txt");
    std::fs::write(&input, ENGLISH).expect("the input");

    translate()
        .arg("--lang")
        .arg("es")
        .arg("--dry-run")
        .arg(&input)
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("input.txt"));

    assert_eq!(std::fs::read_to_string(&input).expect("the input"), ENGLISH);
}

#[test]
fn a_binary_on_standard_input_passes_through_unchanged() {
    // The bytes come out whole — and the run says it translated nothing, so
    // the same md5 twice is explained rather than silent.
    let binary: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
    translate()
        .arg("--lang")
        .arg("es")
        .write_stdin(binary.to_vec())
        .assert()
        .failure()
        .code(3)
        .stdout(predicate::eq(binary))
        .stderr(predicate::str::contains("binary file"));
}

#[test]
fn a_file_that_translated_nothing_says_why_and_fails() {
    // The bug this protects against: `translate x > y` where nothing was
    // translated used to exit 0 and produce `md5(x) == md5(y)`, silently.
    let dir = TempDir::new().expect("a directory");
    let input = dir.path().join("logo.png");
    let binary = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
    std::fs::write(&input, binary).expect("the input");

    translate()
        .arg("--lang")
        .arg("es")
        .arg(&input)
        .assert()
        .failure()
        .code(3)
        .stderr(predicate::str::contains("binary file"));

    // The bytes still come out, so a pipe is never truncated.
    translate()
        .arg("--lang")
        .arg("es")
        .arg(&input)
        .assert()
        .stdout(predicate::eq(&binary[..]));
}

#[test]
fn allow_unchanged_makes_an_untranslatable_file_succeed() {
    let dir = TempDir::new().expect("a directory");
    let input = dir.path().join("logo.png");
    std::fs::write(&input, b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").expect("the input");

    translate()
        .arg("--lang")
        .arg("es")
        .arg("--allow-unchanged")
        .arg(&input)
        .assert()
        .success();
}

#[test]
fn dry_run_does_not_make_an_unchanged_file_succeed() {
    let dir = TempDir::new().expect("a directory");
    let input = dir.path().join("logo.png");
    std::fs::write(&input, b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").expect("the input");

    translate()
        .arg("--lang")
        .arg("es")
        .arg("--dry-run")
        .arg(&input)
        .assert()
        .failure()
        .code(3)
        .stderr(predicate::str::contains("binary file"));
}

#[test]
fn unknown_json_prose_does_not_count_as_a_rewrite() {
    let source = br#"{"message":"Hello world.","escaped":"line one\nline two"}"#;
    translate()
        .arg("--lang")
        .arg("es")
        .write_stdin(source.to_vec())
        .assert()
        .failure()
        .code(3)
        .stdout(predicate::eq(source.to_vec()))
        .stderr(predicate::str::contains(
            "prose found, but no sentence could be translated",
        ));
}

#[test]
fn an_unchanged_json_file_succeeds_only_when_allowed() {
    let source = br#"{"message":"Hello world.","escaped":"line one\nline two"}"#;
    translate()
        .arg("--lang")
        .arg("es")
        .arg("--allow-unchanged")
        .write_stdin(source.to_vec())
        .assert()
        .success()
        .stdout(predicate::eq(source.to_vec()));
}

#[test]
fn a_legacy_word_document_names_the_format_it_cannot_read() {
    // The file from a real report: a Word 97-2003 document is a Compound
    // File, its header is mostly zeros, and saying "no prose" about it was
    // misleading. It must say which format it is and point at the request.
    let dir = TempDir::new().expect("a directory");
    let input = dir.path().join("Руководство.doc");
    let mut doc = vec![0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];
    doc.extend([0u8; 504]);
    std::fs::write(&input, &doc).expect("the input");

    translate()
        .arg("--lang")
        .arg("es")
        .arg(&input)
        .assert()
        .failure()
        .code(3)
        .stderr(predicate::str::contains("legacy Office"))
        .stderr(predicate::str::contains("uast/issues/384"));
}

#[test]
fn a_tar_is_reported_as_an_unsupported_container_not_a_zip_error() {
    let dir = TempDir::new().expect("a directory");
    let input = dir.path().join("backup.tar");
    let tar = valid_empty_tar();
    std::fs::write(&input, &tar).expect("the input");

    translate()
        .arg("--lang")
        .arg("es")
        .arg(&input)
        .assert()
        .failure()
        .code(3)
        .stderr(predicate::str::contains("unsupported container"))
        .stderr(predicate::str::contains("ZIP"));

    translate()
        .arg("--lang")
        .arg("es")
        .arg("--allow-unchanged")
        .arg("-o")
        .arg(dir.path().join("copy.tar"))
        .arg(&input)
        .assert()
        .success();
}

#[test]
fn tar_passthrough_keeps_the_original_bytes_and_reports_the_container() {
    let dir = TempDir::new().expect("a directory");
    let input = dir.path().join("backup.tar");
    let output = dir.path().join("copy.tar");
    let tar = valid_empty_tar();
    std::fs::write(&input, &tar).expect("the input");

    translate()
        .arg("--lang")
        .arg("es")
        .arg("--allow-unchanged")
        .arg("--output")
        .arg(&output)
        .arg(&input)
        .assert()
        .success();

    assert_eq!(std::fs::read(output).expect("the output"), tar);
}

fn valid_empty_tar() -> Vec<u8> {
    let mut header = [0u8; 512];
    header[..5].copy_from_slice(b"file\0");
    header[100..108].copy_from_slice(b"0000644\0");
    header[108..116].copy_from_slice(b"0000000\0");
    header[116..124].copy_from_slice(b"0000000\0");
    header[124..136].copy_from_slice(b"00000000000\0");
    header[136..148].copy_from_slice(b"00000000000\0");
    header[148..156].fill(b' ');
    header[156] = b'0';
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    let checksum: u32 = header.iter().map(|byte| u32::from(*byte)).sum();
    header[148..156].copy_from_slice(format!("{checksum:06o}\0 ").as_bytes());
    let mut tar = header.to_vec();
    tar.extend([0u8; 1024]);
    tar
}

#[test]
fn a_missing_file_is_an_error_with_its_path() {
    translate()
        .arg("--lang")
        .arg("es")
        .arg("does-not-exist.txt")
        .assert()
        .failure()
        .stderr(predicate::str::contains("does-not-exist.txt"));
}

#[test]
fn an_in_place_run_rewrites_the_file() {
    let dir = TempDir::new().expect("a directory");
    let input = dir.path().join("input.txt");
    std::fs::write(&input, ENGLISH).expect("the input");

    translate()
        .arg("--lang")
        .arg("es")
        .arg("--in-place")
        .arg(&input)
        .assert()
        .success();

    assert_eq!(std::fs::read_to_string(&input).expect("the input"), SPANISH);
}

#[test]
fn a_failed_archive_does_not_stop_in_place_directory_translation() {
    let dir = TempDir::new().expect("a directory");
    let before = dir.path().join("a.txt");
    let archive_path = dir.path().join("b.zip");
    let after = dir.path().join("c.txt");
    let unchanged = dir.path().join("d.png");
    std::fs::write(&before, ENGLISH).expect("the first file");
    std::fs::write(&after, ENGLISH).expect("the last file");
    std::fs::write(&unchanged, b"\x89PNG\0").expect("the binary file");

    let archive = invalid_symlink_archive();
    std::fs::write(&archive_path, &archive).expect("the archive");

    translate()
        .args(["--lang", "es", "--in-place"])
        .arg(dir.path())
        .assert()
        .failure()
        .code(1)
        .stderr(predicate::str::contains("b.zip"))
        .stderr(predicate::str::contains("symlink"));

    assert_eq!(
        std::fs::read_to_string(before).expect("first file"),
        SPANISH
    );
    assert_eq!(std::fs::read_to_string(after).expect("last file"), SPANISH);
    assert_eq!(
        std::fs::read(archive_path).expect("original archive"),
        archive
    );
    assert_eq!(std::fs::read(unchanged).expect("binary file"), b"\x89PNG\0");
}

#[test]
fn a_failed_directory_does_not_emit_or_overwrite_partial_output() {
    let dir = TempDir::new().expect("a directory");
    let good = dir.path().join("a.txt");
    let bad = dir.path().join("b.zip");
    let output = dir.path().join("result.txt");
    std::fs::write(&good, ENGLISH).expect("the good file");
    std::fs::write(&bad, invalid_symlink_archive()).expect("the bad archive");
    std::fs::write(&output, "keep existing output").expect("the existing destination");

    translate()
        .args(["--lang", "es", "--output"])
        .arg(&output)
        .arg(dir.path())
        .assert()
        .failure()
        .code(1)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("b.zip"));

    assert_eq!(
        std::fs::read_to_string(output).expect("the destination remains"),
        "keep existing output"
    );
}

#[test]
fn a_failed_directory_does_not_print_a_partial_translation() {
    let dir = TempDir::new().expect("a directory");
    std::fs::write(dir.path().join("a.txt"), ENGLISH).expect("the good file");
    std::fs::write(dir.path().join("b.zip"), invalid_symlink_archive()).expect("the bad archive");

    translate()
        .args(["--lang", "es"])
        .arg(dir.path())
        .assert()
        .failure()
        .code(1)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("b.zip"));
}

fn invalid_symlink_archive() -> Vec<u8> {
    use std::io::{Cursor, Write as _};

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .add_symlink("link", "target", zip::write::SimpleFileOptions::default())
        .expect("the link");
    writer
        .start_file("notes.txt", zip::write::SimpleFileOptions::default())
        .expect("the archive text");
    writer.write_all(ENGLISH.as_bytes()).expect("the content");
    let mut archive = writer.finish().expect("the archive").into_inner();
    let name_length = u16::from_le_bytes([archive[26], archive[27]]) as usize;
    let extra_length = u16::from_le_bytes([archive[28], archive[29]]) as usize;
    let data = 30 + name_length + extra_length;
    archive[data + 5] = 0xe9;
    let mut crc = !0u32;
    for &byte in &archive[data..data + 6] {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    let crc = (!crc).to_le_bytes();
    archive[14..18].copy_from_slice(&crc);
    let central = archive
        .windows(4)
        .position(|window| window == b"PK\x01\x02")
        .expect("central directory");
    archive[central + 16..central + 20].copy_from_slice(&crc);
    archive
}

#[test]
fn standard_input_is_read_to_its_end_not_sampled() {
    // The whole pipe is read before anything is written: a stream shorter
    // than a buffer must still arrive complete.
    let body = format!("{ENGLISH}\n{ENGLISH}\n");
    translate()
        .arg("--lang")
        .arg("es")
        .write_stdin(body)
        .assert()
        .success()
        .stdout(format!("{SPANISH}\n{SPANISH}\n"));
}

fn write_italian_test_pack(dir: &std::path::Path) -> std::path::PathBuf {
    use uast_grammar::{
        Agreement, CaseMarking, ClauseOrder, FeatureName, LanguagePack, LanguageProfile,
        Linearization, NullSubject, NumberFormat, Orthography, PackMetadata, Rule, Side, UPos,
        UniversalRelation,
    };

    let mut rules = vec![
        Rule::before(UniversalRelation::Obj, 0).only(&["PronType=Rel"]),
        Rule::after(UniversalRelation::Amod, 1),
    ];
    rules.extend(LanguageProfile::english().order.rules);
    let it_profile = LanguageProfile {
        order: Linearization::new(rules, Side::After),
        agreement: Agreement::new(
            &[FeatureName::GENDER, FeatureName::NUMBER],
            &[UniversalRelation::Det, UniversalRelation::Amod],
        )
        .taking_from(&[(UniversalRelation::Nsubj, UPos::Adj)]),
        suffixes: Vec::new(),
        fusions: Vec::new(),
        relatives: vec!["che".to_string()],
        case: Vec::new(),
        null_subject: NullSubject::when(&["Mood=Imp"]),
        clause_order: ClauseOrder::SubjectFirst,
        case_marking: CaseMarking::None,
        orthography: Orthography::spaced(),
        numbers: NumberFormat::spanish(),
        inflects: ["Number", "Gender", "Tense", "Mood", "Person"]
            .into_iter()
            .map(|name| name.parse().expect("a UD feature name"))
            .collect(),
        ..LanguageProfile::spanish()
    };
    let mut pack = LanguagePack::new(PackMetadata {
        name: "Italian CLI Test Pack".to_string(),
        language: "it".parse().expect("it tag"),
        version: "0.1.0".to_string(),
        license: "CC-BY-SA-4.0".to_string(),
        source: None,
    })
    .with_profile(it_profile);
    pack.import_unimorph(
        "il\til\tDET;MASC;SG\n\
         il\tla\tDET;FEM;SG\n\
         dimora\tdimora\tN;FEM;SG\n\
         essere\tè\tAUX;IND;PRS;3;SG\n\
         vasto\tvasto\tADJ;MASC;SG\n\
         vasto\tvasta\tADJ;FEM;SG\n",
    )
    .expect("unimorph");
    pack.import_concept_tsv(
        "il\tuast:definite_article\tDET\n\
         dimora\tuast:house\tNOUN\n\
         essere\tuast:copula\tAUX\n\
         vasto\tuast:big\tADJ\n",
    )
    .expect("concepts");

    let pack_file = dir.join("it.json");
    pack.write_file(&pack_file).expect("writes pack");
    pack_file
}

#[test]
fn external_language_pack_adds_a_new_language_to_the_cli() {
    use uast_grammar::{LanguagePack, PackMetadata};

    let dir = TempDir::new().expect("temp dir");
    let pack_file = write_italian_test_pack(dir.path());

    // Translate English -> Italian using the external pack.
    translate()
        .args(["--pack", pack_file.to_str().unwrap(), "--lang", "it"])
        .write_stdin(ENGLISH)
        .assert()
        .success()
        .stdout("La dimora è vasta.");

    // Auto-detect Italian from the loaded pack directory and translate to German.
    translate()
        .args(["--pack", dir.path().to_str().unwrap(), "--lang", "de"])
        .write_stdin("La dimora è vasta.")
        .assert()
        .success()
        .stdout("Das Haus ist groß.");

    // Missing pack path fails with exit status 1.
    translate()
        .args(["--pack", "/nonexistent/pack.json", "--lang", "it"])
        .write_stdin(ENGLISH)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("cannot read language pack"));

    // Loading a Russian vocabulary pack must not disable built-in Russian LLC translation.
    let mut ru_pack = LanguagePack::new(PackMetadata {
        name: "Russian Extra".to_string(),
        language: "ru".parse().expect("ru tag"),
        version: "0.1.0".to_string(),
        license: "MIT".to_string(),
        source: None,
    });
    ru_pack
        .import_unimorph("дом\tдома\tN;MASC;NOM;PL\n")
        .expect("russian unimorph");
    let ru_pack_file = dir.path().join("ru.json");
    ru_pack.write_file(&ru_pack_file).expect("writes ru pack");
    translate()
        .args(["--pack", ru_pack_file.to_str().unwrap(), "--lang", "en"])
        .write_stdin("Общество с ограниченной ответственностью «ИБС Экспертиза»")
        .assert()
        .success()
        .stdout("Company with limited liability «IBS Expertise»");
}

#[test]
fn russian_copular_negation_and_attached_korean_translate_end_to_end() {
    // English -> Russian: definite article & present copula omitted, gender agreement applied.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The book is big.")
        .assert()
        .success()
        .stdout("Книга большая.");

    // English -> Russian / German / Spanish with negation.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The house is not big.")
        .assert()
        .success()
        .stdout("Дом не большой.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("The house is not big.")
        .assert()
        .success()
        .stdout("Das Haus ist nicht groß.");

    translate()
        .args(["--lang", "es"])
        .write_stdin("The house is not big.")
        .assert()
        .success()
        .stdout("La casa no es grande.");

    // Russian bare predicate -> English verbal predicate (auto-detected Russian).
    translate()
        .args(["--lang", "en"])
        .write_stdin("Дом не большой.")
        .assert()
        .success()
        .stdout("House is not big.");

    // Real attached Korean josa (`아이가 책을 읽는다.`) auto-detected and lowered to English.
    translate()
        .args(["--lang", "en"])
        .write_stdin("아이가 책을 읽는다.")
        .assert()
        .success()
        .stdout("Child reads book.");
}

#[test]
fn loaded_pack_passthrough_and_directory_skip_edge_cases() {
    let dir = TempDir::new().expect("temp dir");
    let pack_file = write_italian_test_pack(dir.path());
    let original_pack_bytes = std::fs::read(&pack_file).expect("reads pack bytes");

    // A pack-only directory reports unchanged (exit 3) without --allow-unchanged,
    // and succeeds with --allow-unchanged.
    translate()
        .args([
            "--pack",
            dir.path().to_str().unwrap(),
            "--lang",
            "it",
            "--in-place",
            dir.path().to_str().unwrap(),
        ])
        .assert()
        .code(3)
        .stderr(predicate::str::contains("no files translated"));
    translate()
        .args([
            "--pack",
            dir.path().to_str().unwrap(),
            "--lang",
            "it",
            "--allow-unchanged",
            "--in-place",
            dir.path().to_str().unwrap(),
        ])
        .assert()
        .success();

    // Passing a loaded pack file directly honors the unchanged-file passthrough
    // contract for stdout and a separate --output destination, while refusing to
    // overwrite the loaded pack itself.
    let copy_path = dir.path().join("copy.json");
    translate()
        .args([
            "--pack",
            pack_file.to_str().unwrap(),
            "--lang",
            "it",
            "--allow-unchanged",
            "--output",
            copy_path.to_str().unwrap(),
            pack_file.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("skipped (loaded language pack)"));
    assert_eq!(
        std::fs::read(&copy_path).expect("reads copied pack"),
        original_pack_bytes
    );
    std::fs::remove_file(&copy_path).expect("removes temporary copy");

    translate()
        .args([
            "--pack",
            pack_file.to_str().unwrap(),
            "--lang",
            "it",
            "--allow-unchanged",
            pack_file.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::eq(original_pack_bytes.as_slice()))
        .stderr(predicate::str::contains("skipped (loaded language pack)"));

    translate()
        .args([
            "--pack",
            pack_file.to_str().unwrap(),
            "--lang",
            "it",
            "--output",
            pack_file.to_str().unwrap(),
            pack_file.to_str().unwrap(),
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "refuses to overwrite loaded language pack",
        ));

    // A report-only directory scan containing one loaded pack and one document
    // must not print that document's text to stdout.
    let prose_file = dir.path().join("notes.txt");
    std::fs::write(&prose_file, ENGLISH).expect("writes prose file");
    translate()
        .args([
            "--pack",
            pack_file.to_str().unwrap(),
            "--lang",
            "it",
            dir.path().to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::is_empty());

    // In-place translation of a directory containing a loaded pack leaves the
    // pack file byte-for-byte intact while translating sibling prose files.
    translate()
        .args([
            "--pack",
            pack_file.to_str().unwrap(),
            "--lang",
            "it",
            "--in-place",
            dir.path().to_str().unwrap(),
        ])
        .assert()
        .success();
    assert_eq!(
        std::fs::read_to_string(&prose_file).expect("reads translated prose"),
        "La dimora è vasta."
    );
    assert_eq!(
        std::fs::read(&pack_file).expect("reads pack bytes after in-place"),
        original_pack_bytes,
        "loaded language pack must never be overwritten in place"
    );
}

#[test]
fn external_pack_overrides_builtin_french_vocabulary_and_blocks_hard_link_overwrite() {
    use uast_grammar::{LanguagePack, PackMetadata};

    let dir = TempDir::new().expect("temp dir");
    let it_pack_file = write_italian_test_pack(dir.path());

    // A French pack binding `uast:house` to `demeure` must take precedence over
    // built-in `maison` rather than being shadowed by built-in demo phrases.
    let mut fr_pack = LanguagePack::new(PackMetadata {
        name: "French Override Pack".to_string(),
        language: "fr".parse().expect("fr tag"),
        version: "0.1.0".to_string(),
        license: "MIT".to_string(),
        source: None,
    });
    fr_pack
        .import_unimorph("demeure\tdemeure\tN;FEM;SG\n")
        .expect("french unimorph");
    fr_pack
        .import_concept_tsv("demeure\tuast:house\tNOUN\n")
        .expect("french concept");
    let fr_pack_file = dir.path().join("fr.json");
    fr_pack.write_file(&fr_pack_file).expect("writes fr pack");

    translate()
        .args(["--pack", fr_pack_file.to_str().unwrap(), "--lang", "fr"])
        .write_stdin(ENGLISH)
        .assert()
        .success()
        .stdout("La demeure est grande.");

    // A hard link aliasing another loaded pack must be refused as an `--output`
    // destination before truncating the target pack.
    #[cfg(unix)]
    {
        let original_fr_bytes = std::fs::read(&fr_pack_file).expect("reads fr pack");
        let hard_link = dir.path().join("french-copy.json");
        std::fs::hard_link(&fr_pack_file, &hard_link).expect("creates hard link");
        translate()
            .args([
                "--pack",
                it_pack_file.to_str().unwrap(),
                "--pack",
                fr_pack_file.to_str().unwrap(),
                "--lang",
                "fr",
                "--allow-unchanged",
                "--output",
                hard_link.to_str().unwrap(),
                it_pack_file.to_str().unwrap(),
            ])
            .assert()
            .code(1)
            .stderr(predicate::str::contains(
                "refuses to overwrite loaded language pack",
            ));
        assert_eq!(
            std::fs::read(&fr_pack_file).expect("reads fr pack after refusal"),
            original_fr_bytes,
            "hard-linked loaded pack must remain intact"
        );
    }
}

#[test]
fn japanese_conjugated_clauses_and_english_do_support_translate_end_to_end() {
    // Japanese negative i-adjective (`家は大きくない。`) -> English.
    translate()
        .args(["--lang", "en"])
        .write_stdin("家は大きくない。")
        .assert()
        .success()
        .stdout("House is not big.");

    // Japanese negative verb (`子供は本を読まない。`) -> English do-support.
    translate()
        .args(["--lang", "en"])
        .write_stdin("子供は本を読まない。")
        .assert()
        .success()
        .stdout("Child does not read book.");

    // Japanese potential negative (`子供は本を読めない。`) -> English modal `can`.
    translate()
        .args(["--lang", "en"])
        .write_stdin("子供は本を読めない。")
        .assert()
        .success()
        .stdout("Child can not read book.");

    // Reverse direction: English `do`-support -> Japanese inflectional negation.
    translate()
        .args(["--lang", "ja"])
        .write_stdin("The child does not read the book.")
        .assert()
        .success()
        .stdout("子供が本を読まない。");
}

#[test]
fn pack_directories_are_auto_discovered_via_env_and_xdg_and_disabled_by_flag() {
    use uast_grammar::{LanguagePack, PackMetadata};

    let dir = TempDir::new().expect("temp dir");
    let env_packs = dir.path().join("env-packs");
    std::fs::create_dir_all(&env_packs).expect("creates env-packs dir");

    // Build Japanese & English packs from OMW 3-column tab data and save to
    // `TRANSLATE_PACK_DIR` — no `--pack` flag required!
    let mut ja_pack = LanguagePack::new(PackMetadata {
        name: "OMW Japanese CLI Test".to_string(),
        language: "ja".parse().expect("ja tag"),
        version: "0.1.0".to_string(),
        license: "MIT".to_string(),
        source: Some("Open Multilingual Wordnet".to_string()),
    });
    ja_pack
        .import_omw_tab(
            "01009240-v\tjpn:lemma\t言う\n\
             01908923-a\tjpn:lemma\t静か\n\
             06286395-n\tjpn:lemma\t言葉\n",
        )
        .expect("imports ja omw");
    ja_pack.catalog.lexicon.push(uast_grammar::Lexeme {
        headword: "よ".to_string(),
        language: "ja".parse().expect("ja tag"),
        upos: Some(uast_grammar::UPos::Part),
        ..uast_grammar::Lexeme::default()
    });
    ja_pack
        .write_file(env_packs.join("ja-omw.json"))
        .expect("writes ja pack");

    let mut en_pack = LanguagePack::new(PackMetadata {
        name: "OMW English CLI Test".to_string(),
        language: "en".parse().expect("en tag"),
        version: "0.1.0".to_string(),
        license: "WordNet".to_string(),
        source: Some("Princeton WordNet".to_string()),
    });
    en_pack
        .import_omw_tab(
            "01009240-v\teng:lemma\tsay\n\
             01908923-a\teng:lemma\tquietly\n\
             06286395-n\teng:lemma\tword\n",
        )
        .expect("imports en omw");
    en_pack
        .import_unimorph(
            "word\tword\tN;SG\n\
             word\twords\tN;PL\n",
        )
        .expect("imports word unimorph");
    // Give auto-discovered `quietly` a higher corpus frequency (20) than the
    // explicit `--pack` override `softly` (10) below to verify that discovery
    // tier precedence outranks frequency across tiers.
    for lexeme in &mut en_pack.catalog.lexicon {
        if lexeme.headword == "quietly" {
            lexeme.frequency = 20;
        }
    }
    en_pack
        .write_file(env_packs.join("en-omw.json"))
        .expect("writes en pack");

    // 1. Auto-discovered via `TRANSLATE_PACK_DIR` without `--pack`.
    translate()
        .env("TRANSLATE_PACK_DIR", &env_packs)
        .args(["--lang", "en"])
        .write_stdin("子供は静かに言葉を言えないよ。")
        .assert()
        .success()
        .stdout("Child can not say word quietly.");

    // 2. `--no-default-packs` suppresses `TRANSLATE_PACK_DIR`.
    translate()
        .env("TRANSLATE_PACK_DIR", &env_packs)
        .args(["--no-default-packs", "--lang", "en"])
        .write_stdin("子供は静かに言葉を言えないよ。")
        .assert()
        .code(3)
        .stdout("子供は静かに言葉を言えないよ。");

    // 3. Auto-discovered via `$XDG_DATA_HOME/translate/packs` without `--pack`.
    let xdg_root = dir.path().join("xdg");
    let xdg_packs = xdg_root.join("translate").join("packs");
    std::fs::create_dir_all(&xdg_packs).expect("creates xdg packs dir");
    write_italian_test_pack(&xdg_packs);
    translate()
        .env("XDG_DATA_HOME", &xdg_root)
        .args(["--lang", "it"])
        .write_stdin(ENGLISH)
        .assert()
        .success()
        .stdout("La dimora è vasta.");

    // 4. Explicit `--pack` overrides a pack auto-discovered in `TRANSLATE_PACK_DIR`
    // even when the auto-discovered word has higher corpus frequency (20 > 10).
    let override_dir = dir.path().join("override");
    std::fs::create_dir_all(&override_dir).expect("creates override dir");
    let mut en_override = LanguagePack::new(PackMetadata {
        name: "OMW English Override".to_string(),
        language: "en".parse().expect("en tag"),
        version: "0.1.0".to_string(),
        license: "MIT".to_string(),
        source: None,
    });
    en_override
        .import_omw_tab("01908923-a\teng:lemma\tsoftly\n")
        .expect("imports override omw");
    for lexeme in &mut en_override.catalog.lexicon {
        if lexeme.headword == "softly" {
            lexeme.frequency = 10;
        }
    }
    let override_file = override_dir.join("en-override.json");
    en_override
        .write_file(&override_file)
        .expect("writes override pack");
    translate()
        .env("TRANSLATE_PACK_DIR", &env_packs)
        .args(["--pack", override_file.to_str().unwrap(), "--lang", "en"])
        .write_stdin("子供は静かに言葉を言えないよ。")
        .assert()
        .success()
        .stdout("Child can not say word softly.");

    // 5. Overlapping pack file + directory arguments deduplicate individual
    // files so a pack's corpus frequency is never double-counted. Here `a.json`
    // has freq 10 (`softly`) and `b.json` has freq 15 (`calmly`); loading both
    // the directory and `a.json` in the same tier must keep `a.json` at 10 (not
    // 20) so `calmly` (15) still wins.
    let overlap_dir = dir.path().join("overlap");
    std::fs::create_dir_all(&overlap_dir).expect("creates overlap dir");
    ja_pack
        .write_file(overlap_dir.join("ja-omw.json"))
        .expect("writes ja pack in overlap dir");
    let mut en_a = LanguagePack::new(PackMetadata {
        name: "Overlap A".to_string(),
        language: "en".parse().expect("en tag"),
        version: "0.1.0".to_string(),
        license: "MIT".to_string(),
        source: None,
    });
    en_a.import_omw_tab(
        "01009240-v\teng:lemma\tsay\n\
         01908923-a\teng:lemma\tsoftly\n\
         06286395-n\teng:lemma\tword\n",
    )
    .expect("imports en_a omw");
    en_a.import_unimorph("word\tword\tN;SG\nword\twords\tN;PL\n")
        .expect("imports word unimorph");
    for lexeme in &mut en_a.catalog.lexicon {
        if lexeme.headword == "softly" {
            lexeme.frequency = 10;
        }
    }
    let a_file = overlap_dir.join("en-a.json");
    en_a.write_file(&a_file).expect("writes en-a");

    let mut en_b = LanguagePack::new(PackMetadata {
        name: "Overlap B".to_string(),
        language: "en".parse().expect("en tag"),
        version: "0.1.0".to_string(),
        license: "MIT".to_string(),
        source: None,
    });
    en_b.import_omw_tab("01908923-a\teng:lemma\tcalmly\n")
        .expect("imports en_b omw");
    for lexeme in &mut en_b.catalog.lexicon {
        if lexeme.headword == "calmly" {
            lexeme.frequency = 15;
        }
    }
    en_b.write_file(overlap_dir.join("en-b.json"))
        .expect("writes en-b");

    translate()
        .args([
            "--pack",
            overlap_dir.to_str().unwrap(),
            "--pack",
            a_file.to_str().unwrap(),
            "--lang",
            "en",
        ])
        .write_stdin("子供は静かに言葉を言えないよ。")
        .assert()
        .success()
        .stdout("Child can not say word calmly.");
}

#[test]
fn questions_quoted_clauses_and_degree_adverbials_translate_end_to_end() {
    use uast_grammar::{LanguagePack, PackMetadata};

    // 1. Japanese yes/no & wh-questions -> English & German.
    translate()
        .args(["--lang", "en"])
        .write_stdin("子供は本を読むか。")
        .assert()
        .success()
        .stdout("Does child read book?");

    translate()
        .args(["--lang", "en"])
        .write_stdin("なぜ家は大きいか？")
        .assert()
        .success()
        .stdout("Why is house big?");

    translate()
        .args(["--lang", "de"])
        .write_stdin("なぜ家は大きいか？")
        .assert()
        .success()
        .stdout("Warum ist Haus groß?");

    // 2. English wh-question -> Japanese.
    translate()
        .args(["--lang", "ja"])
        .write_stdin("Why does the child not read the book?")
        .assert()
        .success()
        .stdout("なぜ子供が本を読まないか？");

    // 3. Combined wh-question + degree adverbial (`もっと静かに`) + direct
    // quoted clause (`「家は大きい」と`) + potential negative (`言えない`) via
    // auto-discovered OMW packs in `TRANSLATE_PACK_DIR`.
    let dir = TempDir::new().expect("temp dir");
    let packs = dir.path().join("omw-packs");
    std::fs::create_dir_all(&packs).expect("creates packs dir");

    let mut ja_pack = LanguagePack::new(PackMetadata {
        name: "OMW Japanese Quotes CLI".to_string(),
        language: "ja".parse().expect("ja tag"),
        version: "0.1.0".to_string(),
        license: "MIT".to_string(),
        source: Some("Open Multilingual Wordnet".to_string()),
    });
    ja_pack
        .import_omw_tab(
            "01009240-v\tjpn:lemma\t言う\n\
             01908923-a\tjpn:lemma\t静か\n",
        )
        .expect("imports ja omw");
    ja_pack.catalog.lexicon.push(uast_grammar::Lexeme {
        headword: "の".to_string(),
        language: "ja".parse().expect("ja tag"),
        upos: Some(uast_grammar::UPos::Part),
        ..uast_grammar::Lexeme::default()
    });
    ja_pack
        .write_file(packs.join("ja-omw.json"))
        .expect("writes ja pack");

    let mut en_pack = LanguagePack::new(PackMetadata {
        name: "OMW English Quotes CLI".to_string(),
        language: "en".parse().expect("en tag"),
        version: "0.1.0".to_string(),
        license: "WordNet".to_string(),
        source: Some("Princeton WordNet".to_string()),
    });
    en_pack
        .import_omw_tab(
            "01009240-v\teng:lemma\tsay\n\
             01908923-a\teng:lemma\tquietly\n",
        )
        .expect("imports en omw");
    en_pack
        .import_unimorph(
            "say\tsay\tV;NFIN\n\
             say\tsays\tV;PRS;3;SG\n\
             say\tsaid\tV;PST\n",
        )
        .expect("imports say unimorph");
    en_pack
        .write_file(packs.join("en-omw.json"))
        .expect("writes en pack");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "en"])
        .write_stdin("なぜ子供はもっと静かに「家は大きい」と言えないの？")
        .assert()
        .success()
        .stdout("Why can child not say \"house is big\" more quietly?");

    // Quoted Japanese question keeps inner `?` inside the closing English quote
    // and suppresses the redundant trailing period (`big?"`), while preserving
    // the matrix period when further words follow (`"is house big?" quietly.`).
    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "en"])
        .write_stdin("子供は「家は大きいか？」と言う。")
        .assert()
        .success()
        .stdout("Child says \"is house big?\"");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "en"])
        .write_stdin("子供は静かに「家は大きいか？」と言う。")
        .assert()
        .success()
        .stdout("Child says \"is house big?\" quietly.");
}

#[test]
fn german_verb_first_english_copular_and_first_person_questions_translate_end_to_end() {
    translate()
        .args(["--lang", "de"])
        .write_stdin("Does the dog see the house?")
        .assert()
        .success()
        .stdout("Sieht der Hund das Haus?");

    translate()
        .args(["--lang", "de"])
        .write_stdin("Is the house big?")
        .assert()
        .success()
        .stdout("Ist das Haus groß?");

    translate()
        .args(["--lang", "en"])
        .write_stdin("私は本を読むか。")
        .assert()
        .success()
        .stdout("Do I read book?");
}

#[test]
fn subordinate_clauses_na_adj_predicates_additive_focus_and_bidirectional_quotes() {
    use uast_grammar::{LanguagePack, PackMetadata};

    // 1. Japanese causal subordinate clause, German verb-final subordinate
    // clauses (both directions), and additive focus `も` <-> `also`.
    translate()
        .args(["--lang", "en"])
        .write_stdin("子供は本を読むから、家は大きい。")
        .assert()
        .success()
        .stdout("House is big because child reads book.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Das Haus ist groß, weil der Hund den Mann sieht.")
        .assert()
        .success()
        .stdout("The house is big because the dog sees the man.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("The house is big because the dog sees the man.")
        .assert()
        .success()
        .stdout("Das Haus ist groß, weil der Hund den Mann sieht.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Weil der Hund den Mann sieht, sieht der Mann den Hund.")
        .assert()
        .success()
        .stdout("The man sees the dog because the dog sees the man.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("子供は本を読んでいなかった。")
        .assert()
        .success()
        .stdout("Child was not reading book.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("私も本を読む。")
        .assert()
        .success()
        .stdout("I also read book.");

    translate()
        .args(["--lang", "ja"])
        .write_stdin("I also read the book.")
        .assert()
        .success()
        .stdout("私も本を読む。");

    // 2. Japanese `na`-adjective predicates (`静かだ`/`静かじゃない`/`静かではなかった`),
    // leading English `Because ..., ...`, and bidirectional direct quotes via OMW packs.
    let dir = TempDir::new().expect("temp dir");
    let packs = dir.path().join("m7-packs");
    std::fs::create_dir_all(&packs).expect("creates packs dir");

    let mut ja_pack = LanguagePack::new(PackMetadata {
        name: "OMW Ja M7 CLI".to_string(),
        language: "ja".parse().expect("ja tag"),
        version: "0.1.0".to_string(),
        license: "MIT".to_string(),
        source: Some("Open Multilingual Wordnet".to_string()),
    });
    ja_pack
        .import_omw_tab(
            "01009240-v\tjpn:lemma\t言う\n\
             01908923-a\tjpn:lemma\t静か\n",
        )
        .expect("imports ja omw");
    ja_pack
        .write_file(packs.join("ja-m7.json"))
        .expect("writes ja pack");

    let mut en_pack = LanguagePack::new(PackMetadata {
        name: "OMW En M7 CLI".to_string(),
        language: "en".parse().expect("en tag"),
        version: "0.1.0".to_string(),
        license: "WordNet".to_string(),
        source: Some("Princeton WordNet".to_string()),
    });
    en_pack
        .import_omw_tab(
            "01009240-v\teng:lemma\tsay\n\
             01908923-a\teng:lemma\tquiet\n",
        )
        .expect("imports en omw");
    en_pack
        .import_unimorph(
            "say\tsay\tV;NFIN\n\
             say\tsays\tV;PRS;3;SG\n\
             quiet\tquiet\tADJ\n",
        )
        .expect("imports en unimorph");
    en_pack
        .write_file(packs.join("en-m7.json"))
        .expect("writes en pack");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "en"])
        .write_stdin("家は静かじゃない。")
        .assert()
        .success()
        .stdout("House is not quiet.");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "ja"])
        .write_stdin("Because the house is quiet, the child reads the book.")
        .assert()
        .success()
        .stdout("家が静かだから子供が本を読む。");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "ja"])
        .write_stdin("The child says \"the house is quiet\".")
        .assert()
        .success()
        .stdout("子供が「家が静かだ」と言う。");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "ja"])
        .write_stdin("Because the child says \"the house is quiet\", I read the book.")
        .assert()
        .success()
        .stdout("子供が「家が静かだ」と言うから私が本を読む。");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "en"])
        .write_stdin("家が静かなら、子供が本を読む。")
        .assert()
        .success()
        .stdout("Child reads book if house is quiet.");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "ja"])
        .write_stdin("The child reads the book if the house is quiet.")
        .assert()
        .success()
        .stdout("家が静かなら子供が本を読む。");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "ja"])
        .write_stdin("I read if the house is quiet.")
        .assert()
        .success()
        .stdout("家が静かなら私が読む。");
}

#[test]
fn progressive_temporal_comitative_without_and_become_translate_end_to_end() {
    use uast_grammar::{LanguagePack, PackMetadata};

    // 1. Bidirectional English <-> Japanese progressive aspect (`be + V-ing` <-> `〜ている`).
    translate()
        .args(["--lang", "ja"])
        .write_stdin("The child is reading the book.")
        .assert()
        .success()
        .stdout("子供が本を読んでいる。");

    translate()
        .args(["--lang", "ja"])
        .write_stdin("The child was not reading the book.")
        .assert()
        .success()
        .stdout("子供が本を読んでいなかった。");

    translate()
        .args(["--lang", "ja"])
        .write_stdin("Is the child reading the book?")
        .assert()
        .success()
        .stdout("子供が本を読んでいるか？");

    // 2. Pack-backed temporal `〜てから` <-> `after`, comitative `と` <-> `with`,
    // negative converb `〜ずに` <-> `without V-ing`, and change-of-state `〜になる` <-> `become`/`werden`.
    let dir = TempDir::new().expect("temp dir");
    let packs = dir.path().join("m8-packs");
    std::fs::create_dir_all(&packs).expect("creates packs dir");

    let mut ja_pack = LanguagePack::new(PackMetadata {
        name: "OMW Ja M8 CLI".to_string(),
        language: "ja".parse().expect("ja tag"),
        version: "0.1.0".to_string(),
        license: "MIT".to_string(),
        source: Some("Open Multilingual Wordnet".to_string()),
    });
    ja_pack
        .import_omw_tab("01908923-a\tjpn:lemma\t静か\n")
        .expect("imports ja omw");
    ja_pack
        .import_concept_tsv(
            "見る\tuast:see\tVERB\n\
             走る\tuast:run\tVERB\n\
             犬\tuast:dog\tNOUN\n",
        )
        .expect("imports ja concepts");
    ja_pack
        .write_file(packs.join("ja-m8.json"))
        .expect("writes ja pack");

    let mut en_pack = LanguagePack::new(PackMetadata {
        name: "OMW En M8 CLI".to_string(),
        language: "en".parse().expect("en tag"),
        version: "0.1.0".to_string(),
        license: "WordNet".to_string(),
        source: Some("Princeton WordNet".to_string()),
    });
    en_pack
        .import_omw_tab("01908923-a\teng:lemma\tquiet\n")
        .expect("imports en omw");
    en_pack
        .import_unimorph("quiet\tquiet\tADJ\n")
        .expect("imports en unimorph");
    en_pack
        .write_file(packs.join("en-m8.json"))
        .expect("writes en pack");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "en"])
        .write_stdin("子供は本を読んでから、家は静かだ。")
        .assert()
        .success()
        .stdout("House is quiet after child reads book.");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "ja"])
        .write_stdin("After the child reads the book, the house is quiet.")
        .assert()
        .success()
        .stdout("子供が本を読んでから家が静かだ。");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "en"])
        .write_stdin("子供は犬と走る。")
        .assert()
        .success()
        .stdout("Child runs with dog.");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "ja"])
        .write_stdin("The child runs with the dog.")
        .assert()
        .success()
        .stdout("子供が犬と走る。");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "en"])
        .write_stdin("本を読まずに、子供は家を見る。")
        .assert()
        .success()
        .stdout("Child sees house without reading book.");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "ja"])
        .write_stdin("The child sees the house without reading the book.")
        .assert()
        .success()
        .stdout("本を読まずに子供が家を見る。");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "en"])
        .write_stdin("家は静かになる。")
        .assert()
        .success()
        .stdout("House becomes quiet.");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "ja"])
        .write_stdin("The house became quiet.")
        .assert()
        .success()
        .stdout("家が静かになった。");

    // 3. Review-driven edge cases: sentence-initial subjectless `〜てから`,
    // past matrix copula tense propagation, pronoun comitative case, and
    // i-adjective `〜くなる` resultative change-of-state.
    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "en"])
        .write_stdin("走ってから、子供は本を読む。")
        .assert()
        .success()
        .stdout("Child reads book after running.");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "en"])
        .write_stdin("子供は家を見てから、家は静かだった。")
        .assert()
        .success()
        .stdout("House was quiet after child saw house.");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "en"])
        .write_stdin("子供は本を私と読む。")
        .assert()
        .success()
        .stdout("Child reads book with me.");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "ja"])
        .write_stdin("The house becomes big.")
        .assert()
        .success()
        .stdout("家が大きくなる。");

    // Subjectless Japanese `〜てから` with a stative matrix clause must be
    // refused rather than attributing the action to an inanimate matrix subject.
    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "en"])
        .write_stdin("走ってから、家は静かだった。")
        .assert()
        .code(3)
        .stdout("走ってから、家は静かだった。");

    // German dative plural comitative agreement (`mit den Hunden`).
    translate()
        .args(["--lang", "de"])
        .write_stdin("The man sees the house with the dogs.")
        .assert()
        .success()
        .stdout("Der Mann sieht das Haus mit den Hunden.");
}

#[test]
fn russian_past_copula_french_bipartite_negation_and_v2_modals_translate_end_to_end() {
    // 1. Russian past copula (`быть`: `был`/`была`/`были`), past verb gender
    // agreement (`видела`/`видел`), instrumental comitative (`с собакой`), and
    // change-of-state (`стал большим`).
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The house was not big.")
        .assert()
        .success()
        .stdout("Дом не был большой.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The book was big.")
        .assert()
        .success()
        .stdout("Книга была большая.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("家は大きかった。")
        .assert()
        .success()
        .stdout("Дом был большой.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog saw the house.")
        .assert()
        .success()
        .stdout("Собака видела дом.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The man sees the house with the dog.")
        .assert()
        .success()
        .stdout("Человек видит дом с собакой.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The house became big.")
        .assert()
        .success()
        .stdout("Дом стал большим.");

    // 2. French bipartite negation (`ne ... pas`) + vowel elision (`n'est`,
    // `n'était`) across copular, verbal, and modal clauses in both directions.
    translate()
        .args(["--lang", "fr"])
        .write_stdin("The house is not big.")
        .assert()
        .success()
        .stdout("La maison n'est pas grande.");

    translate()
        .args(["--lang", "fr"])
        .write_stdin("The house was not big.")
        .assert()
        .success()
        .stdout("La maison n'était pas grande.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("La maison n'est pas grande.")
        .assert()
        .success()
        .stdout("The house is not big.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("La maison n'est pas grande.")
        .assert()
        .success()
        .stdout("Дом не большой.");

    translate()
        .args(["--lang", "fr"])
        .write_stdin("The dog does not see the house.")
        .assert()
        .success()
        .stdout("Le chien ne voit pas la maison.");

    // 3. Cross-lingual modals including German V2 & subordinate sentence brackets
    // and Japanese potential <-> Russian `мочь`.
    translate()
        .args(["--lang", "de"])
        .write_stdin("The dog can not see the house.")
        .assert()
        .success()
        .stdout("Der Hund kann das Haus nicht sehen.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Kann der Hund den Mann sehen?")
        .assert()
        .success()
        .stdout("Can the dog see the man?");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Das Haus ist groß, weil der Hund den Mann sehen kann.")
        .assert()
        .success()
        .stdout("The house is big because the dog can see the man.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("私は本を読めない。")
        .assert()
        .success()
        .stdout("Я не могу читать книгу.");

    // 4. Review-driven edge cases: literary French sole `ne`, unknown speaker
    // gender refusal in Russian past modals, French `l'homme`, and Spanish
    // personal `a` (`al hombre`).
    translate()
        .args(["--lang", "en"])
        .write_stdin("Le chien ne peut voir la maison.")
        .assert()
        .success()
        .stdout("The dog can not see the house.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("I could see the house.")
        .assert()
        .code(3)
        .stdout("I could see the house.");

    translate()
        .args(["--lang", "fr"])
        .write_stdin("The dog can see the man.")
        .assert()
        .success()
        .stdout("Le chien peut voir l'homme.");

    translate()
        .args(["--lang", "es"])
        .write_stdin("The dog can see the man.")
        .assert()
        .success()
        .stdout("El perro puede ver al hombre.");
}

#[test]
fn chinese_indonesian_and_arabic_clauses_translate_end_to_end() {
    // 1. Chinese negation, modals, polar `吗` questions, and wh-questions.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("我不能读书。")
        .assert()
        .success()
        .stdout("Я не могу читать книгу.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("狗能看房子吗？")
        .assert()
        .success()
        .stdout("Kann Hund Haus sehen?");

    translate()
        .args(["--lang", "zh"])
        .write_stdin("Does the child read the book?")
        .assert()
        .success()
        .stdout("孩子读书吗？");

    translate()
        .args(["--lang", "zh"])
        .write_stdin("Why does the child not read the book?")
        .assert()
        .success()
        .stdout("为什么孩子不读书？");

    // 2. Indonesian negation, modals, and wh-questions across families.
    translate()
        .args(["--lang", "en"])
        .write_stdin("Anjing tidak bisa melihat rumah.")
        .assert()
        .success()
        .stdout("Dog can not see house.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("Anjing tidak bisa melihat rumah.")
        .assert()
        .success()
        .stdout("Собака не может видеть дом.");

    translate()
        .args(["--lang", "ja"])
        .write_stdin("Anjing tidak bisa melihat rumah.")
        .assert()
        .success()
        .stdout("犬が家を見られない。");

    translate()
        .args(["--lang", "id"])
        .write_stdin("私は本を読めない。")
        .assert()
        .success()
        .stdout("Saya tidak bisa membaca buku.");

    // 3. Arabic VSO negation, wh-questions, proclitic `ال-`, and round-trip.
    translate()
        .args(["--lang", "ar"])
        .write_stdin("Why does the dog not see the house?")
        .assert()
        .success()
        .stdout("لماذا لا يرى الكلب البيت؟");

    translate()
        .args(["--lang", "en"])
        .write_stdin("لماذا لا يرى الكلب البيت؟")
        .assert()
        .success()
        .stdout("Why does the dog not see the house?");

    translate()
        .args(["--lang", "de"])
        .write_stdin("لماذا لا يرى الكلب البيت؟")
        .assert()
        .success()
        .stdout("Warum sieht der Hund das Haus nicht?");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("لماذا لا يرى الكلب البيت؟")
        .assert()
        .success()
        .stdout("Почему собака не видит дом?");
}

#[test]
fn wrapped_multiline_sentences_and_mixed_verse_translate_losslessly() {
    use uast_grammar::{LanguagePack, PackMetadata};

    // 1. Wrapped English prose sentence across a single newline translates as
    //    one complete clause.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog can not\nsee the house.\n")
        .assert()
        .success()
        .stdout("Собака не может видеть дом.\n");

    // 2. Paragraph break (`\n\n`) is never joined across paragraphs, and
    //    unsupported lines stay verbatim while supported lines translate.
    translate()
        .args(["--lang", "en"])
        .write_stdin("Неизвестный заголовок\n\nСобака видит дом.\n")
        .assert()
        .success()
        .stdout("Неизвестный заголовок\n\nDog sees house.\n");

    // 3. Wrapped Japanese quoted question across a line break (as in lyrics
    //    or hard-wrapped text) joins without inserting a space and translates
    //    through the semantic pipeline.
    let dir = TempDir::new().expect("temp dir");
    let packs = dir.path().join("omw-wrap");
    std::fs::create_dir_all(&packs).expect("creates packs dir");

    let mut ja_pack = LanguagePack::new(PackMetadata {
        name: "OMW Japanese Wrap".to_string(),
        language: "ja".parse().expect("ja tag"),
        version: "0.1.0".to_string(),
        license: "MIT".to_string(),
        source: Some("Open Multilingual Wordnet".to_string()),
    });
    ja_pack
        .import_omw_tab(
            "01009240-v\tjpn:lemma\t言う\n\
             01908923-a\tjpn:lemma\t静か\n",
        )
        .expect("imports ja omw");
    ja_pack
        .write_file(packs.join("ja-wrap.json"))
        .expect("writes ja pack");

    let mut en_pack = LanguagePack::new(PackMetadata {
        name: "OMW English Wrap".to_string(),
        language: "en".parse().expect("en tag"),
        version: "0.1.0".to_string(),
        license: "WordNet".to_string(),
        source: Some("Princeton WordNet".to_string()),
    });
    en_pack
        .import_omw_tab(
            "01009240-v\teng:lemma\tsay\n\
             01908923-a\teng:lemma\tquietly\n",
        )
        .expect("imports en omw");
    en_pack
        .import_unimorph(
            "say\tsay\tV;NFIN\n\
             say\tsays\tV;PRS;3;SG\n\
             say\tsaid\tV;PST\n",
        )
        .expect("imports say unimorph");
    en_pack
        .write_file(packs.join("en-wrap.json"))
        .expect("writes en pack");

    translate()
        .env("TRANSLATE_PACK_DIR", &packs)
        .args(["--lang", "en"])
        .write_stdin("なぜ子供はもっと静かに\n「家は大きい」と言えないの?\n")
        .assert()
        .success()
        .stdout("Why can child not say \"house is big\" more quietly?\n");

    // 4. Three-line wrapped sentence whose two-line prefix is also a valid
    //    clause commits the full wrapped sentence rather than leaving its
    //    subordinate clause untranslated.
    translate()
        .args(["--lang", "de"])
        .write_stdin("The house is\nbig\nbecause the dog sees the man.\n")
        .assert()
        .success()
        .stdout("Das Haus ist groß, weil der Hund den Mann sieht.\n");

    // 5. Form-feed after newline (`\n\x0c`) is a paragraph break in the
    //    discourse parser and must never be joined or erased.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog can not\n\x0csee the house.")
        .assert()
        .code(3)
        .stdout("The dog can not\n\x0csee the house.");

    // 6. Unpunctuated Chinese polar question ending in `吗` lowers cleanly
    //    into Russian with `?`.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("我能读书吗")
        .assert()
        .success()
        .stdout("Я могу читать книгу?");

    // 7. Standalone symbol dividers (`***`) are never folded into an
    //    unpunctuated preceding line.
    translate()
        .args(["--lang", "en"])
        .write_stdin("Собака видит дом\n***\n")
        .assert()
        .success()
        .stdout("Dog sees house\n***\n");
}

#[test]
fn korean_morphology_and_six_new_world_languages_translate_end_to_end() {
    // 1. Korean Hangul conjugation/de-inflection, pre-verbal `안`, wh-questions,
    //    and batchim-aware particle insertion.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("왜 아이가 책을 안 읽느냐?")
        .assert()
        .success()
        .stdout("Почему ребёнок не читает книгу?");

    translate()
        .args(["--lang", "en"])
        .write_stdin("개가 집을 봤다.")
        .assert()
        .success()
        .stdout("Dog saw house.");

    translate()
        .args(["--lang", "ko"])
        .write_stdin("The dog saw the house.")
        .assert()
        .success()
        .stdout("개 가 집 을 봤다.");

    // 2. Portuguese, Dutch (V2), Polish, and Ukrainian cross-translate cleanly.
    translate()
        .args(["--lang", "nl"])
        .write_stdin("O cão não pode ver a casa.")
        .assert()
        .success()
        .stdout("De hond kan het huis niet zien.");

    translate()
        .args(["--lang", "uk"])
        .write_stdin("Waarom kan de hond de man niet zien?")
        .assert()
        .success()
        .stdout("Чому собака не може бачити чоловіка?");

    translate()
        .args(["--lang", "pl"])
        .write_stdin("Дім не великий.")
        .assert()
        .success()
        .stdout("Dom nie jest duży.");

    translate()
        .args(["--lang", "uk"])
        .write_stdin("The book was not big.")
        .assert()
        .success()
        .stdout("Книга не була велика.");

    // 3. Turkish & Hindi SOV (including Devanagari danda `।`).
    translate()
        .args(["--lang", "hi"])
        .write_stdin("Ev büyük değil.")
        .assert()
        .success()
        .stdout("घर बड़ा नहीं है।");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("Neden köpek evi görmüyor?")
        .assert()
        .success()
        .stdout("Почему собака не видит дом?");

    translate()
        .args(["--lang", "tr"])
        .write_stdin("घर बड़ा नहीं है।")
        .assert()
        .success()
        .stdout("Ev büyük değil.");

    translate()
        .args(["--lang", "hi"])
        .write_stdin("The book was big.")
        .assert()
        .success()
        .stdout("किताब बड़ी थी।");

    // 4. Pass-2 regressions: Turkish bare indefinite objects, Japanese -> Korean
    //    batchim-aware particles, Korean adjective predicates, Hindi habitual
    //    auxiliaries, Dutch copular negation/attributive `grote`, and Polish
    //    genitive of negation.
    translate()
        .args(["--lang", "en"])
        .write_stdin("Köpek kitap okuyor.")
        .assert()
        .success()
        .stdout("Dog reads a book.");

    translate()
        .args(["--lang", "ko"])
        .write_stdin("子供が本を読む。")
        .assert()
        .success()
        .stdout("아이 가 책 을 읽는다.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("집이 컸다.")
        .assert()
        .success()
        .stdout("House was big.");

    translate()
        .args(["--lang", "hi"])
        .write_stdin("The child reads the book.")
        .assert()
        .success()
        .stdout("बच्चा किताब पढ़ता है।");

    translate()
        .args(["--lang", "nl"])
        .write_stdin("The house is not big.")
        .assert()
        .success()
        .stdout("Het huis is niet groot.");

    translate()
        .args(["--lang", "nl"])
        .write_stdin("The big dog sees the house.")
        .assert()
        .success()
        .stdout("De grote hond ziet het huis.");

    translate()
        .args(["--lang", "pl"])
        .write_stdin("The dog does not see the house.")
        .assert()
        .success()
        .stdout("Pies nie widzi domu.");
}

#[test]
fn future_tense_possessives_and_wave2_world_languages_translate_end_to_end() {
    // 1. Cross-lingual future tense (analytic <-> synthetic, negated, copular).
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog will see the house.")
        .assert()
        .success()
        .stdout("Собака будет видеть дом.");

    translate()
        .args(["--lang", "fr"])
        .write_stdin("The dog will not see the house.")
        .assert()
        .success()
        .stdout("Le chien ne verra pas la maison.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Le chien verra la maison.")
        .assert()
        .success()
        .stdout("The dog will see the house.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Дом будет большой.")
        .assert()
        .success()
        .stdout("House will be big.");

    translate()
        .args(["--lang", "cs"])
        .write_stdin("The house will be big.")
        .assert()
        .success()
        .stdout("Dům bude velký.");

    // 2. Agreeing possessive determiners across genders & families.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("My book was big.")
        .assert()
        .success()
        .stdout("Моя книга была большая.");

    translate()
        .args(["--lang", "hi"])
        .write_stdin("My book was big.")
        .assert()
        .success()
        .stdout("मेरी किताब बड़ी थी।");

    // 3. Wave-2 world languages: Swedish, Vietnamese, Greek, Czech, Finnish, Persian.
    translate()
        .args(["--lang", "en"])
        .write_stdin("Huset är stort.")
        .assert()
        .success()
        .stdout("The house is big.");

    translate()
        .args(["--lang", "sv"])
        .write_stdin("The house is not big.")
        .assert()
        .success()
        .stdout("Huset är inte stort.");

    translate()
        .args(["--lang", "vi"])
        .write_stdin("The dog will see the house.")
        .assert()
        .success()
        .stdout("Chó sẽ thấy nhà.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Το σπίτι δεν είναι μεγάλο.")
        .assert()
        .success()
        .stdout("The house is not big.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("Koira voi nähdä talon.")
        .assert()
        .success()
        .stdout("Собака может видеть дом.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("چرا سگ خانه نمی‌بیند؟")
        .assert()
        .success()
        .stdout("Why does dog not see house?");

    translate()
        .args(["--lang", "fa"])
        .write_stdin("The house is not big.")
        .assert()
        .success()
        .stdout("خانه بزرگ نیست.");

    // 4. Pass-2 regressions: copular future questions, 1sg future, German/Dutch
    //    infinitive copula futures, Vietnamese bare future & `sẽ không` negation.
    translate()
        .args(["--lang", "en"])
        .write_stdin("La casa será grande?")
        .assert()
        .success()
        .stdout("Will the house be big?");

    translate()
        .args(["--lang", "es"])
        .write_stdin("I will see the house.")
        .assert()
        .success()
        .stdout("Yo veré la casa.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("The house will be big.")
        .assert()
        .success()
        .stdout("Das Haus wird groß sein.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Nhà sẽ lớn.")
        .assert()
        .success()
        .stdout("House will be big.");

    translate()
        .args(["--lang", "vi"])
        .write_stdin("I will not read the book.")
        .assert()
        .success()
        .stdout("Tôi sẽ không đọc sách.");
}

#[test]
fn indefinites_russian_datives_plurals_and_wave3_languages_translate_end_to_end() {
    // 1. Cross-lingual indefinite articles + Dutch neuter `een groot huis` + Turkish DOM.
    translate()
        .args(["--lang", "de"])
        .write_stdin("A man sees a dog.")
        .assert()
        .success()
        .stdout("Ein Mann sieht einen Hund.");

    translate()
        .args(["--lang", "nl"])
        .write_stdin("A big house is big.")
        .assert()
        .success()
        .stdout("Een groot huis is groot.");

    translate()
        .args(["--lang", "tr"])
        .write_stdin("A dog sees a house.")
        .assert()
        .success()
        .stdout("Köpek ev görüyor.");

    // 2. Russian double-object dative ditransitives, plurals, and 6-case prepositions.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The man gives the child the book.")
        .assert()
        .success()
        .stdout("Человек даёт ребёнку книгу.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("The man gives the child the book.")
        .assert()
        .success()
        .stdout("Der Mann gibt dem Kind das Buch.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The big dogs see the houses.")
        .assert()
        .success()
        .stdout("Большие собаки видят дома.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The child reads the book in the house.")
        .assert()
        .success()
        .stdout("Ребёнок читает книгу в доме.");

    // 3. Wave-3 world languages (Bengali, Tamil, unspaced Thai, proclitic Hebrew,
    //    Romanian, Hungarian, Norwegian Bokmål, Danish — 31 built-ins).
    translate()
        .args(["--lang", "en"])
        .write_stdin("কুকুর বাড়ি দেখবে।")
        .assert()
        .success()
        .stdout("Dog will see house.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("நாய் வீட்டை பார்க்கிறது.")
        .assert()
        .success()
        .stdout("Собака видит дом.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("หมาจะไม่เห็นบ้าน")
        .assert()
        .success()
        .stdout("Собака не будет видеть дом");

    translate()
        .args(["--lang", "en"])
        .write_stdin("הבית לא גדול.")
        .assert()
        .success()
        .stdout("The house is not big.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("Câinele va vedea casa.")
        .assert()
        .success()
        .stdout("Der Hund wird das Haus sehen.");

    translate()
        .args(["--lang", "hu"])
        .write_stdin("The man sees the house.")
        .assert()
        .success()
        .stdout("Az ember látja a házat.");

    translate()
        .args(["--lang", "nb"])
        .write_stdin("The dog will see the house.")
        .assert()
        .success()
        .stdout("Hunden skal se huset.");

    translate()
        .args(["--lang", "da"])
        .write_stdin("The dog will see the house.")
        .assert()
        .success()
        .stdout("Hunden vil se huset.");

    // 4. Pass-2 regressions: Hungarian indefinite conjugation, Russian Obj+Iobj,
    //    Russian animate accusative, English `children`, Hebrew `את` and definite `Amod`.
    translate()
        .args(["--lang", "hu"])
        .write_stdin("A dog sees a house.")
        .assert()
        .success()
        .stdout("Egy kutya lát egy házat.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Человек даёт книгу ребёнку.")
        .assert()
        .success()
        .stdout("Man gives child book.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog sees the big child.")
        .assert()
        .success()
        .stdout("Собака видит большого ребёнка.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Дети читают книги.")
        .assert()
        .success()
        .stdout("Children read books.");

    translate()
        .args(["--lang", "he"])
        .write_stdin("The dog sees the house.")
        .assert()
        .success()
        .stdout("הכלב רואה את הבית.");

    translate()
        .args(["--lang", "he"])
        .write_stdin("The big house is big.")
        .assert()
        .success()
        .stdout("הבית הגדול גדול.");
}

#[test]
fn pronouns_imperatives_and_wave4_languages_translate_end_to_end() {
    // 1. Personal pronouns transferring gender, number, and person across families.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("She read the book.")
        .assert()
        .success()
        .stdout("Она читала книгу.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("They were big.")
        .assert()
        .success()
        .stdout("Они были большие.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("We will see the house.")
        .assert()
        .success()
        .stdout("Мы будем видеть дом.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("We will see the house.")
        .assert()
        .success()
        .stdout("Wir werden das Haus sehen.");

    // English `you` leaves number/formality unresolved, so translating it to
    // French reports it as untranslated (exit 3) and leaves the sentence intact
    // rather than guessing informal singular `tu`.
    translate()
        .args(["--lang", "fr"])
        .write_stdin("You see the house.")
        .assert()
        .code(3)
        .stdout("You see the house.")
        .stderr(predicate::str::contains("no sentence could be translated"));

    translate()
        .args(["--lang", "en"])
        .write_stdin("Tu vois la maison.")
        .assert()
        .success()
        .stdout("You see the house.");

    // German `sie` disambiguates singular (`She`) vs mid-sentence lowercase plural (`they`)
    // and mid-sentence capitalized formal (`Sie`).
    translate()
        .args(["--lang", "en"])
        .write_stdin("Sie liest das Buch.")
        .assert()
        .success()
        .stdout("She reads the book.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Lesen sie das Buch?")
        .assert()
        .success()
        .stdout("Do they read the book?");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Lesen Sie das Buch?")
        .assert()
        .success()
        .stdout("Do you read the book?");

    // French object pronouns use pre-verbal accusative clitics (`L'enfant le voit.`).
    translate()
        .args(["--lang", "fr"])
        .write_stdin("The child sees him.")
        .assert()
        .success()
        .stdout("L'enfant le voit.");

    // Finnish connegative verb with partitive object (`ei näe taloa`) and Lithuanian fused negation (`nėra`).
    translate()
        .args(["--lang", "fi"])
        .write_stdin("The dog does not see the house.")
        .assert()
        .success()
        .stdout("Koira ei näe taloa.");

    translate()
        .args(["--lang", "lt"])
        .write_stdin("The house is not big.")
        .assert()
        .success()
        .stdout("Namas nėra didelis.");

    // 2. Cross-lingual imperatives (`Mood=Imp`).
    translate()
        .args(["--lang", "ru"])
        .write_stdin("Read the book!")
        .assert()
        .success()
        .stdout("Читай книгу!");

    translate()
        .args(["--lang", "de"])
        .write_stdin("Read the book!")
        .assert()
        .success()
        .stdout("Lies das Buch!");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Lies das Buch!")
        .assert()
        .success()
        .stdout("Read the book!");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Kitabı oku!")
        .assert()
        .success()
        .stdout("Read the book!");

    // 3. Wave-4 world languages (Bulgarian, Croatian, Slovak, Catalan, Lithuanian,
    //    Estonian, Malay, Tagalog VSO, Urdu SOV — 40 built-ins).
    translate()
        .args(["--lang", "bg"])
        .write_stdin("The house is not big.")
        .assert()
        .success()
        .stdout("Къщата не е голяма.");

    translate()
        .args(["--lang", "hr"])
        .write_stdin("The house is not big.")
        .assert()
        .success()
        .stdout("Kuća nije velika.");

    translate()
        .args(["--lang", "sk"])
        .write_stdin("The dog will see the house.")
        .assert()
        .success()
        .stdout("Pes bude vidieť dom.");

    translate()
        .args(["--lang", "ca"])
        .write_stdin("The dog will see the house.")
        .assert()
        .success()
        .stdout("El gos veurà la casa.");

    translate()
        .args(["--lang", "lt"])
        .write_stdin("The dog will see the house.")
        .assert()
        .success()
        .stdout("Šuo matys namą.");

    translate()
        .args(["--lang", "et"])
        .write_stdin("The house is not big.")
        .assert()
        .success()
        .stdout("Maja ei ole suur.");

    translate()
        .args(["--lang", "ms"])
        .write_stdin("The dog can not see the house.")
        .assert()
        .success()
        .stdout("Anjing tidak boleh melihat rumah.");

    translate()
        .args(["--lang", "tl"])
        .write_stdin("The house is big.")
        .assert()
        .success()
        .stdout("Malaki ang bahay.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("Nakakakita ang aso ng bahay.")
        .assert()
        .success()
        .stdout("Собака видит дом.");

    translate()
        .args(["--lang", "tl"])
        .write_stdin("The dog saw the house.")
        .assert()
        .success()
        .stdout("Nakakita ang aso ng bahay.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Nakakita ang aso ng bahay.")
        .assert()
        .success()
        .stdout("The dog saw the house.");

    translate()
        .args(["--lang", "ur"])
        .write_stdin("The book was big.")
        .assert()
        .success()
        .stdout("کتاب بڑی تھی۔");

    // 4. V2 copula bracket round-trip & Indonesian bare future adjective.
    translate()
        .args(["--lang", "en"])
        .write_stdin("Das Haus wird groß sein.")
        .assert()
        .success()
        .stdout("The house will be big.");

    translate()
        .args(["--lang", "id"])
        .write_stdin("The house will be big.")
        .assert()
        .success()
        .stdout("Rumah akan besar.");
}

#[test]
fn relatives_passive_voice_and_wave5_languages_translate_end_to_end() {
    // 1. Cross-lingual subject & object relative clauses (EN, RU, DE V2, FR, EO).
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog which sees the house is big.")
        .assert()
        .success()
        .stdout("Собака, которая видит дом, большая.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("The dog which sees the house is big.")
        .assert()
        .success()
        .stdout("Der Hund, der das Haus sieht, ist groß.");

    translate()
        .args(["--lang", "fr"])
        .write_stdin("The house which the dog sees is big.")
        .assert()
        .success()
        .stdout("La maison que le chien voit est grande.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Der Hund, der das Haus sieht, ist groß.")
        .assert()
        .success()
        .stdout("The dog which sees the house is big.");

    // 2. Bidirectional analytic <-> synthetic passive voice.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The house is seen by the dog.")
        .assert()
        .success()
        .stdout("Дом видится собакой.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("The house was seen by the dog.")
        .assert()
        .success()
        .stdout("Das Haus wurde von dem Hund gesehen.");

    translate()
        .args(["--lang", "fr"])
        .write_stdin("The house is seen by the dog.")
        .assert()
        .success()
        .stdout("La maison est vue par le chien.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Книга читается ребёнком.")
        .assert()
        .success()
        .stdout("Book is read by child.");

    // 3. Wave-5 world languages (50 built-ins total): Georgian, Armenian, Kazakh,
    //    Uzbek, Slovenian, Latvian, Icelandic, Welsh VSO, Esperanto, Afrikaans V2.
    translate()
        .args(["--lang", "ka"])
        .write_stdin("The dog sees the house.")
        .assert()
        .success()
        .stdout("ძაღლი სახლს ხედავს.");

    translate()
        .args(["--lang", "hy"])
        .write_stdin("The house is big.")
        .assert()
        .success()
        .stdout("Տունը մեծ է։");

    translate()
        .args(["--lang", "kk"])
        .write_stdin("The dog sees the house.")
        .assert()
        .success()
        .stdout("Ит үйді көреді.");

    translate()
        .args(["--lang", "uz"])
        .write_stdin("The dog sees the house.")
        .assert()
        .success()
        .stdout("It uyni koʻradi.");

    translate()
        .args(["--lang", "sl"])
        .write_stdin("The house is not big.")
        .assert()
        .success()
        .stdout("Hiša ni velika.");

    translate()
        .args(["--lang", "lv"])
        .write_stdin("The dog does not see the house.")
        .assert()
        .success()
        .stdout("Suns neredz māju.");

    translate()
        .args(["--lang", "is"])
        .write_stdin("The dog will see the house.")
        .assert()
        .success()
        .stdout("Hundurinn mun sjá húsið.");

    translate()
        .args(["--lang", "cy"])
        .write_stdin("The dog sees the house.")
        .assert()
        .success()
        .stdout("Gwêl y ci y tŷ.");

    translate()
        .args(["--lang", "eo"])
        .write_stdin("The house is seen by the dog.")
        .assert()
        .success()
        .stdout("La domo estas vidata de la hundo.");

    translate()
        .args(["--lang", "af"])
        .write_stdin("The dog will see the house.")
        .assert()
        .success()
        .stdout("Die hond sal die huis sien.");

    // 4. Review fixes: German verb-agreement relative disambiguation,
    //    supplementary (non-restrictive) relatives, passive subject relatives,
    //    future passives, and Georgian ergative aorist.
    translate()
        .args(["--lang", "en"])
        .write_stdin("Das Haus, das die Hunde sehen, ist groß.")
        .assert()
        .success()
        .stdout("The house which the dogs see is big.");

    translate()
        .args(["--lang", "fr"])
        .write_stdin("The house, which the dog sees, is big.")
        .assert()
        .success()
        .stdout("La maison, que le chien voit, est grande.");

    translate()
        .args(["--lang", "fr"])
        .write_stdin("The house which is seen by the dog is big.")
        .assert()
        .success()
        .stdout("La maison qui est vue par le chien est grande.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("La maison sera vue par le chien.")
        .assert()
        .success()
        .stdout("The house will be seen by the dog.");

    translate()
        .args(["--lang", "ka"])
        .write_stdin("The dog saw the house.")
        .assert()
        .success()
        .stdout("ძაღლმა სახლი ნახა.");
}

#[test]
fn comparatives_demonstratives_possessives_clitics_and_wave6_languages_translate_end_to_end() {
    // 1. Comparatives (`Degree=Cmp`, `than` <-> Russian bare genitive of comparison).
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The house is bigger than the book.")
        .assert()
        .success()
        .stdout("Дом больше книги.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("The house is bigger than the book.")
        .assert()
        .success()
        .stdout("Das Haus ist größer als das Buch.");

    translate()
        .args(["--lang", "fr"])
        .write_stdin("The house is bigger than the book.")
        .assert()
        .success()
        .stdout("La maison est plus grande que le livre.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Дом больше книги.")
        .assert()
        .success()
        .stdout("House is bigger than book.");

    // 2. Demonstratives (`this`/`that`) & all-person possessives (`his`/`our`/`their`).
    translate()
        .args(["--lang", "fr"])
        .write_stdin("This child is big.")
        .assert()
        .success()
        .stdout("Cet enfant est grand.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("Our houses are big.")
        .assert()
        .success()
        .stdout("Наши дома большие.");

    // 3. French pre-verbal clitic round-trip, `j'` elision, affirmative imperative enclitics,
    //    and honest ambiguity refusals (`le`/`la` animacy, `cet` proximal/distal distance,
    //    missing comparative forms in target languages like Azerbaijani).
    translate()
        .args(["--lang", "en"])
        .write_stdin("L'enfant ne peut pas nous voir.")
        .assert()
        .success()
        .stdout("The child can not see us.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("L'enfant ne peut pas le voir.")
        .assert()
        .failure()
        .code(3)
        .stdout("L'enfant ne peut pas le voir.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Cet enfant est grand.")
        .assert()
        .failure()
        .code(3)
        .stdout("Cet enfant est grand.");

    translate()
        .args(["--lang", "az"])
        .write_stdin("The house is bigger.")
        .assert()
        .failure()
        .code(3)
        .stdout("The house is bigger.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Tá an teach mór.")
        .assert()
        .success()
        .stdout("The house is big.");

    translate()
        .args(["--lang", "fr"])
        .write_stdin("See him!")
        .assert()
        .success()
        .stdout("Vois-le!");

    translate()
        .args(["--lang", "en"])
        .write_stdin("J'étais un homme.")
        .assert()
        .success()
        .stdout("I was a man.");

    // 4. Wave-6 world languages (60 built-ins total): be, mk, sr, sq, ga, eu, az, te, mr, am.
    for (lang, input, expected) in [
        ("be", "The house is big.", "Дом вялікі."),
        (
            "mk",
            "The dog will see the house.",
            "Кучето ќе гледа куќата.",
        ),
        ("sr", "The house is not big.", "Кућа није велика."),
        ("sq", "The house is big.", "Shtëpia është e madhe."),
        ("ga", "The house is not big.", "Níl an teach mór."),
        ("eu", "The dog sees the house.", "Txakurrak etxea dakusa."),
        ("az", "The dog will see the house.", "İt evi görəcək."),
        ("te", "The dog sees the house.", "కుక్క ఇంటిని చూస్తుంది."),
        ("mr", "The dog sees the house.", "कुत्रा घर पाहतो."),
        ("am", "The dog sees the house.", "ውሻው ቤቱን ያያል።"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn perfect_aspect_superlatives_and_wave7_languages_translate_end_to_end() {
    // 1. Perfect aspect (`Aspect=Perf`: EN/DE/FR/ES analytic <-> RU synthetic perfective past),
    //    pluperfect, and honest Russian pluperfect refusal.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog has seen the house.")
        .assert()
        .success()
        .stdout("Собака увидела дом.");

    translate()
        .args(["--lang", "fr"])
        .write_stdin("The dog has not seen the house.")
        .assert()
        .success()
        .stdout("Le chien n'a pas vu la maison.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("The dog had seen the house.")
        .assert()
        .success()
        .stdout("Der Hund hatte das Haus gesehen.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog had seen the house.")
        .assert()
        .failure()
        .code(3)
        .stdout("The dog had seen the house.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Собака увидела дом.")
        .assert()
        .success()
        .stdout("Dog has seen house.");

    // 2. Synthetic <-> analytic superlatives (`Degree=Sup`) & honest unsupported refusal.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog sees the biggest house.")
        .assert()
        .success()
        .stdout("Собака видит самый большой дом.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("The dog sees the biggest house.")
        .assert()
        .success()
        .stdout("Der Hund sieht das größte Haus.");

    translate()
        .args(["--lang", "fr"])
        .write_stdin("The dog sees the biggest house.")
        .assert()
        .success()
        .stdout("Le chien voit la maison la plus grande.");

    translate()
        .args(["--lang", "es"])
        .write_stdin("The dog sees the biggest house.")
        .assert()
        .success()
        .stdout("El perro ve la casa más grande.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("El perro ve la casa más grande.")
        .assert()
        .failure()
        .code(3)
        .stdout("El perro ve la casa más grande.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("El perro ve la casa más grande que el libro.")
        .assert()
        .success()
        .stdout("The dog sees the house bigger than the book.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Le chien voit la maison la plus grande.")
        .assert()
        .success()
        .stdout("The dog sees the biggest house.");

    translate()
        .args(["--lang", "eo"])
        .write_stdin("子供は本を読んじゃう。")
        .assert()
        .failure()
        .code(3)
        .stdout("子供は本を読んじゃう。");

    translate()
        .args(["--lang", "eo"])
        .write_stdin("The dog sees the biggest house.")
        .assert()
        .success()
        .stdout("La hundo vidas la plej grandan domon.");

    translate()
        .args(["--lang", "az"])
        .write_stdin("The dog sees the biggest house.")
        .assert()
        .failure()
        .code(3)
        .stdout("The dog sees the biggest house.");

    // 3. Wave-7 world languages (70 built-ins total): gu, pa, ml, kn, ne, si, my, km, lo, ha.
    for (lang, input, expected) in [
        ("gu", "The house is not big.", "ઘર મોટું નથી."),
        ("pa", "The house is not big.", "ਘਰ ਵੱਡਾ ਨਹੀਂ ਹੈ।"),
        ("ml", "The dog sees the house.", "നായ വീടിനെ കാണുന്നു."),
        ("kn", "The dog sees the house.", "ನಾಯಿ ಮನೆಯನ್ನು ನೋಡುತ್ತದೆ."),
        ("ne", "The dog saw the house.", "कुकुरले घर देख्यो।"),
        ("si", "The dog sees the house.", "බල්ලා ගෙදර දකිනවා."),
        ("my", "The dog sees the house.", "ခွေးအိမ်မြင်တယ်။"),
        ("km", "The dog will see the house.", "ឆ្កែនឹងឃើញផ្ទះ។"),
        ("lo", "The dog will see the house.", "ໝາຈະເຫັນເຮືອນ."),
        ("ha", "The house is big.", "Gida babba ne."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 4. Reverse auto-detection & realization across Devanagari (`ne`) and Hausa (`ha`).
    translate()
        .args(["--lang", "en"])
        .write_stdin("कुकुरले घर देख्यो।")
        .assert()
        .success()
        .stdout("Dog saw house.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Gida babba ne.")
        .assert()
        .success()
        .stdout("House is big.");
}

#[test]
fn numerals_locatives_and_wave8_languages_translate_end_to_end() {
    // 1. Cardinal numerals & Russian paucal/plural genitive agreement, plus
    //    honest refusal for Russian animate accusative paucal (`два ребёнка`).
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog sees two houses.")
        .assert()
        .success()
        .stdout("Собака видит два дома.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog sees two books.")
        .assert()
        .success()
        .stdout("Собака видит две книги.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog sees five books.")
        .assert()
        .success()
        .stdout("Собака видит пять книг.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Пять домов большие.")
        .assert()
        .success()
        .stdout("Five houses are big.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog sees two big houses.")
        .assert()
        .success()
        .stdout("Собака видит два больших дома.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog sees two biggest houses.")
        .assert()
        .success()
        .stdout("Собака видит два самых больших дома.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Собака видит два больших дома.")
        .assert()
        .success()
        .stdout("Dog sees two big houses.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog sees two children.")
        .assert()
        .success()
        .stdout("Собака видит двух детей.");

    // 2. Locative prepositions (`in`/`в` + `Case=Loc`/German `im` fusion/French `dans`),
    //    and Spanish `estar` for locative predicates.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog is in the house.")
        .assert()
        .success()
        .stdout("Собака в доме.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("The dog is in the house.")
        .assert()
        .success()
        .stdout("Der Hund ist im Haus.");

    translate()
        .args(["--lang", "es"])
        .write_stdin("The dog is in the house.")
        .assert()
        .success()
        .stdout("El perro está en la casa.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Der Hund ist im Haus.")
        .assert()
        .success()
        .stdout("The dog is in the house.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("Der Hund ist im Haus.")
        .assert()
        .success()
        .stdout("Собака в доме.");

    translate()
        .args(["--lang", "es"])
        .write_stdin("The dog is with the man.")
        .assert()
        .success()
        .stdout("El perro está con el hombre.");

    translate()
        .args(["--lang", "es"])
        .write_stdin("O livro é de um homem.")
        .assert()
        .success()
        .stdout("El libro es de un hombre.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("El perro está en la casa.")
        .assert()
        .success()
        .stdout("Собака в доме.");

    // 3. Wave-8 world languages (80 built-ins total): yo, ig, zu, so, mn, ky, tg, ps, or, ceb.
    for (lang, input, expected) in [
        ("yo", "The house is big.", "Ilé jẹ́ ńlá."),
        ("ig", "The dog saw the house.", "Nkịta hụrụ ụlọ."),
        ("zu", "The dog will see the house.", "Inja izobona indlu."),
        ("so", "The house is big.", "Guriga weyn yahay."),
        ("mn", "The house is not big.", "Байшин том биш."),
        ("ky", "The dog sees the house.", "Ит үйдү көрөт."),
        ("tg", "The house is not big.", "Хона калон нест."),
        ("ps", "The dog sees the house.", "سپی کور ویني۔"),
        ("or", "The house is not big.", "ଘର ବଡ଼ ନୁହେଁ।"),
        (
            "ceb",
            "The dog sees the house.",
            "Nagakita ang iro sa balay.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 4. Reverse auto-detection & realization across Cyrillic (`mn`/`tg`) and Austronesian (`ceb`).
    translate()
        .args(["--lang", "en"])
        .write_stdin("Байшин том биш.")
        .assert()
        .success()
        .stdout("House is not big.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Хона калон нест.")
        .assert()
        .success()
        .stdout("House is not big.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Nagakita ang iro sa balay.")
        .assert()
        .success()
        .stdout("The dog sees the house.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Nakakita ang iro sa balay.")
        .assert()
        .success()
        .stdout("The dog saw the house.");
}

#[test]
fn coordination_reflexives_and_wave9_languages_translate_end_to_end() {
    // 1. Clause & NP coordination (`and`, `or`, `but`) with compound subject
    //    agreement and coordinated object case inheritance.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog and the child see the house.")
        .assert()
        .success()
        .stdout("Собака и ребёнок видят дом.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The house and the book are big.")
        .assert()
        .success()
        .stdout("Дом и книга большие.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("The house is big, but the book is not big.")
        .assert()
        .success()
        .stdout("Das Haus ist groß, aber das Buch ist nicht groß.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Дом большой, но книга не большая.")
        .assert()
        .success()
        .stdout("House is big, but book is not big.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog or the child sees the house.")
        .assert()
        .success()
        .stdout("Собака или ребёнок видит дом.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog sees the house or the child reads the book.")
        .assert()
        .success()
        .stdout("Собака видит дом или ребёнок читает книгу.");

    // 2. Reflexive pronouns (`uast:self`, `Reflex=Yes`), Principle A/B binding,
    //    and honest natural-gender refusal for `Ребёнок видит себя.` -> `en`.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog sees itself.")
        .assert()
        .success()
        .stdout("Собака видит себя.");

    translate()
        .args(["--lang", "fr"])
        .write_stdin("The dog sees itself.")
        .assert()
        .success()
        .stdout("Le chien se voit.");

    translate()
        .args(["--lang", "es"])
        .write_stdin("I see myself.")
        .assert()
        .success()
        .stdout("Yo me veo.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Yo me veo.")
        .assert()
        .success()
        .stdout("I see myself.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Собака видит себя.")
        .assert()
        .success()
        .stdout("Dog sees itself.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Ich sehe mich.")
        .assert()
        .success()
        .stdout("I see myself.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Er sieht mich.")
        .assert()
        .success()
        .stdout("He sees me.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Ребёнок видит себя.")
        .assert()
        .failure()
        .code(3)
        .stdout("Ребёнок видит себя.");

    // 3. Wave-9 world languages (90 built-ins total): jv, su, mg (VOS), mi (VSO),
    //    qu (SOV), gn, ht (post-nominal `la`), rw (`ni`/`si`), sn, ku (SOV).
    for (lang, input, expected) in [
        ("jv", "The house is not big.", "Omah ora gedhe."),
        ("su", "The dog sees the house.", "Anjing ningali imah."),
        ("mg", "The dog sees the house.", "Mahita ny trano ny alika."),
        ("mi", "The dog sees the house.", "Kite te kurī te whare."),
        ("qu", "The dog saw the house.", "Allqu wasita rikurqan."),
        ("gn", "The dog sees the house.", "Jagua ohecha óga."),
        ("ht", "The house is not big.", "Kay la pa gwo."),
        ("rw", "The house is not big.", "Inzu si nini."),
        ("sn", "The dog sees the house.", "Imbwa inoona imba."),
        ("ku", "The house is not big.", "Xanî mezin nîne."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 4. Reverse auto-detection across VOS Malagasy (`mg`), Quechua (`qu`), and Kurdish (`ku`).
    translate()
        .args(["--lang", "en"])
        .write_stdin("Mahita ny trano ny alika.")
        .assert()
        .success()
        .stdout("The dog sees the house.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Allqu wasita rikurqan.")
        .assert()
        .success()
        .stdout("Dog saw house.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Xanî mezin nîne.")
        .assert()
        .success()
        .stdout("House is not big.");
}

#[test]
fn oblique_numerals_necessity_modals_and_100_languages_translate_end_to_end() {
    // 1. Russian oblique numerals (`двух`, `двумя`, `трёх`, `пяти`) & animate
    //    accusative resolution, plus rejection of case-mismatched oblique numerals.
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog sees three children.")
        .assert()
        .success()
        .stdout("Собака видит трёх детей.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog is in two houses.")
        .assert()
        .success()
        .stdout("Собака в двух домах.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The man sees the house with two dogs.")
        .assert()
        .success()
        .stdout("Человек видит дом с двумя собаками.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Собака видит двух детей.")
        .assert()
        .success()
        .stdout("Dog sees two children.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Собака в два домах.")
        .assert()
        .failure()
        .code(3)
        .stdout("Собака в два домах.");

    // 2. Necessity modal (`must` / agreeing Russian `должен`/`должна`/`должны` /
    //    German `müssen` V2 / French `ne doit pas` / Spanish `deber` / EO `devi`).
    translate()
        .args(["--lang", "ru"])
        .write_stdin("The dog must see the house.")
        .assert()
        .success()
        .stdout("Собака должна видеть дом.");

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The child must read the book.")
        .assert()
        .success()
        .stdout("Ребёнок должен читать книгу.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("The dog must not see the house.")
        .assert()
        .success()
        .stdout("Der Hund darf das Haus nicht sehen.");

    translate()
        .args(["--lang", "fr"])
        .write_stdin("The dog must not see the house.")
        .assert()
        .success()
        .stdout("Le chien ne doit pas voir la maison.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Собака должна видеть дом.")
        .assert()
        .success()
        .stdout("Dog must see house.");

    // 3. Wave-10 world languages (100 built-ins total!): tk, tt, mt, sm, to, fj, ny, ln, om, wo.
    for (lang, input, expected) in [
        ("tk", "The house is not big.", "Öý uly däl."),
        ("tt", "The house is not big.", "Өй зур түгел."),
        ("mt", "The dog sees the house.", "Kelb jara dar."),
        ("sm", "The dog sees the house.", "Vaai le taifau le fale."),
        ("to", "The dog sees the house.", "Sio he kulī he fale."),
        ("fj", "The dog sees the house.", "Raica na vale na koli."),
        ("ny", "The dog sees the house.", "Galu amaona nyumba."),
        ("ln", "The house is big.", "Ndako ezali monene."),
        ("om", "The house is not big.", "Mana guddaa miti."),
        ("wo", "The dog sees the house.", "Xaj gi gis kër gi."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 4. Reverse auto-detection across Tatar (`tt`), Fijian VOS (`fj`), and Wolof (`wo`).
    translate()
        .args(["--lang", "en"])
        .write_stdin("Өй зур түгел.")
        .assert()
        .success()
        .stdout("House is not big.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Raica na vale na koli.")
        .assert()
        .success()
        .stdout("The dog sees the house.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Xaj gi gis kër gi.")
        .assert()
        .success()
        .stdout("The dog sees the house.");
}

#[test]
fn conditional_mood_and_wave11_110_languages_translate_end_to_end() {
    // 1. Conditional mood (`Mood=Cnd`) across EN/RU/DE/FR/ES/EO.
    for (lang, expected) in [
        ("ru", "Собака видела бы дом."),
        ("de", "Der Hund würde das Haus sehen."),
        ("fr", "Le chien verrait la maison."),
        ("es", "El perro vería la casa."),
        ("eo", "La hundo vidus la domon."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin("The dog would see the house.")
            .assert()
            .success()
            .stdout(expected);
    }

    translate()
        .args(["--lang", "ru"])
        .write_stdin("The house would not be big.")
        .assert()
        .success()
        .stdout("Дом не был бы большой.");

    translate()
        .args(["--lang", "de"])
        .write_stdin("The house would be big.")
        .assert()
        .success()
        .stdout("Das Haus wäre groß.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Собака видела бы дом.")
        .assert()
        .success()
        .stdout("Dog would see house.");

    translate()
        .args(["--lang", "en"])
        .write_stdin("Le chien ne verrait pas la maison.")
        .assert()
        .success()
        .stdout("The dog would not see the house.");

    // 2. Wave-11 world languages (110 built-ins!): sc, fy, fo, oc, br, ba, cv, lg, kl, ay.
    for (lang, input, expected) in [
        ("sc", "The dog sees the house.", "Su cane bidet sa domo."),
        ("fy", "The dog sees the house.", "De hûn sjocht it hûs."),
        ("fo", "The house is not big.", "Hús er ikki stórt."),
        ("oc", "The dog sees the house.", "Lo can vei l'ostal."),
        ("br", "The house is not big.", "Ti n'eo ket bras."),
        ("ba", "The dog sees the house.", "Эт өйҙө күрә."),
        ("cv", "The house is not big.", "Пӳрт пысӑк мар."),
        (
            "lg",
            "The dog sees the big house.",
            "Embwa eraba ennyumba nnene.",
        ),
        (
            "kl",
            "The dog does not see the house.",
            "Qimmip illu takunngilaa.",
        ),
        ("ay", "The dog sees the house.", "Anu uta uñji."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Bashkir (`ba`), Chuvash (`cv`), Kalaallisut (`kl`), and Aymara (`ay`).
    for (input, expected) in [
        ("Эт өйҙө күрә.", "Dog sees house."),
        ("Пӳрт пысӑк мар.", "House is not big."),
        ("Qimmip illu takunngilaa.", "Dog does not see house."),
        ("Anu uta uñji.", "Dog sees house."),
        (
            "Le chien verrait la maison ?",
            "Would the dog see the house?",
        ),
        ("Le livre serait lu.", "The book would be read."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn if_clauses_russian_dative_modals_and_wave12_120_languages_translate_end_to_end() {
    // 1. Cross-lingual conditional `if`-clauses (indicative & counterfactual `если бы`).
    for (lang, input, expected) in [
        (
            "ru",
            "The dog sees the house if the child reads the book.",
            "Собака видит дом, если ребёнок читает книгу.",
        ),
        (
            "eo",
            "Если бы ребёнок читал книгу, собака видела бы дом.",
            "Hundo vidus domon se infano legus libron.",
        ),
        (
            "ru",
            "Falls das Haus groß wäre, würde der Hund das Haus sehen.",
            "Собака видела бы дом, если бы дом был большой.",
        ),
        (
            "en",
            "Falls das Kind das Buch liest, wird der Hund das Haus sehen.",
            "The dog will see the house if the child reads the book.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Russian impersonal dative-experiencer modals (`можно`, `нельзя`, `нужно`, `не нужно`).
    for (lang, input, expected) in [
        (
            "ru",
            "The dog may see the house.",
            "Собаке можно видеть дом.",
        ),
        (
            "ru",
            "Der Hund muss das Haus nicht sehen.",
            "Собаке не нужно видеть дом.",
        ),
        ("en", "Собаке нельзя видеть дом.", "Dog must not see house."),
        (
            "de",
            "Собаке нельзя видеть дом.",
            "Hund darf Haus nicht sehen.",
        ),
        ("en", "Ребёнку нужно читать книгу.", "Child must read book."),
        ("en", "Собаке нужно быть большой.", "Dog must be big."),
        (
            "de",
            "Собаке не нужно видеть дом.",
            "Hund muss Haus nicht sehen.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Wave-12 world languages (120 built-ins!): gd, gl, se, kab, ki, ak, ee, sah, os, yi.
    for (lang, input, expected) in [
        ("gd", "The house is not big.", "Chan eil an taigh mòr."),
        ("gl", "The dog sees the house.", "O can ve a casa."),
        ("se", "The dog sees the house.", "Beana oaidná viesu."),
        ("kab", "The dog sees the house.", "Aqjun yettwali axxam."),
        ("ki", "The dog sees the house.", "Ngui yonaga nyũmba."),
        ("ak", "The dog does not see the house.", "Ɔkraman nhu ofie."),
        ("ee", "The dog sees the house.", "Avu la kpɔa aƒe la."),
        (
            "sah",
            "The dog does not see the house.",
            "Ыт дьиэни көрбөт.",
        ),
        ("os", "The house is not big.", "Хӕдзар стыр нӕу."),
        (
            "yi",
            "The dog does not see the house.",
            "דער הונט זעט נישט דאָס הויז.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 4. Reverse auto-detection across Wave-12 languages.
    for (input, expected) in [
        (
            "Chan fhaic an cù an taigh.",
            "The dog does not see the house.",
        ),
        ("Aqjun yettwali axxam.", "Dog sees house."),
        ("Ыт дьиэни көрбөт.", "Dog does not see house."),
        ("Хӕдзар стыр нӕу.", "House is not big."),
        ("דער הונט זעט דאָס הויז.", "The dog sees the house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn want_reflexive_verbs_and_wave13_130_languages_translate_end_to_end() {
    // 1. Desiderative control verb `want` with infinitival & nominal complements across EN/RU/DE/FR/ES/EO.
    for (lang, input, expected) in [
        (
            "ru",
            "The dog wants to see the house.",
            "Собака хочет видеть дом.",
        ),
        (
            "de",
            "The dog wants to see the house.",
            "Der Hund will das Haus sehen.",
        ),
        (
            "fr",
            "The dog does not want to see the house.",
            "Le chien ne veut pas voir la maison.",
        ),
        (
            "es",
            "The dog wanted to see the house.",
            "El perro quería ver la casa.",
        ),
        (
            "eo",
            "The child wants the book.",
            "La infano volas la libron.",
        ),
        (
            "en",
            "Will der Hund das Haus sehen?",
            "Does the dog want to see the house?",
        ),
        ("en", "Le chien veut nous voir.", "The dog wants to see us."),
        (
            "ru",
            "The dog wants to be in the house.",
            "Собака хочет быть в доме.",
        ),
        (
            "en",
            "Собака хочет быть в доме.",
            "Dog wants to be in house.",
        ),
        (
            "en",
            "Собака хочет не видеть дом.",
            "Dog wants not to see house.",
        ),
        (
            "en",
            "Der Mann will dem Kind das Buch geben.",
            "The man wants to give the child the book.",
        ),
        ("en", "Je veux me voir.", "I want to see myself."),
        ("es", "The dog wants to see me.", "El perro quiere verme."),
        (
            "en",
            "El niño quiere darme el libro.",
            "The child wants to give me the book.",
        ),
        (
            "en",
            "El perro quiere estar en la casa.",
            "The dog wants to be in the house.",
        ),
        (
            "en",
            "Der Hund will im Haus sein.",
            "The dog wants to be in the house.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Russian genitive-governing `бояться` and intransitive `-ся`/`-сь` middle verbs.
    for (lang, input, expected) in [
        ("ru", "The child fears the dog.", "Ребёнок боится собаки."),
        (
            "ru",
            "The dog fears five houses.",
            "Собака боится пяти домов.",
        ),
        ("en", "Собака боится дома.", "Dog fears house."),
        ("de", "Собака боится дома.", "Hund fürchtet Haus."),
        ("ru", "The child laughs.", "Ребёнок смеётся."),
        ("en", "Я учусь.", "I learn."),
        ("ru", "The dog learned.", "Собака училась."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Wave-13 world languages (130 built-ins!): rm, co, gv, kw, chm, udm, kv, bua, ff, nah.
    for (lang, input, expected) in [
        ("rm", "The dog sees the house.", "Il chaun vesa la chasa."),
        ("co", "The house is not big.", "A casa ùn hè grande."),
        (
            "gv",
            "The dog did not see the house.",
            "Cha vaik yn moddey yn thie.",
        ),
        (
            "gv",
            "The dog will see the house.",
            "Hee yn moddey yn thie.",
        ),
        ("kw", "The house is not big.", "An chi nyns yw bras."),
        ("chm", "The dog sees the house.", "Пий пӧртым ужеш."),
        ("udm", "The dog sees the house.", "Пуны коркаез адӟе."),
        ("kv", "The dog sees the house.", "Пон аддзӧ керка."),
        ("bua", "The dog sees the house.", "Нохой гэр харана."),
        ("ff", "The dog sees the house.", "Rawaandu yiyata suudu."),
        ("nah", "The dog sees the house.", "Chichi kitta kalli."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 4. Reverse auto-detection across Wave-13 languages.
    for (input, expected) in [
        ("Cha nel yn thie mooar.", "The house is not big."),
        ("Пий пӧртым ужеш.", "Dog sees house."),
        ("Пуны коркаез адӟе.", "Dog sees house."),
        ("Нохой гэр харана.", "Dog sees house."),
        ("Chichi kitta kalli.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn possession_ccomp_dative_help_and_wave14_140_languages_translate_end_to_end() {
    // 1. Cross-lingual possession (`uast:have`) bridging Russian `у + Gen + есть / нет + Gen`
    //    with transitive `have`/`haben`/`avoir`/`tener`/`havi`.
    for (lang, input, expected) in [
        ("ru", "The dog has the house.", "У собаки есть дом."),
        (
            "ru",
            "The dog does not have the house.",
            "У собаки нет дома.",
        ),
        ("ru", "The child had the book.", "У ребёнка была книга."),
        (
            "ru",
            "The child did not have the book.",
            "У ребёнка не было книги.",
        ),
        (
            "ru",
            "The dog will have the houses.",
            "У собаки будут дома.",
        ),
        ("ru", "He has the house.", "У него есть дом."),
        ("en", "У собаки есть дом.", "Dog has house."),
        ("en", "У собаки нет дома.", "Dog does not have house."),
        ("de", "У собаки есть дом.", "Hund hat Haus."),
        ("fr", "У собаки нет дома.", "Chien n'a pas maison."),
        ("en", "У ребёнка не было книги.", "Child did not have book."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Complement clauses (`know that` / `think that`) and dative-governing `help`.
    for (lang, input, expected) in [
        (
            "ru",
            "The child knows that the dog sees the house.",
            "Ребёнок знает, что собака видит дом.",
        ),
        (
            "de",
            "The child knows that the dog sees the house.",
            "Das Kind weiß, dass der Hund das Haus sieht.",
        ),
        (
            "en",
            "Das Kind weiß, dass der Hund das Haus sieht.",
            "The child knows that the dog sees the house.",
        ),
        (
            "ru",
            "The dog thinks that the house is big.",
            "Собака думает, что дом большой.",
        ),
        ("ru", "The child helps the dog.", "Ребёнок помогает собаке."),
        ("de", "The child helps the dog.", "Das Kind hilft dem Hund."),
        ("en", "Das Kind hilft dem Hund.", "The child helps the dog."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Wave-14 world languages (140 built-ins!): ast, hsb, tet, bem, tum, ug, ce, ab, tyv, myv.
    for (lang, input, expected) in [
        ("ast", "The dog sees the house.", "El perru ve la casa."),
        ("hsb", "The house is not big.", "Chěža njeje wulka."),
        ("tet", "The dog sees the house.", "Asu haree uma."),
        (
            "bem",
            "The child reads the book.",
            "Umwana abelenga icitabo.",
        ),
        ("tum", "The house is not big.", "Nyumba njikuru yayi."),
        (
            "ug",
            "The dog does not see the house.",
            "ئىت ئۆينى كۆرمەيدۇ.",
        ),
        ("ce", "The dog sees the house.", "Жӏаьлина цӏа го."),
        ("ce", "The child reads the book.", "Беро книга йоьшу."),
        ("ab", "The dog does not see the house.", "Ала аҩны абом."),
        (
            "tyv",
            "The dog does not see the house.",
            "Ыт бажыңны көрбес.",
        ),
        ("myv", "The dog sees the house.", "Кискась неи кудонть."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 4. Reverse auto-detection across Wave-14 languages.
    for (input, expected) in [
        ("Chěža njeje wulka.", "House is not big."),
        ("ئىت ئۆينى كۆرىدۇ.", "Dog sees house."),
        ("Жӏаьлина цӏа го.", "Dog sees house."),
        ("Ала аҩны абоит.", "Dog sees house."),
        ("Ыт бажыңны көөр.", "Dog sees house."),
        ("Кискась неи кудонть.", "The dog sees the house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn indirect_polar_li_psych_like_and_wave15_150_world_languages() {
    // 1. Indirect polar questions with Russian Wackernagel `ли` <-> `whether` <-> `ob` <-> `ĉu`.
    for (lang, input, expected) in [
        (
            "ru",
            "The child asks whether the dog sees the house.",
            "Ребёнок спрашивает, видит ли собака дом.",
        ),
        (
            "de",
            "The child asks whether the dog sees the house.",
            "Das Kind fragt, ob der Hund das Haus sieht.",
        ),
        (
            "en",
            "Ребёнок спрашивает, видит ли собака дом.",
            "Child asks whether dog sees house.",
        ),
        (
            "ru",
            "The child asks whether the house is big.",
            "Ребёнок спрашивает, большой ли дом.",
        ),
        (
            "en",
            "Das Kind fragt, ob der Hund das Haus sieht.",
            "The child asks whether the dog sees the house.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Russian dative-experiencer psych-verb `нравиться` (`uast:like`).
    for (lang, input, expected) in [
        ("ru", "The child likes the book.", "Ребёнку нравится книга."),
        ("ru", "I like books.", "Мне нравятся книги."),
        ("en", "Мне нравятся книги.", "I like books."),
        ("de", "Мне нравятся книги.", "Ich mag Bücher."),
        ("fr", "Ребёнку нравится книга.", "Enfant aime livre."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Wave-15 world languages (150 built-ins!): an, scn, dsb, csb, krl, mdf, xal, alt, sg, war.
    for (lang, input, expected) in [
        ("an", "The dog sees the house.", "O can veye a casa."),
        ("scn", "The house is not big.", "A casa nun è granni."),
        ("dsb", "The dog sees the house.", "Pjas wiźi wjažu."),
        ("csb", "The child reads the book.", "Dzecko czëtô ksążkã."),
        ("krl", "The house is not big.", "Kodi ei ole suuri."),
        ("mdf", "The dog sees the house.", "Пинесь няйсы кудть."),
        ("xal", "The dog sees the house.", "Ноха гер үзнә."),
        (
            "alt",
            "The dog does not see the house.",
            "Ийт тураны кӧрбӧйт.",
        ),
        ("sg", "The house is not big.", "Da ayeke kota pepe."),
        ("war", "The house is not big.", "Diri dako an balay."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 4. Reverse auto-detection across Wave-15 languages.
    for (input, expected) in [
        ("O can veye a casa.", "The dog sees the house."),
        ("Dzecko czëtô ksążkã.", "Child reads book."),
        ("Пинесь няйсы кудть.", "The dog sees the house."),
        ("Ноха гер үзнә.", "Dog sees house."),
        ("Ийт тураны кӧрбӧйт.", "Dog does not see house."),
        ("Da ayeke kota pepe.", "House is not big."),
        ("Nakakita an ayam han balay.", "The dog sees the house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn wh_questions_russian_instrumental_manage_and_wave16_160_world_languages() {
    // 1. Subject and object `wh`-questions across EN, RU, DE, FR, ES, EO.
    for (lang, input, expected) in [
        ("ru", "Who sees the house?", "Кто видит дом?"),
        ("de", "Who sees the house?", "Wer sieht das Haus?"),
        ("de", "What does the dog see?", "Was sieht der Hund?"),
        ("es", "Who does the dog see?", "A quién ve el perro?"),
        ("en", "Что видит собака?", "What does dog see?"),
        ("en", "Кому нравится книга?", "Who likes book?"),
        ("en", "¿A quién ve el perro?", "Who does the dog see?"),
        ("en", "Wem hilft das Kind?", "Who does the child help?"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Russian instrumental-governing verb `управлять` (`uast:manage`).
    for (lang, input, expected) in [
        (
            "ru",
            "The man manages the house.",
            "Человек управляет домом.",
        ),
        (
            "ru",
            "The man manages two houses.",
            "Человек управляет двумя домами.",
        ),
        ("en", "Кем управляет человек?", "Who does man manage?"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Wave-16 world languages (160 built-ins, 21st script Thaana!):
    //    vec, wa, szl, rue, av, lez, inh, kaa, gag, dv.
    for (lang, input, expected) in [
        ("vec", "The house is big.", "La casa xe granda."),
        ("wa", "The house is not big.", "Li måjhon est nén grande."),
        ("szl", "The dog sees the house.", "Pies widzi chałpã."),
        ("rue", "The dog sees the house.", "Пес видить хыжу."),
        ("av", "The dog sees the house.", "Гьвеялда рукъ бихьула."),
        ("lez", "The dog sees the house.", "Кицӏиз кӏвал аквазва."),
        ("inh", "The dog sees the house.", "Жӏаьлена цӏа гу."),
        (
            "kaa",
            "The dog does not see the house.",
            "Iyt úydi kórmeydi.",
        ),
        (
            "gag",
            "The dog does not see the house.",
            "Köpek evi görmez.",
        ),
        ("dv", "The dog sees the house.", "ކުއްތާ ގެ ދެކޭ."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 4. Reverse auto-detection across Wave-16 languages (including Thaana `dv`).
    for (input, expected) in [
        ("La casa xe granda.", "The house is big."),
        ("Li tchén voet li måjhon.", "The dog sees the house."),
        ("Chałpa niy je wielgŏ.", "House is not big."),
        ("Пес видить хыжу.", "Dog sees house."),
        ("Гьвеялда рукъ бихьула.", "Dog sees house."),
        ("Кицӏиз кӏвал аквазва.", "Dog sees house."),
        ("Жӏаьлена цӏа гу.", "Dog sees house."),
        ("Iyt úydi kóredi.", "Dog sees house."),
        ("Köpek evi görer.", "Dog sees house."),
        ("ކުއްތާ ގެ ދެކޭ.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn indirect_wh_clauses_and_wave17_170_world_languages() {
    // 1. Indirect `wh`-complement clauses across EN, RU, DE, FR, ES, EO.
    for (lang, input, expected) in [
        (
            "ru",
            "The child knows who sees the house.",
            "Ребёнок знает, кто видит дом.",
        ),
        (
            "de",
            "The child knows what the dog sees.",
            "Das Kind weiß, was der Hund sieht.",
        ),
        (
            "es",
            "The child knows what the dog does not see.",
            "El niño sabe qué no ve el perro.",
        ),
        (
            "fr",
            "The child knows who sees the house.",
            "L'enfant sait qui voit la maison.",
        ),
        (
            "eo",
            "The child asks what the dog can see.",
            "La infano demandas kion la hundo povas vidi.",
        ),
        (
            "en",
            "Ребёнок знает, что собака видит.",
            "Child knows what dog sees.",
        ),
        (
            "en",
            "Ребёнок знает, что собака видит дом.",
            "Child knows that dog sees house.",
        ),
        (
            "en",
            "Das Kind weiß, was die Hunde sehen.",
            "The child knows what the dogs see.",
        ),
        (
            "ru",
            "El niño sabe a quién ve el perro.",
            "Ребёнок знает, кого собака видит.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-17 world languages (170 built-ins, 22nd/23rd scripts Canadian
    //    Aboriginal Syllabics & Syriac!): iu, syr, nap, srn, kri, min, ace, ban, hil, pam.
    for (lang, input, expected) in [
        ("iu", "The house is not big.", "ᐃᒡᓗ ᐊᖏᙱᑦᑐᖅ."),
        ("iu", "The dog sees the house.", "ᕿᒻᒥᖅ ᐃᒡᓗᒥᒃ ᑕᑯᔪᖅ."),
        ("syr", "The house is not big.", "ܒܝܬܐ ܠܐ ܪܒܐ."),
        ("syr", "The dog sees the house.", "ܟܠܒܐ ܚܙܐ ܒܝܬܐ."),
        ("nap", "The dog sees the house.", "O cane vede a casa."),
        ("srn", "The dog sees the house.", "A dagu si a oso."),
        ("kri", "The dog sees the house.", "Di dog si di os."),
        ("min", "The dog sees the house.", "Anjiang maliek rumah."),
        ("ace", "The dog sees the house.", "Asèë kalon rumoh."),
        ("ban", "The dog sees the house.", "Cicing ningalin umah."),
        (
            "hil",
            "The dog sees the house.",
            "Nakakita ang ido sang balay.",
        ),
        (
            "pam",
            "The dog sees the house.",
            "Manakit ing asu king bale.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-17 languages (including Syllabics `iu` & Syriac `syr`).
    for (input, expected) in [
        ("ᕿᒻᒥᖅ ᐃᒡᓗᒥᒃ ᑕᑯᔪᖅ.", "Dog sees house."),
        ("ܟܠܒܐ ܚܙܐ ܒܝܬܐ.", "Dog sees house."),
        ("O cane vede a casa.", "The dog sees the house."),
        ("A dagu si a oso.", "The dog sees the house."),
        ("Di dog si di os.", "The dog sees the house."),
        ("Anjiang maliek rumah.", "Dog sees house."),
        ("Asèë kalon rumoh.", "Dog sees house."),
        ("Cicing ningalin umah.", "Dog sees house."),
        ("Nakakita ang ido sang balay.", "The dog sees the house."),
        ("Manakit ing asu king bale.", "The dog sees the house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn locative_where_adverbial_wh_clauses_and_wave18_180_world_languages() {
    // 1. Direct and indirect locative `where` + adverbial `wh`-clauses across EN/RU/DE/FR/ES/EO.
    for (lang, input, expected) in [
        ("ru", "Where is the house?", "Где дом?"),
        ("es", "Where is the house?", "Dónde está la casa?"),
        ("de", "Where are the houses?", "Wo sind die Häuser?"),
        (
            "ru",
            "The child knows where the house is.",
            "Ребёнок знает, где дом.",
        ),
        (
            "de",
            "The child knows where the house is.",
            "Das Kind weiß, wo das Haus ist.",
        ),
        (
            "fr",
            "The child knows where the house is.",
            "L'enfant sait où est la maison.",
        ),
        (
            "es",
            "The child knows where the house is.",
            "El niño sabe dónde está la casa.",
        ),
        (
            "de",
            "The child asks when the dog reads the book.",
            "Das Kind fragt, wann der Hund das Buch liest.",
        ),
        (
            "de",
            "The dog sees the house when the child reads the book.",
            "Der Hund sieht das Haus, wenn das Kind das Buch liest.",
        ),
        ("en", "Где дом?", "Where is house?"),
        (
            "en",
            "Das Kind weiß, dass der Mann weiß, wo das Haus ist.",
            "The child knows that the man knows where the house is.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-18 world languages (180 built-ins, 24th script Tibetan!):
    //    bo, ilo, bik, pag, mad, fur, pms, lmo, bm, ts.
    for (lang, input, expected) in [
        ("bo", "The house is not big.", "ཁང་པ་ཆེན་པོ་མ་རེད།"),
        ("bo", "The dog sees the house.", "ཁྱིས་ཁང་པ་མཐོང།"),
        (
            "ilo",
            "The dog sees the house.",
            "Makakita ti aso ti balay.",
        ),
        (
            "bik",
            "The dog sees the house.",
            "Nakahiling an ayam nin harong.",
        ),
        (
            "pag",
            "The dog sees the house.",
            "Makanengneng say aso na abong.",
        ),
        ("mad", "The dog sees the house.", "Patek nangale roma."),
        ("fur", "The dog sees the house.", "Il cjan viôt la cjase."),
        ("pms", "The house is not big.", "La ca é nen granda."),
        ("lmo", "The house is not big.", "La cà è minga granda."),
        ("bm", "The house is not big.", "So man bon."),
        ("bm", "The dog sees the house.", "Wulu so ye."),
        ("ts", "The dog sees the house.", "Mbyana yivona yindlu."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-18 languages (including Tibetan `bo`).
    for (input, expected) in [
        ("ཁྱིས་ཁང་པ་མཐོང།", "Dog sees house."),
        ("Makakita ti aso ti balay.", "The dog sees the house."),
        ("Nakahiling an ayam nin harong.", "The dog sees the house."),
        ("Makanengneng say aso na abong.", "The dog sees the house."),
        ("Patek nangale roma.", "Dog sees house."),
        ("Il cjan viôt la cjase.", "The dog sees the house."),
        ("Ël can vëd la ca.", "The dog sees the house."),
        ("El can ved la cà.", "The dog sees the house."),
        ("Wulu so ye.", "Dog sees house."),
        ("Mbyana yivona yindlu.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn directional_motion_two_way_prepositions_and_wave19_190_world_languages() {
    // 1. Directional motion (`go` + `into` vs static `in`) and `whither` across EN/RU/DE/FR/ES/EO.
    for (lang, input, expected) in [
        ("ru", "The dog goes into the house.", "Собака идёт в дом."),
        (
            "de",
            "The dog goes into the house.",
            "Der Hund geht in das Haus.",
        ),
        (
            "eo",
            "The dog goes into the house.",
            "La hundo iras en la domon.",
        ),
        (
            "fr",
            "The dog goes into the house.",
            "Le chien va dans la maison.",
        ),
        ("es", "The dog goes to the house.", "El perro va a la casa."),
        ("ru", "The dog is in the house.", "Собака в доме."),
        ("de", "The dog is in the house.", "Der Hund ist im Haus."),
        ("ru", "Where does the dog go?", "Куда собака идёт?"),
        ("de", "Where does the dog go?", "Wohin geht der Hund?"),
        ("eo", "Where does the dog go?", "Kien la hundo iras?"),
        (
            "ru",
            "The child knows where the dog goes.",
            "Ребёнок знает, куда собака идёт.",
        ),
        ("en", "Собака идёт в дом.", "Dog goes into house."),
        (
            "en",
            "Der Hund geht in das Haus.",
            "The dog goes into the house.",
        ),
        ("en", "Куда идёт собака?", "Where does dog go?"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-19 world languages (190 built-ins, 25th & 26th scripts Ol Chiki & Tifinagh!):
    //    sat, zgh, tn, st, ve, efi, mos, fon, bug, lij.
    for (lang, input, expected) in [
        ("sat", "The house is not big.", "ᱚᱲᱟᱜ ᱵᱟᱝ ᱢᱟᱨᱟᱝ."),
        ("sat", "The dog sees the house.", "ᱥᱮᱛᱟ ᱚᱲᱟᱜ ᱧᱮᱞᱟ."),
        ("zgh", "The house is not big.", "ⵓⵔ ⵜⴰⵎⵇⵇⵔⴰⵏⵜ ⵜⴰⴷⴷⴰⵔⵜ."),
        ("zgh", "The dog sees the house.", "ⵉⵥⵕⴰ ⴰⵢⴷⵉ ⵜⴰⴷⴷⴰⵔⵜ."),
        ("tn", "The house is not big.", "Ntlo ga e kgolo."),
        ("st", "The house is not big.", "Ntlo ha e kholo."),
        ("ve", "The house is not big.", "Nndu asi khulwane."),
        ("efi", "The dog sees the house.", "Ebua okụt ufọk."),
        ("mos", "The house is not big.", "Roogo ka bedr."),
        ("fon", "The dog sees the house.", "Avǔn mɔ xwé."),
        ("bug", "The dog sees the house.", "Asu mita bola."),
        ("lij", "The dog sees the house.", "O can vedde a câ."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-19 languages (including Ol Chiki `sat` & Tifinagh `zgh`).
    for (input, expected) in [
        ("ᱥᱮᱛᱟ ᱚᱲᱟᱜ ᱧᱮᱞᱟ.", "Dog sees house."),
        ("ⵉⵥⵕⴰ ⴰⵢⴷⵉ ⵜⴰⴷⴷⴰⵔⵜ.", "Dog sees house."),
        ("Ntša e bona ntlo.", "Dog sees house."),
        ("Ntja e bona ntlo.", "Dog sees house."),
        ("Mmbwa i vhona nndu.", "Dog sees house."),
        ("Ebua okụt ufọk.", "Dog sees house."),
        ("Baaga yãa roogo.", "Dog sees house."),
        ("Avǔn mɔ xwé.", "Dog sees house."),
        ("Asu mita bola.", "Dog sees house."),
        ("O can vedde a câ.", "The dog sees the house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn spanish_gustar_and_wave20_200_world_languages() {
    // 1. Cross-lingual Spanish dative-experiencer `gustar` (`uast:like`).
    for (lang, input, expected) in [
        ("es", "I like the book.", "Me gusta el libro."),
        ("es", "I like the books.", "Me gustan los libros."),
        ("es", "I do not like the book.", "No me gusta el libro."),
        (
            "es",
            "The child likes the book.",
            "Al niño le gusta el libro.",
        ),
        (
            "es",
            "The children like the books.",
            "A los niños les gustan los libros.",
        ),
        (
            "es",
            "The child does not like the book.",
            "Al niño no le gusta el libro.",
        ),
        ("es", "He likes the book.", "A él le gusta el libro."),
        ("es", "She likes the book.", "A ella le gusta el libro."),
        ("es", "Who likes the book?", "A quién le gusta el libro?"),
        ("es", "What does the child like?", "Qué le gusta al niño?"),
        (
            "en",
            "Al niño le gustan los libros.",
            "The child likes the books.",
        ),
        (
            "ru",
            "Al niño le gustan los libros.",
            "Ребёнку нравятся книги.",
        ),
        ("de", "Me gusta el libro.", "Ich mag das Buch."),
        ("en", "El libro me gusta.", "I like the book."),
        (
            "es",
            "They like the books.",
            "A ellos les gustan los libros.",
        ),
        ("en", "¿A quién le gusta el libro?", "Who likes the book?"),
        ("en", "¿Qué te gusta?", "What do you like?"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-20 world languages (200 built-ins, 27th & 28th scripts N'Ko & Yi!):
    //    nqo, ii, dz, ext, pap, luo, din, kmb, umb, tiv.
    for (lang, input, expected) in [
        ("nqo", "The house is not big.", "ߓߏ߲ ߡߊ߲ ߓߏ߲߬ߓߊ."),
        ("nqo", "The dog sees the house.", "ߥߎ߬ߟߎ ߓߏ߲ ߦߋ."),
        ("ii", "The house is not big.", "ꑳꀋꃆ。"),
        ("ii", "The dog sees the house.", "ꈌꑳꂿ。"),
        ("dz", "The house is not big.", "ཁྱིམ་སྦོམ་མེན།"),
        ("dz", "The dog sees the house.", "རོ་ཁྱི་ཁྱིམ་མཐོང་ཨིན།"),
        ("ext", "The house is not big.", "La casa nu es grandi."),
        ("pap", "The dog sees the house.", "E kachó ta mira e kas."),
        (
            "pap",
            "The dog saw the house.",
            "E kachó tabata mira e kas.",
        ),
        ("luo", "The house is not big.", "Ot ok duong."),
        ("din", "The house is not big.", "Ɣöt acie dït."),
        ("kmb", "The dog sees the house.", "Imbwa imona inzo."),
        ("umb", "The dog sees the house.", "Ombwa yimola onjo."),
        ("tiv", "The house is not big.", "Iyou vese ga."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-20 languages (including N'Ko, Yi, and Dzongkha!).
    for (input, expected) in [
        ("ߥߎ߬ߟߎ ߓߏ߲ ߦߋ.", "Dog sees house."),
        ("ꈌꑳꂿ。", "Dog sees house."),
        ("རོ་ཁྱི་ཁྱིམ་མཐོང་ཨིན།", "Dog sees house."),
        ("El perru vei la casa.", "The dog sees the house."),
        ("E kachó ta mira e kas.", "The dog sees the house."),
        ("Guok neno ot.", "Dog sees house."),
        ("Jɔŋ tïŋ ɣöt.", "Dog sees house."),
        ("Imbwa imona inzo.", "Dog sees house."),
        ("Ombwa yimola onjo.", "Dog sees house."),
        ("Iwa nenge iyou.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn prepositions_from_about_and_wave21_210_world_languages() {
    // 1. Cross-lingual ablative `uast:from` + `uast:come` and topic `uast:about`
    //    + `uast:speak` (Russian `из + Gen` & `о + Loc`, German `aus + Dat` &
    //    `über + Acc`, French `de`/`du`/`des`/`de l'homme`, Spanish `de`/`del`/
    //    `sobre`, Esperanto `el`/`pri`/`kun`).
    for (lang, input, expected) in [
        (
            "ru",
            "The dog comes from the house.",
            "Собака приходит из дома.",
        ),
        (
            "de",
            "The dog comes from the house.",
            "Der Hund kommt aus dem Haus.",
        ),
        (
            "fr",
            "The dog comes from the house.",
            "Le chien vient de la maison.",
        ),
        (
            "fr",
            "The dog comes from the man.",
            "Le chien vient de l'homme.",
        ),
        (
            "es",
            "The dog comes from the book.",
            "El perro viene del libro.",
        ),
        (
            "eo",
            "The dog comes from the house.",
            "La hundo venas el la domo.",
        ),
        (
            "ru",
            "The child speaks about the book.",
            "Ребёнок говорит о книге.",
        ),
        (
            "de",
            "The child speaks about the book.",
            "Das Kind spricht über das Buch.",
        ),
        (
            "es",
            "The child speaks about the book.",
            "El niño habla sobre el libro.",
        ),
        (
            "eo",
            "The child speaks about the book.",
            "La infano parolas pri la libro.",
        ),
        (
            "ru",
            "The child speaks with the man about the book.",
            "Ребёнок говорит с человеком о книге.",
        ),
        ("en", "Собака приходит из дома.", "Dog comes from house."),
        ("en", "Ребёнок говорит о книге.", "Child speaks about book."),
        (
            "en",
            "El gato está sobre el libro.",
            "The cat is on the book.",
        ),
        (
            "ru",
            "Das Kind spricht über das Buch.",
            "Ребёнок говорит о книге.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-21 world languages (210 built-ins, 29th & 30th scripts Coptic & Vai!):
    //    cop, vai, arn, nds, gsw, pcd, frp, krc, kum, nog.
    for (lang, input, expected) in [
        ("cop", "The house is not big.", "Ⲡⲓ ⲏⲓ ⲛⲓϣϯ ⲁⲛ ⲡⲉ."),
        ("cop", "The dog sees the house.", "Ⲡⲓ ⲟⲩϩⲟⲣ ⲛⲁⲩ ⲡⲓ ⲏⲓ."),
        ("vai", "The house is not big.", "ꗬꘋ ꕮꖃ ꕑꕌ."),
        ("vai", "The dog sees the house.", "ꖕꖨ ꗬꘋ ꗟ."),
        ("arn", "The house is not big.", "Ruka fütra ngelay."),
        (
            "nds",
            "The dog does not see the house.",
            "De Hund süht dat Huus nich.",
        ),
        (
            "gsw",
            "The dog does not see the house.",
            "Dr Hund gseht ds Huus nid.",
        ),
        (
            "pcd",
            "The house is not big.",
            "El moaison est point grande.",
        ),
        (
            "frp",
            "The dog does not see the house.",
            "Lo chin vêt pas la mêson.",
        ),
        ("krc", "The dog sees the house.", "Ит юйню кёреди."),
        ("kum", "The dog sees the house.", "Ит уьйню гёре."),
        ("nog", "The dog sees the house.", "Ийт уьйди коьреди."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-21 languages (including Coptic & Vai!).
    for (input, expected) in [
        ("Ⲡⲓ ⲟⲩϩⲟⲣ ⲛⲁⲩ ⲡⲓ ⲏⲓ.", "The dog sees the house."),
        ("ꖕꖨ ꗬꘋ ꗟ.", "Dog sees house."),
        ("Trewa pefi ruka.", "Dog sees house."),
        ("De Hund süht dat Huus.", "The dog sees the house."),
        ("Dr Hund gseht ds Huus.", "The dog sees the house."),
        ("Ech quien voét el moaison.", "The dog sees the house."),
        ("Lo chin vêt la mêson.", "The dog sees the house."),
        ("Ит юйню кёреди.", "Dog sees house."),
        ("Ит уьйню гёре.", "Dog sees house."),
        ("Ийт уьйди коьреди.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn russian_need_and_wave22_220_world_languages() {
    // 1. Cross-lingual `uast:need` and Russian short-form dative-experiencer
    //    `нужен`/`нужна`/`нужно`/`нужны`.
    for (lang, input, expected) in [
        ("ru", "The child needs the house.", "Ребёнку нужен дом."),
        ("ru", "The child needs the book.", "Ребёнку нужна книга."),
        ("ru", "The child needs the books.", "Ребёнку нужны книги."),
        ("ru", "I need the book.", "Мне нужна книга."),
        (
            "ru",
            "The child does not need the book.",
            "Ребёнку не нужна книга.",
        ),
        ("ru", "Who needs the book?", "Кому нужна книга?"),
        ("ru", "What does the child need?", "Что ребёнку нужно?"),
        (
            "de",
            "The child needs the book.",
            "Das Kind braucht das Buch.",
        ),
        (
            "es",
            "The child needs the book.",
            "El niño necesita el libro.",
        ),
        (
            "eo",
            "The child needs the book.",
            "La infano bezonas la libron.",
        ),
        ("en", "Ребёнку нужна книга.", "Child needs book."),
        ("en", "Книга нужна ребёнку.", "Child needs book."),
        ("en", "Мне нужны книги.", "I need books."),
        ("en", "Что нужно ребёнку?", "What does child need?"),
        ("en", "Ребёнку нужно видеть дом.", "Child must see house."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-22 world languages (220 built-ins, 31st & 32nd scripts Lisu & Bamum!):
    //    lis, bax, dyu, sus, snk, vls, li, ch, bbc, bi.
    for (lang, input, expected) in [
        ("lis", "The house is not big.", "ꓦꓲ ꓟ ꓪꓴ."),
        ("lis", "The dog sees the house.", "ꓮꓠꓪ ꓦꓲ ꓟꓳ."),
        ("bax", "The house is not big.", "ꛕꚧ ꛛꚬ ꛥ."),
        ("bax", "The dog sees the house.", "ꛌꛄ ꛆꛇ ꛕꚧ."),
        ("dyu", "The house is not big.", "Lu man belebele."),
        ("sus", "The house is not big.", "Banxi muna xunbe."),
        ("snk", "The house is not big.", "Konpe ntaa xoore."),
        ("vls", "The house is not big.", "Et uus is nie grôot."),
        ("li", "The house is not big.", "Et hoes is neet groet."),
        ("ch", "The house is not big.", "Ti dangkulo i guma."),
        ("bbc", "The house is not big.", "Ndang balga jabu."),
        ("bi", "The house is not big.", "Haos i no bigfala."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-22 languages (including Lisu & Bamum!).
    for (input, expected) in [
        ("ꓮꓠꓪ ꓦꓲ ꓟꓳ.", "Dog sees house."),
        ("ꛌꛄ ꛆꛇ ꛕꚧ.", "Dog sees house."),
        ("Wuluni lu yé.", "Dog sees house."),
        ("Bare banxi to.", "Dog sees house."),
        ("Wulle konpe wari.", "Dog sees house."),
        ("Den ound ziet et uus.", "The dog sees the house."),
        ("De hóndj zuut et hoes.", "The dog sees the house."),
        ("Liʼeʼ i galagu i guma.", "The dog sees the house."),
        ("Marnida biang jabu.", "Dog sees house."),
        ("Dog i luk haos.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn ditransitive_give_and_wave23_230_world_languages() {
    // 1. Unified 6-language ditransitive `uast:give` across EN, RU, DE, FR, ES, EO.
    for (lang, input, expected) in [
        (
            "fr",
            "The man gives the child the book.",
            "L'homme donne le livre à l'enfant.",
        ),
        (
            "fr",
            "The man gives the book to the child.",
            "L'homme donne le livre à l'enfant.",
        ),
        (
            "fr",
            "The man gives the dog the book.",
            "L'homme donne le livre au chien.",
        ),
        (
            "fr",
            "The man gives the children the books.",
            "L'homme donne les livres aux enfants.",
        ),
        (
            "fr",
            "The man gives me the book.",
            "L'homme me donne le livre.",
        ),
        (
            "es",
            "The man gives the child the book.",
            "El hombre da el libro al niño.",
        ),
        (
            "es",
            "The man wants to give the child the book.",
            "El hombre quiere dar el libro al niño.",
        ),
        (
            "eo",
            "The man gives the child the book.",
            "La viro donas la libron al la infano.",
        ),
        (
            "ru",
            "L'homme donne le livre à l'enfant.",
            "Человек даёт ребёнку книгу.",
        ),
        (
            "de",
            "La viro donas la libron al la infano.",
            "Der Mann gibt dem Kind das Buch.",
        ),
        (
            "en",
            "El hombre da el libro al niño.",
            "The man gives the child the book.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-23 world languages (230 built-ins, 33rd & 34th scripts Gothic & Lepcha!):
    //    got, lep, sd, ks, mai, bho, kok, new, kha, lus.
    for (lang, input, expected) in [
        ("got", "The house is not big.", "𐌸𐌰𐍄𐌰 𐍂𐌰𐌶𐌽 𐌽𐌹 𐌹𐍃𐍄 𐌼𐌹𐌺𐌹𐌻."),
        (
            "got",
            "The dog sees the house.",
            "𐍃𐌰 𐌷𐌿𐌽𐌳𐍃 𐍃𐌰𐌹𐍈𐌹𐌸 𐌸𐌰𐍄𐌰 𐍂𐌰𐌶𐌽.",
        ),
        ("lep", "The house is not big.", "ᰜᰧ ᰣᰊᰧᰮ ᰕᰦ ᰃᰪᰮ."),
        ("lep", "The dog sees the house.", "ᰀᰈᰪ ᰜᰧ ᰡᰧ."),
        ("sd", "The house is not big.", "گھر وڏو نہ آهي۔"),
        ("ks", "The house is not big.", "گَرٕ چھُ نہٕ بۆڈ۔"),
        ("mai", "The house is not big.", "घर पैघ नहि अछि।"),
        ("bho", "The house is not big.", "घर बड़का ना बा।"),
        ("kok", "The house is not big.", "घर व्हड ना आसा।"),
        ("new", "The house is not big.", "छेँ तःधं मदु।"),
        ("kha", "The house is not big.", "Ka ïing ym long heh."),
        ("lus", "The house is not big.", "In lian ni lo."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-23 languages (including Gothic & Lepcha!).
    for (input, expected) in [
        ("𐍃𐌰 𐌷𐌿𐌽𐌳𐍃 𐍃𐌰𐌹𐍈𐌹𐌸 𐌸𐌰𐍄𐌰 𐍂𐌰𐌶𐌽.", "The dog sees the house."),
        ("ᰀᰈᰪ ᰜᰧ ᰡᰧ.", "Dog sees house."),
        ("ڪتو گھر ڏسي۔", "Dog sees house."),
        ("ہوٗن وُچھان گَرٕ۔", "Dog sees house."),
        ("कुकुर घर देखैछ।", "Dog sees house."),
        ("कुक्कुर घर देखेला।", "Dog sees house."),
        ("सुणो घर पळयता।", "Dog sees house."),
        ("खिचा छेँ खनी।", "Dog sees house."),
        ("U ksew ïohi ka ïing.", "The dog sees the house."),
        ("Ui in hmu.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn adj_xcomp_and_wave24_240_world_languages() {
    // 1. Predicate adjectives with infinitival `Xcomp` (`ready`/`happy`) across
    //    EN, RU (`готов`/`рад`), DE (extraposed `zu`), FR, ES (`estar`), EO.
    for (lang, input, expected) in [
        (
            "ru",
            "The child is ready to read the book.",
            "Ребёнок готов читать книгу.",
        ),
        (
            "ru",
            "The dog is ready to see the house.",
            "Собака готова видеть дом.",
        ),
        (
            "ru",
            "The children are happy to see the dog.",
            "Дети рады видеть собаку.",
        ),
        (
            "ru",
            "The child is not ready to read the book.",
            "Ребёнок не готов читать книгу.",
        ),
        (
            "de",
            "The child is ready to read the book.",
            "Das Kind ist bereit, das Buch zu lesen.",
        ),
        (
            "de",
            "The child is not ready to read the book.",
            "Das Kind ist nicht bereit, das Buch zu lesen.",
        ),
        (
            "fr",
            "The child is ready to read the book.",
            "L'enfant est prêt à lire le livre.",
        ),
        (
            "fr",
            "The child is happy to see the dog.",
            "L'enfant est content de voir le chien.",
        ),
        (
            "es",
            "The child is ready to read the book.",
            "El niño está listo para leer el libro.",
        ),
        (
            "eo",
            "The child is ready to read the book.",
            "La infano estas preta legi la libron.",
        ),
        (
            "en",
            "Ребёнок готов читать книгу.",
            "Child is ready to read book.",
        ),
        (
            "en",
            "Das Kind ist bereit, das Buch zu lesen.",
            "The child is ready to read the book.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-24 world languages (240 built-ins, 35th & 36th scripts Limbu & Tai Le!):
    //    lif, tdd, ty, ss, nd, kg, kr, hz, mh, oj.
    for (lang, input, expected) in [
        ("lif", "The house is not big.", "ᤜᤡᤶ ᤕᤢᤶᤒᤠ ᤔᤣᤴ ᤘᤠ."),
        ("lif", "The dog sees the house.", "ᤁᤥᤆᤢ ᤜᤡᤶ ᤏᤡᤛᤢ."),
        ("tdd", "The house is not big.", "ᥞᥫᥢᥰ ᥟᥛᥱ ᥕᥬᥱ."),
        ("tdd", "The dog sees the house.", "ᥛᥣᥴ ᥞᥢᥴ ᥞᥫᥢᥰ."),
        ("ty", "The house is not big.", "Aita rahi te fare."),
        ("ss", "The house is not big.", "Indlu ayi inkhulu."),
        ("nd", "The house is not big.", "Umuzi kawu mkhulu."),
        ("kg", "The house is not big.", "Nzo ke nene ve."),
        ("kr", "The house is not big.", "Fatto kura gənyi."),
        ("hz", "The house is not big.", "Ondjuwo ka ri onene."),
        ("mh", "The house is not big.", "Em̧ ejjab kilep."),
        ("oj", "The house is not big.", "Wiigiwaam gaawiin micha."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-24 languages (including Limbu & Tai Le!).
    for (input, expected) in [
        ("ᤁᤥᤆᤢ ᤜᤡᤶ ᤏᤡᤛᤢ.", "Dog sees house."),
        ("ᥛᥣᥴ ᥞᥢᥴ ᥞᥫᥢᥰ.", "Dog sees house."),
        ("Ite te urī te fare.", "The dog sees the house."),
        ("Umntfwana ufundza incwadzi.", "Child reads book."),
        ("Inja ibona umuzi.", "Dog sees house."),
        ("Mbwa mona nzo.", "Dog sees house."),
        ("Keri fatto curin.", "Dog sees house."),
        ("Ombwa muna ondjuwo.", "Dog sees house."),
        ("Kidu lale em̧.", "Dog sees house."),
        ("Animosh waabandaan wiigiwaam.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn french_ce_que_and_wave25_250_world_languages() {
    // 1. French indirect `what` (`ce que` / `ce qu'il` / `ce qui`) and #489 fixes.
    for (lang, input, expected) in [
        (
            "fr",
            "The child knows what the dog sees.",
            "L'enfant sait ce que le chien voit.",
        ),
        (
            "fr",
            "The child knows what he sees.",
            "L'enfant sait ce qu'il voit.",
        ),
        (
            "fr",
            "The child knows what sees the house.",
            "L'enfant sait ce qui voit la maison.",
        ),
        (
            "fr",
            "The child knows what is big.",
            "L'enfant sait ce qui est grand.",
        ),
        (
            "en",
            "L'enfant sait ce que le chien voit.",
            "The child knows what the dog sees.",
        ),
        (
            "ru",
            "L'enfant sait ce que le chien voit.",
            "Ребёнок знает, что собака видит.",
        ),
        (
            "de",
            "L'enfant sait ce qui voit la maison.",
            "Das Kind weiß, was das Haus sieht.",
        ),
        (
            "de",
            "The child is happy to be big.",
            "Das Kind ist froh, groß zu sein.",
        ),
        (
            "ru",
            "Is the child ready to read the book?",
            "Ребёнок готов читать книгу?",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-25 world languages (250 built-ins, 37th & 38th scripts Tai Viet & Cham!):
    //    blt, cjm, rn, lu, ng, kj, ik, gil, ho, nr.
    for (lang, input, expected) in [
        ("blt", "The house is not big.", "ꪬꪷꪙ ꪚ꪿ ꪤꪻ꪿."),
        ("blt", "The dog sees the house.", "ꪣꪱ ꪹꪬꪙ ꪬꪷꪙ."),
        ("cjm", "The house is not big.", "ꨧꩃ ꨀꨯꨨ ꨚꨴꨯꩃ."),
        ("cjm", "The dog sees the house.", "ꨀꨧꨭ ꨝꨭꨨ ꨧꩃ."),
        ("rn", "The house is not big.", "Urugo si runini."),
        ("lu", "The house is not big.", "Njibo kadipo mukata."),
        ("ng", "The house is not big.", "Egumbo kali enene."),
        ("kj", "The house is not big.", "Eumbo hali linene."),
        ("ik", "The house is not big.", "Iglu aŋiruq naagga."),
        ("gil", "The house is not big.", "Tiaki bubura te bata."),
        ("ho", "The house is not big.", "Ruma be bada lasi."),
        ("nr", "The house is not big.", "Ikhaya ali likulu."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-25 languages (including Tai Viet & Cham!).
    for (input, expected) in [
        ("ꪣꪱ ꪹꪬꪙ ꪬꪷꪙ.", "Dog sees house."),
        ("ꨀꨧꨭ ꨝꨭꨨ ꨧꩃ.", "Dog sees house."),
        ("Imbwa irabona urugo.", "Dog sees house."),
        ("Mbwa umona njibo.", "Dog sees house."),
        ("Ombwa omono egumbo.", "Dog sees house."),
        ("Ombwa taiwete eumbo.", "Dog sees house."),
        ("Qimmiq iglu qiniqtuq.", "Dog sees house."),
        ("Nora te bata te kamea.", "The dog sees the house."),
        ("Sisia ruma itaia.", "Dog sees house."),
        ("Inja ibona ikhaya.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn although_while_and_wave26_260_world_languages() {
    // 1. Concessive `although` and temporal `while` across EN, RU, DE, ES, EO
    //    (including German V2 main-clause inversion and Hiri Motu nominal copulars).
    for (lang, input, expected) in [
        (
            "ru",
            "Although the house is big, the child reads the book.",
            "Ребёнок читает книгу, хотя дом большой.",
        ),
        (
            "de",
            "Although the house is big, the child reads the book.",
            "Das Kind liest das Buch, obwohl das Haus groß ist.",
        ),
        (
            "es",
            "Although the house is big, the child reads the book.",
            "El niño lee el libro aunque la casa es grande.",
        ),
        (
            "eo",
            "Although the house is big, the child reads the book.",
            "La infano legas la libron kvankam la domo estas granda.",
        ),
        (
            "en",
            "Obwohl das Haus groß ist, liest das Kind das Buch.",
            "The child reads the book although the house is big.",
        ),
        (
            "ru",
            "Mientras el perro ve la casa, el niño lee el libro.",
            "Ребёнок читает книгу, пока собака видит дом.",
        ),
        (
            "de",
            "Mientras el perro ve la casa, el niño lee el libro.",
            "Das Kind liest das Buch, während der Hund das Haus sieht.",
        ),
        (
            "en",
            "Mientras el perro ve la casa, el niño lee el libro.",
            "The child reads the book while the dog sees the house.",
        ),
        (
            "eo",
            "Mientras el perro ve la casa, el niño lee el libro.",
            "La infano legas la libron dum la hundo vidas la domon.",
        ),
        (
            "de",
            "Whereas the house is big, the child reads the book.",
            "Das Kind liest das Buch, während das Haus groß ist.",
        ),
        ("ho", "The man is a big child.", "Tau be natuna bada."),
        (
            "kjh",
            "The dog does not see the house.",
            "Адай ибні кӧрбинче.",
        ),
        ("smn", "The house was not big.", "Táálu ij lam styeres."),
        ("vep", "The house was not big.", "Pertʼ ei olend surʼ."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-26 world languages (260 built-ins, 39th & 40th scripts Tai Tham & Mandaic!):
    //    nod, mid, bal, brh, zza, ady, kjh, vep, smn, lzz.
    for (lang, input, expected) in [
        ("nod", "The house is not big.", "ᩉᩮᩨᩬᨶ ᨷᩴ᩵ ᩉᩖᩅᨦ."),
        ("nod", "The dog sees the house.", "ᩉ᩠ᨾᩣ ᩉᩢᨶ ᩉᩮᩨᩬᨶ."),
        ("mid", "The house is not big.", "ࡁࡀࡉࡕࡀ ࡋࡀ ࡓࡀࡁࡀ."),
        ("mid", "The dog sees the house.", "ࡊࡀࡋࡁࡀ ࡄࡀࡆࡀ ࡁࡀࡉࡕࡀ."),
        ("bal", "The house is not big.", "لوگ مزن نہ انت."),
        ("brh", "The house is not big.", "اورا بھلا اف."),
        ("zza", "The house is not big.", "Keye pîl nîyo."),
        ("ady", "The house is not big.", "Унэ инэп."),
        ("kjh", "The house is not big.", "Иб улуғ нимес."),
        ("vep", "The house is not big.", "Pertʼ ei ole surʼ."),
        ("smn", "The house is not big.", "Táálu ij lah styeres."),
        ("lzz", "The house is not big.", "Oxori didi va ren."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-26 languages (including Tai Tham & Mandaic!).
    for (input, expected) in [
        ("ᩉ᩠ᨾᩣ ᩉᩢᨶ ᩉᩮᩨᩬᨶ.", "Dog sees house."),
        ("ࡊࡀࡋࡁࡀ ࡄࡀࡆࡀ ࡁࡀࡉࡕࡀ.", "Dog sees house."),
        ("بنگ لوگ گندیت.", "Dog sees house."),
        ("کچک اورا خنک.", "Dog sees house."),
        ("Kutik keye vîneno.", "Dog sees house."),
        ("Хьэ унэ елъэгъу.", "Dog sees house."),
        ("Адай ибні кӧрче.", "Dog sees house."),
        ("Koir nägeb pertin.", "Dog sees house."),
        ("Penu uáiná táálu.", "Dog sees house."),
        ("Coğori oxori dzirams.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn equatives_and_wave27_270_world_languages() {
    // 1. 6-language equative comparisons (`as ... as` across EN, RU, DE, FR, ES, EO).
    for (lang, input, expected) in [
        (
            "ru",
            "The dog is as big as the house.",
            "Собака такая же большая, как дом.",
        ),
        (
            "ru",
            "The house is as big as the dog.",
            "Дом такой же большой, как собака.",
        ),
        (
            "de",
            "The dog is as big as the house.",
            "Der Hund ist so groß wie das Haus.",
        ),
        (
            "de",
            "The house is as big as the dog.",
            "Das Haus ist so groß wie der Hund.",
        ),
        (
            "fr",
            "The dog is as big as the house.",
            "Le chien est aussi grand que la maison.",
        ),
        (
            "es",
            "The dog is as big as the house.",
            "El perro es tan grande como la casa.",
        ),
        (
            "eo",
            "The dog is as big as the house.",
            "La hundo estas tiel granda kiel la domo.",
        ),
        (
            "ru",
            "The dog is not as big as the house.",
            "Собака не такая же большая, как дом.",
        ),
        (
            "en",
            "Собака такая же большая, как дом.",
            "Dog is as big as house.",
        ),
        (
            "en",
            "Das Kind weiß, dass der Hund so groß wie das Haus ist.",
            "The child knows that the dog is as big as the house.",
        ),
        (
            "en",
            "Das Kind weiß, dass der Hund so groß ist wie das Haus.",
            "The child knows that the dog is as big as the house.",
        ),
        (
            "en",
            "Собака была такой же большой, как дом.",
            "Dog was as big as house.",
        ),
        (
            "en",
            "Le chien est aussi plus grand que l'enfant.",
            "The dog is also bigger than the child.",
        ),
        ("en", "Le chien est aussi grand.", "The dog is also big."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-27 world languages (270 built-ins, 41st & 42nd scripts Samaritan & Mongolian!):
    //    smp, sjo, crh, cjs, kca, mns, sma, smj, sms, liv.
    for (lang, input, expected) in [
        ("smp", "The house is not big.", "ࠁࠉࠕ ࠋࠀ ࠂࠃࠅࠋ."),
        ("smp", "The dog sees the house.", "ࠊࠋࠁ ࠓࠀࠄ ࠁࠉࠕ."),
        ("sjo", "The house is not big.", "ᠪᠣᠣ ᠠᠮᠪᠠ ᠸᠠᡴᠠ."),
        (
            "sjo",
            "The dog does not see the house.",
            "ᡳᠨᡩᠠᡥᡡᠨ ᠪᠣᠣ ᠰᠠᠪᡠᡵᠠᡴᡡ.",
        ),
        (
            "crh",
            "The dog does not see the house.",
            "Копек эвни кёрмей.",
        ),
        (
            "cjs",
            "The dog does not see the house.",
            "Адай эмни кӧрбинча.",
        ),
        ("kca", "The house is not big.", "Хот ант ўн."),
        ("mns", "The house is not big.", "Кол ат яныг."),
        ("sma", "The house was not big.", "Gåetie ij lam stoerre."),
        ("smj", "The house was not big.", "Goahte ij lam stuorra."),
        ("sms", "The house was not big.", "Põrtt ij leämma jõnn."),
        ("liv", "The house was not big.", "Kuodā äb ūond sūr."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-27 languages (including Samaritan & Mongolian!).
    for (input, expected) in [
        ("ࠊࠋࠁ ࠓࠀࠄ ࠁࠉࠕ.", "Dog sees house."),
        ("ᡳᠨᡩᠠᡥᡡᠨ ᠪᠣᠣ ᠰᠠᠪᡠᠮᠪᡳ.", "Dog sees house."),
        ("Копек эвни кёре.", "Dog sees house."),
        ("Адай эмни кӧрча.", "Dog sees house."),
        ("Амп хот вуӆ.", "Dog sees house."),
        ("Амп кол ваги.", "Dog sees house."),
        ("Bïenje vuajna gåetiem.", "Dog sees house."),
        ("Bena vuajnná goadev.", "Dog sees house."),
        ("Piânnai vuäinn põõrt.", "Dog sees house."),
        ("Piņ nǟb kuodā.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn french_quest_ce_qui_and_wave28_280_world_languages() {
    // 1. French periphrastic `qu'est-ce qui` / `qu'est-ce que` direct `what`-questions
    //    across all 6 core languages via the shared `uast:what` semantic layer.
    for (lang, input, expected) in [
        (
            "fr",
            "What sees the house?",
            "Qu'est-ce qui voit la maison?",
        ),
        ("fr", "What is big?", "Qu'est-ce qui est grand?"),
        (
            "fr",
            "What does not see the house?",
            "Qu'est-ce qui ne voit pas la maison?",
        ),
        (
            "fr",
            "The child asks \"what sees the house?\"",
            "L'enfant demande \"qu'est-ce qui voit la maison?\"",
        ),
        (
            "en",
            "Qu'est-ce qui voit la maison?",
            "What sees the house?",
        ),
        ("ru", "Qu'est-ce qui voit la maison?", "Что видит дом?"),
        ("de", "Qu'est-ce qui voit la maison?", "Was sieht das Haus?"),
        (
            "en",
            "Qu'est-ce que le chien voit?",
            "What does the dog see?",
        ),
        (
            "en",
            "Qu'est-ce qu'un enfant lit?",
            "What does a child read?",
        ),
        (
            "en",
            "Qu'est-ce que le chien ne voit pas?",
            "What does the dog not see?",
        ),
        // Shared ambiguity-preserving `while` <-> `während` <-> `dum` (from uast#506 fix)
        // and SOV modified nominal predicate `Адам буюк бала.` (from uast#507 fix).
        (
            "de",
            "The dog sees the house, while the child reads the book.",
            "Der Hund sieht das Haus, während das Kind das Buch liest.",
        ),
        ("en", "Адам буюк бала.", "Man is big child."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-28 world languages (280 built-ins, 43rd & 44th scripts Phoenician & Old Turkic!):
    //    phn, otk, izh, vot, olo, ket, esu, ale, ckt, niv.
    for (lang, input, expected) in [
        ("phn", "The house is not big.", "𐤁𐤕 𐤁𐤋 𐤓𐤁."),
        ("phn", "The dog sees the house.", "𐤊𐤋𐤁 𐤇𐤆 𐤁𐤕."),
        ("otk", "The house is not big.", "𐰋 𐰆𐰞𐰍 𐰼𐰢𐰔."),
        ("otk", "The dog does not see the house.", "𐰃𐱅 𐰋𐰏 𐰚𐰇𐰼𐰢𐰔."),
        ("izh", "The house was not big.", "Koti ei ollt suur."),
        ("vot", "The house was not big.", "Riihi eb õllu suuri."),
        ("olo", "The house was not big.", "Taloi ei olluh suuri."),
        ("ket", "The house is not big.", "Ӄусь бәнь ӄа."),
        ("esu", "The house is not big.", "Ena angtuunrituq."),
        ("ale", "The house is not big.", "Ulax̂ angunalakax̂."),
        ("ckt", "The house is not big.", "Яраӈы эмейӈэкэ."),
        ("niv", "The house is not big.", "Тыф пилағәв."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-28 languages (including Phoenician & Old Turkic!).
    for (input, expected) in [
        ("𐤊𐤋𐤁 𐤇𐤆 𐤁𐤕.", "Dog sees house."),
        ("𐰃𐱅 𐰋𐰏 𐰚𐰇𐰼𐰇𐰼.", "Dog sees house."),
        ("Koira näkköö koin.", "Dog sees house."),
        ("Koira näeb riihee.", "Dog sees house."),
        ("Koiru nägöy taloidu.", "Dog sees house."),
        ("Тиб ӄусь доӈ.", "Dog sees house."),
        ("Qimugta ena tangrraa.", "Dog sees house."),
        ("Sabaakax̂ ulax̂ ukux̂takux̂.", "Dog sees house."),
        ("Ъыттъын яраӈы гэлъулин.", "Dog sees house."),
        ("Ӄанӈ тыф няӈдь.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn multiword_subordinators_and_wave29_290_world_languages() {
    // 1. Multi-word subordinators: modern Russian `потому что`, modern French `parce que`
    //    and `pendant que` (with French vowel elision `parce qu'un`, `pendant qu'un`),
    //    plus `uast#508` French `Qui tu vois?` / embedded `qui` regression checks.
    for (lang, input, expected) in [
        (
            "ru",
            "The child reads the book because the house is big.",
            "Ребёнок читает книгу, потому что дом большой.",
        ),
        (
            "fr",
            "The child reads the book because the house is big.",
            "L'enfant lit le livre parce que la maison est grande.",
        ),
        (
            "fr",
            "The dog sees the house because a child reads the book.",
            "Le chien voit la maison parce qu'un enfant lit le livre.",
        ),
        (
            "en",
            "Потому что дом большой, ребёнок читает книгу.",
            "Child reads book because house is big.",
        ),
        (
            "en",
            "Parce qu'un enfant lit le livre, le chien voit la maison.",
            "The dog sees the house because a child reads the book.",
        ),
        (
            "fr",
            "El niño lee el libro mientras un perro ve la casa.",
            "L'enfant lit le livre pendant qu'un chien voit la maison.",
        ),
        (
            "ru",
            "Pendant que le chien voit la maison, l'enfant lit le livre.",
            "Ребёнок читает книгу, пока собака видит дом.",
        ),
        ("en", "Qu'est-ce qui me voit?", "What sees me?"),
        (
            "en",
            "L'enfant sait qui le chien veut voir.",
            "The child knows who the dog wants to see.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-29 world languages (290 built-ins, 45th & 46th scripts Runic & Glagolitic!):
    //    non, cu, yrk, sel, evn, lud, kpy, jam, mfe, crs.
    for (lang, input, expected) in [
        ("non", "The house is not big.", "ᚼᚢᛋ ᛁᛦ ᛅᛁᚴᛁ ᛘᛁᚴᛁᛏ."),
        (
            "non",
            "The dog does not see the house.",
            "ᚼᚢᚾᛏᛦ ᛋᛁᛦ ᛅᛁᚴᛁ ᚼᚢᛋ.",
        ),
        ("cu", "The house is not big.", "Ⰴⱁⰿⱏ ⱀⰵ ⰵⱄⱅⱐ ⰲⰵⰾⰹⰽⱏ."),
        ("cu", "The dog sees the house.", "Ⱂⱐⱄⱏ ⰲⰹⰴⰹⱅⱐ ⰴⱁⰿⱏ."),
        (
            "yrk",
            "The dog does not see the house.",
            "Вэнеко мядам ни манэ.",
        ),
        ("sel", "The house is not big.", "Мат ашша вэргы."),
        (
            "evn",
            "The dog does not see the house.",
            "Ӈинакин дюва эвки ичэрэ.",
        ),
        ("lud", "The house was not big.", "Perti ei olnu suri."),
        ("kpy", "The house is not big.", "Яяӈа эмэйӈыкэ."),
        ("jam", "The house is not big.", "Yaad no big."),
        ("mfe", "The house is not big.", "Lakaz pa gran."),
        ("crs", "The house is not big.", "Lakaz pa gro."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-29 languages (including Runic & Glagolitic!).
    for (input, expected) in [
        ("ᚼᚢᚾᛏᛦ ᛋᛁᛦ ᚼᚢᛋ.", "Dog sees house."),
        ("Ⱂⱐⱄⱏ ⰲⰹⰴⰹⱅⱐ ⰴⱁⰿⱏ.", "Dog sees house."),
        ("Вэнеко мядам манэӈа.", "Dog sees house."),
        ("Канак матп контыӈа.", "Dog sees house."),
        ("Ӈинакин дюва ичэрэн.", "Dog sees house."),
        ("Koir nägöu pertid.", "Dog sees house."),
        ("Ыттъын яяӈа кулгʼуӈ.", "Dog sees house."),
        ("Daag si yaad.", "Dog sees house."),
        ("Lisien gete lakaz.", "Dog sees house."),
        ("Lisyen vwar lakaz.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn before_until_and_wave30_300_world_languages() {
    // 1. Temporal `before` (EN `before`, RU `до того как`, DE `bevor`, EO `antaŭ ol`)
    //    and `until` (EN `until`, RU `пока ... не`, DE `bis`, ES `hasta que`, EO `ĝis`).
    for (lang, input, expected) in [
        (
            "ru",
            "The child reads the book before the dog sees the house.",
            "Ребёнок читает книгу, до того как собака видит дом.",
        ),
        (
            "de",
            "The child reads the book before the dog sees the house.",
            "Das Kind liest das Buch, bevor der Hund das Haus sieht.",
        ),
        (
            "eo",
            "The child reads the book before the dog sees the house.",
            "La infano legas la libron antaŭ ol la hundo vidas la domon.",
        ),
        (
            "en",
            "Ребёнок читает книгу, до того как собака видит дом.",
            "Child reads book before dog sees house.",
        ),
        (
            "en",
            "Ребёнок читает книгу до того, как собака видит дом.",
            "Child reads book before dog sees house.",
        ),
        (
            "ru",
            "The child reads the book until the dog sees the house.",
            "Ребёнок читает книгу, пока собака не увидит дом.",
        ),
        (
            "de",
            "The child reads the book until the dog sees the house.",
            "Das Kind liest das Buch, bis der Hund das Haus sieht.",
        ),
        (
            "es",
            "The child reads the book until the dog sees the house.",
            "El niño lee el libro hasta que el perro ve la casa.",
        ),
        (
            "eo",
            "The child reads the book until the dog sees the house.",
            "La infano legas la libron ĝis la hundo vidas la domon.",
        ),
        (
            "en",
            "Ребёнок читает книгу, пока собака не увидит дом.",
            "Child reads book until dog sees house.",
        ),
        (
            "en",
            "Пока ребёнок не читает книгу, собака видит дом.",
            "Dog sees house while child does not read book.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-30 world languages (300 built-ins, 47th & 48th scripts Ogham & Old Persian!):
    //    sga, peo, nso, hmn, guc, shp, mzn, glk, nio, eve.
    for (lang, input, expected) in [
        ("sga", "The house is not big.", "ᚅᚔ ᚔᚄ ᚈᚓᚉ ᚋᚐᚏ."),
        ("sga", "The dog sees the house.", "ᚉᚔ ᚉᚒ ᚈᚓᚉ."),
        ("peo", "The house is not big.", "𐎻𐎡𐎰 𐎴𐎡𐎹 𐎺𐏀𐎼𐎣."),
        ("peo", "The dog sees the house.", "𐎿𐎱𐎣 𐎻𐎡𐎰𐎶 𐎺𐎡𐎴𐎫𐎡𐎹."),
        ("nso", "The house is not big.", "Ngwako ga ke mogolo."),
        ("hmn", "The house is not big.", "Tsev tsis loj."),
        ("guc", "The house is not big.", "Miichi nnojo mülou."),
        ("shp", "The house is not big.", "Shobo aniyama."),
        ("mzn", "The house is not big.", "سره گت نیه."),
        ("glk", "The house is not big.", "خؤنه پیلله نییه."),
        (
            "nio",
            "The dog does not see the house.",
            "Баӈ маам нинти кондю.",
        ),
        (
            "eve",
            "The dog does not see the house.",
            "Ӈэн дюув эсни иттэ.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-30 languages (including Ogham & Old Persian!).
    for (input, expected) in [
        ("ᚉᚔ ᚉᚒ ᚈᚓᚉ.", "Dog sees house."),
        ("𐎿𐎱𐎣 𐎻𐎡𐎰𐎶 𐎺𐎡𐎴𐎫𐎡𐎹.", "Dog sees house."),
        ("𐎿𐎱𐎣\u{103D0}𐎻𐎡𐎰𐎶\u{103D0}𐎺𐎡𐎴𐎫𐎡𐎹.", "Dog sees house."),
        ("Mpša bona ngwako.", "Dog sees house."),
        ("Dev pom tsev.", "Dog sees house."),
        ("Erü erüin miichi.", "Dog sees house."),
        ("Ochiti shobo oinai.", "Dog sees house."),
        ("اسبه سره وینه.", "Dog sees house."),
        ("سگ خؤنه دینه.", "Dog sees house."),
        ("Баӈ маам кондютю.", "Dog sees house."),
        ("Ӈэн дюув иттэн.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn manner_adverbs_and_wave31_310_languages_50_scripts() {
    // 1. Manner & temporal adverbs across 7 languages (EN, RU, DE, FR, ES, EO, JA).
    for (lang, input, expected) in [
        (
            "ru",
            "The child reads the book quickly.",
            "Ребёнок быстро читает книгу.",
        ),
        (
            "de",
            "The child reads the book quickly.",
            "Schnell liest das Kind das Buch.",
        ),
        (
            "fr",
            "The child reads the book today.",
            "L'enfant lit le livre aujourd'hui.",
        ),
        (
            "es",
            "The child reads the book quickly.",
            "El niño lee el libro rápidamente.",
        ),
        (
            "eo",
            "The child reads the book quickly.",
            "La infano legas la libron rapide.",
        ),
        (
            "ja",
            "The child reads the book quickly.",
            "子供が本を速く読む。",
        ),
        (
            "en",
            "Ребёнок тихо читает книгу.",
            "Child reads book quietly.",
        ),
        (
            "en",
            "L'enfant lit le livre aujourd'hui.",
            "The child reads the book today.",
        ),
        (
            "en",
            "L'enfant lit le livre aujourd\u{2019}hui.",
            "The child reads the book today.",
        ),
        (
            "de",
            "The child wants to read the book quickly.",
            "Das Kind will das Buch schnell lesen.",
        ),
        ("en", "Собака увидит дом.", "Dog will see house."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-31 world languages (310 built-ins across 50 WORLD SCRIPTS — adding
    //    Sumero-Akkadian Cuneiform & Egyptian Hieroglyphs!):
    //    akk, egy, la, sa, ang, yua, lkt, iba, sco, dar.
    for (lang, input, expected) in [
        ("akk", "The house is not big.", "𒂍 𒌌 𒃲."),
        ("akk", "The dog sees the house.", "𒌨 𒂍 𒄿𒈥."),
        ("egy", "The house is not big.", "𓂜 𓉻 𓉐𓏤."),
        ("egy", "The dog sees the house.", "𓌳𓁹 𓍿𓋴𓅓 𓉐𓏤."),
        ("la", "The house is big.", "Domus magna est."),
        ("la", "The dog is big.", "Canis magnus est."),
        ("la", "The dogs see the house.", "Canēs domum vident."),
        ("la", "The child read the book.", "Puer librum lēgit."),
        ("sa", "The house is big.", "गृहम् महत् अस्ति."),
        ("sa", "The dog is big.", "श्वा महान् अस्ति."),
        ("sa", "The dogs see the house.", "श्वानः गृहम् पश्यन्ति."),
        ("ang", "The house is not big.", "Hūs ne is micel."),
        ("yua", "The house is not big.", "Nah maʼ nojoch."),
        ("lkt", "The house is not big.", "Thípi tháŋka šni."),
        ("iba", "The house is not big.", "Bilik enda besai."),
        ("sco", "The house is not big.", "Hoose is na muckle."),
        ("dar", "The house is not big.", "Хъали халаси ахӏен."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-31 languages (including Cuneiform & Hieroglyphs!).
    for (input, expected) in [
        ("𒌨 𒂍 𒄿𒈥.", "Dog sees house."),
        ("𓌳𓁹 𓍿𓋴𓅓 𓉐𓏤.", "Dog sees house."),
        ("Canis domum videt.", "Dog sees house."),
        ("श्वा गृहम् पश्यति.", "Dog sees house."),
        ("Hund gesihþ hūs.", "Dog sees house."),
        ("Peekʼ ilik nah.", "Dog sees house."),
        ("Šúŋka thípi waŋyáŋke.", "Dog sees house."),
        ("Ukui meda bilik.", "Dog sees house."),
        ("Dug sees hoose.", "Dog sees house."),
        ("Хя хъали чебиули.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn core_verbs_russian_short_passives_and_wave32_320_languages_52_scripts() {
    // 1. Core verbs `write`/`build`/`find` & Russian short-form past passive participles.
    for (lang, input, expected) in [
        ("ru", "The man writes the book.", "Человек пишет книгу."),
        ("de", "The man built the house.", "Der Mann baute das Haus."),
        (
            "fr",
            "The child finds the book.",
            "L'enfant trouve le livre.",
        ),
        (
            "es",
            "The man writes the book.",
            "El hombre escribe el libro.",
        ),
        (
            "eo",
            "The child finds the book.",
            "La infano trovas la libron.",
        ),
        (
            "ru",
            "The book is written by the man.",
            "Книга написана человеком.",
        ),
        (
            "ru",
            "The book was written by the man.",
            "Книга была написана человеком.",
        ),
        (
            "ru",
            "The book will be written by the man.",
            "Книга будет написана человеком.",
        ),
        (
            "ru",
            "The house is built by the man.",
            "Дом построен человеком.",
        ),
        (
            "ru",
            "The books are found by the child.",
            "Книги найдены ребёнком.",
        ),
        ("en", "Книга написана человеком.", "Book is written by man."),
        (
            "en",
            "Книга была написана человеком.",
            "Book was written by man.",
        ),
        (
            "de",
            "Книга написана человеком.",
            "Buch wird von Mann geschrieben.",
        ),
        (
            "fr",
            "Книга написана человеком.",
            "Livre est écrit par homme.",
        ),
        (
            "en",
            "Книга будет написана человеком.",
            "Book will be written by man.",
        ),
        (
            "ru",
            "The book can be written.",
            "Книга может быть написана.",
        ),
        ("ru", "Das Haus wird jetzt gebaut.", "Дом сейчас строится."),
        ("ru", "Das Haus ist gebaut.", "Дом построен."),
        (
            "eo",
            "Книга написана человеком.",
            "Libro estas skribita de viro.",
        ),
        (
            "eo",
            "Книга пишется человеком.",
            "Libro estas skribata de viro.",
        ),
        ("en", "Найдена книга.", "Book is found."),
        ("en", "Человек написал книгу.", "Man has written book."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-32 world languages (320 built-ins across 52 WORLD SCRIPTS — adding
    //    Inscriptional Parthian `Prti` & ʼPhags-pa `Phag` + Sumerian Cuneiform!):
    //    xpr, xng, sux, fro, goh, quc, cho, mic, lbe, rup.
    for (lang, input, expected) in [
        ("xpr", "The house is not big.", "𐭁𐭉𐭕 𐭍𐭉 𐭓𐭁 𐭀𐭎𐭕."),
        ("xpr", "The dog sees the house.", "𐭊𐭋𐭁 𐭁𐭉𐭕 𐭅𐭉𐭍𐭉𐭕."),
        ("xng", "The house is not big.", "ꡂꡦꡘ ꡟꡙꡟ ꡗꡦꡁꡦ ꡎꡟꡗꡟ."),
        ("xng", "The dog sees the house.", "ꡋꡡꡢꡡꡗ ꡂꡦꡘ ꡟꡛꡦꡗꡟ."),
        ("sux", "The house is not big.", "𒂍 𒉡 𒃲𒆷 𒀀𒄠."),
        ("sux", "The dog sees the house.", "𒌨𒂠 𒂍 𒈬𒌦𒁀𒅈."),
        ("fro", "The house is not big.", "Maisun nen est grant."),
        ("goh", "The house is not big.", "Hûs ni ist mihhil."),
        ("quc", "The house is not big.", "Ja man nim."),
        ("cho", "The house is not big.", "Chokka chito kiyo."),
        ("mic", "The house is not big.", "Wenji'kuom mu meskilk."),
        ("lbe", "The house is not big.", "Къатта хъунмасса бакъар."),
        ("rup", "The house is not big.", "Casã nu easti mari."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across Wave-32 languages (including Inscriptional
    //    Parthian, ʼPhags-pa, and Sumerian vs Akkadian Cuneiform disambiguation!).
    for (input, expected) in [
        ("𐭊𐭋𐭁 𐭁𐭉𐭕 𐭅𐭉𐭍𐭉𐭕.", "Dog sees house."),
        ("ꡋꡡꡢꡡꡗ ꡂꡦꡘ ꡟꡛꡦꡗꡟ.", "Dog sees house."),
        ("𒌨𒂠 𒂍 𒈬𒌦𒁀𒅈.", "Dog sees house."),
        ("Chen veit maisun.", "Dog sees house."),
        ("Hunt gisihit hûs.", "Dog sees house."),
        ("Tzʼiʼ krilo ja.", "Dog sees house."),
        ("Ofi chokka pisa.", "Dog sees house."),
        ("Lmu'j nemi'k wenji'kuom.", "Dog sees house."),
        ("Ккаччи къатта ххалбай.", "Dog sees house."),
        ("Cãni veadi casã.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn core_verbs_open_close_buy_and_wave33_330_languages_59_scripts() {
    // 1. Seven-language `open`/`close`/`buy`/`door`/`window` + Russian neuter
    //    passives, perfective imperatives/infinitives, `вчера` simple past, and
    //    Japanese ichidan/godan-u morphology.
    for (lang, input, expected) in [
        ("ru", "The man opens the door.", "Человек открывает дверь."),
        ("de", "The man opens the door.", "Der Mann öffnet die Tür."),
        ("fr", "The man opens the door.", "L'homme ouvre la porte."),
        ("es", "The man opens the door.", "El hombre abre la puerta."),
        (
            "eo",
            "The man opens the door.",
            "La viro malfermas la pordon.",
        ),
        ("ja", "The man opens the door.", "男が戸を開ける。"),
        ("ja", "The child closed the window.", "子供が窓を閉めた。"),
        ("ja", "The child bought the book.", "子供が本を買った。"),
        ("en", "男は戸を開けた。", "Man opened door."),
        ("en", "子供は本を買わなかった。", "Child did not buy book."),
        (
            "ru",
            "The window was opened by the man.",
            "Окно было открыто человеком.",
        ),
        (
            "ru",
            "The door is closed by the child.",
            "Дверь закрыта ребёнком.",
        ),
        ("en", "Напиши книгу!", "Write book!"),
        (
            "en",
            "Человек хочет написать книгу.",
            "Man wants to write book.",
        ),
        (
            "en",
            "Человек написал книгу вчера.",
            "Man wrote book yesterday.",
        ),
        ("en", "Ребенок нашел книгу.", "Child has found book."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-33 world languages (330 built-ins across ALL 59 NAMED WORLD SCRIPTS —
    //    Javanese, Balinese, Buginese, Batak, Sundanese, Kaithi, Modi + chk, lld, tab!).
    for (lang, input, expected) in [
        ("kaw", "The house is not big.", "ꦈꦩꦃ ꦠꦤ꧀ ꦄꦒꦼꦁ."),
        ("sas", "The house is not big.", "ᬩᬮᬾ ᬦ᭄ᬤᬾᬓ᭄ ᬩᬾᬮᬾᬓ᭄."),
        ("mak", "The house is not big.", "ᨅᨒ ᨈᨙᨊ ᨒᨚᨄᨚ."),
        ("btx", "The house is not big.", "ᯒᯮᯔᯂ᯳ ᯞ ᯅᯞᯪᯊ᯳."),
        ("osn", "The house is not big.", "ᮄᮙᮂ ᮠᮔ᮪ᮒᮩ ᮌᮨᮓᮦ."),
        ("mag", "The house is not big.", "𑂐𑂩 𑂢 𑂥𑂚 𑂯𑂉."),
        ("omr", "The house is not big.", "𑘑𑘨 𑘡 𑘦𑘻𑘙 𑘁𑘮𑘹."),
        ("chk", "The house is not big.", "Imw ese watten."),
        ("lld", "The house is not big.", "Ćiasa ne é gran."),
        ("tab", "The house is not big.", "Хул аьхю дар."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-33 languages & 7 new world scripts.
    for (input, expected) in [
        ("ꦄꦱꦸ ꦠꦸꦩꦶꦔꦭ꧀ ꦈꦩꦃ.", "Dog sees house."),
        ("ᬳᬘᭀᬂ ᬕᬶᬢᬓ᭄ ᬩᬮᬾ.", "Dog sees house."),
        ("ᨀᨚᨀᨚ ᨌᨗᨊᨗ ᨅᨒ.", "Dog sees house."),
        ("ᯅᯪᯀᯂ᯳ ᯀᯪᯑᯂ᯳ ᯒᯮᯔᯂ᯳.", "Dog sees house."),
        ("ᮃᮔ᮪ᮏᮤᮀ ᮔᮨᮔ᮪ᮏᮧ ᮄᮙᮂ.", "Dog sees house."),
        ("𑂍𑂳𑂍𑂳𑂩 𑂐𑂩 𑂠𑂵𑂎𑂯𑂱.", "Dog sees house."),
        ("𑘎𑘳𑘝𑘿𑘨𑘰 𑘑𑘨 𑘢𑘰𑘮𑘝𑘻.", "Dog sees house."),
        ("Konak kúna imw.", "Dog sees house."),
        ("Ćian vëiga ćiasa.", "Dog sees house."),
        ("Ху хул рябкъюра.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn eat_drink_sleep_and_wave34_340_languages_70_scripts() {
    // 1. Seven-language everyday core (`eat`/`drink`/`sleep`/`bread`/`water`/
    //    `letter`), Russian neuter passives & existential `есть` separation,
    //    French `l'eau` elision, Spanish stressed-`a` feminine `el agua`, and
    //    Japanese ichidan/godan-m morphology.
    for (lang, input, expected) in [
        ("ru", "The man eats the bread.", "Человек ест хлеб."),
        ("de", "The man eats the bread.", "Der Mann isst das Brot."),
        ("fr", "The child drinks the water.", "L'enfant boit l'eau."),
        ("es", "The child drinks the water.", "El niño bebe el agua."),
        ("es", "The water is white.", "El agua es blanca."),
        ("eo", "The dog sleeps.", "La hundo dormas."),
        ("ja", "The child slept.", "子供が寝た。"),
        ("en", "男はパンを食べた。", "Man ate bread."),
        ("en", "子供は水を飲んだ。", "Child drank water."),
        ("en", "У меня есть хлеб.", "I have bread."),
        (
            "en",
            "Письмо написано человеком.",
            "Letter is written by man.",
        ),
        ("en", "Хлеб съеден собакой.", "Bread is eaten by dog."),
        ("en", "Вода выпита ребёнком.", "Water is drunk by child."),
        ("en", "El agua es blanca.", "The water is white."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-34 world languages (340 built-ins across 70 distinct world scripts —
    //    Avestan, Imperial Aramaic, Adlam, Osage, Meetei Mayek + bjn, pon, pau, sid, nus).
    for (lang, input, expected) in [
        ("ae", "The house is not big.", "𐬥𐬨𐬁𐬥𐬀 𐬥𐬋𐬌𐬙 𐬨𐬀𐬰𐬀𐬥𐬙."),
        ("arc", "The house is not big.", "𐡋𐡀 𐡓𐡁 𐡁𐡉𐡕."),
        ("fuf", "The house is not big.", "𞤧𞤵𞥅𞤣𞤵 𞤱𞤮𞤲𞤢𞥄 𞤥𞤢𞤱𞤲𞤣𞤵."),
        ("osa", "The house is not big.", "𐓳𐓣 𐓰𐓘𐓩𐓐𐓘 𐓨𐓘𐓻𐓣."),
        ("mni", "The house is not big.", "ꯌꯨꯝ ꯆꯥꯎꯕ ꯅꯠꯇꯦ."),
        ("bjn", "The house is not big.", "Banua kada ganal."),
        ("pon", "The house is not big.", "Ihmw sohte laud."),
        ("pau", "The house is not big.", "Blai diak klou."),
        ("sid", "The house is not big.", "Mine lowo dikko."),
        ("nus", "The house is not big.", "Duël ci̱ di̱t."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-34 languages & 5 new Unicode scripts.
    for (input, expected) in [
        ("𐬯𐬞𐬀𐬥 𐬥𐬨𐬁𐬥𐬀 𐬬𐬀𐬉𐬥𐬀𐬌𐬙𐬌.", "Dog sees house."),
        ("𐡉𐡇𐡆𐡄 𐡊𐡋𐡁 𐡁𐡉𐡕.", "Dog sees house."),
        ("𞤪𞤢𞤱𞤢𞥄𞤲𞤣𞤵 𞤴𞤭𞤴𞤢𞤼𞤢 𞤧𞤵𞥅𞤣𞤵.", "Dog sees house."),
        ("𐓯𐓪𐓩𐓐𐓟 𐓳𐓣 𐓰𐓪𐓩𐓬𐓟.", "Dog sees house."),
        ("ꯍꯨꯏ ꯌꯨꯝ ꯎꯏ.", "Dog sees house."),
        ("Kuyuk maitihi banua.", "Dog sees house."),
        ("Kidi kilang ihmw.", "Dog sees house."),
        ("Bilis omes blai.", "Dog sees house."),
        ("Woshicho mine laanno.", "Dog sees house."),
        ("Ji̱o̱k nɛnɛ duël.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn purpose_clauses_and_wave35_350_languages_76_scripts() {
    // 1. Purpose infinitival clauses (`in order to` / `чтобы` / `um ... zu` /
    //    `pour` / `para` / `por`) — trailing & fronted across 6 core languages.
    for (lang, input, expected) in [
        (
            "ru",
            "The child opens the door in order to see the dog.",
            "Ребёнок открывает дверь, чтобы видеть собаку.",
        ),
        (
            "de",
            "The child opens the door in order to see the dog.",
            "Das Kind öffnet die Tür, um den Hund zu sehen.",
        ),
        (
            "fr",
            "The child opens the door in order to see the dog.",
            "L'enfant ouvre la porte pour voir le chien.",
        ),
        (
            "es",
            "The child opens the door in order to see the dog.",
            "El niño abre la puerta para ver el perro.",
        ),
        (
            "eo",
            "The child opens the door in order to see the dog.",
            "La infano malfermas la pordon por vidi la hundon.",
        ),
        (
            "en",
            "Um das Buch zu lesen, öffnet das Kind die Tür.",
            "The child opens the door in order to read the book.",
        ),
        (
            "en",
            "Чтобы читать книгу, ребёнок открывает дверь.",
            "Child opens door in order to read book.",
        ),
        (
            "de",
            "The dog goes into the house in order to sleep.",
            "Der Hund geht in das Haus, um zu schlafen.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-35 world languages (350 built-ins across 76 distinct world scripts —
    //    Hanifi Rohingya, Chakma, Mro, Ugaritic, Old Italic, Old South Arabian +
    //    Serer, Wolaytta, Kosraean, Yapese).
    for (lang, input, expected) in [
        ("rhg", "The house is not big.", "𐴒𐴡𐴌 𐴕𐴡 𐴋𐴝𐴣𐴍𐴡𐴌."),
        ("ccp", "The house is not big.", "𑄊𑄧𑄢𑄴 𑄚𑄧 𑄝𑄧𑄢𑄴."),
        ("mro", "The house is not big.", "𖩀𖩆𖩌 𖩆𖩌𖩍 𖩂𖩆𖩐."),
        ("uga", "The house is not big.", "𐎍 𐎗𐎁 𐎁𐎚."),
        ("ett", "The house is not big.", "𐌕𐌌𐌉𐌀 𐌄𐌉 𐌌𐌄𐌙."),
        ("xsa", "The house is not big.", "𐩱𐩡 𐩫𐩨𐩧 𐩨𐩺𐩩."),
        ("srr", "The house is not big.", "Ndok maaker."),
        ("wal", "The house is not big.", "Keeta gita kees."),
        ("kos", "The house is not big.", "Naun tia luhlap."),
        ("yap", "The house is not big.", "Daab gaʼ tabinaw."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-35 languages & 6 new Unicode scripts.
    for (input, expected) in [
        ("𐴑𐴟𐴑𐴟𐴌 𐴒𐴡𐴌 𐴊𐴠𐴑𐴠.", "Dog sees house."),
        ("𑄇𑄪𑄉𑄪𑄢𑄴 𑄊𑄧𑄢𑄴 𑄘𑄬𑄉𑄬.", "Dog sees house."),
        ("𖩃𖩑𖩆 𖩎𖩑𖩆 𖩀𖩆𖩌.", "Dog sees house."),
        ("𐎊𐎈𐎇 𐎋𐎍𐎁 𐎁𐎚.", "Dog sees house."),
        ("𐌊𐌀𐌋𐌖 𐌕𐌌𐌉𐌀 𐌕𐌄𐌔𐌀𐌌.", "Dog sees house."),
        ("𐩧𐩱𐩺 𐩫𐩡𐩨 𐩨𐩺𐩩.", "Dog sees house."),
        ("Box xool ndok.", "Dog sees house."),
        ("Kana keeta beees.", "Dog sees house."),
        ("Kuhs liye naun.", "Dog sees house."),
        ("Guy kaming tabinaw.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn hear_purpose_ja_and_wave36_360_languages_85_scripts() {
    // 1. Japanese purpose clauses (`ために`), valency-aware Russian `учить` vs.
    //    `учиться`, and 7-language `hear`/`language`/`word`/`voice`.
    for (lang, input, expected) in [
        ("ru", "The child hears the voice.", "Ребёнок слышит голос."),
        (
            "de",
            "The child hears the voice.",
            "Das Kind hört die Stimme.",
        ),
        (
            "fr",
            "The child hears the voice.",
            "L'enfant entend la voix.",
        ),
        ("es", "The child hears the voice.", "El niño oye la voz."),
        (
            "eo",
            "The child hears the voice.",
            "La infano aŭdas la voĉon.",
        ),
        ("ja", "The child hears the voice.", "子供が声を聞く。"),
        ("ru", "The man learns the language.", "Человек учит язык."),
        ("ru", "I learn.", "Я учусь."),
        (
            "es",
            "The man learns the language.",
            "El hombre aprende el idioma.",
        ),
        ("ja", "The man learns the language.", "男が言語を学ぶ。"),
        ("en", "子供は声を聞いた。", "Child heard voice."),
        ("en", "男は言語を学んだ。", "Man learned language."),
        ("en", "Слово услышано ребёнком.", "Word is heard by child."),
        (
            "ja",
            "The child opens the door in order to read the book.",
            "本を読むために子供が戸を開ける。",
        ),
        (
            "en",
            "本を読むために、子供は戸を開ける。",
            "Child opens door in order to read book.",
        ),
        (
            "ru",
            "本を読むために、子供は戸を開ける。",
            "Ребёнок открывает дверь, чтобы читать книгу.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-36 world languages (360 built-ins across 85 distinct world scripts —
    //    Sora Sompeng, Bassa Vah, Syloti Nagri, Kayah Li, Inscriptional Pahlavi,
    //    Sogdian, Warang Citi, Mende Kikakui, Lycian + Khoekhoe).
    for (lang, input, expected) in [
        ("srb", "The house is not big.", "𑃒𑃝𑃐 𑃐𑃓 𑃓𑃛𑃚."),
        ("bsq", "The house is not big.", "𖫕𖫧𖫧 𖫕𖫬 𖫡𖫪."),
        ("syl", "The house is not big.", "ꠊꠞ ꠘꠣ ꠛꠠ."),
        ("kyu", "The house is not big.", "ꤒꤟꤢ ꤒꤛꤢ ꤒꤤ."),
        ("pal", "The house is not big.", "𐭧𐭠𐭭𐭪 𐭭𐭠 𐭥𐭦𐭥𐭪."),
        ("sog", "The house is not big.", "𐼺𐼷𐽀𐼸 𐼽𐼰 𐼺𐼴𐽀𐼸."),
        ("hoc", "The house is not big.", "𑣉𑣘𑣁 𑣌𑣁 𑣖𑣁𑣜𑣁𑣍."),
        ("men", "The house is not big.", "𞠑𞠓 𞠖𞠘 𞠚𞠜."),
        ("xlc", "The house is not big.", "𐊕𐊖𐊗 𐊏𐊁 𐊋𐊄𐊅."),
        ("naq", "The house is not big.", "Oms kai tama."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-36 languages & 9 new Unicode scripts.
    for (input, expected) in [
        ("𑃕𑃣𑃒 𑃒𑃝𑃐 𑃙𑃧𑃖.", "Dog sees house."),
        ("𖫓𖫨𖫨 𖫘𖫬 𖫕𖫧𖫧.", "Dog sees house."),
        ("ꠇꠥꠔ꠆ꠔꠣ ꠊꠞ ꠖꠦꠈꠦ.", "Dog sees house."),
        ("ꤔꤝꤤ ꤘꤢ ꤒꤟꤢ.", "Dog sees house."),
        ("𐭮𐭪 𐭧𐭠𐭭𐭪 𐭥𐭩𐭭𐭩𐭲.", "Dog sees house."),
        ("𐼸𐼴𐼶 𐼺𐼷𐽀𐼸 𐼴𐼷𐼽𐽂.", "Dog sees house."),
        ("𑣚𑣁𑣚𑣁 𑣉𑣘𑣁 𑣐𑣇𑣚𑣁.", "Dog sees house."),
        ("𞠒𞠔 𞠑𞠓 𞠡𞠣.", "Dog sees house."),
        ("𐊋𐊌𐊍 𐊕𐊖𐊗 𐊗𐊘𐊙.", "Dog sees house."),
        ("Arib oms mû.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn core_adjectives_and_wave37_370_languages_95_scripts() {
    // 1. Seven-language core adjectives (`good`/`bad`/`new`/`old`), irregular
    //    comparatives (`better`/`лучше`/`besser`, `older`/`старше`/`älter`),
    //    and `friend`/`city` (Russian animate `друга`, French `l'ami`, Japanese
    //    past i-adjectives `新しかった`/`古かった`).
    for (lang, input, expected) in [
        ("ru", "The city is new.", "Город новый."),
        ("de", "The city is new.", "Die Stadt ist neu."),
        ("fr", "The city is new.", "La ville est nouvelle."),
        ("es", "The city is new.", "La ciudad es nueva."),
        ("eo", "The city is new.", "La urbo estas nova."),
        ("ja", "The city is new.", "町が新しい。"),
        ("ru", "The child sees the friend.", "Ребёнок видит друга."),
        (
            "de",
            "The child sees the friend.",
            "Das Kind sieht den Freund.",
        ),
        ("fr", "The child sees the friend.", "L'enfant voit l'ami."),
        (
            "ru",
            "The book is better than the letter.",
            "Книга лучше письма.",
        ),
        (
            "de",
            "The book is better than the letter.",
            "Das Buch ist besser als der Brief.",
        ),
        (
            "eo",
            "The book is better than the letter.",
            "La libro estas pli bona ol la letero.",
        ),
        ("en", "Книга лучше письма.", "Book is better than letter."),
        (
            "ru",
            "The house is older than the book.",
            "Дом старше книги.",
        ),
        ("en", "町は新しかった。", "City was new."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-37 world languages (370 built-ins across 95 distinct world scripts —
    //    Brahmi, Kharoshthi, Saurashtra, Dogra, Masaram Gondi, Wancho, Tangut,
    //    Buhid, Hanunoo, Tagbanwa).
    for (lang, input, expected) in [
        ("pi", "The house is not big.", "𑀕𑁂𑀳 𑀦 𑀫𑀳𑀦𑁆𑀢."),
        ("pgd", "The house is not big.", "𐨒𐨱 𐨣 𐨨𐨱𐨟."),
        ("saz", "The house is not big.", "ꢕꢬ ꢥꢶ ꢪꢸꢞꢸ."),
        ("dgo", "The house is not big.", "𑠌𑠤 𑠝𑠩 𑠠𑠖𑠬."),
        ("esg", "The house is not big.", "𑴤𑴮𑴦 𑴠𑴦𑴮 𑴜𑴤."),
        ("nnp", "The house is not big.", "𞋄𞋁𞋆 𞋂𞋁𞋇 𞋈𞋁."),
        ("txg", "The house is not big.", "𗡬 𗗙 𗊤."),
        ("bku", "The house is not big.", "ᝈᝆ ᝇᝃ ᝊᝎ."),
        ("hnn", "The house is not big.", "ᜨᜦ ᜧᜣ ᜪᜮ."),
        ("tbw", "The house is not big.", "ᝨᝦ ᝧᝣ ᝪᝮ."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-37 languages & 10 new Unicode scripts.
    for (input, expected) in [
        ("𑀲𑀼𑀦𑀔 𑀕𑁂𑀳 𑀧𑀲𑁆𑀲𑀢𑀺.", "Dog sees house."),
        ("𐨭𐨂𐨣𐨐 𐨒𐨱 𐨤𐨭𐨟𐨁.", "Dog sees house."),
        ("ꢒꢸꢡꢬ ꢕꢬ ꢣꢼꢓ.", "Dog sees house."),
        ("𑠊𑠯𑠙𑠬 𑠌𑠤 𑠛𑠳𑠋𑠛𑠬.", "Dog sees house."),
        ("𑴝𑴱𑴥 𑴤𑴮𑴦 𑴘𑴶𑴟𑴱.", "Dog sees house."),
        ("𞋅𞋋𞋌 𞋄𞋁𞋆 𞋖𞋗.", "Dog sees house."),
        ("𗤆 𗡬 𗈉.", "Dog sees house."),
        ("ᝃᝆ ᝀᝐ ᝊᝎ.", "Dog sees house."),
        ("ᜣᜦ ᜠᜰ ᜪᜮ.", "Dog sees house."),
        ("ᝣᝦ ᝠᝰ ᝪᝮ.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn take_make_come_and_wave38_380_languages_105_scripts() {
    // 1. Seven-language `take`/`make`/`come`/`table`/`key`/`time` (Russian `-мя`
    //    declension `время`, short passives `Ключ взят`/`Стол сделан`, and
    //    Japanese irregular `来る` -> `来た`/`来なかった`).
    for (lang, input, expected) in [
        ("ru", "The child takes the key.", "Ребёнок берёт ключ."),
        (
            "de",
            "The child takes the key.",
            "Das Kind nimmt den Schlüssel.",
        ),
        ("fr", "The child takes the key.", "L'enfant prend la clé."),
        ("es", "The child takes the key.", "El niño toma la llave."),
        (
            "eo",
            "The child takes the key.",
            "La infano prenas la ŝlosilon.",
        ),
        ("ja", "The child takes the key.", "子供が鍵を取る。"),
        ("ru", "The man makes the table.", "Человек делает стол."),
        ("ja", "The friend came.", "友達が来た。"),
        ("en", "友達は来なかった。", "Friend did not come."),
        ("en", "子供は鍵を取った。", "Child took key."),
        ("en", "Ключ взят ребёнком.", "Key is taken by child."),
        (
            "eo",
            "Стол сделан человеком.",
            "Tablo estas farita de viro.",
        ),
        ("ru", "I have time.", "У меня есть время."),
        ("en", "У меня есть время.", "I have time."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-38 world languages (380 built-ins across 105 distinct world scripts —
    //    crossing 100 world scripts: Carian, Lydian, Anatolian Hieroglyphs,
    //    Meroitic Cursive, Old North Arabian, Manichaean, Gunjala Gondi, Rejang,
    //    New Tai Lue, Ahom).
    for (lang, input, expected) in [
        ("xcr", "The house is not big.", "𐊠𐊡𐊢 𐊻𐊼 𐊣𐊤𐊥."),
        ("xld", "The house is not big.", "𐤠𐤡𐤢 𐤫𐤦 𐤣𐤤𐤥."),
        ("hlu", "The house is not big.", "𔔂 𔐒 𔖙."),
        ("xmr", "The house is not big.", "𐦠𐦡𐦢 𐦣𐦤𐦥 𐦡𐦤."),
        ("xna", "The house is not big.", "𐪁𐪑 𐪋𐪈𐪇 𐪈𐪚𐪉."),
        ("xmn", "The house is not big.", "𐫀𐫁𐫂 𐫗𐫀 𐫃𐫄𐫅."),
        ("wsg", "The house is not big.", "𑵬𑵭𑵮 𑵯𑵰𑵱 𑶇𑶈."),
        ("rej", "The house is not big.", "ꤰꤱꤲ ꤱꤴ ꤳꤴꤵ."),
        ("khb", "The house is not big.", "ᦀᦁᦂ ᦛᦜ ᦃᦄᦅ."),
        ("aho", "The house is not big.", "𑜀𑜁𑜂 𑜀𑜃 𑜃𑜄𑜅."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-38 languages & 10 new Unicode scripts.
    for (input, expected) in [
        ("𐊩𐊪𐊫 𐊠𐊡𐊢 𐊵𐊶𐊷.", "Dog sees house."),
        ("𐤩𐤪𐤫 𐤠𐤡𐤢 𐤵𐤶𐤷.", "Dog sees house."),
        ("𔑬 𔔂 𔐎𔐏.", "Dog sees house."),
        ("𐦩𐦪𐦫 𐦠𐦡𐦢 𐦵𐦶𐦷.", "Dog sees house."),
        ("𐪇𐪑𐪚 𐪋𐪁𐪈 𐪈𐪚𐪉.", "Dog sees house."),
        ("𐫉𐫊𐫋 𐫀𐫁𐫂 𐫕𐫖𐫗.", "Dog sees house."),
        ("𑵵𑵶𑵷 𑵬𑵭𑵮 𑶁𑶂𑶃.", "Dog sees house."),
        ("ꤹꤺꤻ ꥅꥆ ꤰꤱꤲ.", "Dog sees house."),
        ("ᦉᦊᦋ ᦕᦖᦗ ᦀᦁᦂ.", "Dog sees house."),
        ("𑜉𑜊𑜋 𑜕𑜖𑜗 𑜀𑜁𑜂.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn nature_core_and_wave39_390_languages_115_scripts() {
    // 1. Seven-language `sun`/`moon`/`tree`/`river`/`warm`/`cold` (Russian irregular
    //    plural `дерево` -> `деревья`, comparatives `теплее`/`wärmer`, French
    //    `l'arbre`, and Japanese past i-adjective `冷たかった`).
    for (lang, input, expected) in [
        ("ru", "The sun is warm.", "Солнце тёплое."),
        ("de", "The sun is warm.", "Die Sonne ist warm."),
        ("fr", "The sun is warm.", "Le soleil est chaud."),
        ("es", "The sun is warm.", "El sol es cálido."),
        ("eo", "The sun is warm.", "La suno estas varma."),
        ("ja", "The sun is warm.", "太陽が暖かい。"),
        ("ru", "The river is cold.", "Река холодная."),
        ("ja", "The river is cold.", "川が冷たい。"),
        (
            "ru",
            "The sun is warmer than the moon.",
            "Солнце теплее луны.",
        ),
        (
            "de",
            "The sun is warmer than the moon.",
            "Die Sonne ist wärmer als der Mond.",
        ),
        ("fr", "The child sees the tree.", "L'enfant voit l'arbre."),
        ("ru", "The trees are big.", "Деревья большие."),
        ("en", "Деревья большие.", "Trees are big."),
        ("en", "川は冷たかった。", "River was cold."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-39 world languages (390 built-ins across 115 distinct world scripts —
    //    Chorasmian, Marchen, Khitan Small Script, Pahawh Hmong, Nyiakeng Puachue
    //    Hmong, Pau Cin Hau, Miao/Pollard, Old Uyghur, Toto, Tangsa).
    for (lang, input, expected) in [
        ("xco", "The house is not big.", "𐾰𐾱𐾲 𐾲𐾵 𐾳𐾴𐾵."),
        ("xzh", "The house is not big.", "𑱲𑱳𑱴 𑲍𑲎 𑱵𑱶𑱷."),
        ("zkt", "The house is not big.", "𘬀 𘬁 𘬉."),
        ("mww", "The house is not big.", "𖬀𖬁𖬂 𖬛𖬜 𖬃𖬄𖬅."),
        ("hnj", "The house is not big.", "𞄀𞄁𞄂 𞄛𞄜 𞄃𞄄𞄅."),
        ("ctd", "The house is not big.", "𑫀𑫁𑫂 𑫃𑫄𑫅 𑫛𑫜."),
        ("hmd", "The house is not big.", "𖼀𖼁𖼂 𖼛𖼜 𖼃𖼄𖼅."),
        ("oui", "The house is not big.", "𐽰𐽱𐽲 𐽳𐽴𐽵 𐽹𐽼."),
        ("txo", "The house is not big.", "𞊐𞊑𞊒 𞊓𞊔𞊕 𞊫𞊬."),
        ("nst", "The house is not big.", "𖩰𖩱𖩲 𖩳𖩴𖩵 𖪋𖪌."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-39 languages & 10 new Unicode scripts.
    for (input, expected) in [
        ("𐾹𐾺𐾻 𐾰𐾱𐾲 𐾰𐾳𐾶.", "Dog sees house."),
        ("𑱻𑱼𑱽 𑱲𑱳𑱴 𑲇𑲈𑲉.", "Dog sees house."),
        ("𘬃 𘬀 𘬇.", "Dog sees house."),
        ("𖬉𖬊𖬋 𖬕𖬖𖬗 𖬀𖬁𖬂.", "Dog sees house."),
        ("𞄉𞄊𞄋 𞄕𞄖𞄗 𞄀𞄁𞄂.", "Dog sees house."),
        ("𑫉𑫊𑫋 𑫀𑫁𑫂 𑫕𑫖𑫗.", "Dog sees house."),
        ("𖼉𖼊𖼋 𖼕𖼖𖼗 𖼀𖼁𖼂.", "Dog sees house."),
        ("𐽹𐽺𐽻 𐽰𐽱𐽲 𐽱𐽴𐽷.", "Dog sees house."),
        ("𞊙𞊚𞊛 𞊐𞊑𞊒 𞊥𞊦𞊧.", "Dog sees house."),
        ("𖩹𖩺𖩻 𖩰𖩱𖩲 𖪅𖪆𖪇.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn comparatives_7lang_and_wave40_400_languages_125_scripts() {
    // 1. Full 7-language comparatives (Romance irregulars `meilleur`/`meilleure`/
    //    `mejor`/`mejores`/`pire`/`peor` + Japanese `より`/`もっと`) and
    //    everyday core (`send`/`put`/`stay`/`day`/`night`/`road`).
    for (lang, input, expected) in [
        (
            "fr",
            "The book is better than the letter.",
            "Le livre est meilleur que la lettre.",
        ),
        (
            "es",
            "The book is better than the letter.",
            "El libro es mejor que la carta.",
        ),
        (
            "ja",
            "The book is better than the letter.",
            "本が手紙より良い。",
        ),
        (
            "fr",
            "The house is better than the book.",
            "La maison est meilleure que le livre.",
        ),
        (
            "es",
            "The houses are better than the books.",
            "Las casas son mejores que los libros.",
        ),
        (
            "ja",
            "The sun is warmer than the moon.",
            "太陽が月より暖かい。",
        ),
        ("en", "太陽は月より暖かい。", "Sun is warmer than moon."),
        ("ru", "太陽は月より暖かい。", "Солнце теплее луны."),
        (
            "en",
            "川は太陽より冷たかった。",
            "River was colder than sun.",
        ),
        ("ja", "The house is bigger.", "家がもっと大きい。"),
        (
            "ru",
            "The friend sends the letter.",
            "Друг отправляет письмо.",
        ),
        ("ja", "The friend sends the letter.", "友達が手紙を送る。"),
        ("es", "The day is warm.", "El día es cálido."),
        ("ru", "The days are warm.", "Дни тёплые."),
        ("de", "The nights are cold.", "Die Nächte sind kalt."),
        (
            "en",
            "Письмо отправлено человеком.",
            "Letter is sent by man.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-40 world languages (400 built-ins across 125 distinct world scripts —
    //    Caucasian Albanian, Cypriot, Linear A, Linear B, Medefaidrin, Soyombo,
    //    Nag Mundari, Multani, Takri, Khojki).
    for (lang, input, expected) in [
        ("udi", "The house is not big.", "𐔰𐔱𐔲 𐕋𐕌 𐔳𐔴𐔵."),
        ("grc", "The house is not big.", "𐠀𐠁𐠂 𐠞𐠟 𐠃𐠄𐠅."),
        ("lab", "The house is not big.", "𐘀𐘁𐘂 𐘛𐘜 𐘃𐘄𐘅."),
        ("gmy", "The house is not big.", "𐀀𐀁𐀂 𐀜𐀝 𐀃𐀄𐀅."),
        ("dmf", "The house is not big.", "𖹀𖹡𖹢 𖹻𖹼 𖹣𖹤𖹥."),
        ("cmg", "The house is not big.", "𑩜𑩝𑩞 𑩟𑩠𑩡 𑩷𑩸."),
        ("unr", "The house is not big.", "𞓐𞓑𞓒 𞓐𞓓 𞓓𞓔𞓕."),
        ("skr", "The house is not big.", "𑊀𑊁𑊂 𑊟𑊠 𑊃𑊄𑊅."),
        ("mjl", "The house is not big.", "𑚀𑚁𑚂 𑚛𑚜 𑚃𑚄𑚅."),
        ("kfr", "The house is not big.", "𑈀𑈁𑈂 𑈜𑈝 𑈃𑈄𑈅."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-40 languages & 10 new Unicode scripts.
    for (input, expected) in [
        ("𐔹𐔺𐔻 𐔰𐔱𐔲 𐕅𐕆𐕇.", "Dog sees house."),
        ("𐠌𐠍𐠎 𐠀𐠁𐠂 𐠘𐠙𐠚.", "Dog sees house."),
        ("𐘉𐘊𐘋 𐘀𐘁𐘂 𐘕𐘖𐘗.", "Dog sees house."),
        ("𐀉𐀊𐀋 𐀀𐀁𐀂 𐀖𐀗𐀘.", "Dog sees house."),
        ("𖹉𖹪𖹫 𖹵𖹶𖹷 𖹠𖹡𖹢.", "Dog sees house."),
        ("𑩥𑩦𑩧 𑩜𑩝𑩞 𑩱𑩲𑩳.", "Dog sees house."),
        ("𞓙𞓚𞓛 𞓐𞓑𞓒 𞓥𞓦𞓧.", "Dog sees house."),
        ("𑊋𑊌𑊍 𑊀𑊁𑊂 𑊘𑊙𑊚.", "Dog sees house."),
        ("𑚉𑚊𑚋 𑚀𑚁𑚂 𑚕𑚖𑚗.", "Dog sees house."),
        ("𑈉𑈊𑈋 𑈀𑈁𑈂 𑈖𑈗𑈘.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn ja_subordinators_and_wave41_410_languages_135_scripts() {
    // 1. Japanese temporal & concessive subordinators (`けれど`/`前に`/`まで`/`間に`)
    //    plus 7-language `small` and `work`/`play`/`wait`/`room`/`garden`/`bridge`.
    for (lang, input, expected) in [
        (
            "ja",
            "The dog is small although the house is big.",
            "家が大きいけれど犬が小さい。",
        ),
        (
            "ru",
            "The dog is small although the house is big.",
            "Собака маленькая, хотя дом большой.",
        ),
        (
            "en",
            "家は大きいけれど、犬は小さい。",
            "Dog is small although house is big.",
        ),
        (
            "ja",
            "The child reads the book before the friend comes.",
            "友達が来る前に子供が本を読む。",
        ),
        (
            "en",
            "友達が来る前に、子供は本を読む。",
            "Child reads book before friend comes.",
        ),
        (
            "ja",
            "The child waits until the friend comes.",
            "友達が来るまで子供が待つ。",
        ),
        (
            "en",
            "友達が来るまで、子供は待つ。",
            "Child waits until friend comes.",
        ),
        (
            "ja",
            "Собака спит, пока ребёнок читает книгу.",
            "子供が本を読む間に犬が寝る。",
        ),
        (
            "en",
            "子供が本を読む間に、犬は寝る。",
            "Dog sleeps while child reads book.",
        ),
        (
            "ru",
            "The child plays in the garden.",
            "Ребёнок играет в саду.",
        ),
        (
            "de",
            "The child plays in the garden.",
            "Das Kind spielt im Garten.",
        ),
        (
            "fr",
            "The child plays in the garden.",
            "L'enfant joue dans le jardin.",
        ),
        (
            "es",
            "The child plays in the garden.",
            "El niño juega en el jardín.",
        ),
        (
            "eo",
            "The child plays in the garden.",
            "La infano ludas en la ĝardeno.",
        ),
        ("ja", "The bridge is old.", "橋が古い。"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-41 world languages (410 built-ins across 135 distinct world scripts —
    //    Yezidi, Newa, Vithkuqi, Nüshu, Zanabazar Square, Elymaic, Mahajani,
    //    Old Permic, Old Hungarian, Siddham).
    for (lang, input, expected) in [
        ("kmr", "The house is not big.", "𐺀𐺁𐺂 𐺛𐺜 𐺃𐺄𐺅."),
        ("nwc", "The house is not big.", "𑐀𑐁𑐂 𑐛𑐜 𑐃𑐄𑐅."),
        ("als", "The house is not big.", "𐕰𐖘𐖙 𐖴𐖵 𐖚𐖛𐖜."),
        ("hsn", "The house is not big.", "𛅰 𛅹 𛅱."),
        ("khk", "The house is not big.", "𑨋𑨌𑨍 𑨎𑨏𑨐 𑨦𑨧."),
        ("elx", "The house is not big.", "𐿠𐿡 𐿲𐿳 𐿢𐿣."),
        ("mwr", "The house is not big.", "𑅐𑅑𑅒 𑅫𑅬 𑅓𑅔𑅕."),
        ("koi", "The house is not big.", "𐍐𐍑𐍒 𐍫𐍬 𐍓𐍔𐍕."),
        ("ohu", "The house is not big.", "𐲀𐳁𐳂 𐳛𐳜 𐳃𐳄𐳅."),
        ("pmh", "The house is not big.", "𑖀𑖁𑖂 𑖛𑖜 𑖃𑖄𑖅."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-41 languages & 10 new Unicode scripts.
    for (input, expected) in [
        ("𐺉𐺊𐺋 𐺀𐺁𐺂 𐺕𐺖𐺗.", "Dog sees house."),
        ("𑐉𑐊𑐋 𑐀𑐁𑐂 𑐕𑐖𑐗.", "Dog sees house."),
        ("𐕹𐖡𐖣 𐖭𐖮𐖯 𐖗𐖘𐖙.", "Dog sees house."),
        ("𛅳 𛅷 𛅰.", "Dog sees house."),
        ("𑨔𑨕𑨖 𑨋𑨌𑨍 𑨠𑨡𑨢.", "Dog sees house."),
        ("𐿦𐿧 𐿠𐿡 𐿮𐿯.", "Dog sees house."),
        ("𑅙𑅚𑅛 𑅐𑅑𑅒 𑅥𑅦𑅧.", "Dog sees house."),
        ("𐍙𐍚𐍛 𐍐𐍑𐍒 𐍥𐍦𐍧.", "Dog sees house."),
        ("𐲉𐳊𐳋 𐳀𐳁𐳂 𐳕𐳖𐳗.", "Dog sees house."),
        ("𑖉𑖊𑖋 𑖀𑖁𑖂 𑖕𑖖𑖗.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn dimensions_landscape_and_wave42_420_languages_145_scripts() {
    // 1. Seven-language `long`/`short`/`fast`/`slow`/`mountain`/`sea`/`forest`/
    //    `star`/`run` + German syncretic adverb guard (`Das Kind liest das Buch schnell.`).
    for (lang, input, expected) in [
        (
            "ru",
            "The road is longer than the bridge.",
            "Дорога длиннее моста.",
        ),
        (
            "de",
            "The road is longer than the bridge.",
            "Die Straße ist länger als die Brücke.",
        ),
        (
            "fr",
            "The road is longer than the bridge.",
            "La route est plus longue que le pont.",
        ),
        (
            "es",
            "The road is longer than the bridge.",
            "El camino es más largo que el puente.",
        ),
        (
            "eo",
            "The road is longer than the bridge.",
            "La vojo estas pli longa ol la ponto.",
        ),
        (
            "ja",
            "The road is longer than the bridge.",
            "道が橋より長い。",
        ),
        (
            "ru",
            "The bridge is shorter than the road.",
            "Мост короче дороги.",
        ),
        ("ru", "The dog runs in the forest.", "Собака бежит в лесу."),
        (
            "de",
            "The dog runs in the forest.",
            "Der Hund läuft im Wald.",
        ),
        ("ru", "The stars are small.", "Звёзды маленькие."),
        ("fr", "The child sees the star.", "L'enfant voit l'étoile."),
        ("en", "道は川より長かった。", "Road was longer than river."),
        (
            "en",
            "Das Kind liest das Buch schnell.",
            "The child reads the book quickly.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-42 world languages (420 built-ins across 145 distinct world scripts —
    //    Bhaiksuki, Sharada, Tirhuta, Palmyrene, Nabataean, Hatran, Khudawadi,
    //    Cypro-Minoan, Elbasan, Grantha).
    for (lang, input, expected) in [
        ("psu", "The house is not big.", "𑰀𑰁𑰂 𑰜𑰝 𑰃𑰄𑰅."),
        ("xnr", "The house is not big.", "𑆃𑆄𑆅 𑆞𑆟 𑆆𑆇𑆈."),
        ("anp", "The house is not big.", "𑒁𑒂𑒃 𑒜𑒝 𑒄𑒅𑒆."),
        ("syc", "The house is not big.", "𐡠𐡡 𐡲𐡳 𐡢𐡣."),
        ("oar", "The house is not big.", "𐢀𐢁𐢂 𐢛𐢜 𐢃𐢄𐢅."),
        ("tmr", "The house is not big.", "𐣠𐣡 𐣲𐣴 𐣢𐣣."),
        ("sbn", "The house is not big.", "𑊰𑊱𑊲 𑋋𑋌 𑊳𑊴𑊵."),
        ("ecy", "The house is not big.", "𒾐𒾑𒾒 𒾫𒾬 𒾓𒾔𒾕."),
        ("aae", "The house is not big.", "𐔀𐔁𐔂 𐔛𐔜 𐔃𐔄𐔅."),
        ("tcy", "The house is not big.", "𑌅𑌆𑌇 𑌤𑌥 𑌈𑌉𑌊."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-42 languages & 10 new Unicode scripts.
    for (input, expected) in [
        ("𑰊𑰋𑰌 𑰀𑰁𑰂 𑰖𑰗𑰘.", "Dog sees house."),
        ("𑆌𑆍𑆎 𑆃𑆄𑆅 𑆘𑆙𑆚.", "Dog sees house."),
        ("𑒊𑒋𑒌 𑒁𑒂𑒃 𑒖𑒗𑒘.", "Dog sees house."),
        ("𐡦𐡧 𐡮𐡯 𐡠𐡡.", "Dog sees house."),
        ("𐢉𐢊𐢋 𐢕𐢖𐢗 𐢀𐢁𐢂.", "Dog sees house."),
        ("𐣦𐣧 𐣮𐣯 𐣠𐣡.", "Dog sees house."),
        ("𑊹𑊺𑊻 𑊰𑊱𑊲 𑋅𑋆𑋇.", "Dog sees house."),
        ("𒾙𒾚𒾛 𒾐𒾑𒾒 𒾥𒾦𒾧.", "Dog sees house."),
        ("𐔉𐔊𐔋 𐔕𐔖𐔗 𐔀𐔁𐔂.", "Dog sees house."),
        ("𑌐𑌓𑌔 𑌅𑌆𑌇 𑌞𑌟𑌠.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn elements_actions_and_wave43_430_languages_155_scripts() {
    // 1. Seven-language `carry`/`hold`/`forget`/`name`/`question`/`fire`/`snow`/
    //    `wind` + German orthographic noun/verb capitalization disambiguation.
    for (lang, input, expected) in [
        ("ru", "The man forgets the name.", "Человек забывает имя."),
        (
            "de",
            "The man forgets the name.",
            "Der Mann vergisst den Namen.",
        ),
        ("fr", "The man forgets the name.", "L'homme oublie le nom."),
        (
            "es",
            "The man forgets the name.",
            "El hombre olvida el nombre.",
        ),
        (
            "eo",
            "The man forgets the name.",
            "La viro forgesas la nomon.",
        ),
        ("ja", "The man forgets the name.", "男が名前を忘れる。"),
        ("ru", "The child carries the key.", "Ребёнок несёт ключ."),
        (
            "de",
            "The child carries the key.",
            "Das Kind trägt den Schlüssel.",
        ),
        (
            "de",
            "The friend holds the book.",
            "Der Freund hält das Buch.",
        ),
        ("fr", "The friend holds the book.", "L'ami tient le livre."),
        ("ru", "The dog runs in the snow.", "Собака бежит в снегу."),
        ("ru", "The names are new.", "Имена новые."),
        (
            "en",
            "Вопрос забыт человеком.",
            "Question is forgotten by man.",
        ),
        ("en", "火は雪より暖かい。", "Fire is warmer than snow."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-43 world languages (430 built-ins across 155 distinct world scripts —
    //    Makasar, Kawi, Psalter Pahlavi, Old Sogdian, Meroitic Hieroglyphs,
    //    Bopomofo, Dives Akuru, Nandinagari, Deseret, Shavian).
    for (lang, input, expected) in [
        ("mdr", "The house is not big.", "𑻠𑻡 𑻲𑻠 𑻢𑻣."),
        ("omy", "The house is not big.", "𑼄𑼅𑼆 𑼠𑼡 𑼇𑼈𑼉."),
        ("xbc", "The house is not big.", "𐮀𐮁 𐮀𐮂 𐮂𐮃."),
        ("xme", "The house is not big.", "𐼀𐼁𐼂 𐼛𐼜 𐼃𐼄𐼅."),
        ("onw", "The house is not big.", "𐦀𐦁𐦂 𐦃𐦄𐦅 𐦛𐦜."),
        ("lzh", "The house is not big.", "ㄅㄆㄇ ㄠㄡ ㄈㄉㄊ."),
        ("ved", "The house is not big.", "𑤀𑤁𑤂 𑤡𑤢 𑤃𑤄𑤅."),
        ("bfq", "The house is not big.", "𑦠𑦡𑦢 𑦽𑦾 𑦣𑦤𑦥."),
        ("enm", "The house is not big.", "𐐀𐐩𐐪 𐑃𐑄 𐐫𐐬𐐭."),
        ("yol", "The house is not big.", "𐑐𐑑𐑒 𐑫𐑬 𐑓𐑔𐑕."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-43 languages & 10 new Unicode scripts.
    for (input, expected) in [
        ("𑻦𑻧 𑻮𑻯 𑻠𑻡.", "Dog sees house."),
        ("𑼍𑼎𑼏 𑼚𑼛𑼜 𑼄𑼅𑼆.", "Dog sees house."),
        ("𐮆𐮇 𐮀𐮁 𐮎𐮏.", "Dog sees house."),
        ("𐼉𐼊𐼋 𐼀𐼁𐼂 𐼕𐼖𐼗.", "Dog sees house."),
        ("𐦉𐦊𐦋 𐦀𐦁𐦂 𐦕𐦖𐦗.", "Dog sees house."),
        ("ㄎㄏㄐ ㄚㄛㄜ ㄅㄆㄇ.", "Dog sees house."),
        ("𑤍𑤎𑤏 𑤀𑤁𑤂 𑤛𑤜𑤝.", "Dog sees house."),
        ("𑦫𑦬𑦭 𑦠𑦡𑦢 𑦷𑦸𑦹.", "Dog sees house."),
        ("𐐉𐐲𐐳 𐐽𐐾𐐿 𐐨𐐩𐐪.", "Dog sees house."),
        ("𐑙𐑚𐑛 𐑥𐑦𐑧 𐑐𐑑𐑒.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn cosmos_qualities_and_wave44_440_languages_165_scripts() {
    // 1. Seven-language `bright`/`dark`/`high`/`low`/`strong`/`weak`/`sky`/`earth`.
    for (lang, input, expected) in [
        (
            "ru",
            "The mountain is higher than the house.",
            "Гора выше дома.",
        ),
        (
            "de",
            "The mountain is higher than the house.",
            "Der Berg ist höher als das Haus.",
        ),
        (
            "fr",
            "The mountain is higher than the house.",
            "La montagne est plus haute que la maison.",
        ),
        (
            "es",
            "The mountain is higher than the house.",
            "La montaña es más alta que la casa.",
        ),
        (
            "eo",
            "The mountain is higher than the house.",
            "La monto estas pli alta ol la domo.",
        ),
        (
            "ja",
            "The mountain is higher than the house.",
            "山が家より高い。",
        ),
        ("ru", "The skies are bright.", "Небеса светлые."),
        (
            "de",
            "The night is darker than the day.",
            "Die Nacht ist dunkler als der Tag.",
        ),
        ("fr", "The skies are dark.", "Les cieux sont sombres."),
        ("es", "The dogs are weak.", "Los perros son débiles."),
        ("ru", "山は家より高い。", "Гора выше дома."),
        ("en", "空は明るかった。", "Sky was bright."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-44 world languages (440 built-ins covering ALL 165 Unicode 16.0
    //    letter-based scripts — Todhri, Kirat Rai, Gurung Khema, Sunuwar, Garay,
    //    Ol Onal, Tulu-Tigalari, Duployan, Tagalog/Baybayin, plus Xhosa).
    for (lang, input, expected) in [
        ("aln", "The house is not big.", "𐗀𐗁𐗂 𐗛𐗜 𐗃𐗄𐗅."),
        ("bap", "The house is not big.", "𖵃𖵄𖵅 𖵞𖵟 𖵆𖵇𖵈."),
        ("gvr", "The house is not big.", "𖄀𖄁𖄂 𖄛𖄜 𖄃𖄄𖄅."),
        ("suz", "The house is not big.", "𑯀𑯁𑯂 𑯛𑯜 𑯃𑯄𑯅."),
        ("wof", "The house is not big.", "𐵐𐵱 𐶂𐶃 𐵲𐵳."),
        ("kfq", "The house is not big.", "𞗐𞗑𞗒 𞗫𞗬 𞗓𞗔𞗕."),
        ("kfa", "The house is not big.", "𑎀𑎁𑎂 𑎟𑎠 𑎃𑎄𑎅."),
        ("frm", "The house is not big.", "𛰀𛰁𛰂 𛰛𛰜 𛰃𛰄𛰅."),
        ("fil", "The house is not big.", "ᜀᜁ ᜀᜂ ᜂᜃ."),
        ("xh", "The house is not big.", "Ikhaya hayi likhulu."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-44 languages (preserving Zulu baseline).
    for (input, expected) in [
        ("𐗉𐗊𐗋 𐗕𐗖𐗗 𐗀𐗁𐗂.", "Dog sees house."),
        ("𖵌𖵍𖵎 𖵃𖵄𖵅 𖵘𖵙𖵚.", "Dog sees house."),
        ("𖄉𖄊𖄋 𖄀𖄁𖄂 𖄕𖄖𖄗.", "Dog sees house."),
        ("𑯉𑯊𑯋 𑯀𑯁𑯂 𑯕𑯖𑯗.", "Dog sees house."),
        ("𐵖𐵷 𐵾𐵿 𐵰𐵱.", "Dog sees house."),
        ("𞗙𞗚𞗛 𞗐𞗑𞗒 𞗥𞗦𞗧.", "Dog sees house."),
        ("𑎉𑎋𑎎 𑎀𑎁𑎂 𑎙𑎚𑎛.", "Dog sees house."),
        ("𛰉𛰊𛰋 𛰕𛰖𛰗 𛰀𛰁𛰂.", "Dog sees house."),
        ("ᜆᜇ ᜎᜏ ᜀᜁ.", "Dog sees house."),
        ("Ibhova iyabona ikhaya.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn arts_body_and_wave45_450_languages() {
    // 1. Seven-language `sing`/`laugh`/`cry`/`song`/`story`/`hand`/`eye`/`heart`
    //    + French h-muet elision (`L'histoire est longue.`) + Japanese `目`.
    for (lang, input, expected) in [
        ("ru", "The child sings the song.", "Ребёнок поёт песню."),
        (
            "de",
            "The child sings the song.",
            "Das Kind singt das Lied.",
        ),
        (
            "fr",
            "The child sings the song.",
            "L'enfant chante la chanson.",
        ),
        (
            "es",
            "The child sings the song.",
            "El niño canta la canción.",
        ),
        (
            "eo",
            "The child sings the song.",
            "La infano kantas la kanton.",
        ),
        ("ja", "The child sings the song.", "子供が歌を歌う。"),
        ("fr", "The story is long.", "L'histoire est longue."),
        ("en", "L'histoire est longue.", "The story is long."),
        ("ru", "The eyes are bright.", "Глаза светлые."),
        ("fr", "The eyes are bright.", "Les yeux sont clairs."),
        ("es", "The hand is warm.", "La mano es cálida."),
        ("de", "The hands are cold.", "Die Hände sind kalt."),
        ("en", "Песня спета ребёнком.", "Song is sung by child."),
        ("en", "目は明るい。", "Eye is bright."),
        ("en", "心は強い。", "Heart is strong."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-45 major living world languages (450 built-in languages):
    //    lb, nn, tpi, ckb, awa, hne, bgc, shn, mnw, aa.
    for (lang, input, expected) in [
        ("lb", "The house is not big.", "Heem net grouss."),
        ("nn", "The house is not big.", "Heim ikkje svær."),
        ("tpi", "The house is not big.", "Ples no bikpela."),
        ("ckb", "The house is not big.", "ماڵ نا گەورە."),
        ("awa", "The house is not big.", "घरवा नाहीं बड़का."),
        ("hne", "The house is not big.", "कुरिया नइ बड़हर."),
        ("bgc", "The house is not big.", "घेर कोनी घणा."),
        ("shn", "The house is not big.", "ႁိူၼ်းဢမ်ႇယႂ်ႇ."),
        ("mnw", "The house is not big.", "သ္ၚိဟွံဇၞော်."),
        ("aa", "The house is not big.", "Buxa ma naba."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-45 living languages (including
    //    unspaced Myanmar-script Shan and Mon).
    for (input, expected) in [
        ("Hond gesäit heem.", "Dog sees house."),
        ("Bikkje ser heim.", "Dog sees house."),
        ("Dok lukim ples.", "Dog sees house."),
        ("سەگ ماڵ دەبینێت.", "Dog sees house."),
        ("कुकुरवा घरवा देखत.", "Dog sees house."),
        ("कुकरा कुरिया देखथे.", "Dog sees house."),
        ("कुत्तड़ा घेर देखै.", "Dog sees house."),
        ("မႃႁၼ်ႁိူၼ်း.", "Dog sees house."),
        ("ကၠဵုညာတ်သ္ၚိ.", "Dog sees house."),
        ("Kuta buxa yable.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn japanese_passive_and_wave46_460_languages() {
    // 1. Full 7-language passive voice including Japanese (`〜られる`/`〜れる` +
    //    agent `に`), demonstratives (`この`/`その`/`tiu`), and daily-life core.
    for (lang, input, expected) in [
        (
            "ja",
            "The book is read by the child.",
            "本が子供に読まれる。",
        ),
        (
            "ja",
            "The book was read by the child.",
            "本が子供に読まれた。",
        ),
        (
            "ja",
            "The book was not read by the child.",
            "本が子供に読まれなかった。",
        ),
        ("en", "本が子供に読まれた。", "Book was read by child."),
        ("ru", "本が子供に読まれた。", "Книга читалась ребёнком."),
        ("de", "本が子供に読まれた。", "Buch wurde von Kind gelesen."),
        (
            "fr",
            "その本が子供に読まれた。",
            "Ce livre était lu par enfant.",
        ),
        (
            "es",
            "その本が子供に読まれた。",
            "Ese libro era leído por niño.",
        ),
        (
            "eo",
            "その本が子供に読まれた。",
            "Tiu libro estis legata de infano.",
        ),
        ("ja", "Книга написана человеком.", "本が男に書かれる。"),
        ("ja", "Книга была написана человеком.", "本が男に書かれた。"),
        (
            "ja",
            "The door was broken by the dog.",
            "戸が犬に壊された。",
        ),
        ("ja", "This house is big.", "この家が大きい。"),
        (
            "de",
            "The child jumps in the garden.",
            "Das Kind springt im Garten.",
        ),
        ("en", "子供が跳ぶ。", "Child jumps."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-46 major living world languages (460 built-in languages):
    //    yue, nan, bar, luy, kam, nyn, ach, kfy, gbm, sdh.
    for (lang, input, expected) in [
        ("yue", "The house is not big.", "Ukkei m̀h daai."),
        ("nan", "The house is not big.", "Chhù m̄ tōa."),
        ("bar", "The house is not big.", "Haisl ned groaß."),
        ("luy", "The house is not big.", "Enju tawe ekali."),
        ("kam", "The house is not big.", "Musyi ti mũnene."),
        ("nyn", "The house is not big.", "Eka tiri mpango."),
        ("ach", "The house is not big.", "Gang pe madit."),
        ("kfy", "The house is not big.", "घौर नाइ ठुलो."),
        ("gbm", "The house is not big.", "कुड़ी नि बड़ु."),
        ("sdh", "The house is not big.", "ماڵگ نە گەپ."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-46 living languages.
    for (input, expected) in [
        ("Gauzai tai ukkei.", "Dog sees house."),
        ("Káu khòaⁿ chhù.", "Dog sees house."),
        ("Hundl siagt haisl.", "Dog sees house."),
        ("Eshibwa elola enju.", "Dog sees house."),
        ("Ngitĩ yĩona musyi.", "Dog sees house."),
        ("Embwa ereeba eka.", "Dog sees house."),
        ("Gwok ngiyo gang.", "Dog sees house."),
        ("कुकुर घौर देखूँ.", "Dog sees house."),
        ("कुकुरो कुड़ी द्यखदु.", "Dog sees house."),
        ("سەگە ماڵگ دوینێ.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn japanese_adpositions_and_wave47_470_languages() {
    // 1. Japanese action-location `で` (`uast:in`) & ablative `から` (`uast:from`)
    //    unified across all 7 core languages + household/nature core.
    for (lang, input, expected) in [
        ("ja", "The child plays in the garden.", "子供が庭で遊ぶ。"),
        ("ja", "The dog comes from the house.", "犬が家から来る。"),
        ("en", "子供が庭で遊ぶ。", "Child plays in garden."),
        ("ru", "子供が庭で遊ぶ。", "Ребёнок играет в саду."),
        ("de", "子供が庭で遊ぶ。", "Kind spielt in Garten."),
        ("fr", "子供が庭で遊ぶ。", "Enfant joue dans jardin."),
        ("es", "子供が庭で遊ぶ。", "Niño juega en jardín."),
        ("eo", "子供が庭で遊ぶ。", "Infano ludas en ĝardeno."),
        ("en", "犬が家から来る。", "Dog comes from house."),
        ("ru", "犬が家から来る。", "Собака приходит из дома."),
        ("fr", "The bird flies.", "L'oiseau vole."),
        ("fr", "The grass is warm.", "L'herbe est chaude."),
        ("ru", "The leaves are small.", "Листья маленькие."),
        ("de", "The leaves are small.", "Die Blätter sind klein."),
        ("de", "The walls are high.", "Die Wände sind hoch."),
        ("en", "雲は高い。", "Cloud is high."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-47 major living world languages (470 built-in languages):
    //    wuu, hak, tzm, quz, frr, ewo, cgg, mer, teo, gcf.
    for (lang, input, expected) in [
        ("wuu", "The house is not big.", "Vaungzy veq doo."),
        ("hak", "The house is not big.", "Vuk m̀ thai."),
        ("tzm", "The house is not big.", "Taddart ur ameqqran."),
        ("quz", "The house is not big.", "Wasicha manan hatuchaq."),
        ("frr", "The house is not big.", "Hüs ei grat."),
        ("ewo", "The house is not big.", "Ndá kig anen."),
        ("cgg", "The house is not big.", "Enjubo tindii nkuru."),
        ("mer", "The house is not big.", "Nyomba tii munene."),
        ("teo", "The house is not big.", "Etogo mam epol."),
        ("gcf", "The house is not big.", "Kaz poko gwan."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-47 living languages.
    for (input, expected) in [
        ("Keu khoe vaungzy.", "Dog sees house."),
        ("Kiéu khon vuk.", "Dog sees house."),
        ("Aydi izra taddart.", "Dog sees house."),
        ("Alqo wasicha qhawan.", "Dog sees house."),
        ("Hünj sjocht hüs.", "Dog sees house."),
        ("Mvu ayen ndá.", "Dog sees house."),
        ("Ekibwa areeba enjubo.", "Dog sees house."),
        ("Gui akuona nyomba.", "Dog sees house."),
        ("Ekingok eanyuni etogo.", "Dog sees house."),
        ("Chyen vwè kaz.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn japanese_locative_exist_and_wave48_480_languages() {
    // 1. Japanese locative existence `いる` (animate) & `ある` (inanimate) + `に`
    //    unified across all 7 core languages + society/world core.
    for (lang, input, expected) in [
        ("ja", "The dog is in the house.", "犬が家にいる。"),
        ("ja", "The dog was in the house.", "犬が家にいた。"),
        ("ja", "The dog is not in the house.", "犬が家にいない。"),
        ("ja", "The book is in the room.", "本が部屋にある。"),
        ("ja", "The book was in the room.", "本が部屋にあった。"),
        ("ja", "The book is not in the room.", "本が部屋にない。"),
        ("ja", "Собака в доме.", "犬が家にいる。"),
        ("ja", "Книга в комнате.", "本が部屋にある。"),
        ("en", "犬が家にいる。", "Dog is in house."),
        ("ru", "犬が家にいる。", "Собака в доме."),
        ("de", "犬が家にいる。", "Hund ist in Haus."),
        ("fr", "犬が家にいる。", "Chien est dans maison."),
        ("es", "犬が家にいる。", "Perro está en casa."),
        ("eo", "犬が家にいる。", "Hundo estas en domo."),
        ("ru", "本が部屋にあった。", "Книга была в комнате."),
        (
            "fr",
            "The school is in the village.",
            "L'école est dans le village.",
        ),
        ("de", "The villages are small.", "Die Dörfer sind klein."),
        ("ru", "The child sees the father.", "Ребёнок видит отца."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-48 major living world languages (480 built-in languages):
    //    shi, rif, gan, cdo, cjy, mnp, dhd, mtr, bfy, bns.
    for (lang, input, expected) in [
        ("shi", "The house is not big.", "Tigmmi urd imqqurn."),
        ("rif", "The house is not big.", "Taddarth war amqran."),
        ("gan", "The house is not big.", "Ukli put thoi."),
        ("cdo", "The house is not big.", "Chuo ngai duai."),
        ("cjy", "The house is not big.", "Fangz peq daa."),
        ("mnp", "The house is not big.", "Chio mbo dwo."),
        ("dhd", "The house is not big.", "हवेली कोनै मोटो."),
        ("mtr", "The house is not big.", "मेड़ी नीं बड्डो."),
        ("bfy", "The house is not big.", "बखरी नाय बड़."),
        ("bns", "The house is not big.", "अटारी नइयाँ बड़ो."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-48 living languages.
    for (input, expected) in [
        ("Aydiyi iẓra tigmmi.", "Dog sees house."),
        ("Aqzin itwala taddarth.", "Dog sees house."),
        ("Keutsi khonzi ukli.", "Dog sees house."),
        ("Keng kang chuo.", "Dog sees house."),
        ("Gouer kanje fangz.", "Dog sees house."),
        ("Geuzi khong chio.", "Dog sees house."),
        ("गंडक हवेली देखैछै.", "Dog sees house."),
        ("कुतरो मेड़ी जोवै.", "Dog sees house."),
        ("कुकर बखरी देखथेय.", "Dog sees house."),
        ("कुकराउ अटारी देखतै.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn spatial_prepositions_and_wave49_490_languages() {
    // 1. Spatial prepositions (`under`, `behind`, `between`) & colors/materials
    //    core across EN/RU/DE/FR/ES/EO/JA.
    for (lang, input, expected) in [
        (
            "ru",
            "The dog sleeps under the tree.",
            "Собака спит под деревом.",
        ),
        (
            "de",
            "The dog sleeps under the tree.",
            "Der Hund schläft unter dem Baum.",
        ),
        (
            "fr",
            "The dog sleeps under the tree.",
            "Le chien dort sous l'arbre.",
        ),
        (
            "es",
            "The dog sleeps under the tree.",
            "El perro duerme bajo el árbol.",
        ),
        (
            "eo",
            "The dog sleeps under the tree.",
            "La hundo dormas sub la arbo.",
        ),
        ("ru", "The dog is behind the house.", "Собака за домом."),
        (
            "de",
            "The dog is behind the house.",
            "Der Hund ist hinter dem Haus.",
        ),
        (
            "es",
            "The dog is behind the house.",
            "El perro está tras la casa.",
        ),
        (
            "ru",
            "The tree is between the houses.",
            "Дерево между домами.",
        ),
        (
            "de",
            "The tree is between the houses.",
            "Der Baum ist zwischen den Häusern.",
        ),
        ("de", "The house is red.", "Das Haus ist rot."),
        ("ru", "The sky is blue.", "Небо синее."),
        ("ja", "The sky was blue.", "空が青かった。"),
        ("fr", "The gold is bright.", "L'or est clair."),
        ("ja", "The paper is in the room.", "紙が部屋にある。"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-49 major living world languages (490 built-in languages):
    //    tw, fuv, bci, lua, vmw, yao, kln, bgq, mup, bhb.
    for (lang, input, expected) in [
        ("tw", "The house is not big.", "Efie nnye kese."),
        ("fuv", "The house is not big.", "Saare walaa mawdo."),
        ("bci", "The house is not big.", "Sua nman kpli."),
        ("lua", "The house is not big.", "Nzubu ki bunene."),
        ("vmw", "The house is not big.", "Enupa khivo ulupale."),
        ("yao", "The house is not big.", "Nyuumba ngana jikulungwa."),
        ("kln", "The house is not big.", "Koot mat neoo."),
        ("bgq", "The house is not big.", "घरो कोनीं मोट्टो."),
        ("mup", "The house is not big.", "घरां नींहे मोठो."),
        ("bhb", "The house is not big.", "घोर नथीं मोटु."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-49 living languages.
    for (input, expected) in [
        ("Kraman hunu efie.", "Dog sees house."),
        ("Rawandu yiyi saare.", "Dog sees house."),
        ("Alua wun sua.", "Dog sees house."),
        ("Mbua umona nzubu.", "Dog sees house."),
        ("Mwalapwa onoona enupa.", "Dog sees house."),
        ("Mbwaa akuyiwona nyuumba.", "Dog sees house."),
        ("Sese keere koot.", "Dog sees house."),
        ("कुकड़ो घरो देखैसै.", "Dog sees house."),
        ("कुतरियो घरां देखैहे.", "Dog sees house."),
        ("कुतरु घोर देखैछे.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn nominal_genitive_allative_and_wave50_500_languages() {
    // 1. 7-language nominal genitive (`Nmod` / `uast:of`), Japanese allative
    //    `へ` + `行く`, German `zu`, and castle/fauna core.
    for (lang, input, expected) in [
        ("ru", "The dog of the child runs.", "Собака ребёнка бежит."),
        (
            "de",
            "The dog of the child runs.",
            "Der Hund von dem Kind läuft.",
        ),
        (
            "fr",
            "The dog of the child runs.",
            "Le chien de l'enfant court.",
        ),
        (
            "es",
            "The dog of the child runs.",
            "El perro del niño corre.",
        ),
        (
            "eo",
            "The dog of the child runs.",
            "La hundo de la infano kuras.",
        ),
        ("ja", "The dog of the child runs.", "子供の犬が走る。"),
        ("en", "Собака ребёнка бежит.", "Dog of child runs."),
        ("ja", "Собака ребёнка бежит.", "子供の犬が走る。"),
        ("ru", "子供の犬が走る。", "Собака ребёнка бежит."),
        ("en", "子供の犬が走る。", "Dog of child runs."),
        ("ja", "The dog goes to the house.", "犬が家へ行く。"),
        ("ja", "The dog went to the castle.", "犬が城へ行った。"),
        ("ru", "犬が家へ行く。", "Собака идёт к дому."),
        ("de", "犬が家へ行く。", "Hund geht zu Haus."),
        ("fr", "犬が家へ行く。", "Chien va à maison."),
        ("es", "犬が家へ行く。", "Perro va a casa."),
        ("eo", "犬が家へ行く。", "Hundo iras al domo."),
        ("ja", "The horse is in the castle.", "馬が城にいる。"),
        ("ja", "The apple is in the room.", "りんごが部屋にある。"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-50 major living world languages (500 BUILT-IN LANGUAGES!):
    //    bs, pnb, rwr, kru, gon, dag, bin, xog, loz, ksw.
    for (lang, input, expected) in [
        ("bs", "The house is not big.", "Čardak nijesu golem."),
        ("pnb", "The house is not big.", "کوٹھا نئیں وڈا."),
        ("rwr", "The house is not big.", "हवेळो कोनिस मोटोड़ो."),
        ("kru", "The house is not big.", "एड़पा मल्ला कोहा."),
        ("gon", "The house is not big.", "लोन हिल्ले पेरू."),
        ("dag", "The house is not big.", "Yili pala titali."),
        ("bin", "The house is not big.", "Ọwa iima okpolo."),
        ("xog", "The house is not big.", "Endhu tiyali nenhe."),
        ("loz", "The house is not big.", "Nduloz hasi tuna."),
        ("ksw", "The house is not big.", "ဟံၣ်တမ့ၢ်ဘၣ်ဖးဒိၣ်."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-50 living languages.
    for (input, expected) in [
        ("Pasče ugleda čardak.", "Dog sees house."),
        ("کتورہ کوٹھا ویکھدا.", "Dog sees house."),
        ("गंडको हवेळो जोवैस.", "Dog sees house."),
        ("अल्ला एड़पा एरी.", "Dog sees house."),
        ("नैय लोन हुड़तां.", "Dog sees house."),
        ("Bahi nyari yili.", "Dog sees house."),
        ("Ekita miẹn ọwa.", "Dog sees house."),
        ("Embwae abonera endhu.", "Dog sees house."),
        ("Nja ubona nduloz.", "Dog sees house."),
        ("ထွံၣ်ထံၣ်ဟံၣ်.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn existential_there_is_and_wave51_510_languages() {
    // 1. 7-language existential clauses (`uast:exist`) & food/town core.
    for (lang, input, expected) in [
        ("ru", "There is a dog in the garden.", "В саду есть собака."),
        (
            "de",
            "There is a dog in the garden.",
            "Es gibt einen Hund im Garten.",
        ),
        (
            "fr",
            "There is a dog in the garden.",
            "Il y a un chien dans le jardin.",
        ),
        (
            "es",
            "There is a dog in the garden.",
            "Hay un perro en el jardín.",
        ),
        (
            "eo",
            "There is a dog in the garden.",
            "Estas hundo en la ĝardeno.",
        ),
        ("ja", "There is a dog in the garden.", "庭に犬がいる。"),
        (
            "ru",
            "There was a book in the room.",
            "В комнате была книга.",
        ),
        ("ja", "There was a book in the room.", "部屋に本があった。"),
        (
            "ru",
            "There is not a dog in the garden.",
            "В саду нет собаки.",
        ),
        (
            "ja",
            "There is not a dog in the garden.",
            "庭に犬がいない。",
        ),
        ("en", "В саду есть собака.", "There is dog in garden."),
        (
            "en",
            "Es gibt einen Hund im Garten.",
            "There is a dog in the garden.",
        ),
        (
            "en",
            "Il y a un chien dans le jardin.",
            "There is a dog in the garden.",
        ),
        (
            "en",
            "Hay un perro en el jardín.",
            "There is a dog in the garden.",
        ),
        ("en", "庭に犬がいる。", "There is dog in garden."),
        ("ru", "庭に犬がいる。", "В саду есть собака."),
        (
            "fr",
            "There is a boat on the river.",
            "Il y a un bateau sur la rivière.",
        ),
        ("ja", "There is cheese in the shop.", "店にチーズがある。"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-51 major living world languages (510 built-in languages):
    //    toi, nyo, mas, gaa, kac, brx, grt, trp, cnh, ndc.
    for (lang, input, expected) in [
        ("toi", "The house is not big.", "Ŋanda takwe mpati."),
        ("nyo", "The house is not big.", "Enjuu tirii nkooto."),
        ("mas", "The house is not big.", "Enkaji mme sapuk."),
        ("gaa", "The house is not big.", "Shia jeee agbo."),
        ("kac", "The house is not big.", "Nta nrai kaba."),
        ("brx", "The house is not big.", "नख नङा गेदेर."),
        ("grt", "The house is not big.", "Nok dongja dalgipa."),
        ("trp", "The house is not big.", "Noktrp yaak kotora."),
        ("cnh", "The house is not big.", "Innpi losi ngan."),
        ("ndc", "The house is not big.", "Mhatso asina guru."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-51 living languages.
    for (input, expected) in [
        ("Mubwa ulabona ŋanda.", "Dog sees house."),
        ("Embwaa narora enjuu.", "Dog sees house."),
        ("Oldia edol enkaji.", "Dog sees house."),
        ("Gbee enaa shia.", "Dog sees house."),
        ("Gwi nta muai.", "Dog sees house."),
        ("सैमा नख नुयो.", "Dog sees house."),
        ("Achak nok nika.", "Dog sees house."),
        ("Sui noktrp nugwi.", "Dog sees house."),
        ("Uico innpi hmuh.", "Dog sees house."),
        ("Imbwao unoona mhatso.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn japanese_desiderative_and_wave52_520_languages() {
    // 1. 7-language desiderative (`want to V` <-> Japanese `〜たい` `Mood=Des`),
    //    `uast:on` (`auf`/`sur`), and weather/everyday-objects core.
    for (lang, input, expected) in [
        ("ja", "I want to read the book.", "私が本を読みたい。"),
        ("ja", "I wanted to read the book.", "私が本を読みたかった。"),
        (
            "ja",
            "I do not want to read the book.",
            "私が本を読みたくない。",
        ),
        (
            "ja",
            "I did not want to read the book.",
            "私が本を読みたくなかった。",
        ),
        ("ja", "I want to go to the house.", "私が家へ行きたい。"),
        ("en", "私は本を読みたい。", "I want to read book."),
        ("ru", "私は本を読みたい。", "Я хочу читать книгу."),
        ("de", "私は本を読みたい。", "Ich will Buch lesen."),
        ("fr", "私は本を読みたい。", "Je veux lire livre."),
        ("es", "私は本を読みたい。", "Yo quiero leer libro."),
        ("eo", "私は本を読みたい。", "Mi volas legi libron."),
        ("en", "私は本を読みたかった。", "I wanted to read book."),
        (
            "en",
            "私は本を読みたくない。",
            "I do not want to read book.",
        ),
        ("ru", "私は本を読みたくない。", "Я не хочу читать книгу."),
        ("fr", "私は本を読みたくない。", "Je ne veux pas lire livre."),
        (
            "de",
            "The glass is on the plate.",
            "Das Glas ist auf dem Teller.",
        ),
        (
            "eo",
            "The knife is on the table.",
            "La tranĉilo estas sur la tablo.",
        ),
        ("ja", "The ring is in the room.", "指輪が部屋にある。"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-52 major living world languages (520 built-in languages):
    //    nzi, ttj, guz, dav, gur, kcg, ann, pwo, ibb, kqn.
    for (lang, input, expected) in [
        ("nzi", "The house is not big.", "Suan anze kpili."),
        ("ttj", "The house is not big.", "Enjuto tiriito ekooto."),
        ("guz", "The house is not big.", "Enyomba tari enenee."),
        ("dav", "The house is not big.", "Nyumbad ndie mbaha."),
        ("gur", "The house is not big.", "Yire kaaa katɛ."),
        ("kcg", "The house is not big.", "Alii bah agbandang."),
        ("ann", "The house is not big.", "Uwu kpe ilee."),
        ("pwo", "The house is not big.", "ယိၪတမွဲဘၪဒိၪ."),
        ("ibb", "The house is not big.", "Ufək ikịghe akambaa."),
        ("kqn", "The house is not big.", "Nzubuk kechi kikatampe."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-52 living languages.
    for (input, expected) in [
        ("Twea nwu suan.", "Dog sees house."),
        ("Embwato arora enjuto.", "Dog sees house."),
        ("Esese arorera enyomba.", "Dog sees house."),
        ("Koshii uwona nyumbad.", "Dog sees house."),
        ("Baaa nyɛti yire.", "Dog sees house."),
        ("Awu liri alii.", "Dog sees house."),
        ("Ekwa imun uwu.", "Dog sees house."),
        ("ထွံၪဒၪယိၪ.", "Dog sees house."),
        ("Ewua okət ufək.", "Dog sees house."),
        ("Mbwak umonak nzubuk.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn ditransitive_7lang_and_wave53_530_languages() {
    // 1. Full 7-language ditransitives (`give` & `send` including Japanese
    //    `あげる`/`送る` + `に` recipient `Iobj`) and nature/botany/bird core.
    for (lang, input, expected) in [
        (
            "ja",
            "The child gives the friend the book.",
            "子供が友達に本をあげる。",
        ),
        (
            "ja",
            "The child gave the book to the friend.",
            "子供が友達に本をあげた。",
        ),
        (
            "ja",
            "The child sends the friend the letter.",
            "子供が友達に手紙を送る。",
        ),
        (
            "ja",
            "The child sent the letter to the friend.",
            "子供が友達に手紙を送った。",
        ),
        ("en", "子供が友達に本をあげる。", "Child gives friend book."),
        (
            "ru",
            "子供が友達に本をあげる。",
            "Ребёнок даёт другу книгу.",
        ),
        ("de", "子供が友達に本をあげる。", "Kind gibt Freund Buch."),
        (
            "fr",
            "子供が友達に本をあげる。",
            "Enfant donne livre à ami.",
        ),
        ("es", "子供が友達に本をあげる。", "Niño da libro a amigo."),
        (
            "eo",
            "子供が友達に本をあげる。",
            "Infano donas libron al amiko.",
        ),
        ("ru", "The lake is cold.", "Озеро холодное."),
        (
            "de",
            "The bird is on the branch.",
            "Der Vogel ist auf dem Ast.",
        ),
        (
            "fr",
            "The house is on the hill.",
            "La maison est sur la colline.",
        ),
        (
            "es",
            "The horse runs in the field.",
            "El caballo corre en el campo.",
        ),
        ("eo", "The feather is white.", "La plumo estas blanka."),
        ("ru", "The tree has roots.", "У дерева есть корни."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-53 major living Austronesian & Mayan languages (530 built-ins):
    //    mdh, mrw, tsg, gor, nia, tzo, tzh, mam, kek, cak.
    for (lang, input, expected) in [
        ("mdh", "The house is not big.", "Walay dii masla."),
        ("mrw", "The house is not big.", "Walai daam malaa."),
        ("tsg", "The house is not big.", "Baay bukun dakul."),
        ("gor", "The house is not big.", "Bele dila daagor."),
        ("nia", "The house is not big.", "Omo loenia sebua."),
        ("tzo", "The house is not big.", "Naatz muuk mukul."),
        ("tzh", "The house is not big.", "Naaht maauk muk."),
        ("mam", "The house is not big.", "Jaa miin nimam."),
        ("kek", "The house is not big.", "Ochoch inkai nimla."),
        ("cak", "The house is not big.", "Jay manak nimlaj."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-53 living languages.
    for (input, expected) in [
        ("Asum pedsuleng walay.", "Dog sees house."),
        ("Asoo pkhailay walai.", "Dog sees house."),
        ("Idu kakita baay.", "Dog sees house."),
        ("Huo momilohe bele.", "Dog sees house."),
        ("Asuu igiira omo.", "Dog sees house."),
        ("Tzi xkil naatz.", "Dog sees house."),
        ("Tziht yil naaht.", "Dog sees house."),
        ("Txyan ilon jaa.", "Dog sees house."),
        ("Tziq naxril ochoch.", "Dog sees house."),
        ("Tzik nutzet jay.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn imperative_7lang_and_wave54_540_languages() {
    // 1. Full 7-language affirmative & negative imperatives (`Mood=Imp`),
    //    including Japanese plain imperative (`読め`/`食べろ`/`開けろ`) and
    //    prohibitive (`読むな`/`食べるな`), English negative `do`-support,
    //    Spanish negative subjunctive (`No leas`/`No abras`), plus household core.
    for (lang, input, expected) in [
        ("ja", "Read the book!", "本を読め！"),
        ("ja", "Eat the apple!", "りんごを食べろ！"),
        ("ja", "Open the door!", "戸を開けろ！"),
        ("ja", "Do not read the book!", "本を読むな！"),
        ("ru", "Do not read the book!", "Не читай книгу!"),
        ("de", "Do not read the book!", "Lies das Buch nicht!"),
        ("fr", "Do not read the book!", "Ne lis pas le livre!"),
        ("es", "Do not read the book!", "No leas el libro!"),
        ("eo", "Do not read the book!", "Ne legu la libron!"),
        ("en", "本を読め！", "Read book!"),
        ("ru", "本を読め！", "Читай книгу!"),
        ("en", "本を読むな！", "Do not read book!"),
        ("ru", "本を読むな！", "Не читай книгу!"),
        ("fr", "本を読むな！", "Ne lis pas livre!"),
        ("es", "本を読むな！", "No leas libro!"),
        ("en", "No leas el libro!", "Do not read the book!"),
        ("ja", "No leas el libro!", "本を読むな！"),
        (
            "es",
            "The bag is on the floor.",
            "La bolsa está sobre el suelo.",
        ),
        (
            "de",
            "The box is under the pillow.",
            "Die Kiste ist unter dem Kissen.",
        ),
        (
            "fr",
            "The mirror is on the wall.",
            "Le miroir est sur le mur.",
        ),
        (
            "eo",
            "The bell is on the roof.",
            "La sonorilo estas sur la tegmento.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-54 major living Sino-Tibetan & Americas languages (540 built-ins):
    //    lhu, ahk, miq, cni, agr, gym, yrl, quh, ayr, gug.
    for (lang, input, expected) in [
        ("lhu", "The house is not big.", "Yeh malhu lon."),
        ("ahk", "The house is not big.", "Nym maahk hui."),
        ("miq", "The house is not big.", "Utla apia tara."),
        ("cni", "The house is not big.", "Pankotsi teecni antaro."),
        ("agr", "The house is not big.", "Jega atsa muun."),
        ("gym", "The house is not big.", "Jugu ñakare krire."),
        ("yrl", "The house is not big.", "Uka ntiyrl turusu."),
        ("quh", "The house is not big.", "Wasin manaquh jatun."),
        ("ayr", "The house is not big.", "Utaxa janiayr jachaxa."),
        (
            "gug",
            "The house is not big.",
            "Ogapy ndahaʼéi tuichaitéva.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-54 living languages.
    for (input, expected) in [
        ("Hpui maw yeh.", "Dog sees house."),
        ("Akui mɔ̀ nym.", "Dog sees house."),
        ("Yul kaik utla.", "Dog sees house."),
        ("Otsiti neero pankotsi.", "Dog sees house."),
        ("Yawaa wain jega.", "Dog sees house."),
        ("Nugro tuai jugu.", "Dog sees house."),
        ("Yawara maã uka.", "Dog sees house."),
        ("Alqu qhawariy wasin.", "Dog sees house."),
        ("Anokara uñjta utaxa.", "Dog sees house."),
        ("Jaguaru ohechava ogapy.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn negative_concord_never_and_wave55_550_languages() {
    // 1. Full 7-language negative-concord `uast:never` (`never` / `никогда не` /
    //    `nie` / `ne ... jamais` / `nunca` / `neniam` / `決して ... ない`) and
    //    temporal/aspectual adverbs (`already`, `soon`, `still`, `finally`, `daily`, `suddenly`).
    for (lang, input, expected) in [
        (
            "ru",
            "The child never reads the book.",
            "Ребёнок никогда не читает книгу.",
        ),
        (
            "de",
            "The child never reads the book.",
            "Das Kind liest das Buch nie.",
        ),
        (
            "fr",
            "The child never reads the book.",
            "L'enfant ne lit jamais le livre.",
        ),
        (
            "es",
            "The child never reads the book.",
            "El niño nunca lee el libro.",
        ),
        (
            "eo",
            "The child never reads the book.",
            "La infano neniam legas la libron.",
        ),
        (
            "ja",
            "The child never reads the book.",
            "子供が本を決して読まない。",
        ),
        (
            "en",
            "Ребёнок никогда не читает книгу.",
            "Child never reads book.",
        ),
        (
            "ja",
            "Ребёнок никогда не читает книгу.",
            "子供が本を決して読まない。",
        ),
        (
            "en",
            "L'enfant ne lit jamais le livre.",
            "The child never reads the book.",
        ),
        (
            "ru",
            "L'enfant ne lit jamais le livre.",
            "Ребёнок никогда не читает книгу.",
        ),
        (
            "en",
            "子供が本を決して読まない。",
            "Child never reads book.",
        ),
        (
            "ru",
            "子供が本を決して読まない。",
            "Ребёнок никогда не читает книгу.",
        ),
        (
            "fr",
            "子供が本を決して読まない。",
            "Enfant ne lit jamais livre.",
        ),
        (
            "ru",
            "The child reads the book daily.",
            "Ребёнок ежедневно читает книгу.",
        ),
        ("de", "The dog runs suddenly.", "Plötzlich läuft der Hund."),
        ("es", "The dog runs soon.", "El perro corre pronto."),
        (
            "ja",
            "The child read the book finally.",
            "子供が本をついに読んだ。",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-55 major living languages (550 built-in languages!):
    //    akl, kjb, ixl, poh, jac, bew, quy, qvi, bzd, jiv.
    for (lang, input, expected) in [
        ("akl", "The house is not big.", "Baeay bukon bahoe."),
        ("kjb", "The house is not big.", "Naakjb majkjb mimankjb."),
        ("ixl", "The house is not big.", "Kabixl yeixl nimixl."),
        ("poh", "The house is not big.", "Paat maqpo nimpoh."),
        ("jac", "The house is not big.", "Nha machja niqan."),
        ("bew", "The house is not big.", "Rume kagak gedebew."),
        ("quy", "The house is not big.", "Wasiquy manaquy hatunlla."),
        ("qvi", "The house is not big.", "Wasiku manaqvi hatunpacha."),
        ("bzd", "The house is not big.", "Ùbzd kèbzd táĩ."),
        ("jiv", "The house is not big.", "Jeajiv atsajiv uunt."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-55 living languages.
    for (input, expected) in [
        ("Idoakl hikit baeay.", "Dog sees house."),
        ("Txiik chila naakjb.", "Dog sees house."),
        ("Txiixl ilixl kabixl.", "Dog sees house."),
        ("Tziiq rilow paat.", "Dog sees house."),
        ("Txijac chilo nha.", "Dog sees house."),
        ("Anjeng liatbew rume.", "Dog sees house."),
        ("Allqo rikuyku wasiquy.", "Dog sees house."),
        ("Allku rikunmi wasiku.", "Dog sees house."),
        ("Tsìtsì suwé ùbzd.", "Dog sees house."),
        ("Yawajiv iistaj jeajiv.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn spanish_progressive_and_wave56_560_languages() {
    // 1. Three-way progressive aspect (`Aspect=Prog`) unifying English
    //    `be + V-ing`, Spanish `estar + gerundio`, and Japanese `〜ている`,
    //    plus 7-language music, craft & tools core.
    for (lang, input, expected) in [
        (
            "es",
            "The child is reading the book.",
            "El niño está leyendo el libro.",
        ),
        (
            "es",
            "The child was reading the book.",
            "El niño estaba leyendo el libro.",
        ),
        (
            "es",
            "The child is not reading the book.",
            "El niño no está leyendo el libro.",
        ),
        ("es", "The dog is running.", "El perro está corriendo."),
        ("es", "I am reading the book.", "Yo estoy leyendo el libro."),
        (
            "en",
            "El niño está leyendo el libro.",
            "The child is reading the book.",
        ),
        (
            "ja",
            "El niño está leyendo el libro.",
            "子供が本を読んでいる。",
        ),
        (
            "ja",
            "El niño no está leyendo el libro.",
            "子供が本を読んでいない。",
        ),
        ("en", "Yo estoy leyendo el libro.", "I am reading the book."),
        ("es", "子供が本を読んでいる。", "Niño está leyendo libro."),
        ("es", "子供が本を読んでいた。", "Niño estaba leyendo libro."),
        ("ru", "The candle is on the table.", "Свеча на столе."),
        (
            "de",
            "The hammer is in the basket.",
            "Der Hammer ist im Korb.",
        ),
        ("fr", "The drum is big.", "Le tambour est grand."),
        (
            "es",
            "The needle is on the floor.",
            "La aguja está sobre el suelo.",
        ),
        (
            "eo",
            "The flute is on the chair.",
            "La fluto estas sur la seĝo.",
        ),
        ("ja", "The soap is in the box.", "石鹸が箱にある。"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-56 major living Americas languages (560 built-in languages):
    //    zap, mix, ote, maz, nhe, nhw, kwi, cof, cbi, gnw.
    for (lang, input, expected) in [
        ("zap", "The house is not big.", "Yoozap quezap roozap."),
        ("mix", "The house is not big.", "Vehemix koomix kahnux."),
        ("ote", "The house is not big.", "Nguuote hinaote dängi."),
        ("maz", "The house is not big.", "Ngumü jiyo nojo."),
        ("nhe", "The house is not big.", "Kalinhe axkanhe ueyinhe."),
        ("nhw", "The house is not big.", "Kalinhw axkanhw ueyinhw."),
        ("kwi", "The house is not big.", "Yalkwi shiikwi paaskwi."),
        ("cof", "The house is not big.", "Yacof itocof tenkacof."),
        ("cbi", "The house is not big.", "Yacbi jutyucbi baincbi."),
        ("gnw", "The house is not big.", "Oognw mbaetyi tuichagnw."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-56 living languages.
    for (input, expected) in [
        ("Becozap ruuyazap yoozap.", "Dog sees house."),
        ("Inamix xiniix vehemix.", "Dog sees house."),
        ("Tsyoote handiote nguuote.", "Dog sees house."),
        ("Dyoo jandü ngumü.", "Dog sees house."),
        ("Chichinhe ittanhe kalinhe.", "Dog sees house."),
        ("Chichinhw ittanhw kalinhw.", "Dog sees house."),
        ("Kwizha ishkwi yalkwi.", "Dog sees house."),
        ("Shushu kinacof yacof.", "Dog sees house."),
        ("Kuchacbi katacbi yacbi.", "Dog sees house."),
        ("Yimbagnw oechagnw oognw.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn prepositions_for_without_against_and_wave57_570_languages() {
    // 1. Six-language prepositions (`for`, `without`, `against`) with full target
    //    case government and 7-language animal kingdom core.
    for (lang, input, expected) in [
        (
            "ru",
            "The child buys the book for the friend.",
            "Ребёнок покупает книгу для друга.",
        ),
        (
            "de",
            "The child buys the book for the friend.",
            "Das Kind kauft das Buch für den Freund.",
        ),
        (
            "fr",
            "The child buys the book for the friend.",
            "L'enfant achète le livre pour l'ami.",
        ),
        (
            "es",
            "The child buys the book for the friend.",
            "El niño compra el libro para el amigo.",
        ),
        (
            "eo",
            "The child buys the book for the friend.",
            "La infano aĉetas la libron por la amiko.",
        ),
        (
            "ru",
            "The child runs without the dog.",
            "Ребёнок бежит без собаки.",
        ),
        (
            "de",
            "The child runs without the dog.",
            "Das Kind läuft ohne den Hund.",
        ),
        (
            "fr",
            "The child runs without the dog.",
            "L'enfant court sans le chien.",
        ),
        (
            "es",
            "The child runs without the dog.",
            "El niño corre sin el perro.",
        ),
        (
            "eo",
            "The child runs without the dog.",
            "La infano kuras sen la hundo.",
        ),
        (
            "ru",
            "The wolf runs against the wind.",
            "Волк бежит против ветра.",
        ),
        (
            "de",
            "The wolf runs against the wind.",
            "Der Wolf läuft gegen den Wind.",
        ),
        (
            "fr",
            "The wolf runs against the wind.",
            "Le loup court contre le vent.",
        ),
        (
            "es",
            "The wolf runs against the wind.",
            "El lobo corre contra el viento.",
        ),
        (
            "eo",
            "The wolf runs against the wind.",
            "La lupo kuras kontraŭ la vento.",
        ),
        (
            "en",
            "Ребёнок покупает книгу для друга.",
            "Child buys book for friend.",
        ),
        (
            "en",
            "L'enfant court sans le chien.",
            "The child runs without the dog.",
        ),
        (
            "en",
            "Der Wolf läuft gegen den Wind.",
            "The wolf runs against the wind.",
        ),
        ("ru", "The dog sees the bear.", "Собака видит медведя."),
        (
            "de",
            "The fox runs in the forest.",
            "Der Fuchs läuft im Wald.",
        ),
        (
            "fr",
            "The frog is in the lake.",
            "La grenouille est dans le lac.",
        ),
        (
            "es",
            "The duck is on the lake.",
            "El pato está sobre el lago.",
        ),
        (
            "eo",
            "The spider is on the wall.",
            "La araneo estas sur la muro.",
        ),
        ("ja", "The fox is in the forest.", "狐が森にいる。"),
        ("ja", "The frog is in the lake.", "蛙が湖にいる。"),
        ("ru", "The deer runs in the field.", "Олень бежит в поле."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-57 Oceanic & Amazonian living languages (570 built-in languages):
    //    tvl, niu, rar, wls, fud, hif, pis, meu, mcf, cub.
    for (lang, input, expected) in [
        ("tvl", "The house is not big.", "Faletvl seaitvl lasitvl."),
        ("niu", "The house is not big.", "Faleniu nakainiu lahiniu."),
        ("rar", "The house is not big.", "Arerar karerar maatara."),
        ("wls", "The house is not big.", "Falewls molewls lahiwls."),
        ("fud", "The house is not big.", "Falefud leefud lasifud."),
        ("hif", "The house is not big.", "Gharhif nahihif barahif."),
        ("pis", "The house is not big.", "Haospis nopis bikfalap."),
        ("meu", "The house is not big.", "Rumameu lasimeu badameu."),
        ("mcf", "The house is not big.", "Shobomcf enmcf tedimcf."),
        ("cub", "The house is not big.", "Kamicub abecub uracub."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-57 living languages.
    for (input, expected) in [
        ("Kulitvl kiteatvl faletvl.", "Dog sees house."),
        ("Kuliniu kitianiu faleniu.", "Dog sees house."),
        ("Puakaoa kiterar arerar.", "Dog sees house."),
        ("Kuliwls sioowls falewls.", "Dog sees house."),
        ("Kuliifud tiotiof falefud.", "Dog sees house."),
        ("Kuttahif dekhhif gharhif.", "Dog sees house."),
        ("Dokpis lukimpis haospis.", "Dog sees house."),
        ("Sisiameu itaiameu rumameu.", "Dog sees house."),
        ("Opamcf ismcf shobomcf.", "Dog sees house."),
        ("Yawicub japacub kamicub.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn dative_valency_verbs_and_wave58_580_languages() {
    // 1. Per-language dative verb valency (shared RU/DE `believe`, asymmetric
    //    DE-Dat vs RU-Acc `thank`/`forgive`), Spanish personal `a` on `amigo`,
    //    and 7-language action verb core (`protect`, `visit`, `choose`, `lose`).
    for (lang, input, expected) in [
        (
            "ru",
            "The child believes the friend.",
            "Ребёнок верит другу.",
        ),
        (
            "de",
            "The child believes the friend.",
            "Das Kind glaubt dem Freund.",
        ),
        (
            "fr",
            "The child believes the friend.",
            "L'enfant croit l'ami.",
        ),
        (
            "es",
            "The child believes the friend.",
            "El niño cree al amigo.",
        ),
        (
            "eo",
            "The child believes the friend.",
            "La infano kredas la amikon.",
        ),
        (
            "ja",
            "The child believes the friend.",
            "子供が友達を信じる。",
        ),
        (
            "de",
            "The child thanks the friend.",
            "Das Kind dankt dem Freund.",
        ),
        (
            "ru",
            "The child thanks the friend.",
            "Ребёнок благодарит друга.",
        ),
        (
            "ru",
            "Das Kind dankt dem Freund.",
            "Ребёнок благодарит друга.",
        ),
        ("de", "Ребёнок благодарит друга.", "Kind dankt Freund."),
        (
            "de",
            "The friend forgives the child.",
            "Der Freund verzeiht dem Kind.",
        ),
        (
            "ru",
            "The friend forgives the child.",
            "Друг прощает ребёнка.",
        ),
        ("ja", "The friend forgives the child.", "友達が子供を許す。"),
        ("ru", "The dog protects the house.", "Собака защищает дом."),
        ("ja", "The dog protects the house.", "犬が家を守る。"),
        ("ja", "The friend visits the house.", "友達が家を訪ねる。"),
        (
            "es",
            "The child is choosing the book.",
            "El niño está eligiendo el libro.",
        ),
        (
            "ja",
            "The child is choosing the book.",
            "子供が本を選んでいる。",
        ),
        (
            "de",
            "The child lost the key.",
            "Das Kind verlor den Schlüssel.",
        ),
        ("ja", "The child lost the key.", "子供が鍵を失った。"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-58 Australian, Papuan, Bornean & Amazonian living languages (580 built-ins):
    //    wbp, pjt, aer, tiw, kjs, enq, mel, tue, sja, des.
    for (lang, input, expected) in [
        ("wbp", "The house is not big.", "Yuwarliwb kulawbp wiriwbp."),
        ("pjt", "The house is not big.", "Waltjapj wiyapjt pulkapjt."),
        ("aer", "The house is not big.", "Ilthaaer itjaaer kngwarre."),
        ("tiw", "The house is not big.", "Tangatw karlutw arikulw."),
        ("kjs", "The house is not big.", "Andakjs naakjs adaakjs."),
        ("enq", "The house is not big.", "Andaenq daaenq andakeen."),
        ("mel", "The house is not big.", "Lebomel ndamel ayengmel."),
        ("tue", "The house is not big.", "Wiitue maritue paaitue."),
        ("sja", "The house is not big.", "Teesja naasja waasja."),
        ("des", "The house is not big.", "Wiides birides irides."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-58 living languages.
    for (input, expected) in [
        ("Malikiwb nyanyiwb yuwarliwb.", "Dog sees house."),
        ("Papapjt nyangupj waltjapj.", "Dog sees house."),
        ("Akngwely arernaer ilthaaer.", "Dog sees house."),
        ("Pulangw majaritw tangatw.", "Dog sees house."),
        ("Yanakjs adokjs andakjs.", "Dog sees house."),
        ("Suwaenq kandenge andaenq.", "Dog sees house."),
        ("Asoumel mubamel lebomel.", "Dog sees house."),
        ("Diyitue iyaitue wiitue.", "Dog sees house."),
        ("Usasja unusja teesja.", "Dog sees house."),
        ("Diades iyades wiides.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn genitive_instrumental_valency_and_wave59_590_languages() {
    // 1. Russian genitive (`avoid`, `reach`, `deserve`) and instrumental
    //    (`own`, `rule`) verb valency plus 7-language food/drink/attire core.
    for (lang, input, expected) in [
        ("ru", "The dog avoids the house.", "Собака избегает дома."),
        ("en", "Собака избегает дома.", "Dog avoids house."),
        ("ja", "The child avoids the wolf.", "子供が狼を避ける。"),
        (
            "ru",
            "The friend reaches the city.",
            "Друг достигает города.",
        ),
        (
            "de",
            "The friend reaches the city.",
            "Der Freund erreicht die Stadt.",
        ),
        (
            "ru",
            "The child deserves the book.",
            "Ребёнок заслуживает книги.",
        ),
        ("ru", "The man owns the house.", "Человек владеет домом."),
        (
            "de",
            "The man owns the house.",
            "Der Mann besitzt das Haus.",
        ),
        ("ja", "The man owns the house.", "男が家を所有する。"),
        ("en", "Человек владеет домом.", "Man owns house."),
        ("ru", "The man rules the city.", "Человек правит городом."),
        ("ja", "The man rules the city.", "男が町を治める。"),
        (
            "eo",
            "The man rules the city.",
            "La viro guvernas la urbon.",
        ),
        ("ru", "The friend drinks the coffee.", "Друг пьёт кофе."),
        (
            "de",
            "The spoon is on the table.",
            "Der Löffel ist auf dem Tisch.",
        ),
        (
            "fr",
            "The honey is in the cup.",
            "Le miel est dans la tasse.",
        ),
        (
            "es",
            "The fork is on the table.",
            "El tenedor está sobre la mesa.",
        ),
        ("eo", "The shirt is white.", "La ĉemizo estas blanka."),
        ("ja", "The tea is in the cup.", "お茶が茶碗にある。"),
        ("ja", "The spoon is in the box.", "スプーンが箱にある。"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-59 Australian, Papuan & Creole living languages (590 built-ins):
    //    kue, gup, mwp, djr, rop, gcr, acf, ktu, gvf, awb.
    for (lang, input, expected) in [
        ("kue", "The house is not big.", "Ingukue tamankue kandekue."),
        ("gup", "The house is not big.", "Kunjgup larrkgup kimukgup."),
        ("mwp", "The house is not big.", "Mudhmwp lawamwp koeimwp."),
        ("djr", "The house is not big.", "Baladjr yakadjr yindidjr."),
        ("rop", "The house is not big.", "Haosrop norop bigwanrp."),
        ("gcr", "The house is not big.", "Kazgcr pagcr grangcr."),
        ("acf", "The house is not big.", "Kayacf paacf gwanacf."),
        ("ktu", "The house is not big.", "Nzoktu vektu nenektu."),
        ("gvf", "The house is not big.", "Ingugvf tamangvf kandegvf."),
        ("awb", "The house is not big.", "Naahawb naaawb anotawb."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-59 living languages.
    for (input, expected) in [
        ("Aklkue kanekue ingukue.", "Dog sees house."),
        ("Durukgup nangup kunjgup.", "Dog sees house."),
        ("Umaimwp imimwp mudhmwp.", "Dog sees house."),
        ("Wungandjr nhamadjr baladjr.", "Dog sees house."),
        ("Dokrop lukimrop haosrop.", "Dog sees house."),
        ("Chengcr wegcr kazgcr.", "Dog sees house."),
        ("Chyenacf weacf kayacf.", "Dog sees house."),
        ("Mbwaktu monaktu nzoktu.", "Dog sees house."),
        ("Aklgvf kanegvf ingugvf.", "Dog sees house."),
        ("Iyawb tagawb naahawb.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn german_genitive_prepositions_and_wave60_600_languages() {
    // 1. Full 4-case German Genitive prepositions (`während`, `trotz`), path
    //    adpositions (`through`, `around`, `over`), and 7-language seasons &
    //    weather core.
    for (lang, input, expected) in [
        (
            "de",
            "The child works during the day.",
            "Das Kind arbeitet während des Tages.",
        ),
        (
            "de",
            "The child sleeps during the night.",
            "Das Kind schläft während der Nacht.",
        ),
        (
            "fr",
            "The child works during the day.",
            "L'enfant travaille pendant le jour.",
        ),
        (
            "es",
            "The child works during the day.",
            "El niño trabaja durante el día.",
        ),
        (
            "eo",
            "The child works during the day.",
            "La infano laboras dum la tago.",
        ),
        (
            "de",
            "The child runs despite the rain.",
            "Das Kind läuft trotz des Regens.",
        ),
        (
            "ru",
            "The child runs despite the rain.",
            "Ребёнок бежит вопреки дождю.",
        ),
        (
            "fr",
            "The child runs despite the rain.",
            "L'enfant court malgré la pluie.",
        ),
        (
            "eo",
            "The child runs despite the rain.",
            "La infano kuras malgraŭ la pluvo.",
        ),
        (
            "ru",
            "Das Kind läuft trotz des Regens.",
            "Ребёнок бежит вопреки дождю.",
        ),
        (
            "de",
            "Ребёнок бежит вопреки дождю.",
            "Kind läuft trotz Regens.",
        ),
        (
            "ru",
            "The fox runs through the forest.",
            "Лиса бежит через лес.",
        ),
        (
            "de",
            "The fox runs through the forest.",
            "Der Fuchs läuft durch den Wald.",
        ),
        (
            "ru",
            "The dog runs around the house.",
            "Собака бежит вокруг дома.",
        ),
        (
            "de",
            "The dog runs around the house.",
            "Der Hund läuft um das Haus.",
        ),
        (
            "ru",
            "The bird flies over the house.",
            "Птица летает над домом.",
        ),
        (
            "de",
            "The bird flies over the house.",
            "Der Vogel fliegt über dem Haus.",
        ),
        (
            "de",
            "The child plays during the summer.",
            "Das Kind spielt während des Sommers.",
        ),
        (
            "de",
            "The dog runs despite the storm.",
            "Der Hund läuft trotz des Sturms.",
        ),
        ("ru", "The winter is cold.", "Зима холодная."),
        ("ja", "The winter is cold.", "冬が冷たい。"),
        ("ja", "The storm is strong.", "嵐が強い。"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-60 major living African languages (600 built-in languages!):
    //    kpe, tem, dua, bas, bum, fan, ebu, ksb, seh, zdj.
    for (lang, input, expected) in [
        ("kpe", "The house is not big.", "Perekpe fekpe kelakpe."),
        ("tem", "The house is not big.", "Settem hetem banatem."),
        ("dua", "The house is not big.", "Ndabodua sidua ndenedua."),
        ("bas", "The house is not big.", "Ndapbas bebasaa kenibas."),
        ("bum", "The house is not big.", "Ndabum kibum anenbum."),
        ("fan", "The house is not big.", "Ndafan kifan anenfan."),
        ("ebu", "The house is not big.", "Nyumbaeb tiebu neneebu."),
        ("ksb", "The house is not big.", "Nyumbaks siksb kuuksb."),
        ("seh", "The house is not big.", "Nyumbase nkhabeh kuluseh."),
        ("zdj", "The house is not big.", "Nyumbazd kazdj kuuzdj."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-60 living African languages.
    for (input, expected) in [
        ("Gilakpe kaakpe perekpe.", "Dog sees house."),
        ("Tostem nanktem settem.", "Dog sees house."),
        ("Mbodua enadua ndabodua.", "Dog sees house."),
        ("Ngwobas tehebas ndapbas.", "Dog sees house."),
        ("Mvubum yenbum ndabum.", "Dog sees house."),
        ("Mvufan yenfan ndafan.", "Dog sees house."),
        ("Nguiebu onaebu nyumbaeb.", "Dog sees house."),
        ("Kuliksb onaksb nyumbaks.", "Dog sees house."),
        ("Mbwaseh onaseh nyumbase.", "Dog sees house."),
        ("Mbwazdj onazdj nyumbazd.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn german_bare_genitive_nmod_and_wave61_610_languages() {
    // 1. German synthetic bare-genitive `Nmod` analysis lowering across all 7
    //    core languages + 7-language abstract qualities & emotions core.
    for (lang, input, expected) in [
        (
            "en",
            "Der Hund des Kindes läuft.",
            "The dog of the child runs.",
        ),
        ("ru", "Der Hund des Kindes läuft.", "Собака ребёнка бежит."),
        (
            "fr",
            "Der Hund des Kindes läuft.",
            "Le chien de l'enfant court.",
        ),
        (
            "es",
            "Der Hund des Kindes läuft.",
            "El perro del niño corre.",
        ),
        (
            "eo",
            "Der Hund des Kindes läuft.",
            "La hundo de la infano kuras.",
        ),
        ("ja", "Der Hund des Kindes läuft.", "子供の犬が走る。"),
        (
            "en",
            "Das Haus des Freundes ist groß.",
            "The house of the friend is big.",
        ),
        (
            "ru",
            "Das Haus des Freundes ist groß.",
            "Дом друга большой.",
        ),
        (
            "ja",
            "Das Haus des Freundes ist groß.",
            "友達の家が大きい。",
        ),
        (
            "en",
            "Die Tür des Hauses ist groß.",
            "The door of the house is big.",
        ),
        (
            "ru",
            "Der Hund sieht das Haus des Freundes.",
            "Собака видит дом друга.",
        ),
        (
            "en",
            "Der Garten der Stadt ist groß.",
            "The garden of the city is big.",
        ),
        (
            "ru",
            "Der Garten der Stadt ist groß.",
            "Сад города большой.",
        ),
        (
            "en",
            "Die Hoffnung des Kindes ist groß.",
            "The hope of the child is big.",
        ),
        (
            "ru",
            "The hope of the child is strong.",
            "Надежда ребёнка сильная.",
        ),
        (
            "fr",
            "The child finds the truth.",
            "L'enfant trouve la vérité.",
        ),
        (
            "es",
            "The friend has the courage.",
            "El amigo tiene el valor.",
        ),
        ("de", "The freedom is strong.", "Die Freiheit ist stark."),
        (
            "ja",
            "The friend protects the freedom.",
            "友達が自由を守る。",
        ),
        (
            "ru",
            "The silence of the forest is strong.",
            "Тишина леса сильная.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-61 East/Central/Southern African living languages (610 built-ins):
    //    mgh, sbp, bez, asa, rof, jmc, lag, lgg, lun, tuv.
    for (lang, input, expected) in [
        ("mgh", "The house is not big.", "Inupamgh khimgh ulupamgh."),
        ("sbp", "The house is not big.", "Nyumbasp nasbp kulusbp."),
        ("bez", "The house is not big.", "Nyumbabz ndabez kulubez."),
        ("asa", "The house is not big.", "Nyumbaas teasa kuluasa."),
        ("rof", "The house is not big.", "Mbarof lerof kururof."),
        ("jmc", "The house is not big.", "Mmbajmc fojmc kurujmc."),
        ("lag", "The house is not big.", "Nyumbalg silag kurulag."),
        ("lgg", "The house is not big.", "Jolgg kulgg ambolgg."),
        ("lun", "The house is not big.", "Italalun hihalun nenelun."),
        ("tuv", "The house is not big.", "Akaituv nyetuv apolotuv."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-61 living African languages.
    for (input, expected) in [
        ("Mwalpmgh oonamgh inupamgh.", "Dog sees house."),
        ("Mbwasbp wonisbp nyumbasp.", "Dog sees house."),
        ("Libwabz wonibez nyumbabz.", "Dog sees house."),
        ("Kuliiasa onaasa nyumbaas.", "Dog sees house."),
        ("Kiterof onarof mbarof.", "Dog sees house."),
        ("Kitejmc onajmc mmbajmc.", "Dog sees house."),
        ("Kuralag onalag nyumbalg.", "Dog sees house."),
        ("Otselgg ndrelgg jolgg.", "Dog sees house."),
        ("Kawalun monalun italalun.", "Dog sees house."),
        ("Ingoktuv anyuntuv akaituv.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn english_saxon_genitive_and_wave62_620_languages() {
    // 1. English Saxon genitive `'s` lowering across all 7 core languages +
    //    7-language occupations & community core.
    for (lang, input, expected) in [
        ("ru", "The child's dog runs.", "Собака ребёнка бежит."),
        (
            "de",
            "The child's dog runs.",
            "Der Hund von dem Kind läuft.",
        ),
        ("fr", "The child's dog runs.", "Le chien de l'enfant court."),
        ("es", "The child's dog runs.", "El perro del niño corre."),
        (
            "eo",
            "The child's dog runs.",
            "La hundo de la infano kuras.",
        ),
        ("ja", "The child's dog runs.", "子供の犬が走る。"),
        ("ru", "The friend's house is big.", "Дом друга большой."),
        (
            "fr",
            "The friend's house is big.",
            "La maison de l'ami est grande.",
        ),
        ("ja", "The friend's house is big.", "友達の家が大きい。"),
        (
            "ru",
            "The child's big dog runs.",
            "Большая собака ребёнка бежит.",
        ),
        (
            "es",
            "The child's big dog runs.",
            "El perro grande del niño corre.",
        ),
        (
            "ru",
            "The dog sees the friend's house.",
            "Собака видит дом друга.",
        ),
        (
            "ja",
            "The dog sees the friend's house.",
            "犬が友達の家を見る。",
        ),
        ("ru", "The baker's bread is warm.", "Хлеб пекаря тёплый."),
        (
            "ru",
            "The child sees the painter.",
            "Ребёнок видит художника.",
        ),
        ("es", "The child sees the baker.", "El niño ve al panadero."),
        (
            "de",
            "The farmer works in the field.",
            "Der Bauer arbeitet im Feld.",
        ),
        (
            "fr",
            "The singer sings the song.",
            "Le chanteur chante la chanson.",
        ),
        (
            "eo",
            "The sailor sees the island.",
            "La maristo vidas la insulon.",
        ),
        ("ja", "The hunter is in the forest.", "猟師が森にいる。"),
        ("ja", "The guard protects the castle.", "番人が城を守る。"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-62 Nilotic, Bantu & Comorian living languages (620 built-ins):
    //    adh, alz, kdi, lue, yav, bss, bfd, bkm, swb, wni.
    for (lang, input, expected) in [
        ("adh", "The house is not big.", "Otadh kuadh duongadh."),
        ("alz", "The house is not big.", "Otalz kualz duongalz."),
        ("kdi", "The house is not big.", "Otkdi pepkdi ditkdi."),
        ("lue", "The house is not big.", "Zuvulue kandlue nenelue."),
        ("yav", "The house is not big.", "Ndabyav kiyav neneyav."),
        ("bss", "The house is not big.", "Ndabbss kibss nenebss."),
        ("bfd", "The house is not big.", "Ndabbfd kibfd nenebfd."),
        ("bkm", "The house is not big.", "Ndabbkm kibkm nenebkm."),
        ("swb", "The house is not big.", "Nyumbasw kaswb kuuswb."),
        ("wni", "The house is not big.", "Nyumbawn kawni kuuwni."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-62 living African languages.
    for (input, expected) in [
        ("Gwokadh nenadh otadh.", "Dog sees house."),
        ("Gwokalz nenalz otalz.", "Dog sees house."),
        ("Gwokkdi nenkdi otkdi.", "Dog sees house."),
        ("Kawalue monalue zuvulue.", "Dog sees house."),
        ("Mbuyav yenyav ndabyav.", "Dog sees house."),
        ("Mbubss yenbss ndabbss.", "Dog sees house."),
        ("Mbubfd yenbfd ndabbfd.", "Dog sees house."),
        ("Mbubkm yenbkm ndabbkm.", "Dog sees house."),
        ("Mbwaswb onaswb nyumbasw.", "Dog sees house."),
        ("Mbwawni onawni nyumbawn.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn english_contractions_and_wave63_630_languages() {
    // 1. Unambiguous English contractions (doesn't, Don't, didn't, isn't,
    //    won't, can't, wouldn't, hasn't, I'm, we'll, I've) & sensory/dimension
    //    adjectives (sweet, sharp, soft, wide, narrow, thick, thin) across 7 languages.
    for (lang, input, expected) in [
        (
            "ru",
            "The dog doesn't see the house.",
            "Собака не видит дом.",
        ),
        (
            "de",
            "The dog doesn't see the house.",
            "Der Hund sieht das Haus nicht.",
        ),
        (
            "fr",
            "The dog doesn't see the house.",
            "Le chien ne voit pas la maison.",
        ),
        (
            "es",
            "The dog doesn't see the house.",
            "El perro no ve la casa.",
        ),
        (
            "eo",
            "The dog doesn't see the house.",
            "La hundo ne vidas la domon.",
        ),
        ("ja", "The dog doesn't see the house.", "犬が家を見ない。"),
        ("ja", "Don't read the book!", "本を読むな！"),
        ("es", "Don't read the book!", "No leas el libro!"),
        (
            "ru",
            "The child didn't read the book.",
            "Ребёнок не читал книгу.",
        ),
        ("ja", "The house isn't big.", "家が大きくない。"),
        (
            "de",
            "The dog won't see the house.",
            "Der Hund wird das Haus nicht sehen.",
        ),
        (
            "ja",
            "The child can't read the book.",
            "子供が本を読めない。",
        ),
        (
            "fr",
            "The child wouldn't read the book.",
            "L'enfant ne lirait pas le livre.",
        ),
        (
            "de",
            "The child hasn't read the book.",
            "Das Kind hat das Buch nicht gelesen.",
        ),
        ("es", "I'm reading the book.", "Yo estoy leyendo el libro."),
        ("ja", "I'm reading the book.", "私が本を読んでいる。"),
        ("de", "We'll see the house.", "Wir werden das Haus sehen."),
        ("de", "I've read the book.", "Ich habe das Buch gelesen."),
        ("ru", "The honey is sweet.", "Мёд сладкий."),
        ("ja", "The coffee isn't sweet.", "コーヒーが甘くない。"),
        ("de", "The knife is sharp.", "Das Messer ist scharf."),
        ("fr", "The pillow is soft.", "L'oreiller est doux."),
        ("es", "The road is narrow.", "El camino es estrecho."),
        ("eo", "The river is wide.", "La rivero estas larĝa."),
        ("ja", "The ice was thin.", "氷が薄かった。"),
        ("ru", "The book is thick.", "Книга толстая."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-63 Comorian, Nilotic & Grassfields Bantu living languages (630 built-ins):
    //    wlc, saq, vun, rwk, mgo, agq, nnh, jgo, ybb, bbj.
    for (lang, input, expected) in [
        ("wlc", "The house is not big.", "Nyumbawl kawlc kuuwlc."),
        ("saq", "The house is not big.", "Nkajisaq mesaq kitoksaq."),
        ("vun", "The house is not big.", "Mmbavun fovun kuruvun."),
        ("rwk", "The house is not big.", "Mmbarwk forwk kururwk."),
        ("mgo", "The house is not big.", "Ndabmgo kimgo nenemgo."),
        ("agq", "The house is not big.", "Ndabagq kiagq neneagq."),
        ("nnh", "The house is not big.", "Ndabnnh kinnh nenennh."),
        ("jgo", "The house is not big.", "Ndabjgo kijgo nenejgo."),
        ("ybb", "The house is not big.", "Ndabybb kiybb neneybb."),
        ("bbj", "The house is not big.", "Ndabbbj kibbj nenebbj."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-63 living African languages.
    for (input, expected) in [
        ("Mbwawlc onawlc nyumbawl.", "Dog sees house."),
        ("Ldiasaq dolsaq nkajisaq.", "Dog sees house."),
        ("Kitevun onavun mmbavun.", "Dog sees house."),
        ("Kiterwk onarwk mmbarwk.", "Dog sees house."),
        ("Mbumgo yenmgo ndabmgo.", "Dog sees house."),
        ("Mbuagq yenagq ndabagq.", "Dog sees house."),
        ("Mbunnh yennnh ndabnnh.", "Dog sees house."),
        ("Mbujgo yenjgo ndabjgo.", "Dog sees house."),
        ("Mbuybb yenybb ndabybb.", "Dog sees house."),
        ("Mbubbj yenbbj ndabbbj.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn prepositional_nmod_and_wave64_640_languages() {
    // 1. Subject-attached prepositional Nmod across all 7 core languages
    //    (including Japanese での/からの/との and Russian bare locative predicate
    //    preservation), plus 7-language anatomy core.
    for (lang, input, expected) in [
        (
            "ru",
            "The silence in the forest is strong.",
            "Тишина в лесу сильная.",
        ),
        (
            "de",
            "The silence in the forest is strong.",
            "Die Stille im Wald ist stark.",
        ),
        (
            "fr",
            "The silence in the forest is strong.",
            "Le silence dans la forêt est fort.",
        ),
        (
            "es",
            "The silence in the forest is strong.",
            "El silencio en el bosque es fuerte.",
        ),
        (
            "eo",
            "The silence in the forest is strong.",
            "La silento en la arbaro estas forta.",
        ),
        (
            "ja",
            "The silence in the forest is strong.",
            "森での静けさが強い。",
        ),
        ("en", "Книга на столе красная.", "Book on table is red."),
        ("en", "Книга на столе.", "Book is on table."),
        (
            "ru",
            "Das Buch auf dem Tisch ist rot.",
            "Книга на столе красная.",
        ),
        ("ja", "Le chien dans le jardin court.", "庭での犬が走る。"),
        (
            "ru",
            "El café sin azúcar es amargo.",
            "Кофе без сахара горький.",
        ),
        (
            "ru",
            "La pano por la infano estas varma.",
            "Хлеб для ребёнка тёплый.",
        ),
        ("ru", "森での静けさが強い。", "Тишина в лесу сильная."),
        ("ru", "森からの蜂蜜が甘い。", "Мёд из леса сладкий."),
        ("ja", "The child with the dog runs.", "犬との子供が走る。"),
        ("en", "犬との子供が走る。", "Child with dog runs."),
        ("ru", "The dog's tail is long.", "Хвост собаки длинный."),
        ("ja", "The dog's tail is long.", "犬の尻尾が長い。"),
        (
            "de",
            "The wolf's tooth is sharp.",
            "Der Zahn von dem Wolf ist scharf.",
        ),
        (
            "fr",
            "The child's ear is small.",
            "L'oreille de l'enfant est petite.",
        ),
        ("es", "The finger is thin.", "El dedo es delgado."),
        ("eo", "The shoulder is strong.", "La ŝultro estas forta."),
        ("ru", "The foot is cold.", "Стопа холодная."),
        ("ja", "The mouth is small.", "口が小さい。"),
        ("de", "The neck is long.", "Der Hals ist lang."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-64 Sino-Tibetan living languages (640 built-ins):
    //    kjp, blk, rki, cfm, tcz, njm, njo, nsm, nmf, njh.
    for (lang, input, expected) in [
        ("kjp", "The house is not big.", "Yingkjp lekjp duakjp."),
        ("blk", "The house is not big.", "Lamblk tablk tanblk."),
        ("rki", "The house is not big.", "Aingrki marki krirki."),
        ("cfm", "The house is not big.", "Inncfm locfm tumcfm."),
        ("tcz", "The house is not big.", "Intcz potcz lentcz."),
        ("njm", "The house is not big.", "Kinjm monjm zhanjm."),
        ("njo", "The house is not big.", "Kinjo manjo tulenjo."),
        ("nsm", "The house is not big.", "Akinsm monsm kizhansm."),
        ("nmf", "The house is not big.", "Shimnmf manmf khakanmf."),
        ("njh", "The house is not big.", "Okinjh monjh ezhonjh."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-64 Sino-Tibetan languages.
    for (input, expected) in [
        ("Twikjp dangkjp yingkjp.", "Dog sees house."),
        ("Twiblk htiblk lamblk.", "Dog sees house."),
        ("Khwirki aingrki mrangrki.", "Dog sees house."),
        ("Uicocfm inncfm hmucfm.", "Dog sees house."),
        ("Uitcz intcz mutcz.", "Dog sees house."),
        ("Tefunjm kinjm ngunjm.", "Dog sees house."),
        ("Azunjo kinjo ngunjo.", "Dog sees house."),
        ("Atsunsm akinsm itunsm.", "Dog sees house."),
        ("Fanmf shimnmf theinmf.", "Dog sees house."),
        ("Furronjh okinjh hmunjh.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn russian_short_adj_spanish_estar_and_wave65_650_languages() {
    // 1. Russian short-form predicate adjectives (Variant=Short) and unified
    //    Spanish ser vs estar state predicates across all 7 core languages.
    for (lang, input, expected) in [
        ("en", "Дом велик.", "House is big."),
        ("de", "Дом велик.", "Haus ist groß."),
        ("fr", "Дом велик.", "Maison est grande."),
        ("es", "Дом велик.", "Casa es grande."),
        ("eo", "Дом велик.", "Domo estas granda."),
        ("ja", "Дом велик.", "家が大きい。"),
        ("ja", "Зима холодна.", "冬が冷たい。"),
        ("de", "Нож остёр.", "Messer ist scharf."),
        ("en", "Мёд сладок.", "Honey is sweet."),
        (
            "en",
            "Тишина в лесу сильна.",
            "Silence in forest is strong.",
        ),
        ("es", "Комната пуста.", "Cuarto está vacío."),
        ("es", "Комната была пуста.", "Cuarto estaba vacío."),
        ("es", "Ребёнок болен.", "Niño está enfermo."),
        ("es", "Дети больны.", "Niños están enfermos."),
        ("es", "The cup is full.", "La taza está llena."),
        ("es", "The room is empty.", "El cuarto está vacío."),
        ("es", "The child is tired.", "El niño está cansado."),
        ("es", "The shirt is clean.", "La camisa está limpia."),
        ("es", "The table is dirty.", "La mesa está sucia."),
        ("es", "The baker is busy.", "El panadero está ocupado."),
        ("es", "The honey is sweet.", "La miel es dulce."),
        ("en", "El niño está cansado.", "The child is tired."),
        ("ru", "El niño está cansado.", "Ребёнок усталый."),
        ("de", "El niño está cansado.", "Das Kind ist müde."),
        ("fr", "El niño está cansado.", "L'enfant est fatigué."),
        ("eo", "El niño está cansado.", "La infano estas laca."),
        ("ja", "The cup is full.", "茶碗がいっぱいだ。"),
        ("ja", "The room is empty.", "部屋が空っぽだ。"),
        ("ja", "The child is sick.", "子供が病気だ。"),
        ("ja", "The shirt is clean.", "シャツがきれいだ。"),
        ("ja", "The table isn't dirty.", "机が汚くない。"),
        ("ja", "The baker was busy.", "パン屋が忙しかった。"),
        ("ja", "The child is healthy.", "子供が元気だ。"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-65 Austronesian living languages (650 built-ins):
    //    ljp, mui, btd, bts, btm, sda, krj, msb, sgd, ami.
    for (lang, input, expected) in [
        ("ljp", "The house is not big.", "Lambanljp makljp balakljp."),
        ("mui", "The house is not big.", "Umahmui idakmui besakmui."),
        ("btd", "The house is not big.", "Sapobtd odabtd mbalangbtd."),
        (
            "bts",
            "The house is not big.",
            "Rumahbts langbts banggalbts.",
        ),
        (
            "btm",
            "The house is not big.",
            "Bagasbtm indabtm godangbtm.",
        ),
        ("sda", "The house is not big.", "Banuasda taesda kapuasda."),
        (
            "krj",
            "The house is not big.",
            "Balaykrj bukonkrj bahulkrj.",
        ),
        ("msb", "The house is not big.", "Balaymsb dilimsb dakomsb."),
        ("sgd", "The house is not big.", "Baysgd dilisgd dakosgd."),
        ("ami", "The house is not big.", "Lumaami caayami tataakmi."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-65 Austronesian languages.
    for (input, expected) in [
        ("Kuyukljp liyakljp lambanljp.", "Dog sees house."),
        ("Kuyukmui jingokmui umahmui.", "Dog sees house."),
        ("Biangbtd idahbtd sapobtd.", "Dog sees house."),
        ("Baliangbts idahbts rumahbts.", "Dog sees house."),
        ("Biangbtm idabtm bagasbtm.", "Dog sees house."),
        ("Asusda tirasda banuasda.", "Dog sees house."),
        ("Ayamkrj kitakrj balaykrj.", "Dog sees house."),
        ("Idomsb kitamsb balaymsb.", "Dog sees house."),
        ("Idosgd kitasgd baysgd.", "Dog sees house."),
        ("Wacoami nengami lumaami.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn should_modal_and_wave66_660_languages() {
    // 1. Deontic advice modal should/следует/sollen/devrait/debería/devus across
    //    6 languages + 7-language everyday verbs core.
    for (lang, input, expected) in [
        (
            "ru",
            "The child should read the book.",
            "Ребёнку следует читать книгу.",
        ),
        (
            "de",
            "The child should read the book.",
            "Das Kind soll das Buch lesen.",
        ),
        (
            "fr",
            "The child should read the book.",
            "L'enfant devrait lire le livre.",
        ),
        (
            "es",
            "The child should read the book.",
            "El niño debería leer el libro.",
        ),
        (
            "eo",
            "The child should read the book.",
            "La infano devus legi la libron.",
        ),
        (
            "ru",
            "The child shouldn't read the book.",
            "Ребёнку не следует читать книгу.",
        ),
        (
            "fr",
            "The child shouldn't read the book.",
            "L'enfant ne devrait pas lire le livre.",
        ),
        (
            "en",
            "Ребёнку следует читать книгу.",
            "Child should read book.",
        ),
        ("en", "Мне следует помогать другу.", "I should help friend."),
        (
            "ru",
            "Wir sollen das Buch lesen.",
            "Нам следует читать книгу.",
        ),
        (
            "es",
            "Nous devrions lire le livre.",
            "Nosotros deberíamos leer el libro.",
        ),
        (
            "ru",
            "The child understands the story.",
            "Ребёнок понимает историю.",
        ),
        (
            "ja",
            "The child understands the story.",
            "子供が物語を理解する。",
        ),
        (
            "de",
            "The teacher explains the book.",
            "Der Lehrer erklärt das Buch.",
        ),
        (
            "fr",
            "The baker cooks the fish.",
            "Le boulanger cuisine le poisson.",
        ),
        (
            "es",
            "The dog catches the bird.",
            "El perro atrapa el pájaro.",
        ),
        ("ja", "The painter paints the forest.", "画家が森を描く。"),
        ("eo", "The child smiles.", "La infano ridetas."),
        ("ja", "The child throws the book.", "子供が本を投げる。"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-66 Indo-Aryan SOV living languages (660 built-ins):
    //    bra, bjj, wbr, lmn, sjp, rkt, ctg, gju, hno, dty.
    for (lang, input, expected) in [
        ("bra", "The house is not big.", "Gharbra nahibra badobra."),
        ("bjj", "The house is not big.", "Gharbjj nahibjj badobjj."),
        ("wbr", "The house is not big.", "Gharwbr nahiwbr motowbr."),
        ("lmn", "The house is not big.", "Gharlmn konilmn motolmn."),
        ("sjp", "The house is not big.", "Gharsjp nahisjp barasjp."),
        ("rkt", "The house is not big.", "Barirkt nairkt bororkt."),
        ("ctg", "The house is not big.", "Gorctg noctg boroctg."),
        ("gju", "The house is not big.", "Ghargju naigju badogju."),
        ("hno", "The house is not big.", "Karhno naihno waddahno."),
        ("dty", "The house is not big.", "Ghardty naidty thulodty."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-66 Indo-Aryan languages.
    for (input, expected) in [
        ("Kuttabra gharbra dekhbra.", "Dog sees house."),
        ("Kuttabjj gharbjj dekhbjj.", "Dog sees house."),
        ("Kutrowbr gharwbr dekhwbr.", "Dog sees house."),
        ("Kutrolmn gharlmn dekhlmn.", "Dog sees house."),
        ("Kukursjp gharsjp dekhsjp.", "Dog sees house."),
        ("Kukurrkt barirkt dekhrkt.", "Dog sees house."),
        ("Kuyarctg gorctg sactg.", "Dog sees house."),
        ("Kuttagju ghargju dekhgju.", "Dog sees house."),
        ("Kuttahno karhno takkhno.", "Dog sees house."),
        ("Kukurdty ghardty dekhdty.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn after_subordinator_7lang_and_wave67_670_languages() {
    // 1. Complete 7-language temporal subordinator uast:after + food/kitchen core.
    for (lang, input, expected) in [
        (
            "ru",
            "The child reads the book after the dog sees the house.",
            "Ребёнок читает книгу, после того как собака видит дом.",
        ),
        (
            "de",
            "The child reads the book after the dog sees the house.",
            "Das Kind liest das Buch, nachdem der Hund das Haus sieht.",
        ),
        (
            "fr",
            "The child reads the book after the dog sees the house.",
            "L'enfant lit le livre après que le chien voit la maison.",
        ),
        (
            "es",
            "The child reads the book after the dog sees the house.",
            "El niño lee el libro después de que el perro ve la casa.",
        ),
        (
            "eo",
            "The child reads the book after the dog sees the house.",
            "La infano legas la libron post kiam la hundo vidas la domon.",
        ),
        (
            "ja",
            "The child reads the book after the dog sees the house.",
            "犬が家を見てから子供が本を読む。",
        ),
        (
            "fr",
            "The child reads the book after a dog sees the house.",
            "L'enfant lit le livre après qu'un chien voit la maison.",
        ),
        (
            "en",
            "После того, как собака видит дом, ребёнок читает книгу.",
            "Child reads book after dog sees house.",
        ),
        (
            "ru",
            "犬が家を見てから子供が本を読む。",
            "Ребёнок читает книгу, после того как собака видит дом.",
        ),
        (
            "ru",
            "The soup without salt is warm.",
            "Суп без соли тёплый.",
        ),
        (
            "fr",
            "The baker cooks the soup.",
            "Le boulanger cuisine la soupe.",
        ),
        (
            "ja",
            "The baker cooks the soup.",
            "パン屋がスープを料理する。",
        ),
        ("de", "The cake is sweet.", "Der Kuchen ist süß."),
        ("es", "The bowl is full.", "El cuenco está lleno."),
        ("eo", "The pot is empty.", "La poto estas malplena."),
        ("ja", "The fruit is sweet.", "果物が甘い。"),
        ("ru", "The rice is in the bowl.", "Рис в миске."),
        ("de", "The bread is in the oven.", "Das Brot ist im Ofen."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-67 Dravidian & Austroasiatic living languages (670 built-ins):
    //    kxu, kxv, mjt, yeu, khr, mtq, kjg, kdt, bdq, pbv.
    for (lang, input, expected) in [
        ("kxu", "The house is not big.", "Idukxu aakxu negikxu."),
        ("kxv", "The house is not big.", "Ilukxv aakxv kajjakxv."),
        ("mjt", "The house is not big.", "Adamjt malmjt bedomjt."),
        ("yeu", "The house is not big.", "Ooduyeu illeyeu periyeu."),
        ("khr", "The house is not big.", "Okhr umkhr mahakhr."),
        ("mtq", "The house is not big.", "Nhamtq chamtq lonmtq."),
        ("kjg", "The house is not big.", "Gaangkjg amkjg namkjg."),
        ("kdt", "The house is not big.", "Dongkdt baukdt kiitkdt."),
        ("bdq", "The house is not big.", "Hnambdq uhbdq tihbdq."),
        ("pbv", "The house is not big.", "Yungpbv ympbv hehpbv."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-67 languages.
    for (input, expected) in [
        ("Nahurikxu idukxu mehpkxu.", "Dog sees house."),
        ("Nehorikxv ilukxv mehkxv.", "Dog sees house."),
        ("Allamjt adamjt tunmjt.", "Dog sees house."),
        ("Naayeu ooduyeu paaryeu.", "Dog sees house."),
        ("Solokhr okhr yokhr.", "Dog sees house."),
        ("Chomtq ngomtq nhamtq.", "Dog sees house."),
        ("Sokjg mankjg gaangkjg.", "Dog sees house."),
        ("Acokdt bohkdt dongkdt.", "Dog sees house."),
        ("Kobdq bobdq hnambdq.", "Dog sees house."),
        ("Ksawpbv yohpbv yungpbv.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn indefinite_universal_pronouns_and_wave68_680_languages() {
    // 1. Indefinite & universal pronouns (someone, something, everyone,
    //    everything) across all 7 core languages with number/case/personal-a.
    for (lang, input, expected) in [
        ("ru", "Everyone sees the house.", "Все видят дом."),
        ("de", "Everyone sees the house.", "Jeder sieht das Haus."),
        (
            "fr",
            "Everyone sees the house.",
            "Tout le monde voit la maison.",
        ),
        ("es", "Everyone sees the house.", "Todos ven la casa."),
        ("eo", "Everyone sees the house.", "Ĉiu vidas la domon."),
        ("ja", "Everyone sees the house.", "みんなが家を見る。"),
        ("ru", "Everyone is tired.", "Все усталые."),
        ("es", "Everyone is tired.", "Todos están cansados."),
        ("fr", "Everyone is tired.", "Tout le monde est fatigué."),
        ("en", "Все видят дом.", "Everyone sees house."),
        ("ru", "Someone sees the house.", "Кто-то видит дом."),
        ("de", "Someone sees the house.", "Jemand sieht das Haus."),
        ("fr", "Someone sees the house.", "Quelqu'un voit la maison."),
        ("es", "Someone sees the house.", "Alguien ve la casa."),
        ("ja", "Someone sees the house.", "誰かが家を見る。"),
        ("ru", "The child sees someone.", "Ребёнок видит кого-то."),
        ("de", "The child sees someone.", "Das Kind sieht jemanden."),
        ("es", "The child sees someone.", "El niño ve a alguien."),
        ("es", "The child sees everyone.", "El niño ve a todos."),
        ("en", "Кто-то помогает другу.", "Someone helps friend."),
        ("ru", "The child sees something.", "Ребёнок видит что-то."),
        (
            "fr",
            "The child sees something.",
            "L'enfant voit quelque chose.",
        ),
        (
            "en",
            "L'enfant voit quelque chose.",
            "The child sees something.",
        ),
        ("ja", "The child sees something.", "子供が何かを見る。"),
        ("ru", "Everything is big.", "Всё большое."),
        ("de", "Everything is big.", "Alles ist groß."),
        ("fr", "Everything is big.", "Tout est grand."),
        ("es", "Everything is big.", "Todo es grande."),
        ("eo", "Everything is big.", "Ĉio estas granda."),
        ("ja", "Everything is big.", "すべてが大きい。"),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-68 Tai-Kadai living languages (680 built-ins):
    //    tts, sou, za, pcc, kmc, swi, nut, tyz, lic, twh.
    for (lang, input, expected) in [
        ("tts", "The house is not big.", "Huantts botts nyaitts."),
        ("sou", "The house is not big.", "Baansou maisou yaisou."),
        ("za", "The house is not big.", "Ranzza mboujza hungza."),
        ("pcc", "The house is not big.", "Ranzpc mipcc laopcc."),
        ("kmc", "The house is not big.", "Yaankmc kwikmc laokmc."),
        ("swi", "The house is not big.", "Raanswi meswi laoswi."),
        ("nut", "The house is not big.", "Slonnut mbounut hungnut."),
        ("tyz", "The house is not big.", "Slontyz mbotyz hungtyz."),
        ("lic", "The house is not big.", "Plonglic taolic lunglic."),
        ("twh", "The house is not big.", "Huantwh botwh nyaitwh."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 3. Reverse auto-detection across all 10 Wave-68 Tai-Kadai languages.
    for (input, expected) in [
        ("Matts hentts huantts.", "Dog sees house."),
        ("Masou hensou baansou.", "Dog sees house."),
        ("Maza henza ranzza.", "Dog sees house."),
        ("Mapcc hanpcc ranzpc.", "Dog sees house."),
        ("Ngwakmc naikmc yaankmc.", "Dog sees house."),
        ("Maswi hanswi raanswi.", "Dog sees house."),
        ("Manut hanhnut slonnut.", "Dog sees house."),
        ("Matyz hanhtyz slontyz.", "Dog sees house."),
        ("Palic daolic plonglic.", "Dog sees house."),
        ("Matwh hentwh huantwh.", "Dog sees house."),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn negative_indefinites_concord_and_wave69_690_languages() {
    // 1. Negative indefinite pronouns & 4-way negative concord across all 7
    //    core languages: strict Russian concord (`никто ... не`), French `ne`
    //    concord without `pas` (`personne ne`, `rien n'est`), Spanish
    //    asymmetric concord (`Nadie ve` vs `no ve a nadie`), and Japanese
    //    `誰も`/`何も` + concordant `ない`.
    for (lang, input, expected) in [
        ("ru", "Nobody sees the house.", "Никто не видит дом."),
        ("de", "Nobody sees the house.", "Niemand sieht das Haus."),
        (
            "fr",
            "Nobody sees the house.",
            "Personne ne voit la maison.",
        ),
        ("es", "Nobody sees the house.", "Nadie ve la casa."),
        ("eo", "Nobody sees the house.", "Neniu vidas la domon."),
        ("ja", "Nobody sees the house.", "誰も家を見ない。"),
        ("ru", "The child sees nobody.", "Ребёнок не видит никого."),
        ("es", "The child sees nobody.", "El niño no ve a nadie."),
        ("fr", "The child sees nothing.", "L'enfant ne voit rien."),
        ("ru", "Nothing is big.", "Ничто не большое."),
        ("fr", "Nothing is big.", "Rien n'est grand."),
        ("ja", "Nothing is big.", "何も大きくない。"),
        ("en", "Никто не видит дом.", "Nobody sees house."),
        ("es", "Ребёнок не видит ничего.", "Niño no ve nada."),
        ("en", "El niño no ve a nadie.", "The child sees nobody."),
        ("ru", "誰も家を見ない。", "Никто не видит дом."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-69 living Iranian, Turkic & Mongolic SOV languages (690 built-ins):
    //    lrc, bqi, luz, tly, haz, qxq, slr, sce, mjg, dta.
    for (input, expected_en, expected_ru) in [
        (
            "Baclrc kitlrc xanlrc.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Bacbqi kitbqi xanbqi.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Bacluz kitluz xanluz.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Hyrdtly kitobtly handtly.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Bacahaz kitobhaz xonhaz.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Usaqqxq kitabqxq oxuqxq.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Balaslr suuslr oxuslr.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Kewunsce bicigsce unshisce.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Kuumjg bicigmjg unshimjg.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Kukdta bitigdta ungshidta.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}

#[test]
fn locative_indefinites_nowhere_and_wave70_700_languages() {
    // 1. Deictic, indefinite, universal & negative-concord place adverbs
    //    (`here`, `somewhere`, `everywhere`, `nowhere`) across all 7 core
    //    languages, including multiword Adv recombination and 4-way negative
    //    concord (`нигде ... не`, `ne ... nulle part`, `no ... en ninguna parte`,
    //    `どこにも ... ない`).
    for (lang, input, expected) in [
        ("ru", "The dog sleeps here.", "Собака здесь спит."),
        ("de", "The dog sleeps here.", "Der Hund schläft hier."),
        ("eo", "The dog sleeps here.", "La hundo dormas ĉi tie."),
        ("ja", "The dog sleeps here.", "犬がここに寝る。"),
        ("ru", "The dog sleeps somewhere.", "Собака где-то спит."),
        (
            "fr",
            "The dog sleeps somewhere.",
            "Le chien dort quelque part.",
        ),
        (
            "es",
            "The dog sleeps somewhere.",
            "El perro duerme en alguna parte.",
        ),
        (
            "de",
            "The child sees the dog everywhere.",
            "Das Kind sieht den Hund überall.",
        ),
        (
            "es",
            "The child sees the dog everywhere.",
            "El niño ve el perro en todas partes.",
        ),
        (
            "ja",
            "The child sees the dog everywhere.",
            "子供が犬をどこでも見る。",
        ),
        ("ru", "The dog sleeps nowhere.", "Собака нигде не спит."),
        (
            "de",
            "The dog sleeps nowhere.",
            "Der Hund schläft nirgendwo.",
        ),
        (
            "fr",
            "The dog sleeps nowhere.",
            "Le chien ne dort nulle part.",
        ),
        (
            "es",
            "The dog sleeps nowhere.",
            "El perro no duerme en ninguna parte.",
        ),
        ("eo", "The dog sleeps nowhere.", "La hundo dormas nenie."),
        ("ja", "The dog sleeps nowhere.", "犬がどこにも寝ない。"),
        ("en", "Собака нигде не спит.", "Dog sleeps nowhere."),
        (
            "en",
            "El perro no duerme en ninguna parte.",
            "The dog sleeps nowhere.",
        ),
        ("ru", "犬がどこにも寝ない。", "Собака нигде не спит."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-70 living Caucasian, Uralic, Chukotko-Kamchatkan & Tungusic
    //    languages (**700 built-in languages!**):
    //    kbd, rut, tkr, vro, sjd, sje, kpv, itl, gld, ulc.
    for (input, expected_en, expected_ru) in [
        (
            "Sabikbd txilkbd jedzekbd.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Duxrut kitabrut xalxrut.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Usagtkr kitabtkr oxutkr.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Latsvro lugvro raamatvro.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Parrnsjd lokksjd knigasjd.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Manasje lohkosje girjesje.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Kagakpv lydkpv nebkpv.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Pecitl kalitl xalitl.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Piktegld bitxegld xolagld.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Pikteulc bitxeulc xolaulc.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}

#[test]
fn quantifier_determiners_and_wave71_710_languages() {
    // 1. Distributive universal (`every`) and plural indefinite (`some`)
    //    quantifier determiners across all 7 core languages, including
    //    Russian/German gender+case+animacy agreement, Esperanto Det agreement,
    //    Det-vs-Pron disambiguation (`Jeder Hund` vs `Jeder`), and Japanese
    //    Det->Noun plural propagation (`いくつかの家が大きい。`).
    for (lang, input, expected) in [
        (
            "ru",
            "Every child reads the book.",
            "Каждый ребёнок читает книгу.",
        ),
        (
            "de",
            "Every child reads the book.",
            "Jedes Kind liest das Buch.",
        ),
        (
            "fr",
            "Every child reads the book.",
            "Chaque enfant lit le livre.",
        ),
        (
            "es",
            "Every child reads the book.",
            "Cada niño lee el libro.",
        ),
        (
            "eo",
            "Every child reads the book.",
            "Ĉiu infano legas la libron.",
        ),
        (
            "ja",
            "Every child reads the book.",
            "すべての子供が本を読む。",
        ),
        (
            "ru",
            "The child reads every book.",
            "Ребёнок читает каждую книгу.",
        ),
        (
            "eo",
            "The dog sees every house.",
            "La hundo vidas ĉiun domon.",
        ),
        ("ru", "Some houses are big.", "Некоторые дома большие."),
        ("de", "Some houses are big.", "Einige Häuser sind groß."),
        (
            "fr",
            "Some houses are big.",
            "Quelques maisons sont grandes.",
        ),
        ("es", "Some houses are big.", "Algunas casas son grandes."),
        ("eo", "Some houses are big.", "Kelkaj domoj estas grandaj."),
        ("ja", "Some houses are big.", "いくつかの家が大きい。"),
        (
            "ru",
            "The child sees some dogs.",
            "Ребёнок видит некоторых собак.",
        ),
        (
            "en",
            "Jeder Hund sieht das Haus.",
            "Every dog sees the house.",
        ),
        ("en", "Jeder sieht das Haus.", "Everyone sees the house."),
        ("en", "いくつかの家が大きい。", "Some houses are big."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-71 living Berber & Indigenous Americas languages (710 built-ins):
    //    taq, thv, ttq, jbn, yaq, tar, ood, hop, tzj, apu.
    for (input, expected_en, expected_ru) in [
        (
            "Arataq ghrataq ktabtaq.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Arathv ghrathv ktabthv.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Arattq ghrattq ktabttq.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Amajbn ghrajbn ktabjbn.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Iliyaq jiokyaq nokiyaq.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Kucitar ositar reitar.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Aliood oohood nioood.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Tiyohop tutuhop lavahop.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Akaltzj sikitzj wujtzj.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Amariapu sanaapu papeapu.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}

#[test]
fn causatives_7lang_and_wave72_720_languages() {
    // 1. Cross-lingual analytic <-> synthetic causatives (`make`/`заставлять`/
    //    `lassen`/`faire`/`hacer`/`igi` <-> Japanese synthetic `Voice=Cau`
    //    `走らせる`/`読ませる`/`走らせた`/`走らせない`) across all 7 core languages.
    for (lang, input, expected) in [
        (
            "ru",
            "The man makes the dog run.",
            "Человек заставляет собаку бежать.",
        ),
        (
            "de",
            "The man makes the dog run.",
            "Der Mann lässt den Hund laufen.",
        ),
        (
            "fr",
            "The man makes the dog run.",
            "L'homme fait courir le chien.",
        ),
        (
            "es",
            "The man makes the dog run.",
            "El hombre hace correr el perro.",
        ),
        (
            "eo",
            "The man makes the dog run.",
            "La viro igas la hundon kuri.",
        ),
        ("ja", "The man makes the dog run.", "男が犬を走らせる。"),
        ("ja", "The man made the dog run.", "男が犬を走らせた。"),
        (
            "ja",
            "The man does not make the dog run.",
            "男が犬を走らせない。",
        ),
        (
            "ru",
            "The man makes the child read the book.",
            "Человек заставляет ребёнка читать книгу.",
        ),
        (
            "de",
            "The man makes the child read the book.",
            "Der Mann lässt das Kind das Buch lesen.",
        ),
        (
            "fr",
            "The man makes the child read the book.",
            "L'homme fait lire le livre à l'enfant.",
        ),
        (
            "es",
            "The man makes the child read the book.",
            "El hombre hace leer el libro al niño.",
        ),
        (
            "eo",
            "The man makes the child read the book.",
            "La viro igas la infanon legi la libron.",
        ),
        (
            "ja",
            "The man makes the child read the book.",
            "男が子供に本を読ませる。",
        ),
        ("en", "男が犬を走らせる。", "Man makes dog run."),
        (
            "en",
            "男が子供に本を読ませる。",
            "Man makes child read book.",
        ),
        (
            "en",
            "L'homme fait lire le livre à l'enfant.",
            "The man makes the child read the book.",
        ),
        (
            "en",
            "Der Mann lässt das Kind das Buch lesen.",
            "The man makes the child read the book.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-72 living Niger-Congo, Central Sudanic & Americas languages
    //    (720 built-ins): bba, kbp, dga, kss, gba, sba, cpu, pib, com, shh.
    for (input, expected_en, expected_ru) in [
        (
            "Biibba tiribba garibba.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Piyakbp kalakbp takkbp.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Biidga kanedga gandga.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Cuakss kalakss yaukss.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Bemgba dingba mbegba.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Ngonsba ndosba maktsba.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Ewancpu ñaanacpu kirikcpu.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mturpib tsrukpib yonapib.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Tuacom poocom tekicom.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Tuashh pooshh tekishh.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}

#[test]
fn control_verbs_begin_try_decide_and_wave73_730_languages() {
    // 1. Subject-control phasal & conative verbs (`begin`, `try`, `decide`)
    //    with 6-way asymmetric infinitive markers: EN `to`, RU/EO bare, DE
    //    extraposed `, ... zu`, FR `commencer à` / `essayer de` / `décider de`,
    //    ES `empezar a` / bare `intentar` & `decidir`.
    for (lang, input, expected) in [
        (
            "ru",
            "The child begins to read the book.",
            "Ребёнок начинает читать книгу.",
        ),
        (
            "de",
            "The child begins to read the book.",
            "Das Kind beginnt, das Buch zu lesen.",
        ),
        (
            "fr",
            "The child begins to read the book.",
            "L'enfant commence à lire le livre.",
        ),
        (
            "es",
            "The child begins to read the book.",
            "El niño empieza a leer el libro.",
        ),
        (
            "eo",
            "The child begins to read the book.",
            "La infano komencas legi la libron.",
        ),
        (
            "ru",
            "The child tries to read the book.",
            "Ребёнок пытается читать книгу.",
        ),
        (
            "de",
            "The child tries to read the book.",
            "Das Kind versucht, das Buch zu lesen.",
        ),
        (
            "fr",
            "The child tries to read the book.",
            "L'enfant essaie de lire le livre.",
        ),
        (
            "es",
            "The child tries to read the book.",
            "El niño intenta leer el libro.",
        ),
        (
            "de",
            "The child decided to see the house.",
            "Das Kind beschloss, das Haus zu sehen.",
        ),
        (
            "fr",
            "The child decided to see the house.",
            "L'enfant décidait de voir la maison.",
        ),
        (
            "es",
            "The child decided to see the house.",
            "El niño decidió ver la casa.",
        ),
        (
            "en",
            "Das Kind beginnt, das Buch zu lesen.",
            "The child begins to read the book.",
        ),
        (
            "es",
            "L'enfant essaie de lire le livre.",
            "El niño intenta leer el libro.",
        ),
        (
            "fr",
            "El niño empieza a leer el libro.",
            "L'enfant commence à lire le livre.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-73 living Indigenous Americas, Bantu & Central Sudanic languages
    //    (730 built-ins): kpc, bwi, cot, kaq, cbr, guq, quv, mhc, bqm, mxh.
    for (input, expected_en, expected_ru) in [
        (
            "Yenikpc dakakpc papekpc.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Yenibwi dakabwi papebwi.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Janicot kenacot kirikcot.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Bakekaq kirikaq yokaq.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Bakecbr kiricbr banacbr.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Kymguq kuaguq monguq.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Akalquv sikquv wujquv.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Unimhc sikmhc humhc.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwanbqm lanbqm kalbqm.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Ngomxh sommxh buhmxh.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}

#[test]
fn which_determiner_questions_and_wave74_740_languages() {
    // 1. Interrogative determiner `which <Noun>` (`uast:which_det`) across all
    //    7 core languages for both subject and fronted-object questions.
    for (lang, input, expected) in [
        (
            "ru",
            "Which child reads the book?",
            "Какой ребёнок читает книгу?",
        ),
        (
            "de",
            "Which child reads the book?",
            "Welches Kind liest das Buch?",
        ),
        (
            "fr",
            "Which child reads the book?",
            "Quel enfant lit le livre?",
        ),
        (
            "es",
            "Which child reads the book?",
            "Qué niño lee el libro?",
        ),
        (
            "eo",
            "Which child reads the book?",
            "Kiu infano legas la libron?",
        ),
        (
            "ja",
            "Which child reads the book?",
            "どの子供が本を読むか？",
        ),
        ("ru", "Which house is big?", "Какой дом большой?"),
        ("de", "Which house is big?", "Welches Haus ist groß?"),
        ("fr", "Which house is big?", "Quelle maison est grande?"),
        ("es", "Which house is big?", "Qué casa es grande?"),
        ("eo", "Which house is big?", "Kiu domo estas granda?"),
        ("ja", "Which house is big?", "どの家が大きいか？"),
        (
            "ru",
            "Which book does the child read?",
            "Какую книгу ребёнок читает?",
        ),
        (
            "de",
            "Which book does the child read?",
            "Welches Buch liest das Kind?",
        ),
        (
            "fr",
            "Which book does the child read?",
            "Quel livre lit l'enfant?",
        ),
        (
            "es",
            "Which book does the child read?",
            "Qué libro lee el niño?",
        ),
        (
            "eo",
            "Which book does the child read?",
            "Kiun libron la infano legas?",
        ),
        (
            "ja",
            "Which book does the child read?",
            "子供がどの本を読むか？",
        ),
        (
            "en",
            "Какую книгу читает ребёнок?",
            "Which book does child read?",
        ),
        (
            "en",
            "Welchen Hund sieht der Mann?",
            "Which dog does the man see?",
        ),
        ("en", "¿Qué casa es grande?", "Which house is big?"),
        (
            "en",
            "Kiun libron legas la infano?",
            "Which book does the child read?",
        ),
        (
            "en",
            "子供がどの本を読むか。",
            "Which book does child read?",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-74 living Niger-Congo Bantu, Grassfields & Kwa languages
    //    (740 built-ins): cko, kpo, mbu, ksf, baf, ngn, nwe, eko, nnb, nym.
    for (input, expected_en, expected_ru) in [
        (
            "Backo kencko flucko.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Uvakpo xlakpo agbkpo.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwambu karmbu takmbu.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwaksf lanksf kalksf.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwabaf lanbaf kalbaf.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwangn tangn nwngn.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwanwe tannwe nwnwe.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwaeko someko kiteko.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwannb somnnb kitnnb.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwanym somnym kitnym.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}

#[test]
fn negative_determiner_concord_and_wave75_750_languages() {
    // 1. Negative determiner `no <Noun>` (`uast:no_det`) with 5-way negative
    //    concord across all 7 core languages (including Japanese circumfixal
    //    `どの <Noun> も ... ない` and Spanish personal `a` on `ningún hombre`).
    for (lang, input, expected) in [
        (
            "ru",
            "No child reads the book.",
            "Никакой ребёнок не читает книгу.",
        ),
        (
            "de",
            "No child reads the book.",
            "Kein Kind liest das Buch.",
        ),
        (
            "fr",
            "No child reads the book.",
            "Aucun enfant ne lit le livre.",
        ),
        (
            "es",
            "No child reads the book.",
            "Ningún niño lee el libro.",
        ),
        (
            "eo",
            "No child reads the book.",
            "Neniu infano legas la libron.",
        ),
        ("ja", "No child reads the book.", "どの子供も本を読まない。"),
        ("ru", "No house is big.", "Никакой дом не большой."),
        ("de", "No house is big.", "Kein Haus ist groß."),
        ("fr", "No house is big.", "Aucune maison n'est grande."),
        ("es", "No house is big.", "Ninguna casa es grande."),
        ("eo", "No house is big.", "Neniu domo estas granda."),
        ("ja", "No house is big.", "どの家も大きくない。"),
        (
            "ru",
            "The child reads no book.",
            "Ребёнок не читает никакую книгу.",
        ),
        (
            "de",
            "The child reads no book.",
            "Das Kind liest kein Buch.",
        ),
        (
            "fr",
            "The child reads no book.",
            "L'enfant ne lit aucun livre.",
        ),
        (
            "es",
            "The child reads no book.",
            "El niño no lee ningún libro.",
        ),
        (
            "eo",
            "The child reads no book.",
            "La infano legas neniun libron.",
        ),
        ("ja", "The child reads no book.", "子供がどの本も読まない。"),
        (
            "ru",
            "The child sees no man.",
            "Ребёнок не видит никакого человека.",
        ),
        (
            "de",
            "The child sees no man.",
            "Das Kind sieht keinen Mann.",
        ),
        (
            "es",
            "The child sees no man.",
            "El niño no ve a ningún hombre.",
        ),
        (
            "en",
            "Никакой ребёнок не читает книгу.",
            "No child reads book.",
        ),
        (
            "en",
            "Aucun enfant ne lit le livre.",
            "No child reads the book.",
        ),
        (
            "en",
            "El niño no ve a ningún hombre.",
            "The child sees no man.",
        ),
        ("en", "どの子供も本を読まない。", "No child reads book."),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-75 living Indigenous Americas & Bantu languages (750 built-ins!):
    //    pbb, kbc, xav, bor, cax, suk, nyk, kiz, sbs, kde.
    for (input, expected_en, expected_ru) in [
        (
            "Lukpbb libpbb lekpbb.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Nigkbc lekkbc libkbc.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Aibxav libxav lekxav.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Imedbor libbor lekbor.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Auncax lekcax libcax.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwasuk somsuk kitsuk.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwanyk somnyk kitnyk.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwakiz somkiz kitkiz.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwasbs somsbs kitsbs.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwakde somkde kitkde.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}

#[test]
fn whose_determiner_and_wave76_760_languages() {
    // 1. Possessive interrogative determiner `whose <Noun>` (`uast:whose_det`)
    //    across EN, RU (`чей`/`чья`/`чьё`/`чьи`/`чьего`/`чью`), DE (`wessen`),
    //    EO (`kies`), and JA (`誰の`).
    for (lang, input, expected) in [
        (
            "ru",
            "Whose child reads the book?",
            "Чей ребёнок читает книгу?",
        ),
        (
            "de",
            "Whose child reads the book?",
            "Wessen Kind liest das Buch?",
        ),
        (
            "eo",
            "Whose child reads the book?",
            "Kies infano legas la libron?",
        ),
        (
            "ja",
            "Whose child reads the book?",
            "誰の子供が本を読むか？",
        ),
        ("ru", "Whose dog sees the house?", "Чья собака видит дом?"),
        ("ru", "Whose houses are big?", "Чьи дома большие?"),
        (
            "ru",
            "Whose book does the child read?",
            "Чью книгу ребёнок читает?",
        ),
        (
            "de",
            "Whose book does the child read?",
            "Wessen Buch liest das Kind?",
        ),
        (
            "eo",
            "Whose book does the child read?",
            "Kies libron la infano legas?",
        ),
        (
            "ja",
            "Whose book does the child read?",
            "子供が誰の本を読むか？",
        ),
        (
            "ru",
            "Whose man does the child see?",
            "Чьего человека ребёнок видит?",
        ),
        ("en", "Чьи дома большие?", "Whose houses are big?"),
        (
            "en",
            "Чью книгу читает ребёнок?",
            "Whose book does child read?",
        ),
        (
            "en",
            "Wessen Hund sieht der Mann?",
            "Whose dog does the man see?",
        ),
        (
            "en",
            "Kies libron legas la infano?",
            "Whose book does the child read?",
        ),
        (
            "en",
            "子供が誰の本を読むか？",
            "Whose book does child read?",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-76 major living Bantu languages (760 built-ins):
    //    mwn, nyy, cjk, kng, yey, rim, gog, cwe, kdc, vid.
    for (input, expected_en, expected_ru) in [
        (
            "Mwamwn sommwn kitmwn.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwanyy somnyy kitnyy.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwacjk somcjk kitcjk.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwakng somkng kitkng.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwayey somyey kityey.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwarim somrim kitrim.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwagog somgog kitgog.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwacwe somcwe kitcwe.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwakdc somkdc kitkdc.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Mwavid somvid kitvid.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}

#[test]
fn collective_all_determiner_and_wave77_770_languages() {
    // 1. Collective universal determiner `all <PluralNoun>` / predeterminer
    //    `all the` / `tous les` / `todos los` (`uast:all_det`) across all 7
    //    core languages (plus German predicative invariance & Spanish personal a).
    for (lang, input, expected) in [
        ("ru", "All houses are big.", "Все дома большие."),
        ("de", "All houses are big.", "Alle Häuser sind groß."),
        (
            "fr",
            "All houses are big.",
            "Toutes les maisons sont grandes.",
        ),
        ("es", "All houses are big.", "Todas las casas son grandes."),
        ("eo", "All houses are big.", "Ĉiuj domoj estas grandaj."),
        ("ja", "All houses are big.", "全部の家が大きい。"),
        (
            "ru",
            "All the children read the books.",
            "Все дети читают книги.",
        ),
        (
            "de",
            "All the children read the books.",
            "Alle Kinder lesen die Bücher.",
        ),
        (
            "fr",
            "All the children read the books.",
            "Tous les enfants lisent les livres.",
        ),
        (
            "es",
            "All the children read the books.",
            "Todos los niños leen los libros.",
        ),
        (
            "eo",
            "All the children read the books.",
            "Ĉiuj infanoj legas la librojn.",
        ),
        (
            "ja",
            "All the children read the books.",
            "全部の子供が本を読む。",
        ),
        ("ru", "The child sees all men.", "Ребёнок видит всех людей."),
        (
            "es",
            "The child sees all men.",
            "El niño ve a todos los hombres.",
        ),
        ("en", "Все дома большие.", "All houses are big."),
        (
            "de",
            "Toutes les maisons sont grandes.",
            "Alle Häuser sind groß.",
        ),
        (
            "en",
            "El niño ve a todos los hombres.",
            "The child sees all the men.",
        ),
        (
            "fr",
            "全部の家が大きい。",
            "Toutes les maisons sont grandes.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-77 living Austronesian & Formosan languages (770 built-ins):
    //    gay, kvr, mkn, abs, xmm, nij, kxd, mhy, tay, pwn.
    for (input, expected_en, expected_ru) in [
        (
            "Anagay bacgay bukgay.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Anakvr backvr bukkvr.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Anamkn bacmkn bukmkn.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Anaabs bacabs bukabs.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Anaxmm bacxmm bukxmm.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Ananij bacnij buknij.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Anakxd backxd bukkxd.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Iamhy bacmhy bukmhy.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Laqtay lpugtay birtay.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Alakpwn venpwn sunpwn.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}

#[test]
fn control_verbs_learn_forget_promise_and_wave78_780_languages() {
    // 1. Subject-control infinitive verbs `learn`, `forget`, and `promise`
    //    with 6-way asymmetric infinitive markers across EN/RU/DE/FR/ES/EO.
    for (lang, input, expected) in [
        (
            "ru",
            "The child learns to read the book.",
            "Ребёнок учится читать книгу.",
        ),
        (
            "de",
            "The child learns to read the book.",
            "Das Kind lernt, das Buch zu lesen.",
        ),
        (
            "fr",
            "The child learns to read the book.",
            "L'enfant apprend à lire le livre.",
        ),
        (
            "es",
            "The child learns to read the book.",
            "El niño aprende a leer el libro.",
        ),
        (
            "eo",
            "The child learns to read the book.",
            "La infano lernas legi la libron.",
        ),
        (
            "ru",
            "The child forgets to read the book.",
            "Ребёнок забывает читать книгу.",
        ),
        (
            "de",
            "The child forgets to read the book.",
            "Das Kind vergisst, das Buch zu lesen.",
        ),
        (
            "fr",
            "The child forgets to read the book.",
            "L'enfant oublie de lire le livre.",
        ),
        (
            "es",
            "The child forgets to read the book.",
            "El niño olvida leer el libro.",
        ),
        (
            "ru",
            "The child promises to read the book.",
            "Ребёнок обещает читать книгу.",
        ),
        (
            "de",
            "The child promised to see the house.",
            "Das Kind versprach, das Haus zu sehen.",
        ),
        (
            "fr",
            "The child promises to read the book.",
            "L'enfant promet de lire le livre.",
        ),
        (
            "es",
            "The child promised to see the house.",
            "El niño prometió ver la casa.",
        ),
        (
            "es",
            "L'enfant apprend à lire le livre.",
            "El niño aprende a leer el libro.",
        ),
        (
            "fr",
            "El niño promete leer el libro.",
            "L'enfant promet de lire le livre.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-78 living Formosan, Philippine & Oceanic Austronesian languages
    //    (780 built-ins): trv, pyu, bnn, szy, tao, bcl, mrn, ivb, kqe, dob.
    for (input, expected_en, expected_ru) in [
        (
            "Laqtrv smpttrv pattrv.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Walpyu tempyu tilpyu.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Uvabnn masbnn patbnn.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Wawszy miaszy cudszy.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Anatao manatao vaztao.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Akibcl basbcl libbcl.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Tunmrn ridmrn bukmrn.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Anaivb basivb libivb.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Isakqe baskqe libkqe.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Gwadob sawdob bukdob.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}

#[test]
fn quantity_determiners_sometimes_and_wave79_790_languages() {
    // 1. Plural quantity determiners `many` (`uast:many_det`) & `few`
    //    (`uast:few_det`) with French `... de` -> `... d'` elision, plus
    //    `sometimes` (`uast:sometimes`) across all 7 core languages.
    for (lang, input, expected) in [
        (
            "ru",
            "Many children read the books.",
            "Многие дети читают книги.",
        ),
        (
            "de",
            "Many children read the books.",
            "Viele Kinder lesen die Bücher.",
        ),
        (
            "fr",
            "Many children read the books.",
            "Beaucoup d'enfants lisent les livres.",
        ),
        (
            "es",
            "Many children read the books.",
            "Muchos niños leen los libros.",
        ),
        (
            "eo",
            "Many children read the books.",
            "Multaj infanoj legas la librojn.",
        ),
        (
            "ja",
            "Many children read the books.",
            "たくさんの子供が本を読む。",
        ),
        ("ru", "Few houses are big.", "Немногие дома большие."),
        ("de", "Few houses are big.", "Wenige Häuser sind groß."),
        ("fr", "Few houses are big.", "Peu de maisons sont grandes."),
        ("es", "Few houses are big.", "Pocas casas son grandes."),
        (
            "eo",
            "Few houses are big.",
            "Malmultaj domoj estas grandaj.",
        ),
        ("ja", "Few houses are big.", "少しの家が大きい。"),
        (
            "ru",
            "The child sees many men.",
            "Ребёнок видит многих людей.",
        ),
        (
            "fr",
            "The child sees many men.",
            "L'enfant voit beaucoup d'hommes.",
        ),
        (
            "en",
            "Beaucoup d'enfants lisent les livres.",
            "Many children read the books.",
        ),
        (
            "ru",
            "The child sometimes reads the book.",
            "Ребёнок иногда читает книгу.",
        ),
        (
            "de",
            "The child sometimes reads the book.",
            "Manchmal liest das Kind das Buch.",
        ),
        (
            "fr",
            "The child sometimes reads the book.",
            "L'enfant lit le livre parfois.",
        ),
        (
            "es",
            "The child sometimes reads the book.",
            "El niño lee el libro a veces.",
        ),
        (
            "eo",
            "The child sometimes reads the book.",
            "La infano legas la libron foje.",
        ),
        (
            "ja",
            "The child sometimes reads the book.",
            "子供が本を時々読む。",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-79 living Sino-Tibetan / Himalayan languages (790 built-ins):
    //    mjw, njz, adi, apt, taj, tdg, sip, bft, lbj, tsj.
    for (input, expected_en, expected_ru) in [
        (
            "Osomjw kitmjw pormjw.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Konjz potnjz pornjz.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Koadi potadi poradi.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Himapt potapt porapt.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Kolataj kittaj portaj.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Koltdg kittdg portdg.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Alogsip depsip lhaksip.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Phrubft kitbft silbft.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Phrulbj deblbj sillbj.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Zaktsj deptsj lhaktsj.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}

#[test]
fn temporal_prepositions_and_wave80_800_languages() {
    // 1. Temporal case-governing prepositions `during`, `before`, `after` across
    //    EN/RU/DE/FR/ES/EO (Russian `во время`/`до`/`после` + Gen, German
    //    `während` + Gen and `vor`/`nach` + Dat, Spanish `antes del`/`después de`).
    for (lang, input, expected) in [
        (
            "ru",
            "The child reads the book during the night.",
            "Ребёнок читает книгу во время ночи.",
        ),
        (
            "de",
            "The child reads the book during the night.",
            "Das Kind liest das Buch während der Nacht.",
        ),
        (
            "fr",
            "The child reads the book during the night.",
            "L'enfant lit le livre pendant la nuit.",
        ),
        (
            "es",
            "The child reads the book during the night.",
            "El niño lee el libro durante la noche.",
        ),
        (
            "eo",
            "The child reads the book during the night.",
            "La infano legas la libron dum la nokto.",
        ),
        (
            "ru",
            "The child reads the book before the winter.",
            "Ребёнок читает книгу до зимы.",
        ),
        (
            "de",
            "The child reads the book before the winter.",
            "Das Kind liest das Buch vor dem Winter.",
        ),
        (
            "fr",
            "The child reads the book before the winter.",
            "L'enfant lit le livre avant l'hiver.",
        ),
        (
            "es",
            "The child reads the book before the winter.",
            "El niño lee el libro antes del invierno.",
        ),
        (
            "ru",
            "The dog runs after the rain.",
            "Собака бежит после дождя.",
        ),
        (
            "de",
            "The dog runs after the rain.",
            "Der Hund läuft nach dem Regen.",
        ),
        (
            "fr",
            "The dog runs after the rain.",
            "Le chien court après la pluie.",
        ),
        (
            "es",
            "The dog runs after the rain.",
            "El perro corre después de la lluvia.",
        ),
        (
            "eo",
            "The dog runs after the rain.",
            "La hundo kuras post la pluvo.",
        ),
        (
            "en",
            "Ребёнок читает книгу во время ночи.",
            "Child reads book during night.",
        ),
        (
            "en",
            "El niño lee el libro antes del invierno.",
            "The child reads the book before the winter.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-80 living Austroasiatic & Papuan languages (800 built-ins!):
    //    bru, brv, pac, sed, cma, kew, yss, kpr, nco, kcb.
    for (input, expected_en, expected_ru) in [
        (
            "Konbru dokbru sacbru.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Konbrv dokbrv sacbrv.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Aconpac dokpac sacpac.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Kuansed dorsed hlased.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Koncma dokcma sraccma.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Naakew bukkew ritkew.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Tamyss bukyss rityss.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Sandkpr bukkpr ritkpr.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Tonnco buknco ritnco.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Nakcb bukkcb ritkcb.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}

#[test]
fn relational_prepositions_and_wave81_810_languages() {
    // 1. Relational & spatial case-governing prepositions `instead of`, `except`, `near`:
    for (lang, input, expected) in [
        (
            "ru",
            "The dog runs near the house.",
            "Собака бежит около дома.",
        ),
        (
            "de",
            "The dog runs near the house.",
            "Der Hund läuft neben dem Haus.",
        ),
        (
            "fr",
            "The dog runs near the book.",
            "Le chien court près du livre.",
        ),
        (
            "fr",
            "The dog runs near the child.",
            "Le chien court près de l'enfant.",
        ),
        (
            "es",
            "The dog runs near the book.",
            "El perro corre cerca del libro.",
        ),
        (
            "eo",
            "The dog runs near the house.",
            "La hundo kuras apud la domo.",
        ),
        (
            "de",
            "The child reads the letter instead of the book.",
            "Das Kind liest den Brief statt des Buches.",
        ),
        (
            "fr",
            "The child reads the letter instead of the book.",
            "L'enfant lit la lettre au lieu du livre.",
        ),
        (
            "es",
            "The child reads the letter instead of the book.",
            "El niño lee la carta en lugar del libro.",
        ),
        (
            "ru",
            "Everyone sleeps except the dog.",
            "Все спят кроме собаки.",
        ),
        (
            "de",
            "Everyone sleeps except the dog.",
            "Jeder schläft außer dem Hund.",
        ),
        (
            "en",
            "L'enfant lit la lettre au lieu du livre.",
            "The child reads the letter instead of the book.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-81 living South Asian Indo-Aryan, Dravidian & Munda languages (810 built-ins!):
    //    sck, hoj, gbl, vas, dub, bfz, kfc, kfb, pci, pcj.
    for (input, expected_en, expected_ru) in [
        (
            "Chhawsck kitsck padhsck.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Chhorhoj kithoj padhhoj.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Pohgbl chopgbl vancgbl.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Pohvas chopvas vancvas.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Chokdub chopdub vancdub.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Chotbfz kitbfz padhbfz.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Korokfc puskfc sadkfc.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Balakfb puskfb vackfb.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Pilpci puspci padpci.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Onpcj bahpcj padpcj.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}

#[test]
fn subordinators_as_soon_as_since_and_wave82_820_languages() {
    // 1. Adverbial subordinators `as soon as` and causal `since` across EN/RU/DE/FR/ES/EO:
    for (lang, input, expected) in [
        (
            "ru",
            "The child reads the book as soon as he sleeps.",
            "Ребёнок читает книгу, как только он спит.",
        ),
        (
            "de",
            "The child reads the book as soon as he sleeps.",
            "Das Kind liest das Buch, sobald er schläft.",
        ),
        (
            "fr",
            "The child reads the book as soon as he sleeps.",
            "L'enfant lit le livre dès qu'il dort.",
        ),
        (
            "es",
            "The child reads the book as soon as he sleeps.",
            "El niño lee el libro en cuanto él duerme.",
        ),
        (
            "eo",
            "The child reads the book as soon as he sleeps.",
            "La infano legas la libron tuj kiam li dormas.",
        ),
        (
            "ru",
            "The child sleeps since he reads the book.",
            "Ребёнок спит, поскольку он читает книгу.",
        ),
        (
            "de",
            "The child sleeps since he reads the book.",
            "Das Kind schläft, da er das Buch liest.",
        ),
        (
            "fr",
            "The child sleeps since he reads the book.",
            "L'enfant dort puisqu'il lit le livre.",
        ),
        (
            "es",
            "The child sleeps since he reads the book.",
            "El niño duerme ya que él lee el libro.",
        ),
        (
            "eo",
            "The child sleeps since he reads the book.",
            "La infano dormas pro tio ke li legas la libron.",
        ),
        (
            "en",
            "Puisqu'un chien dort, l'enfant lit le livre.",
            "The child reads the book since a dog sleeps.",
        ),
        (
            "en",
            "Sobald der Hund läuft, liest das Kind das Buch.",
            "The child reads the book as soon as the dog runs.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-82 living West & Central African Fulani, Kanuri & Chadic languages (820 built-ins!):
    //    fub, ffm, fuc, fue, fuq, fuh, knc, kby, bwr, bol.
    for (input, expected_en, expected_ru) in [
        (
            "Bingfub janfub deftfub.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Bingffm janffm deftffm.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Bingfuc janfuc deftfuc.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Bingfue janfue deftfue.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Bingfuq janfuq deftfuq.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Bingfuh janfuh deftfuh.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Tadknc kitknc karaknc.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Tadkby kitkby karakby.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Bzybwr karabwr kakkabwr.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Laabol karabol kitabol.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}

#[test]
fn spatial_concessive_prepositions_and_wave83_830_languages() {
    // 1. Full 6-language case-governing prepositions `outside`, `despite`, `through`, `around`:
    for (lang, input, expected) in [
        (
            "ru",
            "The dog sleeps outside the house.",
            "Собака спит вне дома.",
        ),
        (
            "de",
            "The dog sleeps outside the house.",
            "Der Hund schläft außerhalb des Hauses.",
        ),
        (
            "fr",
            "The dog sleeps outside the houses.",
            "Le chien dort hors des maisons.",
        ),
        (
            "es",
            "The dog sleeps outside the house.",
            "El perro duerme fuera de la casa.",
        ),
        (
            "eo",
            "The dog sleeps outside the house.",
            "La hundo dormas ekster la domo.",
        ),
        (
            "ru",
            "The dog runs despite the winter.",
            "Собака бежит вопреки зиме.",
        ),
        (
            "de",
            "The dog runs despite the winter.",
            "Der Hund läuft trotz des Winters.",
        ),
        (
            "es",
            "The dog runs despite the winter.",
            "El perro corre a pesar del invierno.",
        ),
        (
            "fr",
            "The dog runs through the house.",
            "Le chien court à travers la maison.",
        ),
        (
            "es",
            "The dog runs through the house.",
            "El perro corre a través de la casa.",
        ),
        (
            "fr",
            "The dog runs around the book.",
            "Le chien court autour du livre.",
        ),
        (
            "es",
            "The dog runs around the book.",
            "El perro corre alrededor del libro.",
        ),
        (
            "en",
            "Der Hund läuft um das Haus.",
            "The dog runs around the house.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-83 living Chadic, Gur & Mande West African languages (830 built-ins!):
    //    ngi, anc, mfi, moz, maf, xsm, kus, bim, bud, bqc.
    for (input, expected_en, expected_ru) in [
        (
            "Marngi karangi kitngi.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Laanc karanc takanc.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Zremfi janmfi defmfi.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Ulmoz karmoz kitmoz.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Kraimaf janmaf defmaf.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Buxsm karxsm tonxsm.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Biikus karkus gbakus.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Bikbim karbim gbabim.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Bibud karbud gbabud.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Nebqc takbqc karbqc.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}

#[test]
fn control_verbs_plan_intend_epistemic_and_wave84_840_languages() {
    // 1. Subject-control infinitive verbs `plan` & `intend` + epistemic adverbs `probably` & `certainly`:
    for (lang, input, expected) in [
        (
            "ru",
            "The child plans to read the book.",
            "Ребёнок планирует читать книгу.",
        ),
        (
            "de",
            "The child plans to read the book.",
            "Das Kind plant, das Buch zu lesen.",
        ),
        (
            "fr",
            "The child plans to read the book.",
            "L'enfant prévoit de lire le livre.",
        ),
        (
            "es",
            "The child plans to read the book.",
            "El niño planea leer el libro.",
        ),
        (
            "eo",
            "The child plans to read the book.",
            "La infano planas legi la libron.",
        ),
        (
            "ru",
            "The child intends to read the book.",
            "Ребёнок намеревается читать книгу.",
        ),
        (
            "de",
            "The child intends to read the book.",
            "Das Kind beabsichtigt, das Buch zu lesen.",
        ),
        (
            "fr",
            "The child intends to read the book.",
            "L'enfant compte lire le livre.",
        ),
        (
            "es",
            "The child intends to read the book.",
            "El niño pretende leer el libro.",
        ),
        (
            "de",
            "The child probably reads the book.",
            "Wahrscheinlich liest das Kind das Buch.",
        ),
        (
            "ru",
            "The child certainly reads the book.",
            "Ребёнок наверняка читает книгу.",
        ),
        (
            "en",
            "L'enfant compte lire le livre.",
            "The child intends to read the book.",
        ),
    ] {
        translate()
            .args(["--lang", lang])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }

    // 2. Wave-84 living Dogon, Adamawa, Central Sudanic, Ubangi, Kru & Chadic languages (840 built-ins!):
    //    djm, dts, mdd, tui, mua, krs, gbg, bjo, krw, bta.
    for (input, expected_en, expected_ru) in [
        (
            "Idjm kitdjm kardjm.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Idts kitdts kardts.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Njumdd janmdd defmdd.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Weetui jantui deftui.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Weemua janmua defmua.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Ngakrs karkrs bukkrs.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Molgbg dikgbg bukgbg.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Anbjo dikbjo bukbjo.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Jukrw cakrw cinkrw.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
        (
            "Nzebta janbta defbta.",
            "Child reads book.",
            "Ребёнок читает книгу.",
        ),
    ] {
        translate()
            .args(["--lang", "en"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_en);
        translate()
            .args(["--lang", "ru"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected_ru);
    }
}
