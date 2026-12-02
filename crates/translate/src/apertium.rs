//! Adapter for locally installed Apertium rule-based language pairs.
//!
//! Apertium is an external runtime: its executable and language-pair data
//! must be installed separately. The adapter discovers installed modes with
//! `apertium -l` and invokes the selected mode without a shell.

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::io::Write as _;
use std::process::{Command, Stdio};

use isolang::Language as IsoLanguage;

use crate::{Error, Language};

/// Apertium with the language-pair modes installed on this machine.
#[derive(Debug, Clone)]
pub struct Apertium {
    program: OsString,
    modes: BTreeSet<String>,
}

impl Apertium {
    /// Discovers the `apertium` executable on `PATH` and its installed modes.
    pub fn discover() -> Result<Self, Error> {
        Self::with_program("apertium")
    }

    /// Discovers installed modes using `program` instead of `apertium`.
    ///
    /// This is useful when Apertium is installed outside `PATH`.
    pub fn with_program(program: impl AsRef<OsStr>) -> Result<Self, Error> {
        let program = program.as_ref().to_os_string();
        let output = Command::new(&program)
            .arg("-l")
            .output()
            .map_err(|error| Error::engine(program.to_string_lossy(), error))?;
        if !output.status.success() {
            return Err(Error::engine(
                program.to_string_lossy(),
                String::from_utf8_lossy(&output.stderr).trim(),
            ));
        }
        let listing = String::from_utf8(output.stdout)
            .map_err(|error| Error::engine(program.to_string_lossy(), error))?;
        let modes: BTreeSet<_> = listing.split_whitespace().filter_map(valid_mode).collect();
        if modes.is_empty() {
            return Err(Error::engine(
                program.to_string_lossy(),
                "no installed language-pair modes were listed",
            ));
        }
        Ok(Self { program, modes })
    }

    /// Whether an installed Apertium mode translates `from` to `into`.
    pub fn supports(&self, from: &Language, into: &Language) -> bool {
        self.mode(from, into).is_some()
    }

    /// Translates `text` when a matching installed pair exists.
    ///
    /// `Ok(None)` means no installed mode covers this direction. A process
    /// failure is returned as an error rather than treated as unchanged text.
    pub fn translate(
        &self,
        text: &str,
        from: &Language,
        into: &Language,
    ) -> Result<Option<String>, Error> {
        let Some(mode) = self.mode(from, into) else {
            return Ok(None);
        };
        let mut child = Command::new(&self.program)
            .arg(mode)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| Error::engine(mode, error))?;
        let mut input = text.as_bytes().to_vec();
        let appended_linefeed = !text.ends_with('\n');
        if appended_linefeed {
            input.push(b'\n');
        }
        let write_result = child
            .stdin
            .take()
            .expect("stdin was configured as a pipe")
            .write_all(&input);
        if let Err(error) = write_result {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::engine(mode, error));
        }
        let output = child
            .wait_with_output()
            .map_err(|error| Error::engine(mode, error))?;
        if !output.status.success() {
            return Err(Error::engine(
                mode,
                String::from_utf8_lossy(&output.stderr).trim(),
            ));
        }
        let mut translated =
            String::from_utf8(output.stdout).map_err(|error| Error::engine(mode, error))?;
        if appended_linefeed {
            translated = translated
                .strip_suffix("\r\n")
                .or_else(|| translated.strip_suffix('\n'))
                .unwrap_or(&translated)
                .to_string();
        }
        Ok(Some(translated))
    }

    fn mode(&self, from: &Language, into: &Language) -> Option<&str> {
        let from = aliases(from);
        let into = aliases(into);
        self.modes.iter().find_map(|mode| {
            let (source, target) = mode.split_once('-')?;
            (from.iter().any(|alias| alias == source) && into.iter().any(|alias| alias == target))
                .then_some(mode.as_str())
        })
    }
}

fn valid_mode(line: &str) -> Option<String> {
    let mode = line.trim();
    let (source, target) = mode.split_once('-')?;
    if source.is_empty()
        || target.is_empty()
        || target.contains('-')
        || !source.bytes().all(|byte| byte.is_ascii_alphanumeric())
        || !target.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return None;
    }
    Some(mode.to_string())
}

fn aliases(language: &Language) -> Vec<String> {
    let code = language.language().as_str().to_lowercase();
    let mut aliases = vec![code.clone()];
    if let Some(iso) = IsoLanguage::from_639_1(&code) {
        aliases.push(iso.to_639_3().to_string());
    }
    if let Some(iso) = IsoLanguage::from_639_3(&code)
        && let Some(two_letter) = iso.to_639_1()
    {
        aliases.push(two_letter.to_string());
    }
    aliases
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::Apertium;

    fn fake_apertium(script: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let program = directory.path().join("apertium");
        std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).expect("write script");
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
            .expect("make executable");
        (directory, program)
    }

    #[test]
    fn discovers_installed_iso_639_3_modes() {
        let (_directory, program) =
            fake_apertium("test \"$1\" = -l && printf 'rus-eng eng-spa\\n'");
        let engine = Apertium::with_program(program).expect("a mode list");
        let russian: crate::Language = "ru".parse().expect("Russian");
        let english: crate::Language = "en".parse().expect("English");
        let spanish: crate::Language = "es".parse().expect("Spanish");
        assert!(engine.supports(&russian, &english));
        assert!(engine.supports(&english, &spanish));
    }

    #[test]
    fn runs_the_selected_mode_and_removes_only_the_added_linefeed() {
        let (_directory, program) = fake_apertium(
            "if [ \"$1\" = -l ]; then printf 'rus-eng\\n'; else cat >/dev/null; printf 'Translated\\n'; fi",
        );
        let engine = Apertium::with_program(program).expect("a mode list");
        let russian: crate::Language = "ru".parse().expect("Russian");
        let english: crate::Language = "en".parse().expect("English");
        assert_eq!(
            engine
                .translate("Текст.", &russian, &english)
                .expect("translation"),
            Some("Translated".to_string())
        );
    }

    #[test]
    fn does_not_infer_a_reverse_or_missing_pair() {
        let (_directory, program) = fake_apertium("test \"$1\" = -l && printf 'rus-eng\\n'");
        let engine = Apertium::with_program(program).expect("a mode list");
        let russian: crate::Language = "ru".parse().expect("Russian");
        let spanish: crate::Language = "es".parse().expect("Spanish");
        assert_eq!(
            engine
                .translate("Текст.", &russian, &spanish)
                .expect("an unsupported pair is not an engine failure"),
            None
        );
    }
}
