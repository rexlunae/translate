# translate

**Translate the natural language inside any file `uast-grammar` understands,
and leave the structure of the file exactly as it was.**

A file is rarely only prose or only code. A Word document is XML inside a zip;
a Rust file is code with sentences in its comments and string literals; a
spreadsheet is shared strings beside numbers; an archive is a tree of all of
these. [`uast-grammar`](https://crates.io/crates/uast-grammar) reads every one
of them into the same lossless tree — a node is a byte span and a type, and the
leaves in order are the file again, byte for byte.

`translate` uses that. It finds prose (uast's own
`Discourse › Paragraph › Sentence › Token` subtrees), reads supported
sentences into `DependencyAnalysis`, transfers their lemmas, and realizes the
result with the destination language's profile. Unsupported sentences are
left whole. Everything outside a rewritten sentence is copied from the source:
tags, keys, identifiers, syntax, whitespace and line endings.

```text
$ translate --lang es README.md
$ cat notes.txt | translate --lang de > notes.de.txt
$ translate --lang es --in-place src/
```

## Repository layout

```
crates/translate        the library: traversal, semantic transfer and realization
crates/translate-cli    the `translate` binary
```

The split is deliberate: everything the binary does is a library call, so
another project can drive the same traversal with its own vocabulary, its own
readers, or its own reporting.

## What it guarantees

| Property | How |
|---|---|
| Structure is unchanged | Only a semantically translated sentence is replaced; every other byte is copied from the source |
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

## Translation engines

The default engine has no model or service. uast's `Chunker` reads supported
clauses into `DependencyAnalysis`; its `Translator` transfers lemmas on that
structure, and its `Realizer` lowers the result using the target language's
profile and lexicon. The phrase table supplies lexical meanings; callers can
add entries with `ancestry::Seal`:

```rust
use translate::{Language, ProseReader, Translator, Walk};

let en: Language = "en".parse()?;
let es: Language = "es".parse()?;
let reader = ProseReader::new();
let translator = Translator::builtin();
let text = "The house is big.";
let mut walk = Walk::new(&reader, &translator, &es, &en);
let tree = walk.discourse(text)?;
assert_eq!(walk.render_run(&tree, text)?.text, "La casa es grande.");
```

The transfer keys are **lemmas** (`be`, not `is`), because that is how uast's
translator looks them up. Library callers can extend the mappings with
`ancestry::Seal`.

The reusable implementation lives in `uast-natural-language` and is
re-exported by `uast-grammar`: `SentenceAnalysis` separates source reading from
target realization, `translation` provides sentence translation and seed
phrase tables, and language profiles and catalogs can be looked up by tag.
The optional `Apertium` adapter lives there too. `translate` supplies file
traversal, source selection, reporting and the CLI, rather than a separate
language engine.

Until those APIs are released on crates.io, the workspace pins the upstream
Git revision from [uast#386](https://github.com/rexlunae/uast/pull/386).

For example, `The house is big.` becomes `La casa es grande.`: the target
article agrees with the noun, the copula is realized in Spanish, and the
sentence is ordered by the Spanish profile. uast's parser is deliberately
shallow; a sentence it cannot analyze is kept intact rather than partly
translated token by token.

For deterministic machine translation with broader, locally installed
language-pair data, select Apertium:

```sh
translate --engine apertium --source ru --lang en
```

Install the Apertium runtime and the desired pair packages separately. The
adapter discovers installed modes with `apertium -l`, then invokes the local
pair; it does not use a network service or an LLM. Pair availability and
translation quality depend on those packages, so this is not a guarantee of
coverage for every language or direction. See [Apertium](https://apertium.org/)
and its [language-pair list](https://wiki.apertium.org/wiki/List_of_language_pairs).

## Language detection

Detection uses uast's `NaturalLanguageParser` and its seed lexicons, plus
lexical evidence for the supported Russian company-name pattern; this crate
does not rank languages itself.

Script evidence alone does **not** settle every Cyrillic text, because Russian
shares that script with other languages. The Russian legal-form phrase is
identified from lexicon evidence and represented as a company-type concept
before transfer.

- uast's lexicons are small demonstrations, not comprehensive dictionaries.
  Detection and semantic parsing are only as broad as the available language
  data.
- A run the detector leaves `und` is translated only where the **file's** own
  profile is a decision, never where it is a default. When nothing decides, the
  run is left as it was and the report says so.

The Russian company phrase is lowered through each of uast's built-in target
profiles (English, Spanish, German, Japanese, Chinese, Korean, Indonesian,
Swahili and Arabic). For other prose, use `--source` when the detector cannot
settle the source:

```sh
translate --lang es document.docx > translated.docx
```

The semantic engine remains limited by the shallow parser and small phrase
table. Apertium coverage is limited to locally installed pairs. `--source ru`
is an explicit assertion, not a way to supply missing language data. Library
callers can add semantic mappings with `Translator::seal`; the CLI does not
yet load a user dictionary.

The destination language is the user's configured language by default —
`LC_ALL`, then `LC_CTYPE`, then `LANG` (`es_ES.UTF-8` → `es-ES`; `C` and `POSIX`
name none) — or `--lang`.

## Command line

```
translate [OPTIONS] [PATH]…
```

| Option | Meaning |
|---|---|
| `--engine <semantic\|apertium>` | translation backend; Apertium uses locally installed pair data |
| `--apertium-bin <PATH>` | Apertium executable; requires `--engine apertium` |
| `--lang <TAG>` | destination language; defaults to the locale |
| `--source <TAG>` | source language when uast's detector returns `und` |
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
