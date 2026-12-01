# 064 — Instrument grouping

**Epic:** G — Breve for real scores · **Priority:** could · **Size:** S
**Depends on:** 011

## Story

As an orchestrator, I want brackets and braces declared in the header, so that
section groupings survive conversion and render.

## Context

Section 4 and 20 of the spec.

## Acceptance criteria

- [x] `SPEC.md` gives syntax for nested brackets and braces.
- [x] The parser, printer and validation carry them.

MusicXML (`<part-group>`) is in stories 020 and 021.
- [x] Rendering draws them.

## Decisions

Taken from the [grouping demo](../../demos/grouping.md), 2026-11-30: option A,
with the level as the keyword.

- Header lines after the instruments: `group Fl Ob` joins instruments with a
  bracket; `subgroup Vn1 Vn2` joins instruments inside a group with a
  sub-bracket.
- Groups list neighbouring instruments in score order, never overlap, and a
  subgroup lies inside a group; anything else is an error.
- Braces need no syntax: a multi-staff instrument (`staves=`) gets one.
- `group` and `subgroup` join the header keywords.

## Plan

### Syntax and model

Header lines after the instruments: `group Fl Ob`, `subgroup Vn1 Vn2`;
`group` and `subgroup` join the header keywords. `Score::groups:
Vec<Group { level, instruments: Range<usize> }>`, by instrument index.

### Validation

A group lists neighbouring instruments in score order; groups at one level do
not overlap; a subgroup lies inside a group; an instrument named twice in one
line, or not declared, is an error.

### Printing and MEI

Groups after the instruments, groups before subgroups, in score order. MEI
nests `staffGrp symbol="bracket"` and `staffGrp symbol="bracketsq"`, each with
`bar.thru="true"`; a multi-staff instrument keeps its `brace`.

### Throughout

Each construct goes through the whole chain, as the earlier stories did:
`SPEC.md` (its section, section 16's validation, section 21's canonical form,
appendix A's grammar, `CHANGELOG.md`), the model and `ScoreBuilder` (one form
per printed text), the parser, the printer, validation, and the MEI writer.
Tests per construct; the round-trip generator (`tests/common/generate.rs`)
learns the construct, so print-then-parse and MEI validity are checked on
generated scores; a render fixture in `tests/fixtures/render/` with its SVG
snapshot; the demo's Breve becomes a spec example.

## As built

- `Score::groups` (`Group { level, instruments }`), `ScoreBuilder::group`
  checking at least two instruments, neighbours in score order, no overlap at a
  level, and subgroups inside a group (new `BuildError`s, with the column of an
  unknown instrument).
- Parser: `group` and `subgroup` header lines, added groups first whatever
  their order in the file; `group` and `subgroup` join the line types listed by
  an unknown-line-type error.
- Printer: after the instruments, groups then subgroups. MEI: nested
  `staffGrp` with `bracket` and `bracketsq`.
- `SPEC.md` section 4 (rule and example), 16, 21, appendix A; the changelog.
- Tests: each rule, MEI nesting, an invalid fixture, a render fixture checked
  by eye (brackets on woodwinds and strings, sub-bracket on the violins), the
  section 4 example with its canonical form, generated full scores grouped.
