# 060 — Repeats, endings and barlines

**Epic:** G — Breve for real scores · **Priority:** should · **Size:** M
**Depends on:** 011

## Story

As a user importing real scores, I want repeats, first and second endings, D.C.,
D.S., coda, segno, barline types and rehearsal marks in Breve, so that the form
of a piece survives conversion.

## Context

Listed under 'Needed for real scores' in section 20 of the spec. Nearly every
imported score has some of these.

## Acceptance criteria

- [x] `SPEC.md` gives syntax for each, and the grammar is updated.
- [x] The parser, printer, validation and MEI writer carry them.
- [x] The order of play is derived from the score (repeats, endings and
      jumps unfolded), ready for MIDI export (story 030).

MusicXML import and export carry them in stories 020 and 021; MIDI plays the
unfolded order in story 030.

## Decisions

Taken from demos (story 083), 2026-11-30:

- **Barlines** ([demo](../../demos/barlines.md)): words on the bar line, the
  feature as the key: `repeat=start`, `repeat=end`, `repeat=start-end` (a
  one-bar repeat), and `barline=double`, `barline=dashed`, `barline=final` for
  the bar's closing barline.
- **Repeats** ([demo](../../demos/repeats.md)): endings are bars with
  `passes=` (`1-4`, `5`, `1,3`), covering passes 1 to N with no gap or overlap;
  the highest pass is the count. Without endings, `repeats=N` on the bar where
  the repeat ends means the section is played N times in all, and stands for
  `repeat=end`; plain `repeat=end` is two plays. `repeats=` with endings is an
  error.
- **No nesting:** a start-repeat inside an open repeat is an error; a repeat
  within a repeat is written with jumps (D.C., D.S.).
- **Jumps** ([demo](../../demos/jumps.md)): labels and go-to. `label=` names a
  bar (`segno` and `coda` print as their signs), `exit=` at the end of a bar
  leaves for a label ("To Coda"), and `goto=` jumps, with `then=` naming the
  exit to take: `goto=segno then=coda` is D.S. al Coda, `goto=start` D.C.
  Repeats inside the section jumped to are not played again unless the jump
  says `retake=yes` ("con rip.").
- **Rehearsal marks** ([demo](../../demos/rehearsal-marks.md)): their own key,
  `rehearsal=A` on the bar, printed boxed. Labels are jump targets only and
  print only as `segno` and `coda`; a jump cannot target a rehearsal mark, and a
  bar can carry both.

## Plan

### The vocabulary, from the decisions

All on the bar line, *feature=value*:

| Attribute | Values | Meaning |
|---|---|---|
| `repeat=` | `start`, `end`, `start-end` | Repeat signs at the bar's start, end, or both |
| `repeats=` | 3 or more | Ends a repeat played that many times in all; stands for `repeat=end` |
| `passes=` | `1-4`, `5`, `1,3` | The bar is an ending for those passes |
| `barline=` | `double`, `dashed`, `final` | The bar's closing barline |
| `label=` | `segno`, `coda` | A place to jump to, printed as its sign at the bar's start |
| `exit=` | `coda`, `fine` | At the bar's end: "To Coda", or "Fine" |
| `goto=` | `start`, `segno` | At the bar's end: D.C. or D.S. |
| `then=` | `coda`, `fine` | Where the jump leaves: "al Coda", "al Fine" |
| `retake=yes` | | On a jump: repeats are played again ("con rip.") |
| `rehearsal=` | a letter or number | Boxed rehearsal mark at the bar's start |

Labels are limited to `segno` and `coda`, and jump targets to `start` and
`segno`, because the rehearsal-marks decision kept labels as jump targets that
print only as those signs. Any other label could never be printed.

### Model

`Bar` gains `repeat_start: bool`, `repeat_end: Option<u32>` (the count of
plays, 2 for plain `repeat=end`), `passes: Vec<RangeInclusive<u32>>`,
`barline: Option<Barline>`, `label: Option<Label>`, `exit: Option<Exit>`,
`jump: Option<Jump { target, then, retake }>` and `rehearsal: Option<String>`.

### Validation

- A start inside an open repeat is an error (no nesting). An end with no start
  repeats from the score's start, or from the previous end, as performers read
  it.
- A repeat's endings cover passes 1 to N with no gap or overlap, in order;
  `repeats=` with endings is an error.
- `goto=segno` needs a `label=segno` before it; `then=coda` needs an
  `exit=coda` between the target and the jump and a `label=coda` after it;
  `then=fine` needs an `exit=fine` between target and jump. One segno and one
  coda per score.

### Order of play

`Score::play_order() -> Vec<usize>`, the bar indexes in the order they sound:
repeats taken with their endings, jumps followed, repeats inside a jumped
section skipped unless `retake=yes`, a repeat with endings going straight to
its last ending when skipped. Tested against the tables in the
[repeats](../../demos/repeats.md) and [jumps](../../demos/jumps.md) demos.

### Printing

Bar attributes in one order: `bar N key= meter= len= rehearsal= label= repeat=
passes= repeats= exit= goto= then= retake= barline=`. `repeat=start-end` when
a bar has both and plays twice; `repeat=start repeats=3` when it plays three
times.

### MEI

`measure @left="rptstart"`, `@right="rptend"`, `dbl`, `dashed`, `end`;
consecutive bars with the same `passes=` wrapped in `ending n label="1.–4."`;
a count above 2 as a `dir`, "Play 3 times"; labels, exits and jumps as
`repeatMark` (`segno`, `coda`, `fine`, `daCapo`, `dalSegno`) with the printed
text ("To Coda", "D.S. al Coda", "(con rip.)"), anchored on the bar's last
beat; rehearsal marks as `reh` with a boxed `rend`. Placement follows what the
demos checked by eye.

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

- `model/form.rs`: `BarForm` on `Bar::form` (one field instead of the plan's
  eight on `Bar`), with `Barline`, `JumpLabel`, `Exit`, `JumpTarget`, `Jump`;
  `ScoreBuilder::form`. `repeats()` reads the repeats and their endings,
  `check_jumps()` the labels and exits, both returning `FormError` at a bar.
- `Score::play_order()` unfolds repeats, endings and jumps; tested against both
  tables of the jumps demo and the repeats demo, with D.C. al Fine. A fragment
  plays straight through.
- Parser: every attribute of the plan, with errors at the value for bad words,
  `repeats=` under 3, malformed `passes=`, `repeats=` with `repeat=end`, and
  `then=`/`retake=` without `goto=`. The form is checked by `validate` as
  `ProblemKind::Form`, for full scores only, since a fragment can cut a
  repeat. `barline=` on a bar ending a repeat is an error too (MEI has one
  right barline).
- Printer: the plan's attribute order, `repeat=start-end`, `repeats=N`.
- MEI: barlines, `ending` wrappers, `reh`, `repeatMark`, "Play N times" as
  planned; control events take their usual automatic IDs.
- `SPEC.md` section 5 (table, rules, the jumps demo with rehearsal marks as
  the example), 16, 20, 21, appendix A; the changelog.
- Tests: play order, attribute parsing and every form error, MEI output, the
  section 5 example with its canonical form, a render fixture checked by eye
  (repeat signs, 1./2. brackets, segno, coda, To Coda, D.S. al Coda, Play 3
  times, boxed A and B, final barline), and generated full scores using every
  feature by their bar count.
- Found while adding the generator: lyrics looked for a tie into a note only
  in the bar before; `syllable_events` now looks back across bars the voice
  skips, as ties do.
