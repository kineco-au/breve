# The command line

<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->

Two commands: `breve` needs only the library; `breve-render` links Verovio, so it is kept apart, and `breve render` runs it. Exit codes and what every command shares are in [`breve`](breve.md); the [examples](../../README.md#examples) in the root README pipe a score through edits to MIDI, audio, MEI and MusicXML.

| Command | What it does |
|---|---|
| [`breve`](breve.md) | Check, convert, edit and render Breve music notation |
| [`breve check`](check.md) | Check a Breve file and print every error |
| [`breve convert`](convert.md) | Convert between Breve, MusicXML, MIDI and MEI |
| [`breve bars`](bars.md) | Print a range of bars, or the header, as the edits take them back |
| [`breve edit`](edit.md) | Edit a Breve file's bars or header, or apply a batch of edits |
| [`breve edit replace`](edit-replace.md) | Write the content in place of a range of bars |
| [`breve edit insert`](edit-insert.md) | Insert the content's bars after a bar |
| [`breve edit delete`](edit-delete.md) | Delete a range of bars |
| [`breve edit header`](edit-header.md) | Replace the header, keeping every bar |
| [`breve copy`](copy.md) | Copy bars, or some parts' bars, to another place in a Breve file |
| [`breve move`](move.md) | Move bars, or some parts' bars, to another place in a Breve file |
| [`breve upgrade`](upgrade.md) | Upgrade a Breve 0.1, 0.2 or 0.3 file to the current version |
| [`breve transpose`](transpose.md) | Transpose a Breve file, or some of its bars and parts |
| [`breve quantize`](quantize.md) | Snap a Breve file's rhythm to a coarser grid |
| [`breve scale`](scale.md) | Multiply a Breve file's note values by a factor (not a musical scale) |
| [`breve serve`](serve.md) | Open a score in the browser, to edit its markup beside its drawing |
| [`breve render`](render.md) | Render to SVG or PDF, through `breve-render` |
| [`breve-render`](breve-render.md) | Render a score to SVG or PDF |
