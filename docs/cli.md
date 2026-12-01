# The command line

Two binaries. `breve` (`crates/breve-cli`) needs only the library.
`breve-render` (`crates/breve-render`) links Verovio, so it is kept apart, and
`breve render …` runs it from the `PATH` with the same arguments, passing its
exit code through; without one on the `PATH`, `breve render` says so and
exits 2.

Every command exits 0 on success, 1 when the input does not check or read,
and 2 for usage and I/O errors. Messages go to standard error.

## `breve check FILE` (story 050)

Checks a Breve file, or standard input for `-`, against the grammar and
validation (`SPEC.md` sections 16 and appendix A).

- Every error is printed as `FILE:LINE:COLUMN: bar N: message` (`<stdin>` for
  standard input), then the count. A valid file prints nothing.
- `--json` prints `{"valid": …, "errors": [{"line", "column", "bar", "token",
  "message"}, …]}` on standard output instead.
- Only Breve is checked; other formats are read by `breve convert` (story
  051).

## `breve convert IN OUT` (story 051)

```
breve convert IN OUT [--from FORMAT] [--to FORMAT] [--bars 9-12] [--strict] [--verbose]
```

| Format | Extensions | Read | Written |
|---|---|---|---|
| `breve` | `.breve` | yes | yes |
| `musicxml` | `.musicxml`, `.xml` | yes | yes |
| `mxl` | `.mxl` (compressed MusicXML) | yes | yes |
| `midi` | `.mid`, `.midi` | yes | yes |
| `mei` | `.mei` | no | yes |

- Formats come from the extensions; `--from` and `--to` name them instead.
  `IN` `-` reads standard input, as Breve unless `--from` says otherwise;
  `OUT` `-` writes standard output and needs `--to`. `OUT` is overwritten.
- Every pair converts through the model (`breve::import::read`, then
  `breve::export::write`), not through Breve text. System and page breaks
  read from MusicXML are written to MusicXML and MEI (story 076).
- What the reader could not hold prints to standard error as one summary
  line (story 024): `IN: 3 × wedge (bars 4, 9 on Vn); 41 layout elements not
  kept`. `--verbose` lists each place first, `IN: skipped ELEMENT, bar N,
  STAFF`, and each layout element's count, `IN: layout print × 14`.
  `--strict` exits 1 and writes nothing if any music was dropped; layout
  alone does not count.
- `--bars 9-12` (`2:9-12` in movement 2) writes that range as a fragment, with
  what is in force at its start (story 072).
- Exits 0 when written, 1 when the input does not read, a range has no bars or
  `--strict` refused, and 2 for usage and I/O errors.

## `breve-render IN OUT` (story 052)

```
breve-render IN OUT [--bars 9-12 | --part Vn] [--page a4|letter] [--concert]
             [--one-system] [--no-source]
```

- `IN` is Breve (`.breve`), MusicXML (`.musicxml`, `.xml`, or compressed
  `.mxl`) or MIDI (`.mid`, `.midi`), chosen by extension through `breve::import::read`, which `breve
  convert` will share; `-` reads Breve from standard input. Whatever an import
  drops is printed as its summary, as `breve convert` prints it. Other formats are printed
  as Breve before rendering, so `--bars` and the PDF's embedded Breve work for
  all of them.
- `OUT` ending in `.svg` writes SVG: one page as `OUT`, several as
  `NAME-1.svg`, `NAME-2.svg`, …. Ending in `.pdf`, one PDF; `-` writes the PDF
  to standard output. The files written are listed on standard output.
- `--bars` draws that range in context (story 043), `2:9-12` for bars of movement 2; `--page` sets the page;
  `--concert` draws transposing instruments at concert pitch;
  `--one-system` draws one system on one page (SVG only); `--no-source` leaves
  the Breve out of the PDF's metadata (story 041).
- `--part Vn` draws one instrument's part, by its short name, with multi-bar
  rests and its name in the page heads (story 044); an unknown name exits 1
  listing the score's. It does not mix with `--bars`.
