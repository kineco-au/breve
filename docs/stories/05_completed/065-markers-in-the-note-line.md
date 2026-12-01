# 065 — Markers in the note line

**Epic:** G — Breve for real scores · **Priority:** should · **Size:** M
**Depends on:** 061

## Story

As a string player or pianist, I want playing techniques, mutes, breaths and
cross-staff notes in Breve, so that parts keep the instructions they are
played from.

## Context

Decided from the [clef-changes demo](../../demos/clef-changes.md)
(2026-11-30): angle brackets put anything that is not a note into a note line,
from that point. Story 061 brings the form in with clefs; this story adds the
rest of the markers chosen with it. Section 20 of `SPEC.md` lists playing
techniques and cross-staff notes as needed for real scores.

## Acceptance criteria

- [x] `<pizz>` and `<arco>`: playing technique until changed, printed "pizz."
      and "arco".
- [x] `<mute=on>` and `<mute=off>`: printed "con sord." and "senza sord.".
- [x] `<breath>` and `<caesura>`: between two events, attached to neither.
- [x] `<staff=Pf.L>`: the following notes of the voice are drawn on another
      staff of the same instrument, until `<staff=Pf.R>`.
- [x] `SPEC.md` and the grammar give the markers; the parser, printer and MEI
      writer carry them, and an unknown marker lists the valid ones.

## Plan

### Markers

Story 061 brings the `<…>` form and `VoiceItem::Marker`; this story extends
`Marker`:

| Marker | Model | Printed |
|---|---|---|
| `<pizz>`, `<arco>` | `Technique(Pizz \| Arco)` | "pizz.", "arco" above the next event |
| `<mute=on>`, `<mute=off>` | `Mute(bool)` | "con sord.", "senza sord." |
| `<breath>`, `<caesura>` | `Breath`, `Caesura` | The sign after the previous event |
| `<staff=Pf.L>` | `Staff(StaffId)` | The voice's following events drawn on that staff |

### Rules

- Techniques and mutes hold until changed; repeating the one in force is
  dropped, as clefs are.
- `<breath>` and `<caesura>` need an event before them in the line.
- `<staff=…>` names another staff of the same instrument; it holds until the
  next `<staff=…>` or the end of the line, so each bar's line starts on its
  own staff.

### MEI

Techniques and mutes as `dir` with `startid` on the next event; breath and
caesura as `breath` and `caesura` at the previous event's end (`tstamp`);
cross-staff events carry `staff` on their `note` or `chord`.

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

- `Marker` gained `Technique(Pizz | Arco)`, `Mute(bool)`, `Breath`, `Caesura`
  and `Staff(StaffId)`; `ScoreBuilder::instrument_of`.
- Parser: the forms of `SPEC.md` section 14; a technique or mute repeating the
  one in force is dropped and needs an event after it (`NothingToStart`); a
  breath or caesura needs one before (`NothingBefore`); `<staff=…>` resolves
  the label, must be the same instrument (`StaffOfAnotherInstrument`), lasts to
  the end of the line, and repeating the current staff is dropped.
- Printer writes each form; MEI as planned (`dir`, `breath`, `caesura`,
  `staff` on events).
- `SPEC.md` section 14 (with an example), 16, appendix A, the changelog.
- Tests: parser forms, holding and dropping, both placement errors, the
  same-instrument rule; MEI output; two invalid fixtures; a render fixture
  checked by eye (cross-staff notes on the lower piano staff, the directions,
  breath and caesura where written); the section 14 example with its canonical
  form; the generator writing techniques and breaths.
