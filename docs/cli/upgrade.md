# `breve upgrade`

<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->

Upgrade a file written in an older Breve to the current version, and print it. Since 0.2, dynamics are written in angle brackets and 0.1's bare ones are refused: each is bracketed where it stands (`mf` becomes `<mf>`, `...f` becomes `...<f>`). The `breve 0.1` or `breve 0.2` line becomes the current one. Everything else, comments and spacing included, is kept as written; a file in the current version comes back unchanged.

The result goes to standard output unless -o names another file, or --in-place rewrites FILE. A file that still does not read once upgraded prints its errors, as `breve check` does, and nothing is written.

**Usage:** `breve upgrade [OPTIONS] <FILE>`

With --json, a file that does not read prints `{"valid": false, "errors": [{"line", "column", "bar", "token", "message"}, …]}` on standard output.

Exits 0 when written, 1 when the file does not read once upgraded, and 2 for usage and I/O errors.

###### **Arguments:**

* `<FILE>` — The Breve file, or `-` for standard input

###### **Options:**

* `-o`, `--output <OUT>` — Write the result here instead of standard output; not FILE itself
* `--in-place` — Rewrite FILE with the result
* `--json` — Print the errors of a file that does not read as JSON on standard output
