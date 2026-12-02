# `breve`

<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->

Check, convert, edit and render Breve music notation.

Two commands: `breve` needs only the library; `breve-render` links Verovio, so it is kept apart, and `breve render` runs it.

**Usage:** `breve [COMMAND]`

Every command exits 0 on success, 1 when the input does not check or read, and 2 for usage and I/O errors. Messages go to standard error.

###### **Subcommands:**

* [`check`](check.md) — Check a Breve file and print every error
* [`convert`](convert.md) — Convert between Breve, MusicXML, MIDI and MEI
* [`bars`](bars.md) — Print a range of bars, or the header, as the edits take them back
* [`edit`](edit.md) — Edit a Breve file's bars or header, or apply a batch of edits
* [`serve`](serve.md) — Open a score in the browser, to edit its markup beside its drawing
* [`render`](render.md) — Render to SVG or PDF, through `breve-render`
