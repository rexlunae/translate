# translate

**Translate the natural language inside any file `uast-grammar` understands,
and leave the structure of the file exactly as it was.**

A file is rarely only prose or only code. A Word document is XML inside a zip;
a Rust file is code with sentences in its comments and string literals; a
spreadsheet is shared strings beside numbers; an archive is a tree of all of
these. [`uast-grammar`](https://crates.io/crates/uast-grammar) reads every one
of them into the same lossless tree — a node is a byte span and a type, and the
leaves in order are the file again, byte for byte.

`translate` uses that. It walks the tree, finds the prose (uast's own
`Discourse › Paragraph › Sentence › Token` subtrees), and replaces **only the
words**. Everything else is a byte copied from the source: tags, keys,
identifiers, syntax, whitespace, line endings. A translation that cannot be
made leaves the run as it was, so the worst case is a file whose prose is still
in the source language — never one that no longer opens.

```text
$ translate --lang es README.md
$ cat notes.txt | translate --lang de > notes.de.txt
$ translate --lang es --in-place src/
```

## Repository layout

```
crates/translate        the library: traversal, reading, the word layer
crates/translate-cli    the `translate` binary
```

The split is deliberate: everything the binary does is a library call, so
another project can drive the same traversal with its own vocabulary, its own
readers, or its own reporting.

## What it guarantees

| Property | How |
|---|---|
| Structure is unchanged | Only leaf text inside a prose run is replaced; every other byte is copied from the source |
| Lossless round-trip | A translated source file still parses and reconstructs from its own tree |
| Binary files are untouched | A file with a NUL byte, invalid UTF-8 or a binary extension is copied through |
| Unreadable files are untouched | A file a reader rejects comes back unchanged, with no claim made |
| Nothing is guessed | A run uast's detector does not decide is left untranslated unless the file's own profile decides it |

## Formats

Which reader a file gets is decided by uast's own `FileFormat` registry, so a
format uast learns is a format this tool handles.

| Kind | Read by | Prose found in |
|---|---|---|
| Rust (`.rs`) | tree-sitter bridge + `ContentParser` | comments, doc comments, string literals |
| YAML (`.yaml`, `.yml`) | tree-sitter bridge + `ContentParser` | comments, scalars |
| JSON | `JsonParser` | string values (keys are left alone) |
| XML / SVG | `XmlParser` | element text and `CDATA` |
| Plain text | `DiscourseParser` | the whole file |
| zip (`.zip`, `.docx`, `.xlsx`, `.pptx`, ODF) | `zip` | each member |

Containers are recognised by signature **before** a file is called binary. A
Compound File (`d0cf11e0` — Word 97-2003, Excel 97-2003, PowerPoint 97-2003,
`.msi`, OLE documents) is recognised and *named*, and reported as a format uast
does not read yet ([rexlunae/uast#384](https://github.com/rexlunae/uast/issues/384));
it is not mistaken for a binary.

## The word layer

There is **no model and no service**. Words come from uast's phrase-table
`Translator` and its language profiles; a caller with a real lexicon seals more
words with `ancestry::Seal`:

```rust
use translate::{Language, Translator, ancestry::Seal};

let en: Language = "en".parse()?;
let es: Language = "es".parse()?;
let translator = Translator::builtin().seal(Seal::of(
    en.clone(),
    es.clone(),
    [("house", "casa"), ("be", "ser"), ("big", "grande")],
));
assert_eq!(translator.translate("houses", &en, &es).as_deref(), Some("casas"));
```

Keys are **lemmas** (`be`, not `is`), because that is how uast's translator
looks a word up; the crate carries a small English lemma table so `is`, `was`
and `written` find their base forms. A word the table does not have is left
exactly as it was — right for names, identifiers and words the table has no
opinion on.

Translation is currently **word-level**: the table's words are replaced; the
source's other words, its order and its punctuation stay. uast's realizer
(agreement, clause order, articles) works from a clause structure this walk
does not build yet, so articles are not agreed and word order is not changed.


## Language detection

Detection is uast's, and only uast's. `NaturalLanguageParser` decides from its
own lexicon and script evidence; this crate never ranks languages itself.

uast 0.1.1 adds Russian to its language catalog and profile, so callers can
seal Russian words and use the profile with the word layer. Script evidence
alone does **not** settle every Cyrillic text: the example
`Общество с ограниченной ответственностью «ИБС Экспертиза»` remains `und`

share that script. Without a separate signal, the detector correctly refuses
Two consequences worth knowing before relying on it:

- uast's built-in lexicon is small (13 headwords). Prose made of those words is
  decided confidently — a single word such as `colour` settles English; most
  other prose comes back `und`.
- A run the detector leaves `und` is translated only where the **file's** own
  profile is a decision, never where it is a default. When nothing decides, the
  run is left as it was and the report says so.

uast 0.1.1 registers Russian and provides a Russian language profile and seed
lexicon. Script evidence alone still cannot distinguish Russian from other
Cyrillic languages: the sample
`Общество с ограниченной ответственностью «ИБС Экспертиза»` remains `und`.
When you know the source language, pass `--source ru`; this is an explicit
assertion, not an automatic guess:

```sh
translate --source ru --lang es --allow-unchanged document.docx > translated.docx
```

The built-in command currently has no Russian-to-Spanish phrase table, so
`--source ru` makes the source explicit but **does not translate Russian
words**: unknown words remain unchanged and, unless `--allow-unchanged` is
passed, the command reports that no words were translated. Library callers can
provide their own vocabulary with `Translator::seal`; the CLI does not yet
load a user dictionary.

The destination language is the user's configured language by default —
`LC_ALL`, then `LC_CTYPE`, then `LANG` (`es_ES.UTF-8` → `es-ES`; `C` and `POSIX`
name none) — or `--lang`.

## Command line

```
translate [OPTIONS] [PATH]…
```

| Option | Meaning |
|---|---|
| `--lang <TAG>` | destination language; defaults to the locale |
| `-o, --output <PATH>` | write here instead of beside the input |
| `--in-place` | rewrite the input files |
| `--dry-run` | report what would change; write nothing |
| `-v, --verbose` | report each run and the languages it crossed |
| `--allow-unchanged` | succeed even when a file translated nothing |

With no `PATH`, standard input is read and standard output written.

### Nothing is translated silently

A file that comes back byte for byte says why on standard error, and the
command exits with **status 3** unless `--allow-unchanged` is given. The bytes
are still written, so a pipe is never truncated — but a script can tell "this
file needed no translation" from "this file was translated":

```text
$ translate --lang es Руководство.doc > out.doc
Руководство.doc: unsupported format: legacy Office (Compound File Binary) is not
read by uast yet (see https://github.com/rexlunae/uast/issues/384)
$ echo $?
3
```

The reasons are distinct, because they mean different things: `binary file`,
`no prose in this file`, `unsupported format: …`, `the reader rejected this
file`. Exit codes: `0` translated, `1` unreadable input or write failure,
`2` unusable command line, `3` nothing translated.

## Using it as a library

```rust
use translate::{File, Language, ProseReader, Translator};

let reader = ProseReader::new();
let translator = Translator::builtin();
let target: Language = "es".parse()?;

let outcome = File::translate("map.json", &reader, &translator, &target)?;
println!("{} bytes", outcome.bytes().len());
for run in &outcome.runs {
    println!("{} {:?} rewrote={}", run.at, run.crossed, run.rewrote);
}
```

Lower-level pieces — `Walk` (rewrite one prose tree), `ProseReader` (read and
detect), `format::shape` (decide a file's kind), `detect::Detected` (the
locale) — are public for tools that drive the traversal themselves.


## Status

Early, and honest about it:

- ✅ locale detection, `Language` matching (`pt` covers `pt-BR`, `pt-PT` does
  not), `und` handling, binary passthrough, CRLF preservation
- ✅ JSON values, plain text, ZIP metadata preservation, directory walks
- ⚠️ Rust comments and string literals, and XML text nodes, are wired and their
  tests are written, but those fixtures are `und`: they contain no word from
  uast's lexicon, so the runs are correctly left alone
- ✅ the `translate` binary: every CLI contract test passes — standard input
  to standard output, a file to `--output`, `--in-place`, `--dry-run`,
  `--verbose`, the locale default, `--lang` overriding it, binary passthrough,
  and a missing file reported with its path

## Install

From the repository root — **not** from inside `crates/translate`, which is the
library and has no binary:

```sh
cargo install --path crates/translate-cli
```

## Building

```sh
cargo test                                  # unit tests, doc tests, contract suite
cargo run -p translate-cli -- --lang es notes.txt
```

Rust 2024 edition, `1.89` minimum. `zip` is pinned to a release that deflates
through a pure-Rust backend, so the whole dependency tree is MIT/Apache-2.0.

## License

MIT. See [LICENSE](LICENSE).
