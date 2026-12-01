# 063 — Transposing instruments

**Epic:** G — Breve for real scores · **Priority:** should · **Size:** M
**Depends on:** 011

## Story

As an orchestrator, I want transposing instruments declared in the header, so
that a clarinet part exports and renders at written pitch while Breve stays at
concert pitch.

## Context

Section 7 of the spec proposes concert pitch with transposition for display
only; section 4 does not yet cover it.

## Acceptance criteria

- [x] The header declares an instrument's transposition.
- [x] Rendering shows written pitch in the score by default, and concert pitch
      when asked.

MusicXML (`<transpose>` on export, concert pitch on import) is in stories 020
and 021; parts drawn at written pitch come with story 044.

## Decisions

Taken from the [transposition demo](../../demos/transposition.md), 2026-11-30:

- **Option B:** the header gives the interval an instrument sounds at,
  relative to what is written: `instrument Cl name="Clarinet in B♭" sounds=-M2`.
  Intervals are a sign, a quality (`P`, `M`, `m`, `A`, `d`) and a number:
  bass clarinet `-M9`, horn in F `-P5`, alto sax `-M6`, piccolo `+P8`, guitar
  `-P8`. Breve stays at concert pitch.
- **Intervals, not semitones** (asked 2026-11-30): semitones would need a
  fixed table to choose the spelling and could not say a tritone; intervals
  say both the size and the letter step.
- **Scores are drawn transposed by default**, as the players read them, with a
  render option for concert pitch. Parts are always transposed.

## Plan

### Syntax and model

`instrument Cl name="Clarinet in B♭" sounds=-M2`. A new model type, `Interval { up:
bool, quality, number }`, with `FromStr` and `Display`: quality `P`, `M`, `m`,
`A`, `d`; numbers from 1, compounds above 8. Perfect qualities only for 1, 4,
5, 8 and their compounds, major and minor only for the rest; anything else is
an error listing the qualities that fit. `Interval::semitones()` and
`Interval::steps()` give the two numbers MusicXML and MEI store.
`Instrument::sounds: Option<Interval>`. Breve stays at concert pitch.

### Transposing

`Pitch::transpose(Interval)` and `Key::transpose(Interval)`: letters move by
the steps, accidentals make up the semitones, so spelling follows the
interval. Tested on each instrument in the demo, on double sharps and flats at
the edges (a B♭ instrument in C♯ major), and keys past seven sharps or flats
re-spelled enharmonically.

### Rendering

`mei::write_with(score, &MeiOptions { pitch: Pitch::Written | Pitch::Concert })`,
written by default. Written pitch transposes each transposing staff's notes and
key signature and adds `trans.diat` and `trans.semi` to its `staffDef`, so a
reader of the MEI knows what sounds. `breve_render::Options` gains `concert`,
and `POST /render` takes `"pitch": "concert"`.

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

- `Interval` (sign, `IntervalQuality`, number 1–22) with `FromStr`,
  `Display`, `steps`, `semitones`, `inverted`; `Pitch::transpose`,
  `Key::transpose` (re-spelled past seven accidentals, its notes following
  the new letter); `Key::fifths` moved from the MEI writer into the model.
- `Instrument::sounds`, `ScoreBuilder::sounds`; `sounds=` on instrument lines,
  printed after `clef=`; a bad interval is an `Expected` error at the value.
- `mei::write` draws written pitch; `mei::write_with(&MeiOptions { pitch:
  PitchMode::Concert })` concert pitch. Written pitch transposes a copy of the
  score, gives accidentals a key per staff, and sets `keysig`, `trans.diat`,
  `trans.semi` on the staffDef and a staffDef `keysig` at key changes.
  The plan's `Pitch::Written` became `PitchMode`, `Pitch` being the note type.
- `breve_render::Options::concert`; `POST /render` takes `"pitch"`.
- `SPEC.md` sections 4 (rule, example), 7, 16, 20, 21, appendix A; changelog.
- Tests: intervals, pitch and key transposition (enharmonic keys, double
  sharps, out-of-range), parse, print, MEI written and concert, server render
  both ways, an invalid fixture, the section 4 example with its canonical
  form, generated full scores with a transposing flute and cello, and a
  render fixture checked by eye (clarinet in G then E♭, horn in C then A♭).
