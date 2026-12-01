# 043 — A fragment renders in context

**Epic:** E — Notation output · **Priority:** should · **Size:** M
**Depends on:** 040

## Story

As an agent showing a user an edit, I want a range of bars rendered on its own,
with the clef, key and meter in force, so that a preview shows just the bars
that changed.

## Context

This is the main agent use of rendering: a fragment of a few bars, not a whole
score. Bar numbers start at the fragment's first bar.

## Acceptance criteria

- [x] A headerless fragment renders, with staves inferred.
- [x] The first system shows the clef, key and meter in force and starts at the
      fragment's bar number.
- [x] Spans and ties into or out of the range are drawn as open.

## Plan

### A range of a full score

`Renderer::bars(text, RangeInclusive<u32>, &Options)` parses the full score,
prints the range with `breve::print_bars`, and renders that fragment. The
printer already gives a range its context (`SPEC.md` section 21): key and
meter on its first bar, each staff's clef at the start of its first line,
`...` before every span cut at the start, `~` before every note tied in, and
spans cut at the end left open. The renderer adds nothing of its own.

### Drawing what the fragment cuts

What exists today, and what changes in the MEI writer:

| In the fragment | Today | Planned |
|---|---|---|
| Staves | Inferred, clef from the notes | Unchanged; checked by a test |
| First bar number | `measure @n` | Verovio is set to number the first system, so the preview shows where it is |
| `~` tie in | `@tie="t"` on the note | Unchanged if Verovio draws the half tie into the note; otherwise a `tie` from the measure's start (`@tstamp="0"`) |
| `...` span in | Starts at the voice's first note | Starts at the measure's left edge (`@tstamp` at the start), so it is drawn open |
| Span cut at the end | Ends at the voice's last note | Ends past the last note (`@tstamp2` at the end of the last measure), drawn open |
| Tie out of the range | `@tie="i"` | Unchanged if drawn as a half tie |

How Verovio 6.4.1 draws each MEI form is checked first with a spike that
renders each case; the forms above are then fixed by what it draws.

Fragment context for dynamics and tempo in force (`SPEC.md` section 20) is
still open and not part of this story.

### Tests

- A fragment of the spec's complete example (bars 10–11) renders with a
  violin and piano inferred, the clefs, key and meter, and bar number 10.
- Every case in the table has a render fixture, with an SVG snapshot reviewed
  by eye, and an MEI test of the attributes.
- `Renderer::bars` on a full score matches rendering its printed range.

## As built

2026-11-30. `Renderer::bars(text, range, options)` and
`breve_render::fragment`. The MEI
forms are in [`docs/rendering.md`](../../rendering.md).

- A spike rendered each MEI form through Verovio first. `@tie="t"` and
  `@tie="i"` draw nothing, so half ties are `tie` elements from or to the bar
  line; spans cut at the start begin at `tstamp="0"`; spans cut at the end run
  to the last bar line with `tstamp2`. A hairpin or line continued in and
  closed on the first note ended at that note's start and vanished, so it ends
  after the note instead.
- Verovio numbers the first bar of a fragment already; nothing was needed.
- Tests: `fragment-in-context` render fixture and snapshot, the MEI forms in
  `crates/breve/tests/mei.rs`, and `Renderer::bars` and inferred staves in
  `crates/breve-render/tests/render.rs`.
