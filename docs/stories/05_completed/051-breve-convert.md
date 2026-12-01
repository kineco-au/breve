# 051 — `breve convert`

**Epic:** F — Command line · **Priority:** must · **Size:** M
**Depends on:** 020, 021

## Story

As a user, I want a command that converts between Breve and every supported
format, so that conversion needs no code.

## Context

Formats are added as their stories ship; this story ships with Breve and
MusicXML.

## Acceptance criteria

- [x] `breve convert IN OUT` picks formats from the file extensions, with
      `--from` and `--to` to override.
- [x] Every supported format pair works through the model, not just to and from
      Breve.
- [x] The import report (024) prints to standard error; `--strict` fails when
      anything was dropped.
- [x] `--bars 9-12` converts a range.

## Plan

No decisions were needed: the choices follow `breve-render` and story 077.

### The command

```
breve convert IN OUT [--from FORMAT] [--to FORMAT] [--bars 9-12] [--strict]
```

- **Formats:** `breve`, `musicxml`, `midi` read and written; `mei` written.
  By extension as `breve::import::Format::from_extension` takes them, plus
  `.mei` for writing; `--from` and `--to` override. `IN` `-` is standard
  input and needs `--from` unless it is Breve; `OUT` `-` is standard output
  and needs `--to`.
- **Through the model:** every reader gives a `Score` and its layout
  (story 076); every writer takes them. MusicXML to MusicXML keeps breaks;
  MIDI to MusicXML works without Breve in between.
- **The report:** until story 024 shapes it, what the reader skipped prints
  to standard error as `breve-render` prints it, `IN: skipped …, bar N,
  Staff`. `--strict` exits 1 when anything was skipped, after writing
  nothing.
- **`--bars`:** a range, `9-12` or `2:9-12`, written as the fragment
  `breve::print_range` gives, with its reminders (story 072); the layout is
  cut to the range.
- **Exit codes** as `breve check`: 0 written, 1 a file that does not read or
  `--strict` refused, 2 usage and I/O. `OUT` is overwritten.

### Library

`breve::import::read` already returns score, skipped and layout. A
`breve::export` module, the writing half: `Format` gains `Mei` for writing,
`write(score, layout, format) -> Vec<u8>`, so the command line and the
server's `formats.rs` share one table. The server's `formats::export` moves
onto it.

### Tests

`crates/breve-cli/tests/convert.rs`, running the binary:

- each pair of the four formats from a spec example, MusicXML validated
  against the XSD and MIDI parsed;
- MusicXML with breaks to MusicXML keeps them;
- `--from`/`--to` with `-`, an unknown extension, a missing `--to` for `-`;
- `--bars`, `--strict` with and without skipped elements;
- exit codes.

### Docs

`docs/cli.md`: the command, its formats table and the report.

## As built

2026-11-30.

- **Library:** `breve::export::{Format, write}`, the writing half of
  `breve::import`: a format by name or extension, and a score with its layout
  written in it. The server's `formats.rs` now uses it, its `Kind` an alias of
  `export::Format`, so the command line and the server share one table.
- **Command line:** `breve convert` in `crates/breve-cli/src/main.rs`.
  Criterion 3's report is the skipped list as `breve-render` prints it, as
  story 024 has not shipped; `--strict` counts it.
- **Tests:** `crates/breve-cli/tests/convert.rs`: all twelve pairs from the
  section 19 example, each output checked (MusicXML against the XSD); breaks
  from the suite's `52b` to MusicXML and MEI; standard input and output and
  `--from`/`--to`; `--bars`; the report and `--strict`; every usage error and
  an unreadable file. A unit test for format names and extensions.
