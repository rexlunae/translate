# translate-cli

The `translate` command: translate the natural language inside any file
[`uast-grammar`](https://crates.io/crates/uast-grammar) understands, and leave
the structure of the file exactly as it was.

```text
translate [OPTIONS] [PATH]…

--lang <TAG>       destination language; defaults to the locale
-o, --output PATH  write here instead of beside the input
--in-place         rewrite the input files
--dry-run          report what would change; write nothing
-v, --verbose      report each run and the languages it crossed
```

With no path, standard input is read and standard output written:

```sh
cat notes.txt | translate --lang de > notes.de.txt
```

Everything it does is a call into the `translate` library, which is where the
documentation lives: <https://github.com/rexlunae/translate>.

## License

MIT.
