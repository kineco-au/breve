# 117 — Slurs and hairpins take a side

**Epic:** G — Breve for real scores · **Priority:** should · **Size:** M
**Depends on:** 011, 021

## Story

As someone reading or engraving a score, I want a slur or hairpin to keep
the side of the staff it was written on, so that a score converted from
MusicXML draws as its source does, and a crowded passage can be put right by
hand.

## Context

Text takes a side (`^"solo"`, `_"sotto voce"`); slurs and hairpins did not,
so the engraver chose. Among notes crossing from the other staff it chooses
badly: in Schumann's *Widmung*, bars 40 and 42, the source places the right
hand's hairpins and slur above the staff, and drawn without that the slur
loops under the bass and the hairpins sit among the left hand's notes.

## Acceptance criteria

- [x] `^` or `_` before a slur's or hairpin's opening places it: `^(`, `_(`,
      `^cresc(`, `_dim(`, on note lines and `dyn:` lines, and in a fragment's
      `...^cresc(`. Only the opening carries it; other spans refuse it.
- [x] Without one, a hairpin is drawn below the staff, as unplaced text is,
      and a slur on the side its stems leave free, the engraver's choice; a
      slur across staves curves toward its voice's own staff.
- [x] The model keeps the side, the printer writes it, and every edit that
      copies or rewrites a span keeps it.
- [x] MEI: `curvedir` on a slur, `place` on a hairpin. MusicXML: read from a
      slur's and a wedge's `placement`, and written back.
- [x] The spec (sections 14 and 15, appendix A), its changelog, and a spec
      example.
- [x] The library rebuilt, and Widmung's bars 40 and 42 drawn as the source.

## Decisions

- **2026-12-04, the language records the side** (not a rule in the writer
  that guesses it), after bars 40 and 42 of Widmung were compared with their
  source. Demo [`span-placement`](../../demos/span-placement.md).
- **2026-12-04, option A of the demo, optional with a default:** `^` or `_`
  before the opening, as text has it. Unmarked, a hairpin is below and a
  slur is the engraver's (stems, or toward its voice's staff across staves).

## As built

- `Span.place: Option<Placement>`, set with `ScoreBuilder::place_span`, which
  refuses a span other than a slur or hairpin (`BuildError::PlacedSpan`).
- The parser reads `^`/`_` before an opening on note lines (a `^` followed by
  a string is still text), after `...` in a fragment, and on `dyn:` lines.
  The printer writes it back; edits, copies and rebuilds carry it.
- MEI writes `curvedir` or `place`; with no side, a slur across staves curves
  toward its voice's staff. MusicXML writes `placement` on a slur's start and
  a wedge's direction (below when unplaced).
- The MusicXML reader keeps a side only where it differs from the default: a
  wedge above, or a slur on the side its first note's stem takes (or, across
  staves, away from its voice's staff). The library gained sides in nine
  pieces; Widmung's bars 40 and 42 read `^cresc( ^(…) ^dim(`.
- The language is 0.3; `breve upgrade` takes 0.1 and 0.2 files to it.
- Found while updating stored scores: an edit dropped a kept tremolo group's
  tremolo (`trem16{…}` became `2:1{…}`); fixed in the edit copier, with a test.
