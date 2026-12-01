# `breve convert`

<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->

Convert between Breve, MusicXML, MIDI and MEI.

Formats come from the extensions; --from and --to name them instead. IN `-` reads standard input, as Breve unless --from says otherwise; OUT `-` writes standard output and needs --to. OUT is overwritten.

Every pair converts through the score model, not through Breve text. System and page breaks read from MusicXML are written to MusicXML and MEI.

What the reader could not hold prints to standard error as one summary line: `IN: 3 × wedge (bars 4, 9 on Vn); 41 layout elements not kept`.

**Usage:** `breve convert [OPTIONS] <IN> <OUT>`

Formats:

| Format | Extensions | Read | Written |
|---|---|---|---|
| `breve` | `.breve` | yes | yes |
| `musicxml` | `.musicxml`, `.xml` | yes | yes |
| `mxl` | `.mxl` (compressed MusicXML) | yes | yes |
| `midi` | `.mid`, `.midi` | yes | yes |
| `mei` | `.mei` | no | yes |

Exits 0 when written, 1 when the input does not read, a range has no bars or --strict refused, and 2 for usage and I/O errors.

###### **Arguments:**

* `<IN>` — The file to read, or `-` for standard input
* `<OUT>` — The file to write, or `-` for standard output

###### **Options:**

* `--from <FROM>` — The input's format, if not its extension's

  Possible values: `breve`, `musicxml`, `mxl`, `midi`

* `--to <TO>` — The output's format, if not its extension's

  Possible values: `breve`, `musicxml`, `mxl`, `midi`, `mei`

* `--bars <BARS>` — Only these bars, `9-12`, or `2:9-12` in movement 2, written as a fragment with what is in force at its start
* `--strict` — Write nothing and exit 1 if the reader dropped any music; layout alone does not count
* `--verbose` — List every place something was dropped (`IN: skipped ELEMENT, bar N, STAFF`) and each layout element's count (`IN: layout print × 14`), then the summary
