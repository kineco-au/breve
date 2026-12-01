# 044 — Parts from a score

**Epic:** E — Notation output · **Priority:** could · **Size:** M
**Depends on:** 041

## Story

As a player, I want a part for one instrument rendered from the score, so that
each player gets only their own music.

## Context

The spec says multi-bar rests are derived when parts are printed and not stored;
this is where they are derived.

The server offers parts through story 078.

## Acceptance criteria

- [x] Any instrument renders as a part with its own title block.
- [x] Consecutive whole-bar rests are combined into multi-bar rests.

## Decisions

- **Chord symbols in every part** (2026-11-30), above the part's staff as in
  the score.

## Plan

### A part

`breve::part(score, instrument) -> Score`: the instrument's staves and their
voices only, every bar, the header kept with the instrument's full name as
the part's name, and the `tempo:` and `chords:` lines. Transposing
instruments are drawn at written pitch, as in the score.

### Multi-bar rests

The MEI writer, given a part, combines runs of bars in which every voice of
every staff is `R` (or a whole-bar rest) into one `multiRest num="N"`. A run
breaks at anything a player must see: a key, meter or clef change, a
rehearsal mark, a `label=`, a repeat sign or ending, a barline other than
single, a tempo change or text on the `tempo:` line, a movement start, and a
chord symbol. The rule is in `docs/mei.md`. Multi-bar rests are never stored
(`SPEC.md` section 20 already says so).

### Title block

The part's first page carries the title and composer as the score's, and the
instrument's name at the top left (`pgHead func="first"`); later pages the
title, the part name and the page number.

### Entry points

- `Renderer::part(text, instrument, options)` for SVG pages and
  `Renderer::part_pdf` for a PDF.
- `breve-render IN OUT --part Vn`.
- The server serves parts in story 078.

### Tests

- `breve::part` keeps only the instrument's lines, the tempo and chord lines
  and the header.
- Multi-bar rests: a run of rests is one `multiRest` with its count; each
  break in the list above splits it; a part without rests has none.
- A render fixture of a part with a long rest and a rehearsal mark,
  snapshotted and reviewed as an image; a PDF of the part.

## As built

2026-11-30.

- **Library:** `breve::part(score, short)` cuts a score to one instrument by
  its printed lines (its staves, the header, `tempo:`, `chords:`, its `ext`
  values; groups dropped) and parses the result, so a part is checked like
  any score. `PartError::NoInstrument` lists the score's instruments.
- **MEI:** `MeiOptions::part` writes multi-bar rests, the instrument's name in
  the page heads, and no staff label (`docs/mei.md`, "Parts"). A first rule
  kept a bar with a rehearsal mark out of any run; a mark now starts a run, and
  a barline or repeat end closes one after its bar.
- **Renderer and command line:** `Renderer::part`, `Renderer::part_pdf`, and
  `breve-render IN OUT --part Vn`, which does not mix with `--bars`.
- **Found on the way:** a `tempo=N` was never drawn, in scores or parts:
  Verovio draws a tempo's text only, and the MEI held the mark as attributes.
  It is now written out ("Andante ♩ = 72"), with the note in the music font
  from story 072; the MEI golden files and SVG snapshots of section 5 and 19
  were regenerated and reviewed.
- **Tests:** `crates/breve/tests/part.rs`; in `crates/breve/tests/mei.rs`, runs
  combined, each break, a run starting at a rehearsal mark, the page heads and
  tempo text; a render of `tests/fixtures/parts/suite.breve` with two
  multi-bar rests and its PDF's embedded Breve; the command line's `--part`.
  The part was reviewed as an image rather than snapshotted: the render tests
  check its drawn elements.
