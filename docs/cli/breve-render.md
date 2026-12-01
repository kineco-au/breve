# `breve-render`

<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->

Render a score to SVG or PDF.

`breve-render` links Verovio, so it is a command of its own; `breve render` runs it with the same arguments.

--from names IN's format: Breve, MusicXML, compressed MusicXML or MIDI; `-` reads it from standard input. File names never choose a format. Whatever an import drops is printed as its summary, as `breve convert` prints it. Other formats are printed as Breve before rendering, so `--bars` and the PDF's embedded Breve work for all of them.

--to names what is written. `svg` writes one page as OUT, several as OUT-1.svg, OUT-2.svg, … (OUT without its `.svg`). `pdf` writes one PDF; `-` writes it to standard output. The files written are listed on standard output.

**Usage:** `breve-render [OPTIONS] --from <FROM> --to <TO> <IN> <OUT>`

Exits 0 when written, 1 when the input does not read or a part is unknown (the score's parts are listed), and 2 for usage and I/O errors. Messages go to standard error.

###### **Arguments:**

* `<IN>` — The score to read, or `-` for standard input
* `<OUT>` — The file to write, or `-` for a PDF on standard output

###### **Options:**

* `--from <FROM>` — IN's format

  Possible values: `breve`, `musicxml`, `mxl`, `midi`

* `--to <TO>` — What to write

  Possible values: `svg`, `pdf`

* `--bars <BARS>` — Only these bars, drawn in context: `9-12`, `9`, or `2:9-12` in movement 2
* `--part <PART>` — One instrument's part, by its short name (`Vn`), with multi-bar rests and its name in the page heads
* `--page <PAGE>` — The page size

  Default value: `a4`

  Possible values: `a4`, `letter`

* `--concert` — Transposing instruments at concert pitch
* `--one-system` — One system on one page, as wide as it needs (SVG only)
* `--no-source` — Leave the Breve out of a PDF's metadata
