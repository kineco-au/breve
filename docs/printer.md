# The printer

`breve::print` and `breve::print_bars` write the score model as canonical Breve
(`SPEC.md` section 21; story 013). Every import goes format → model → printer.

```rust
pub fn print(score: &Score) -> Result<String, PrintError>;
pub fn print_bars(score: &Score, bars: RangeInclusive<u32>) -> Result<String, PrintError>;
```

- `print` writes the header when the score has one, then every bar. A score
  without a header prints as a fragment. `ext` lines come last in the
  header, in the order written, whatever their namespace; one whose names or
  words are outside the grammar is `PrintError::Extension`.
- `print_bars` takes bar numbers, both ends included, and always prints a
  fragment: no header, key and meter on its first bar, the score's staff labels.
- Printing neither validates nor respells: a voice that does not add up prints
  as it is. What the grammar cannot write is a `PrintError` rather than a guess:
  an instrument with no full name, a multi-staff instrument with a staff that has
  no clef, a continued span or tied-in note in a full score, a grace note with a
  marking of its own.

## Cutting a range

A range of bars may cut spans and ties:

| Cut | Printed as |
|---|---|
| A span opened before the range and closed in it | `...` before its open, before the voice's first event in the range, or at `@1` on a `dyn:` or `tempo:` line |
| A span opened in the range and closed after it | Its open, with no close |
| A span entirely outside the range | Nothing |
| A tie from a note before the range | `~` before the voice's first event in the range |
| The clef in force at the range's start | `<clef=…>` opening each staff's first voice 1 line, unless that line already starts with one |

The parser reads `...` as a span starting at `Anchor::Before`, and `~` as
`Event::tied_in`, so a printed range parses, and prints back unchanged.

## How it works

`print/spans` indexes every span once per print, for the bars being printed:
the opens before and closes after each event, and the opens and closes in each
`@` group of each beat line. `print/notes` writes note lines, carrying the
sticky duration through tuplets and giving a grace group its own; `print/beat`
writes `tempo:`, `chords:` and `dyn:` lines. Lyrics lines follow their voice's note line, one per verse; a verse whose syllables do not fall one to each note that takes one is `PrintError::Lyrics`.

## Round trips

Print then parse is the identity on the model when the model is in its one
form ([`model.md`](model.md)) and was built in document order. Two property
tests check it (`crates/breve/tests/roundtrip.rs`, with `proptest`): generated
scores print and parse back equal, and any range of a generated score prints
as a fragment that parses. A third test checks the generator reaches every
construct.

A score with movements prints each `movement` line, with a blank line around
it, and its first bar states key and meter. `print_range(score, movement,
bars)` prints bars of one movement as a fragment, starting with its
`movement` line when the score declares movements; `print_bars` is movement
1.

A fragment taken from a longer score (`print_bars`, `print_range`,
`print_staves`) reminds what is in force where it starts, from earlier bars
of its movement (story 072, `SPEC.md` section 14): `...f` before each voice's
first event unless it restates a dynamic, `@1 ...tempo=72` unless the first
bar sets a tempo, and `<pizz>` or `<mute=on>` before the voice's first line.
A fragment that already holds reminders prints them as they are.
`print_staves` keeps only the chosen staves' lines, with `tempo:` and
`chords:` always.
