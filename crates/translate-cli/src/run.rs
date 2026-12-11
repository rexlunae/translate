//! What the command does once the arguments are read: pick the destination,
//! translate each input, and report.
//!
//! Everything here takes its inputs as parameters — the arguments, the
//! environment, the three streams — so the behaviour a shell sees is the
//! behaviour the tests drive.

use std::collections::HashSet;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser as _;
use translate::{File, Language, Outcome, PackStore, ProseReader, Translator};

use crate::cli::Arguments;

/// Exit code for a command line that cannot mean anything.
pub const USAGE: u8 = 2;
/// Exit code for an input that could not be read or written.
pub const FAILED: u8 = 1;
/// Exit code for a file that was read and translated nothing: binary, a
/// format uast does not read, or no prose. Distinct from `FAILED` because the
/// file is not broken — the user's input simply has nothing this tool can
/// translate, and a script may want to tell the two apart.
pub const UNCHANGED: u8 = 3;

/// The command, with its inputs passed in.
pub fn main(
    arguments: impl IntoIterator<Item = OsString>,
    environment: &dyn Fn(&str) -> Option<String>,
    out: &mut dyn Write,
    error: &mut dyn Write,
    input: &mut dyn Read,
) -> ExitCode {
    let arguments = Arguments::parse_from(arguments);
    let Some(target) = arguments.target(environment) else {
        let _ = writeln!(
            error,
            "translate: no destination language: pass --lang, or set LC_ALL, LC_CTYPE or LANG"
        );
        return ExitCode::from(USAGE);
    };

    let mut loaded_pack_files = LoadedPacks::default();
    let mut store = PackStore::with_builtins();

    // Load explicit `--pack` files in tier 0 (highest precedence), environment
    // `TRANSLATE_PACK_DIR` files in tier 1, and default user pack directories
    // in tier 2. Individual files are expanded and deduplicated across all
    // sources so overlapping `--pack` and discovered directories never load
    // or double-count the same pack file twice.
    let mut tiered_sources: Vec<(usize, PathBuf, bool)> = arguments
        .packs
        .iter()
        .cloned()
        .map(|path| (0, path, true))
        .collect();
    if !arguments.no_default_packs {
        tiered_sources.extend(
            env_pack_paths(environment)
                .into_iter()
                .map(|path| (1, path, true)),
        );
        tiered_sources.extend(
            default_pack_dirs(environment)
                .into_iter()
                .map(|path| (2, path, false)),
        );
    }

    for (tier, source_path, must_exist) in tiered_sources {
        let files = match expand_pack_files(&source_path, must_exist) {
            Ok(files) => files,
            Err(load_error) => {
                let _ = writeln!(error, "translate: {load_error}");
                return ExitCode::from(FAILED);
            }
        };
        for file in files {
            if loaded_pack_files.contains(&file) {
                continue;
            }
            if let Err(load_error) = store.load_file_in_tier(tier, &file) {
                let _ = writeln!(error, "translate: {load_error}");
                return ExitCode::from(FAILED);
            }
            loaded_pack_files.insert_file(&file);
        }
    }

    let (translator, reader) = if store.has_loaded_packs() {
        let store = Arc::new(store);
        (
            Translator::builtin().with_packs(Arc::clone(&store)),
            ProseReader::with_packs(store),
        )
    } else {
        (Translator::builtin(), ProseReader::new())
    };
    let code = if arguments.paths.is_empty() {
        stream(input, &target, &arguments, out, error, &reader, &translator)
    } else {
        paths(
            &arguments,
            &target,
            out,
            error,
            &reader,
            &translator,
            &loaded_pack_files,
        )
    };
    ExitCode::from(code)
}

/// Standard input to standard output.
#[allow(clippy::too_many_arguments)]
fn stream(
    input: &mut dyn Read,
    target: &Language,
    arguments: &Arguments,
    out: &mut dyn Write,
    error: &mut dyn Write,
    reader: &ProseReader,
    translator: &Translator,
) -> u8 {
    let mut bytes = Vec::new();
    if let Err(io_error) = input.read_to_end(&mut bytes) {
        return report(error, &format!("standard input: {io_error}"));
    }
    let named = File::translate_named_bytes(
        "stdin",
        &bytes,
        reader,
        translator,
        arguments.source.as_ref(),
        target,
    );
    let outcome = match named {
        Ok(outcome) => outcome,
        Err(failure) => return report(error, &failure.to_string()),
    };
    let reported = report_runs(error, arguments, &outcome);
    if arguments.dry_run {
        return reported.err().unwrap_or(0);
    }
    // The bytes are written even when the run is reported as a failure, so a
    // pipe never truncates: an untranslated file still comes out whole.
    let written = out
        .write_all(outcome.bytes())
        .map_err(|io_error| report(error, &format!("standard output: {io_error}")));
    reported.and(written).err().unwrap_or(0)
}

/// Every path, followed into directories; each file translated.
fn paths(
    arguments: &Arguments,
    target: &Language,
    out: &mut dyn Write,
    error: &mut dyn Write,
    reader: &ProseReader,
    translator: &Translator,
    loaded_pack_files: &LoadedPacks,
) -> u8 {
    if arguments.output.is_some() && arguments.paths.len() > 1 {
        let _ = writeln!(
            error,
            "translate: --output names one file, and {} paths were given",
            arguments.paths.len()
        );
        return USAGE;
    }
    if let Some(output) = &arguments.output
        && loaded_pack_files.contains(output)
    {
        return report(
            error,
            &format!(
                "{}: refuses to overwrite loaded language pack",
                output.display()
            ),
        );
    }
    let mut code = 0;
    for path in &arguments.paths {
        let this = one(
            path,
            arguments,
            target,
            out,
            error,
            reader,
            translator,
            loaded_pack_files,
        );
        // Every path is tried; an I/O failure outranks an unchanged result.
        if this == FAILED || (this != 0 && code == 0) {
            code = this;
        }
    }
    code
}

/// One path: a file, or a directory whose files are each translated.
#[allow(clippy::too_many_arguments)]
fn one(
    path: &Path,
    arguments: &Arguments,
    target: &Language,
    out: &mut dyn Write,
    error: &mut dyn Write,
    reader: &ProseReader,
    translator: &Translator,
    loaded_pack_files: &LoadedPacks,
) -> u8 {
    if !path.exists() {
        return report(
            error,
            &format!("{}: no such file or directory", path.display()),
        );
    }
    let is_dir = path.is_dir();
    if !is_dir && loaded_pack_files.contains(path) {
        return passthrough_loaded_pack(path, arguments, out, error);
    }
    let results = if is_dir {
        translate::tree_results_with_source(
            path,
            reader,
            translator,
            arguments.source.as_ref(),
            target,
        )
    } else {
        Ok(vec![(
            path.to_path_buf(),
            File::translate_with_source(
                path,
                reader,
                translator,
                arguments.source.as_ref(),
                target,
            ),
        )])
    };
    let results = match results {
        Ok(results) => results,
        Err(failure) => return report(error, &failure.to_string()),
    };
    let mut code = 0;
    let mut outcomes = Vec::new();
    let mut skipped_packs = 0usize;
    for (file, result) in results {
        if loaded_pack_files.contains(&file) {
            skipped_packs += 1;
            continue;
        }
        match result {
            Ok(outcome) => outcomes.push(outcome),
            Err(failure) => {
                let message = if matches!(failure, translate::Error::File { .. }) {
                    failure.to_string()
                } else {
                    format!("{}: {failure}", file.display())
                };
                report(error, &message);
                code = FAILED;
            }
        }
    }
    for outcome in &outcomes {
        if let Err(this) = report_runs(error, arguments, outcome)
            && code == 0
        {
            code = this;
        }
    }
    if is_dir && outcomes.is_empty() && skipped_packs > 0 && code == 0 {
        let _ = writeln!(
            error,
            "{}: skipped {skipped_packs} loaded language pack(s); no files translated",
            path.display()
        );
        if !arguments.allow_unchanged {
            code = UNCHANGED;
        }
    }
    if arguments.dry_run {
        return code;
    }
    let write = if arguments.in_place {
        in_place(&outcomes, error)
    } else if code == FAILED {
        Ok(())
    } else {
        emit(&outcomes, is_dir, arguments, out, error)
    };
    // A write failure outranks a "nothing translated" report: the file did not
    // get wherever it was meant to go.
    match write {
        Err(failure) => failure,
        Ok(()) => code,
    }
}

/// Writes each outcome where it belongs without `--in-place`:
///
/// - `--output` writes the one file there,
/// - a single path writes its translation to standard output, which is how a
///   translation is piped on without being left beside the source,
/// - a directory writes nothing: a directory is read to report what it holds,
///   and letting it print every file's text would be a flood, while writing
///   beside each source would modify a tree the user only asked about.
fn emit(
    outcomes: &[Outcome],
    is_dir: bool,
    arguments: &Arguments,
    out: &mut dyn Write,
    error: &mut dyn Write,
) -> Result<(), u8> {
    if let Some(output) = &arguments.output {
        let Some(outcome) = outcomes.first() else {
            return Ok(());
        };
        return std::fs::write(output, outcome.bytes())
            .map_err(|io_error| report(error, &format!("{}: {io_error}", output.display())));
    }
    if is_dir {
        return Ok(());
    }
    let [single] = outcomes else {
        return Ok(());
    };
    out.write_all(single.bytes())
        .map_err(|io_error| report(error, &format!("standard output: {io_error}")))
}

/// Writes each outcome back over the file it was read from.
fn in_place(outcomes: &[Outcome], error: &mut dyn Write) -> Result<(), u8> {
    let mut code = Ok(());
    for outcome in outcomes {
        if let Err(io_error) = std::fs::write(outcome.name(), outcome.bytes()) {
            let failure = report(error, &format!("{}: {io_error}", outcome.name().display()));
            if code.is_ok() {
                code = Err(failure);
            }
        }
    }
    code
}

/// What the run says about one file, and whether it counts as a translation.
///
/// This is where "nothing happened" stops being silent. A file that came back
/// byte for byte is always explained on stderr; with `--allow-unchanged` that
/// explanation is a note, and without it the file is a failure, because a
/// pipeline that passes an untranslated file through without saying so is the
/// one outcome a translator must never produce.
fn report_runs(error: &mut dyn Write, arguments: &Arguments, outcome: &Outcome) -> Result<(), u8> {
    let name = outcome.name().display();
    let changed = outcome.runs.iter().filter(|run| run.rewrote).count();
    match outcome.verdict.reason() {
        Some(reason) => {
            let _ = writeln!(error, "{name}: {reason}");
            if arguments.allow_unchanged {
                Ok(())
            } else {
                Err(UNCHANGED)
            }
        }
        None => {
            if arguments.verbose || arguments.dry_run {
                for run in &outcome.runs {
                    let crossed = run.crossed.as_ref().map_or_else(
                        || "-".to_string(),
                        |(from, into)| format!("{from} -> {into}"),
                    );
                    let verb = if run.rewrote {
                        "translated"
                    } else {
                        "left as it was"
                    };
                    let _ = writeln!(error, "{}: {verb} {crossed}", run.at);
                }
                let _ = writeln!(
                    error,
                    "{name}: translated {changed} of {} prose run(s)",
                    outcome.runs.len()
                );
            }
            Ok(())
        }
    }
}

/// A failure, written where the user will see it, as the code to return.
fn report(error: &mut dyn Write, message: &str) -> u8 {
    let _ = writeln!(error, "translate: {message}");
    FAILED
}

/// Reports a directly named loaded pack as skipped and honors the unchanged
/// passthrough contract for stdout or a separate `--output` destination.
fn passthrough_loaded_pack(
    path: &Path,
    arguments: &Arguments,
    out: &mut dyn Write,
    error: &mut dyn Write,
) -> u8 {
    let _ = writeln!(error, "{}: skipped (loaded language pack)", path.display());
    let code = if arguments.allow_unchanged {
        0
    } else {
        UNCHANGED
    };
    if arguments.dry_run || arguments.in_place {
        return code;
    }
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(io_error) => return report(error, &format!("{}: {io_error}", path.display())),
    };
    let write = if let Some(output) = &arguments.output {
        std::fs::write(output, &bytes)
            .map_err(|io_error| report(error, &format!("{}: {io_error}", output.display())))
    } else {
        out.write_all(&bytes)
            .map_err(|io_error| report(error, &format!("standard output: {io_error}")))
    };
    match write {
        Err(failure) => failure,
        Ok(()) => code,
    }
}

/// Expands a pack file or directory path into individual sorted `*.json` pack
/// files, matching `PackStore::load_dir` order and filtering. When `must_exist`
/// is `false` (for default user pack directories), a missing directory yields
/// an empty list rather than an error.
fn expand_pack_files(path: &Path, must_exist: bool) -> Result<Vec<PathBuf>, String> {
    if !must_exist && !path.is_dir() {
        return Ok(Vec::new());
    }
    if path.is_dir() {
        let entries = std::fs::read_dir(path)
            .map_err(|err| format!("cannot read pack directory {}: {err}", path.display()))?;
        let mut files = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|err| {
                format!("cannot inspect pack directory {}: {err}", path.display())
            })?;
            let child = entry.path();
            if child.is_file()
                && child
                    .extension()
                    .and_then(std::ffi::OsStr::to_str)
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            {
                files.push(child);
            }
        }
        files.sort();
        Ok(files)
    } else {
        Ok(vec![path.to_path_buf()])
    }
}

/// Paths configured in `TRANSLATE_PACK_DIR` (using the platform path-list
/// separator, `:` on Unix and `;` on Windows). Empty entries are ignored.
fn env_pack_paths(environment: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let Some(raw) = environment("TRANSLATE_PACK_DIR") else {
        return Vec::new();
    };
    if raw.trim().is_empty() {
        return Vec::new();
    }
    std::env::split_paths(&raw)
        .filter(|path| !path.as_os_str().is_empty())
        .collect()
}

/// Platform default directories for automatically discovered user language
/// packs. Missing directories are skipped quietly by the caller.
fn default_pack_dirs(environment: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(xdg) = environment("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        dirs.push(PathBuf::from(xdg).join("translate").join("packs"));
    } else if let Some(home) = environment("HOME").filter(|v| !v.is_empty()) {
        dirs.push(
            PathBuf::from(&home)
                .join(".local")
                .join("share")
                .join("translate")
                .join("packs"),
        );
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = environment("HOME").filter(|v| !v.is_empty()) {
        dirs.push(
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("translate")
                .join("packs"),
        );
    }
    #[cfg(target_os = "windows")]
    if let Some(appdata) = environment("APPDATA").filter(|v| !v.is_empty()) {
        dirs.push(PathBuf::from(appdata).join("translate").join("packs"));
    }
    dirs
}

/// Tracks loaded JSON pack files by both canonical path and (on Unix)
/// filesystem identity `(dev, ino)` so symlinks and hard links cannot bypass
/// pack-overwrite protection.
#[derive(Default)]
struct LoadedPacks {
    paths: HashSet<PathBuf>,
    #[cfg(unix)]
    file_ids: HashSet<(u64, u64)>,
}

impl LoadedPacks {
    fn insert_file(&mut self, path: &Path) {
        if let Ok(canonical) = std::fs::canonicalize(path) {
            self.paths.insert(canonical);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt as _;
            if let Ok(meta) = std::fs::metadata(path) {
                self.file_ids.insert((meta.dev(), meta.ino()));
            }
        }
    }

    fn contains(&self, path: &Path) -> bool {
        if self.paths.is_empty() {
            #[cfg(unix)]
            if self.file_ids.is_empty() {
                return false;
            }
            #[cfg(not(unix))]
            return false;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt as _;
            if let Ok(meta) = std::fs::metadata(path)
                && self.file_ids.contains(&(meta.dev(), meta.ino()))
            {
                return true;
            }
        }
        std::fs::canonicalize(path).is_ok_and(|canonical| self.paths.contains(&canonical))
    }
}
