# 014 — Durations are spelled from lengths

**Epic:** B — Core · **Priority:** must · **Size:** M
**Depends on:** 010

## Story

As an importer of a format that stores sounding lengths, I want a length at a
position in a bar spelled as written values with ties, dots and rests, so that
MIDI and duration-only input becomes readable notation.

## Context

Section 17 of [`SPEC.md`](../../../spec/SPEC.md) gives the `C5:5/8` shorthand and its
example. MIDI import (031) and some MusicXML (when `<type>` is missing) need the
same rules.

## Acceptance criteria

- [x] A length at an onset in a meter is spelled as tied written values that
      respect the beat, as in the section 17 example.
- [x] Rules for simple and compound meters are documented and tested.
- [x] The `:` shorthand on input is parsed and spelled.
- [x] Written values given directly are never respelled.

## Plan

### Decisions (2026-11-30)

- **Metric groups** (over splitting at every beat). A length is spelled as the
  fewest tied values that keep the bar's beats and groups visible, as in
  section 17's example. Rendered comparison:
  <https://claude.ai/artifact/Ph1CVbn43RVTjkznxdeAJX>.
- **The shorthand covers notes, chords and rests, and is sticky.**
  `C5:5/8`, `[C4 E4]:5/8`, `r:3/8`. `C5:1/4 D5 E5` is three notes a quarter
  long, each spelled at its own position; a written duration ends it.

### The rule

A bar has levels, coarsest first:

| Meter | Groups | Beat | Below the beat |
|---|---|---|---|
| Count 4 (`4/4`, `4/2`, `4/8`) | two of two beats | one unit | halves, repeatedly |
| Count 2 or 3 (`2/4`, `3/4`, `2/2`, `3/8`) | the bar | one unit | halves |
| Compound: count 6, 9 or 12 | `6`: the bar; `9`: the bar; `12`: two of two beats | three units (dotted) | three units, then halves |
| Any other count (`5/4`, `7/8`) | the bar | one unit | halves |

From the onset, take the longest value, single-dotted or plain, that fits in
what is left and **crosses a boundary of a level only if it starts on a
boundary of that level**. Tie it to the next, and repeat.

- Section 17: `C5:5/8` at beat 2 of 4/4. A half would cross the group boundary
  at beat 3 without starting on one, so a quarter; from beat 3, a dotted quarter
  crosses beat 4 but starts on a beat: `C5/4~ C5/4.`.
- **Rests** follow the same rule, untied, and dotted only in compound meters:
  `r:3/8` on beat 3 of 4/4 is `r/4 r/8`, in 6/8 on beat 1 it is `r/4.`.
- **Double dots** are never produced.
- **Pickups:** in the first bar, a `len=` shorter than the meter places its
  music at the end of a full bar, so a pickup's beats line up with the bar that
  follows. Other `len=` bars count from their start, the levels repeating past
  the meter's length.
- Irregular counts get no grouping between bar and beat until the spec has a
  way to state one (section 20); this is lenient, never wrong.

`docs/spelling.md` gives the rule, the table and a worked case per row.

### API

`crates/breve/src/spell.rs`:

```rust
pub struct BarContext { meter: Meter, len: Option<Fraction>, pickup: bool }

pub fn spell(bar: &BarContext, onset: Fraction, length: Fraction, kind: SpellKind)
    -> Result<Vec<Duration>, SpellError>;

pub enum SpellKind { Note, Rest }

pub enum SpellError {
    /// A length whose denominator is not a power of two needs a tuplet.
    NeedsTuplet,
    /// An onset off the binary grid, such as after an unfinished tuplet.
    OffGrid,
    PastBarEnd { by: Fraction },
}
```

Within one bar only: an importer splits a note at the barline itself and ties
across. The MIDI and MusicXML importers (031, 021) call `spell` directly.

### Parser

- `:Digits/Digits` after a pitch, a chord or `r`; `ShorthandUnsupported` goes.
- The build pass knows each event's onset in its bar, so it spells a
  shorthand into one event per value, `~` between them for a note or chord.
- What attaches to the original goes to the pieces:
  - to the first: a dynamic, text, span opens and a slur `(` before it, and
    every mark except `!ferm`;
  - to the last: `!ferm`, its own connector, a slur `)` and span closes.
- The sticky duration becomes a length after a shorthand: later events without a
  duration take the same length, each spelled at its own onset. A written
  duration makes it a written value again.
- Errors, at the shorthand's column: `NeedsTuplet`, `OffGrid`, `PastBarEnd`, and
  a shorthand inside a tuplet or grace group, or a sticky length reaching into
  one (the events there are written values).
- Written durations are never touched.

### Spec changes

- Section 17: the shorthand on notes, chords and rests; stickiness; the rule,
  table and examples above, in place of "standard rules"; "the server spells
  it" becomes "it is spelled when read".
- Section 8: a sticky duration can be a length (section 17).
- Section 16: the shorthand's errors.
- Appendix A: `Shorthand` on `Chord` and `Rest`.

### Tests

- `spell`: section 17's example exactly; per row of the table, a set of cases
  in `crates/breve/tests/spell.rs` (`4/4`, `2/4`, `3/4`, `2/2`, `3/8`, `6/8`,
  `9/8`, `12/8`, `5/4`, a pickup, a long `len=` bar), notes and rests; each
  `SpellError`.
- Property tests (proptest): for any onset and length on the grid, the values
  sum to the length; each obeys the crossing rule; none is double-dotted;
  spelling the length of a value at an onset where that value is allowed gives
  the value back.
- Parser: `C5:5/8` in section 17's bar parses to the same score as
  `r/4 C5/4~ C5/4. r/8`; chords and rests; stickiness through several events
  and back to written values; where marks, connectors, dynamics and spans land;
  every error.
- Section 17's example becomes a fixture pair: the shorthand input and its
  canonical spelling.

## As built

- `breve::spell` with `BarContext`, `SpellKind` and `SpellError` in
  `crates/breve/src/spell.rs`. The rule, table and examples:
  [`docs/spelling.md`](../../spelling.md).
- Parser: `:n/d` after a pitch, a chord or `r` (`DurSyntax::Length`); the build
  pass tracks each event's onset and the tuplet factor, spells the length, and
  shares the markings out between the pieces. A sticky length spells each
  later event at its own onset. `ShorthandUnsupported` is gone; `Spell` and
  `ShorthandInGroup` are new.
- `SPEC.md`: section 17 rewritten with the rule, table and examples, and its
  input example now a fenced example of its own (`section-17-1` is the
  shorthand, `section-17-2` its spelling, both with the same canonical form);
  sections 8 and 16, appendix A; beat grouping for irregular meters added to
  section 20.
- Decisions taken while building it, beyond the plan:
  - in a compound meter, a value that crosses a beat must last whole beats,
    so four eighths from the start of 6/8 are `/4. /8`, not `/2`. Confirmed
    2026-11-30 from the compound-meter demo (story 083), the first decision
    taken that way;
  - spacers take a sticky length too, spelled as rests are;
  - `Empty` and `TooShort` errors, beyond the three planned.
- Tests: 11 in `crates/breve/tests/spell.rs` (meters, rests, pickups, long bars,
  errors, the shorthand against its spelling, where markings land, the
  parser's errors, and a property test over seven meters); unit tests for the
  levels and crossing.
- Unblocks `021` and `031`.
