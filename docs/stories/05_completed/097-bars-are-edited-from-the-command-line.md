# 097 — Bars are edited from the command line

**Epic:** F — Command line · **Priority:** should · **Size:** M
**Depends on:** 051, 096

## Story

As a person or agent working on a `.breve` file, I want to read a range of
bars and write it back, insert bars, delete them and change the header from
the command line, so that a score can be edited a few bars at a time without
hand-editing the whole file.

## Context

The library already edits scores (`breve::edit`, rules in `docs/edit.md`):
- `replace` writes a range of bars, all staves or chosen staves and voices;
- `insert` puts bars after a bar;
- `delete` removes a range;
- `header` replaces the header and keeps every bar.

Each edit validates the score it makes and reports errors that point into
the content. Reading a range is `print_range` and `print_staves`, which state
what is in force where the range starts. The command line only reaches
reading, through `breve convert --bars`. Nothing on it edits.

The command line should do every score edit, with the same rules, so that a
plain file can be edited a few bars at a time as any program built on the
library edits a score.

One edit is missing from the library: several edits applied as one batch.
- It is all or none.
- Each edit names bars as they were before the first, so that a delete does
  not renumber the bars a later step names.
- The bars are carried through the earlier steps by where each came from
  (`Edited::origin`).

That is editing, useful to any program, so it goes in the library and the
command line uses it.

What a program that keeps scores adds around edits is outside this story:
- bars identified by something other than their numbers;
- revisions;
- concurrent writers.

A file is addressed by bar number.

## Acceptance criteria

- [x] **Reading:** `breve bars FILE RANGE [--staves Vn,Pf.R]` prints a range
      as Breve, with what is in force at its start, for all staves or the
      chosen staves (a staff's read holds its voices; a voice is written back
      with `--parts "Pf.R v2"` from its lines). `breve bars FILE --header` prints the header
      alone. The output is what the edits take back unchanged.
- [x] **Editing:**
      - `breve edit FILE replace RANGE [--parts …]` writes the content in
        its place;
      - `insert --after BAR` puts the content after a bar (`0` before the
        first, `2:0` before movement 2's);
      - `delete RANGE` removes the bars;
      - `header` replaces the header.

      The content comes from standard input or `--content FILE`. Ranges are
      written as everywhere else: `9-12`, `9`, `2:9-12`.
- [x] **Batches:** the library applies a list of edits as one batch, all or
      none.
      - Each edit names bars as they were before the first.
      - A bar an earlier step removed cannot be named.
      - Steps apply in order, so a `header` step placed first lets later
        steps use an instrument it adds.
      - Errors say which step failed, and where in its content.

      `breve edit FILE --steps STEPS` applies a batch from a file.
- [x] **The same rules as the library:** what each edit may change, the
      edges of the bars written (spans and ties crossing them), and the
      refusals all follow `docs/edit.md`. The command adds no rule of its
      own.
- [x] **Unchanged when refused:** when an edit is refused, the file is
      unchanged, the errors are printed as `breve check` prints them (`--json`
      too), and the exit code is 1.
- [x] **Tests:**
      - every edit, including writing chosen staves and voices, insert at
        the start of a movement, and the edge cases of `docs/edit.md`;
      - a batch whose delete would renumber a later step's bars, a step
        naming a bar an earlier one removed, and a batch refused at its
        last step leaving the file unchanged;
      - reading then writing back changes nothing, on generated scores;
      - a refused edit leaves the file byte for byte as it was.
- [x] `docs/cli/` (story 096) documents the new commands, generated from their
      help, and `docs/edit.md` documents batches.

## Decisions

Taken 2026-12-01, each as recommended:

- **Where the result goes:** in place, replacing FILE, with `-o OUT` to
  write elsewhere and `-o -` for standard output.
- **The steps file's format:** JSON, a list of
  `{"edit", "bars", "parts", "after", "content"}`.
- **Formats:** `.breve` files only; convert first.

## Plan

- **Library:** `breve::edit::batch(score, &[Step]) -> Result<Edited, Errors>`.
  - `Step` is an enum of the four edits, with their ranges, parts and
    content.
  - Each step's range is mapped through the `origin` of the steps before
    it.
  - The errors are numbered by step.
  - `Edited::origin` covers the whole batch.
- **Command line:**
  - `bars` and `edit`, in `crates/breve-cli`, on `breve::edit` and the
    printers as they are.
  - Each subcommand reads the file, runs the library, and writes only on
    success.
  - Ranges and parts are parsed as `convert --bars` parses ranges, and as
    `breve::edit::parts` resolves staff and voice labels.
- **Docs:** the help carries the rules a user needs, pointing to
  `docs/edit.md` for the edges. `cli-docs` regenerates `docs/cli/`.

## As built

2026-12-01.

- **Library:**
  - `breve::edit::batch(score, &[Step]) -> Result<Edited, BatchError>`;
    `Step` is `Replace`, `Insert`, `Delete` or `Header`, with labels for
    parts.
  - Each step's bars are carried through the earlier steps by `origin`, and
    its content is renumbered to where its bars now are, so that content is
    numbered as the bars were before the batch, as the targets are.
  - `BatchError { step, errors }`; a bar an earlier step removed is refused
    by name.
  - `breve::print_header` prints the header alone, empty for a fragment.
  - `docs/edit.md` has a "Batches" section.
- **Command line:**
  - `breve bars FILE RANGE [--staves …]` and `breve bars FILE --header`.
    Reading takes staves, as `print_staves` does: a staff's read holds its
    voices, and a voice is written back with `--parts "Pf.R v2"`.
  - `breve edit FILE` with `replace RANGE [--parts …]`, `insert --after
    BAR`, `delete RANGE` and `header`, the content from standard input or
    `--content FILE`; or `--steps STEPS` for a JSON batch.
  - The result is written in place, in canonical form, unless `-o OUT` or
    `-o -` says otherwise.
  - A refused edit prints its errors (`--json` too, with the step for a
    batch) and exits 1, leaving the file untouched.
  - A file in another format is refused: convert it first.
- **A range read starts with each staff's clef** (`Vn: <clef=treble> …`), as
  any fragment does, and writing it back changes nothing.
- **Docs:**
  - `docs/cli/` gained pages for `bars`, `edit` and each edit.
  - The docs generator now names each command's file from its path
    (`edit-replace.md`) and links every command's subcommands (story 096).
- **Tests:**
  - Library: a batch carrying bars past a delete and an insert, all or
    none, a header step first, and the header printed alone.
  - CLI (`crates/breve-cli/tests/edit.rs`): every read and edit, output
    elsewhere, a refused edit and batch leaving the file byte for byte, usage
    errors, and every bar of every single-movement canonical fixture read
    and written back unchanged.
- **Bug found while writing the examples:** an empty input converted to an
  empty score. A failed stage in a pipe passed nothing on, and the next
  stage wrote a file of it. `convert`, `bars` and `edit` now refuse empty
  input with exit 1 (`empty_input_is_refused`).

