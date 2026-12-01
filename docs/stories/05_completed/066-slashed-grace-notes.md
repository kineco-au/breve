# 066 — Slashed grace notes

**Epic:** G — Breve for real scores · **Priority:** should · **Size:** S
**Depends on:** 011

## Story

As a player, I want slashed and unslashed grace notes told apart, so that an
acciaccatura is not read as an appoggiatura.

## Context

Decided from the [grace-notes demo](../../demos/grace-notes.md) (2026-11-30):
option A. `SPEC.md` section 13 left the distinction open.

## Acceptance criteria

- [x] `{/C#5/8}` is a slashed grace group (acciaccatura); `{C#5/8}` is
      unslashed (appoggiatura). `SPEC.md` section 13 and the grammar say so.
- [x] The model records it on the grace group; the parser and printer carry it.
- [x] MEI writes `grace="unacc"` for slashed and `grace="acc"` for unslashed.

## Plan

- Syntax: `{/` opens a slashed group; after `{`, a `/` cannot be a duration.
- Model: `VoiceItem::Grace` becomes `Grace(GraceGroup { events, slashed })`;
  every match on it is updated.
- Printer writes `{/…}`; MEI writes `grace="unacc"` for slashed and `acc`
  otherwise, the slash on a beamed group's first stem following Verovio.
- `SPEC.md` section 13 drops its "not yet covered" line; appendix A's
  `GraceGroup` gains the optional `/`.
- Tests: the parser on both forms and `{ /C5/8}` spacing, the printer, MEI, a
  render fixture with both kinds, and the round-trip generator making slashed
  groups.

## As built

- `VoiceItem::Grace(GraceGroup { events, slashed })`; `ScoreBuilder::start_grace`
  takes `slashed`. Parser reads `{/` (spaces allowed around the slash), the
  printer writes `{/…}`, MEI writes `grace="unacc"` for slashed and `acc`
  otherwise.
- `SPEC.md` section 13 (the "not yet covered" line replaced with the rule and
  an example), section 21, appendix A's `GraceGroup`, the changelog.
- Tests: parser (both spellings, an empty slashed group), the round-trip
  generator making half its grace groups slashed, the `grace-notes` render
  fixture now with a slashed group (the slash is drawn: one slash stroke in its
  snapshot), MEI goldens regenerated.
