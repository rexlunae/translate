//! The command line, as a user meets it.
//!
//! Every test runs the real binary, so what is checked is what a shell does:
//! bytes on standard input become bytes on standard output, a path becomes a
//! translated file, and the language comes from `--lang` when it is given and
//! from the locale when it is not.

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

const ENGLISH: &str = "The colour is big.";
const SPANISH: &str = "The colour ser grande.";

/// The binary, with the locale cleared so a machine's own settings never
/// decide a test's outcome.
fn translate() -> Command {
    let mut command = Command::cargo_bin("translate").expect("the binary is built");
    command
        .env_remove("LC_ALL")
        .env_remove("LC_CTYPE")
        .env_remove("LANG")
        .env_remove("LANGUAGE");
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
fn an_undetermined_russian_run_says_so_instead_of_guessing() {
    let source = "Общество с ограниченной ответственностью «ИБС Экспертиза»";
    translate()
        .arg("--lang")
        .arg("es")
        .write_stdin(source)
        .assert()
        .failure()
        .code(3)
        .stdout(source)
        .stderr(predicate::str::contains("no prose in this file"));
}

#[test]
fn an_explicit_source_accepts_the_russian_run_without_claiming_detection() {
    // The built-in table need not know every Russian word to know the source;
    // words without a phrase-table entry pass through, but the run is no
    // longer silently treated as an undetected language.
    let source = "Общество с ограниченной ответственностью «ИБС Экспертиза»";
    translate()
        .arg("--lang")
        .arg("es")
        .arg("--source")
        .arg("ru")
        .arg("--allow-unchanged")
        .write_stdin(source)
        .assert()
        .success()
        .stdout(source);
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
