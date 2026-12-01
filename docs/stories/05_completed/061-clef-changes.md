# 061 — Clef changes within a staff

**Epic:** G — Breve for real scores · **Priority:** should · **Size:** S
**Depends on:** 011

## Story

As a cellist, I want a clef change within a staff in Breve, so that tenor and
treble passages convert correctly.

## Context

Section 20 of the spec. Fragment context (what clef is in force at the first
bar) is part of this.

## Acceptance criteria

- [x] `SPEC.md` gives syntax for a clef change at a point in a bar and for the
      clef in force at a fragment's start.
- [x] The parser, printer and MEI writer carry them.

MusicXML carries them in stories 020 and 021.

## Decisions

Taken from the [clef-changes demo](../../demos/clef-changes.md), 2026-11-30:

- **Angle brackets** are the form for anything that is not a note in a note
  line: `<name>`, or `<name=value>`, holding from that point. Story 065 adds the
  other markers that use it.
- **Clefs** are `<clef=treble>`, `<clef=bass>`, `<clef=alto>`, `<clef=tenor>`;
  the bare name (`<bass>`) is accepted as shorthand, and the printer writes the
  full form. A clef is written in voice 1's line, since it belongs to the staff.
- **The header gives each staff's default clef; a note line overrides it.**
  Revised 2026-11-30, replacing "clefs only in note lines": the header keeps
  clefs, written with the same word as in the note line, `clef=`:
  `instrument Vc name="Cello" clef=bass`, and for several staves
  `instrument Pf name="Piano" staves=R,L clef=treble,bass` (one clef per staff, in
  order). These replace `staff=` and `staves=R:treble,L:bass`. A `<clef=…>` in
  a note line changes the staff's clef from that point and takes precedence
  over the header. A fragment, having no header, starts each staff's first
  line with its clef, which settles the clef part of fragment context. The
  printer writes `<clef=…>` in a full score only where it differs from the clef
  in force.

## Plan

### Header

`instrument Vc name="Cello" clef=bass` and `instrument Pf name="Piano" staves=R,L
clef=treble,bass` replace `staff=bass` and `staves=R:treble,L:bass`: the
language is still 0.x, so the old forms go rather than live on beside the new.
A `clef=` list must have one clef per staff. Every spec example, fixture and
test is updated.

### The marker form

`<name>` or `<name=value>` in a note line, from that point on (appendix A:
`Marker ::= '<' Name ('=' Word)? '>'`). This story brings the form with one
marker, `<clef=…>`, and its shorthand `<treble>`, `<bass>`, `<alto>`,
`<tenor>`; story 065 adds the rest. An unknown marker lists the valid ones.

### Model

`VoiceItem::Marker(Marker)` between events, with `Marker::Clef(Clef)` (065
extends the enum). Markers take no time. `Staff::clef` stays the header's
default, `None` in a fragment.

### Rules

- A clef marker is written in voice 1's line, since a clef belongs to the
  staff; in another voice it is an error.
- The parser keeps track of each staff's clef in force and drops a marker that
  repeats it, so the model has one form.
- Fragments: no header, so a staff's first line starts with its clef.

### Printing

A full score prints the header's clefs and `<clef=…>` only where the clef
changes. A fragment, and `print_bars`, starts each staff's first line with
`<clef=…>` for the clef in force there.

### MEI

`staffDef` takes the header's clef, or a fragment's first marker; a change
mid-layer is a `clef` element in the layer. The clef inferred from pitches
stays only for a staff with neither.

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

- Header: `clef=` (a list, one per staff) and `staves=` (names only) replace
  `staff=` and `staves=R:treble,…`; a count that does not match is
  `ClefCount`. Every spec example, fixture and test moved to the new form.
- Note lines: `<clef=…>` and the shorthand `<tenor>`, parsed to
  `VoiceItem::Marker(Marker::Clef)`, the start of the `<…>` form; an unknown
  change lists the valid ones. A clef change outside voice 1 is
  `ClefNotInVoice1`. The build pass tracks each staff's clef in force and drops
  a change that repeats it.
- Printer: the header's `clef=`; changes in place; a fragment, or a range,
  opens each staff's first voice 1 line with the clef in force.
- MEI: `staffDef` from the header or a fragment's opening change; later
  changes as `clef` elements, each with an ID.
- `SPEC.md` sections 4, 14 (a new subsection, "Changes in the line"), 16, 20,
  21 and appendix A; the changelog.
- Tests: header parsing (lists, counts, the old form rejected), the marker
  (forms, unknown, spaces), one form kept, the voice 1 rule, printing in the
  header and ranges after a change, MEI `staffDef` and `clef`, two invalid
  fixtures, a render fixture, the section 14 example with its canonical form,
  and the round-trip generator writing clef changes.
- Unblocks `065`.
