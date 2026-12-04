# 113 — A Breve 0.1 file is upgraded to 0.2

**Epic:** F — Command line · **Priority:** should · **Size:** S
**Depends on:** 106

## Story

As someone with scores written in Breve 0.1, I want to upgrade them to 0.2
in one command, so that files the library now refuses read again without
editing each dynamic by hand.

## Context

Breve 0.2 writes dynamics in angle brackets (`<mf>`, `...<f>`), and the
reader refuses a bare dynamic, as 0.1 wrote it, naming the bracketed form
(story 106). The reader does not look at the version line, so every 0.1
file with a dynamic is now refused, with knock-on errors after the line
that fails (a `lyrics` line then follows no note line). Found with a store
of scores written by Breve 0.1.

0.2's other change, pitches and chord symbols in either case, only adds
what may be written, so 0.1 needs nothing else.

## Acceptance criteria

- [x] `breve::upgrade(text)` gives the text as 0.2: each bare dynamic
      bracketed where it stands (`mf` → `<mf>`, `...f` → `...<f>`, on note
      and `dyn:` lines), and a `breve 0.1` line made `breve 0.2`. Everything
      else, comments and layout included, is kept as written.
- [x] Text that still does not read is refused with its errors; text that
      is 0.2 already comes back unchanged.
- [x] `breve upgrade FILE` prints the upgraded text; `-o`, `--in-place`,
      `--json` and the exit codes are as `breve transpose`'s.
- [x] Tests; `docs/cli/upgrade.md` generated; the README's command list.

## Decisions

- **An upgrade, not a reader for 0.1** (2026-12-04): the reader keeps
  refusing 0.1's bare dynamics whatever the version line says, and
  `upgrade` rewrites a file once. Chosen over reading a file by its version
  line, which keeps two grammars, and over discarding stored 0.1 scores.
- **The text as written** (2026-12-04, proposed): only the dynamics and the
  version line change, so a file keeps its comments and spacing; it is not
  reprinted in canonical form.

## Plan

`crates/breve/src/upgrade.rs`: read the text; for each `BareDynamic` error,
replace its `found` with its `write` at its line and column; read again,
until no bare dynamic is left (a line reports one error at a time). Then the
version line. Command line `breve upgrade`, as `breve transpose` prints.

## As built

- `crates/breve/src/upgrade.rs`, `breve::upgrade(text) -> Result<String,
  Vec<ParseError>>`. It reads the text and, for each `BareDynamic` error,
  puts the error's `write` in place of its `found` at its line and column,
  then reads again until none is left, since a line reports one error at a
  time. The first line that is not blank or a comment, if it is `breve 0.1`,
  becomes `breve 0.2`. Nothing else changes, so comments and spacing stay,
  and a file that ends without a newline still does.
- `breve upgrade FILE [-o | --in-place] [--json]`, printing as `breve
  transpose` does; `docs/cli/upgrade.md` generated; a README section.
- Tests: three unit tests in `upgrade.rs` (note and `dyn:` lines,
  reminders in a fragment, comments and spacing kept, 0.2 unchanged, other
  errors refused) and `crates/breve-cli/tests/upgrade.rs` (three).
