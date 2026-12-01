# Spelling lengths

`breve::spell` turns a length at a position in a bar into written values
(story 014). The parser uses it for the `C5:5/8` shorthand (`SPEC.md`
section 17); MIDI and duration-only MusicXML import (stories 031 and 021) will
call it directly.

```rust
pub fn spell(bar: &BarContext, onset: Fraction, length: Fraction, kind: SpellKind)
    -> Result<Vec<Duration>, SpellError>;
```

`BarContext::of(bar, first)` reads the meter and `len=` from a bar of a score.
`spell` works within one bar: an importer splits a note at the barline and ties
across it itself.

## The rule

A bar has levels, coarsest first: the bar, the groups between bar and beat, the
beat, then halves below it.

| Meter | Groups | Beat | Below |
|---|---|---|---|
| Count 4 | two of two beats | one unit | halves |
| Count 2 or 3 | none | one unit | halves |
| Compound, count 6 or 9 | none | three units | one unit, then halves |
| Compound, count 12 | two of two beats | three units | one unit, then halves |
| Any other count | none | one unit | halves |

From the onset, the longest value, plain or single-dotted, is taken that fits
in what is left and **crosses a boundary of a level only if it starts on a
boundary of that level**. In a compound meter a value that crosses a beat must
also last whole beats, so that the dotted beat stays visible: confirmed
2026-11-30 from the [compound-meter demo](demos/compound-meter.md), over letting
any value that starts on a beat cross one. It is tied to the
next, and the rule repeats.

| Meter | Onset | Length | Spelled | Why |
|---|---|---|---|---|
| 4/4 | beat 2 | 5/8 | `/4 /4.` | A half would cross the middle of the bar; the dotted quarter starts on beat 3 |
| 4/4 | beat 1.5 | 3/8 | `/8 /4` | Every longer value crosses the middle of the bar from off it |
| 3/4 | beat 2 | 1/2 | `/2` | No groups: a half from a beat may cross beat 3 |
| 2/2 | beat 1.5 | 1/2 | `/4 /4` | The half crosses beat 2 from off it |
| 6/8 | beat 1 | 1/2 | `/4. /8` | A half crosses beat 2 without lasting whole beats |
| 12/8 | beat 2 | 3/4 | `/4. /4.` | A dotted half crosses the middle of the bar from off it |
| 5/4 | beat 2 | 1 | `/1` | No groups until the spec can state one |

- **Rests** follow the same rule as separate rests, dotted only in compound
  meters: `r:3/8` on beat 3 of 4/4 is `r/4 r/8`, on beat 1 of 6/8 `r/4.`.
- **Double dots** are never produced.
- **Pickups:** in the first bar, a `len=` shorter than the meter is spelled as
  the end of a full bar, so `len=3/8` in 4/4 spells 3/8 as `/8 /4`, beats 3.5
  to 4.
- **Long bars** (`len=` longer than the meter) count from their start, the
  levels repeating.

## Errors

| `SpellError` | When |
|---|---|
| `Empty` | The length is zero |
| `NeedsTuplet` | Its denominator is not a power of two, such as 1/12 |
| `TooShort` | It is not a whole number of 128ths |
| `OffGrid` | The onset is off the grid of 128ths, as after an unfinished tuplet |
| `PastBarEnd` | It runs past the end of the bar |

## In the parser

A shorthand becomes one event per value, tied for notes and chords. What is
written with it is shared out: the dynamic, text, span opens and every mark but
`!ferm` go to the first; `!ferm`, the connector and span closes to the last. A
length is sticky, so `C5:1/4 D5` spells both at their own onsets; it is an
error inside a tuplet or grace group, where every event is a written value.

## Tests

`crates/breve/tests/spell.rs`: cases per meter, rests, pickups and long bars;
a property test over seven meters that the values add up, obey the rule
(checked by separate code), never double-dot, and respell to themselves; and
the parser's shorthand against its written spelling.
