# 052 — `breve render`

**Epic:** F — Command line · **Priority:** must · **Size:** S
**Depends on:** 040

## Story

As a user, I want a command that renders a Breve file to SVG or PDF, so that I
can see a score without code.

## Acceptance criteria

- [x] `breve render IN OUT` writes SVG or PDF from the extension.
- [x] `--bars 9-12` renders a fragment.
- [x] Accepts any input format `breve convert` reads: for now Breve,
      MusicXML and MIDI; MEI when story 033 lands.

## Decisions

Taken 2026-11-30:

- **A separate binary,** `breve-render`, so that `breve` itself never needs
  Verovio (LGPL, `libverovio.so`); chosen over a cargo feature and over
  linking it always. `breve render …` still works: `breve` passes any
  `render` subcommand to a `breve-render` found on the `PATH`, the way `git`
  runs `git-foo`, and says how to get it when there is none.
- **Inputs** are the readers that exist now, chosen by extension, through one
  function that story 051 reuses.
- **SVG pages:** one page writes exactly `out.svg`; more write `out-1.svg`,
  `out-2.svg`, …, and the command lists what it wrote.

## Plan

### Reading any format

`breve::import::read_file`-style code lives in the library, not the CLI, so
both binaries share it: `breve::import::Format::from_extension` (`.breve`;
`.musicxml`, `.xml`; `.mid`, `.midi`) and `breve::import::read(bytes, format)
-> Result<Import, ImportError>`, where a Breve file is parsed and gives an
empty report. MEI is added by story 033. Import reports print as warnings on
standard error, `FILE: skipped …, bar N, Staff`.

### `breve-render`

A `[[bin]]` in `crates/breve-render` (with `clap`):

```
breve-render IN OUT [--bars 9-12] [--page a4|letter] [--concert]
             [--one-system] [--no-source]
```

- `OUT`'s extension chooses SVG or PDF; anything else is a usage error. `-`
  for `IN` reads Breve from standard input; `-` for `OUT` is not allowed for
  SVG pages, and writes the PDF to standard output.
- `--bars` renders the range in context (story 043), for any input format:
  it is read, printed as Breve and the range taken with
  `breve_render::fragment`.
- `--one-system` (SVG only) is `Breaks::None`; `--no-source` leaves the Breve
  out of a PDF's metadata (story 041).
- Exit codes as `breve check`: 0, 1 when the input does not read, 2 for usage
  and I/O.

### `breve render`

`breve`'s clap definition accepts `render` with any arguments and runs
`breve-render` with them, passing its exit code through; without one on the
`PATH`, it exits 2 with "breve render needs the breve-render binary, built
with Verovio: see the README".

### Scripts and docs

The README's Build section says how to build and install both binaries;
`docs/cli.md` (new) documents the commands, their options and exit codes.

### Tests

`crates/breve-render/tests/cli.rs` runs the binary: SVG of one page and of
several (the `-1`, `-2` names), PDF with its Breve read back, `--bars`, a
MusicXML and a MIDI input, `--one-system` with PDF refused, and the exit
codes. `crates/breve-cli/tests` checks that `breve render` passes through to
a stand-in `breve-render` script on a temporary `PATH`, and the message
without one.

## As built

2026-11-30. `crates/breve-render/src/bin/breve-render.rs`, `breve::import::{Format,
read, ImportError}`, and the pass-through in `breve`; [`docs/cli/`](../../cli/README.md).

- Other formats are printed as Breve before rendering, so `--bars` and the
  PDF's Breve work for MusicXML and MIDI too.
- Tests: `crates/breve-render/tests/cli.rs` (one and several SVG pages, PDF
  with and without its Breve, `--bars`, MusicXML and MIDI inputs with their
  reports, the exit codes), `render_passes_through_to_breve_render` in
  `crates/breve-cli/tests/check.rs` with a stand-in on a temporary `PATH`, and
  `breve::import`'s unit test.
