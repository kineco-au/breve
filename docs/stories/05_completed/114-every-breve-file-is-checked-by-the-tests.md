# 114 — Every Breve file is checked by the tests

**Epic:** F — Command line · **Priority:** should · **Size:** S
**Depends on:** 113

## Story

As a maintainer, I want the tests to read and validate every Breve file in
the repository, so that a change to the language cannot leave a checked-in
score behind unnoticed.

## Context

Story 106 changed how dynamics are written, and scores written before it
stopped reading (story 113). `tests/library.rs` already checks the library of
scores; the other files (the spec's examples, the canonical, render and
read-back fixtures) were each read only by the tests that use them, if any.

## Acceptance criteria

- [x] One test reads and validates every `.breve` file in the repository,
      except `tests/fixtures/invalid`, written to fail, and build output.
- [x] A failure names every file that does not read or validate, with its
      first error.

## Decisions

- **Asked for on 2026-12-04:** "add a validate command check against all the
  local scores as part of the tests". In this repository, the local scores
  are its checked-in files.

## As built

- `crates/breve/tests/files.rs`, `every_breve_file_reads_and_validates`:
  walks the repository (skipping hidden directories, `target`, `out` and
  `tests/fixtures/invalid`), reads and validates each file with the library,
  as `breve check` does, and lists every failure. 259 files pass today.
