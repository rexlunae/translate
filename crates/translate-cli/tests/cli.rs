//! The command line, as a user meets it.
//!
//! Every test runs the real binary, so what is checked is what a shell does:
//! bytes on standard input become bytes on standard output, a path becomes a
//! translated file, and the language comes from `--lang` when it is given and
//! from the locale when it is not.

use std::process::Stdio;

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

const ENGLISH: &str = "The house is big.";
const SPANISH: &str = "La casa es grande.";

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

    assert_eq!(std::fs::read_to_string(&output).expect("the output"), SPANISH);
    assert_eq!(std::fs::read_to_string(&input).expect("the input"), ENGLISH, "the input is untouched");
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
    translate()
        .env("LANG", "es_ES.UTF-8")
        .arg("--lang")
        .arg("en")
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
    let binary: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
    translate()
        .arg("--lang")
        .arg("es")
        .write_stdin(binary.to_vec())
        .assert()
        .success()
        .stdout(predicate::eq(binary));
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
fn a_standard_input_pipe_that_is_a_terminal_is_read_anyway() {
    // Standard input is not a terminal under `assert_cmd`, but the pipe must
    // still be read to its end rather than sampled.
    let body = format!("{ENGLISH}\n{ENGLISH}\n");
    translate()
        .arg("--lang")
        .arg("es")
        .stdin(Stdio::piped())
        .write_stdin(body)
        .assert()
        .success()
        .stdout(format!("{SPANISH}\n{SPANISH}\n"));
}
