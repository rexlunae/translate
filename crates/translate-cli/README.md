# translate-cli

The `translate` command: translate the natural language inside any file
[`uast-grammar`](https://crates.io/crates/uast-grammar) understands, and leave
the structure of the file exactly as it was.

```text
translate [OPTIONS] [PATH]…

--engine <semantic|apertium> translation backend (default: semantic)
--apertium-bin <PATH>  Apertium executable when using that engine
--lang <TAG>        destination language; defaults to the locale
--source <TAG>      source to use only when uast's detector says `und`
-o, --output PATH   write here instead of beside the input
--in-place          rewrite the input files
--dry-run           report what would change; write nothing
-v, --verbose       report each run and the languages it crossed
--allow-unchanged   succeed even when a file translated nothing
```

With no path, standard input is read and standard output written:

```sh
cat notes.txt | translate --lang de > notes.de.txt
```

The Russian company name is recognized from lexical evidence and translated
through a semantic company-type representation before target-language
realization. With English as the configured destination:

```sh
printf '%s\n' 'Общество с ограниченной ответственностью «ИБС Экспертиза»' \
  | translate
```

The output is `Company with limited liability «IBS Expertise»`. Use `--lang`
to select another built-in target profile; the same semantic company type can
be lowered into English, Spanish, German, Japanese, Chinese, Korean,
Indonesian, Swahili or Arabic. General prose translation still depends on
uast's shallow parser and the small phrase tables. Library callers can add
lemma mappings with `Translator::seal`; loading a user dictionary from the
CLI is not implemented.

For deterministic machine translation, `--engine apertium` uses the Apertium
executable and whichever language-pair packages are installed locally:

```sh
translate --engine apertium --source ru --lang en < notes.ru.txt
```

Install Apertium and the desired pairs separately. The engine is offline and
rule-based; it does not provide universal coverage, and a requested direction
must be present in `apertium -l`.

### Nothing is translated silently

A file that comes back byte for byte says why on standard error, and exits
**3** unless `--allow-unchanged` is passed. Its bytes are still written, so a
pipe is not truncated:

```text
$ translate --lang es Руководство.doc > out.doc
Руководство.doc: unsupported format: legacy Office (Compound File Binary) is
not read by uast yet (see https://github.com/rexlunae/uast/issues/384)
$ echo $?
3
```

Exit codes: `0` translated, `1` unreadable input or write failure, `2` unusable
command line, `3` nothing translated.
For a directory, individual file failures are reported without preventing
other successfully translated files from being written with `--in-place`.

Everything it does is a call into the `translate` library, which is where the
documentation lives: <https://github.com/rexlunae/translate>.

## License

MIT.
