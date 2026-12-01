# `breve check`

<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->

Check a Breve file against the grammar and validation (SPEC.md section 16 and appendix A), and print every error.

Every error is printed as `FILE:LINE:COLUMN: bar N: message` (`<stdin>` for standard input), then the count. A valid file prints nothing. Only Breve is checked; other formats are read by `breve convert`.

**Usage:** `breve check [OPTIONS] <FILE>`

With --json, standard output holds `{"valid": …, "errors": [{"line", "column", "bar", "token", "message"}, …]}` instead.

###### **Arguments:**

* `<FILE>` — The file, or `-` for standard input

###### **Options:**

* `--json` — Print the result as JSON on standard output
