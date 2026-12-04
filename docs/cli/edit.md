# `breve edit`

<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->

Edit a Breve file a few bars at a time: replace a range of bars, insert bars, delete them, or replace the header. The rules (what each edit may change, spans and ties crossing the bars written, and what is refused) are the library's, in docs/edit.md.

The content (Breve bars as a fragment, or for `header` the header alone) comes from standard input, or from --content FILE. It is numbered as the bars it writes, `bar 9` for a replace of bar 9 and `bar 13` for an insert after bar 12; content numbered for other bars, as `breve bars` printed them, is renumbered so.

The file is rewritten in place, in canonical form, unless -o names another file, or `-` for standard output. A refused edit changes nothing: its errors are printed as `breve check` prints them, with the line and column in the content.

**Usage:** `breve edit [OPTIONS] <FILE> [COMMAND]`

A batch, --steps STEPS, applies several edits as one, all or none. STEPS is a JSON file: a list of steps, each with `edit` (`replace`, `insert`, `delete` or `header`) and what that edit takes: `bars` (`9-12`), `parts` (`["Vn", "Pf.R v2"]`), `after` (`"12"`, `"2:0"`) and `content`. Every step names bars, and numbers its content, as they were before the first, so a delete does not move the bars a later step names. A bar an earlier step removed cannot be named. Errors say which step failed, counting from 1.

Exits 0 when written, 1 when the file does not read or an edit is refused, and 2 for usage and I/O errors.

###### **Subcommands:**

* [`replace`](edit-replace.md) — Write the content in place of a range of bars
* [`insert`](edit-insert.md) — Insert the content's bars after a bar
* [`delete`](edit-delete.md) — Delete a range of bars
* [`header`](edit-header.md) — Replace the header, keeping every bar

###### **Arguments:**

* `<FILE>` — The Breve file

###### **Options:**

* `-o`, `--output <OUT>` — Write the result here instead of FILE; `-` for standard output
* `--json` — Print a refused edit's errors as JSON on standard output, as `breve check --json` prints a file's
* `--steps <STEPS>` — Apply a batch of edits from this JSON file
