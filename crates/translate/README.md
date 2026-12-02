# translate

The library behind the `translate` command. It walks a
[`uast-grammar`](https://crates.io/crates/uast-grammar) tree, analyzes supported
prose sentences into a dependency representation, transfers them, and realizes
the result in the target language. Bytes outside translated sentences remain
unchanged.

Sentence analysis, target realization, seed phrase tables, language-data lookup
and the optional Apertium adapter are shared APIs in `uast-natural-language`,
re-exported by `uast-grammar`. This crate adds file traversal and reporting.

The repository README covers formats, guarantees and known limits:
<https://github.com/rexlunae/translate>. This file is what crates.io shows.

## What this crate is for

A tool that translates *files* rather than strings has to know which bytes are
language and which are structure. uast's lossless tree answers that. The
translation path uses `Chunker` → `DependencyAnalysis` → `Translator` →
`Realizer`:

```rust
use translate::{Language, ProseReader, Translator, Walk};

let reader = ProseReader::new();
let translator = Translator::builtin();
let target: Language = "es".parse()?;
let source: Language = "en".parse()?;

let text = "The house is big.";
let mut walk = Walk::new(&reader, &translator, &target, &source);
let tree = walk.discourse(text)?;
let out = walk.render_run(&tree, text)?;

assert_eq!(out.text, "La casa es grande.");
assert_eq!(out.rewritten, 1);
# Ok::<(), translate::Error>(())
```

For files, `File::translate` does all of it — format sniffing, reading, the
walk, archives — and reports what it translated:

```rust
use translate::{File, Language, ProseReader, Translator};

# let dir = std::env::temp_dir().join(format!("translate-readme-{}", std::process::id()));
# std::fs::create_dir_all(&dir)?;
# let path = dir.join("config.json");
# std::fs::write(&path, "{\n  \"message\": \"The house is big.\"\n}\n")?;
let outcome = File::translate(
    &path,
    &ProseReader::new(),
    &Translator::builtin(),
    &"es".parse::<Language>()?,
)?;

assert_eq!(std::str::from_utf8(outcome.bytes())?, "{\n  \"message\": \"La casa es grande.\"\n}\n");
assert!(outcome.runs.iter().any(|run| run.rewrote));
# std::fs::remove_dir_all(&dir)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

## The pieces

| Type | Role |
|---|---|
| `File` / `tree` | a path or a directory in, translated bytes out |
| `Walk` | translate supported sentences through the configured engine |
| `ProseReader` | uast's detector and discourse reader, behind one type |
| `Translator` + `ancestry::Seal` | semantic lemma transfer, with caller-supplied mappings |
| `apertium::Apertium` | optional adapter for locally installed Apertium rule-based language pairs |
| `format::shape` | binary, text, or container — by uast's `FileFormat` |
| `Language`, `detect::Detected` | BCP 47 tags, dialect matching, the locale |
| `Outcome`, `Run` | what was translated, and what was left alone |

## Limits, stated plainly

- **Parsing is shallow.** uast's `Chunker` accepts supported clause shapes and
  refuses sentences it cannot analyze. Those sentences stay intact; they are
  not partly translated by surface-token substitution.
- **Language data is limited.** Phrase tables and seed lexicons are
  demonstrations, not comprehensive translation dictionaries. The Russian
  limited-liability-company expression is modeled as a semantic concept and
  can be realized in each built-in target profile.
- **Detection uses uast.** Seed lexicons add evidence beyond script detection;
  unresolved sources are left untranslated rather than guessed at.
- **Apertium is external.** Its runtime and language-pair packages must be
  installed separately; only installed directions can be used, and coverage
  is not universal.
- **Archives are zip.** Office and OpenDocument documents work because they
  are zips; tar and gzip are not handled.

## Features

| Feature | Default | Effect |
|---|---|---|
| `zip` | no | zip containers: `.docx`, `.xlsx`, `.odt` and archives |

## License

MIT.
