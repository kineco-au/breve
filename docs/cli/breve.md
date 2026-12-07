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
* [`copy`](copy.md) — Copy bars, or some parts' bars, to another place in a Breve file
* [`move`](move.md) — Move bars, or some parts' bars, to another place in a Breve file
* [`upgrade`](upgrade.md) — Upgrade a Breve 0.1, 0.2 or 0.3 file to the current version
* [`transpose`](transpose.md) — Transpose a Breve file, or some of its bars and parts
* [`quantize`](quantize.md) — Snap a Breve file's rhythm to a coarser grid
* [`scale`](scale.md) — Multiply a Breve file's note values by a factor (not a musical scale)
* [`serve`](serve.md) — Open a score in the browser, to edit its markup beside its drawing
* [`render`](render.md) — Render to SVG or PDF, through `breve-render`
