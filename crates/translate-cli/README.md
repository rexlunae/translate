# translate-cli

The `translate` command: translate the natural language inside any file
[`uast-grammar`](https://crates.io/crates/uast-grammar) understands, and leave
the structure of the file exactly as it was.

```text
translate [OPTIONS] [PATH]…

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

For ambiguous Cyrillic, state the source rather than guessing. The built-in
table includes a small Russian-to-English vocabulary, including the terms in
this company name. With English as the configured destination:

```sh
printf '%s\n' 'Общество с ограниченной ответственностью «ИБС Экспертиза»' \
  | translate --source ru
```

The output is `Company with limited liability «IBS Expertise»`. `--source`
identifies ambiguous Russian prose; it does not guess the destination, which
still comes from `--lang` or the user's locale. Other language directions and
words not in the built-in table remain unchanged. Library callers can add
entries with `Translator::seal`; loading a user dictionary from the CLI is not
implemented.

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
