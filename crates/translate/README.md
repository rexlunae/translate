# translate

The library behind the `translate` command: it walks a
[`uast-grammar`](https://crates.io/crates/uast-grammar) tree, finds the prose
in it, and replaces only the words — every other byte of the file is copied
from the source.

The repository README covers the formats, the guarantees and the known limits:
<https://github.com/rexlunae/translate>. This file is what crates.io shows.

## What this crate is for

A tool that translates *files* rather than strings has to know which bytes are
language and which are structure. That question is already answered by uast's
lossless tree, so this crate contributes only the traversal and the word layer:

```rust
use translate::{Language, ProseReader, Translator, Walk};

let reader = ProseReader::new();
let translator = Translator::builtin();
let target: Language = "es".parse()?;
let source: Language = "en".parse()?;

let text = "The colour is big.";
let mut walk = Walk::new(&reader, &translator, &target, &source);
let tree = walk.discourse(text)?;
let out = walk.render_run(&tree, text);

assert_eq!(out.text, "The colour ser grande.");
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
# std::fs::write(&path, "{\n  \"message\": \"The colour is big.\"\n}\n")?;
let outcome = File::translate(
    &path,
    &ProseReader::new(),
    &Translator::builtin(),
    &"es".parse::<Language>()?,
)?;

assert_eq!(std::str::from_utf8(outcome.bytes())?, "{\n  \"message\": \"The colour ser grande.\"\n}\n");
assert!(outcome.runs.iter().any(|run| run.rewrote));
# std::fs::remove_dir_all(&dir)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

## The pieces

| Type | Role |
|---|---|
| `File` / `tree` | a path or a directory in, translated bytes out |
| `Walk` | rewrite one prose tree, leaf by leaf |
| `ProseReader` | uast's detector and discourse reader, behind one type |
| `Translator` + `ancestry::Seal` | uast's phrase table, plus words you seal |
| `format::shape` | binary, text, or container — by uast's `FileFormat` |
| `Language`, `detect::Detected` | BCP 47 tags, dialect matching, the locale |
| `Outcome`, `Run` | what was translated, and what was left alone |

## Limits, stated plainly

- **Word-level.** The word table is consulted; order, agreement and articles
  are not yet rebuilt, so a translation reads like interlinear gloss.
- **Detection is uast's.** Its built-in lexicon is small, so most prose is
  `und` and left untranslated rather than guessed at.
- **Archives are zip.** Office and OpenDocument documents work because they
  are zips; tar and gzip are not handled.

## Features

| Feature | Default | Effect |
|---|---|---|
| `zip` | no | zip containers: `.docx`, `.xlsx`, `.odt` and archives |

## License

MIT.
