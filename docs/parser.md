# The parser

`breve::parse(text) -> Result<Score, Vec<ParseError>>` reads a full score or a
fragment into the score model ([`model.md`](model.md)). It is hand-written and
has no dependencies (story 011).

## Two passes

1. **Syntax** (`parse/line`, `parse/note`, `parse/beat`). Each line is parsed on
   its own, character by character, following appendix A of `SPEC.md`, into a
   private syntax tree (`parse/syntax`) that keeps every column. Lines are
   independent, so an error skips only its line and every bad line is reported.
2. **Build** (`parse/build`). The syntax lines are walked in document order and
   turned into a `Score` through `ScoreBuilder`. Errors here are collected too;
   a missing key or meter on the first bar stops the pass, since nothing after
   it can be placed.

Errors carry the line and the column, counted in characters from 1, the bar
and the token, and an `ErrorKind` that names what went wrong. A failed line does
not stop the build: the score is built from what parsed, then validated. Both
are in [`validation.md`](validation.md).

## What the build pass resolves

| Left implicit in the text | Resolved to |
|---|---|
| Key and meter after the first bar | The values in force, stored on every bar |
| Sticky durations | Each event's own duration. Tuplets share the line's; a grace group has its own and restores the line's after it |
| `@n` beat positions | Offsets in whole notes: `(n − 1) × beat length` under the meter in force |
| A fragment's staves | Instruments in order of first appearance; `Pf.R` and `Pf.L` make instrument `Pf` with two staves. No full names or clefs |
| A dynamic or text before an event | That event's `dynamic` and `texts`; before a tuplet or grace group, its first event's |
| A span opened on a note line | Starts at the voice's next event, which may be in a later bar |
| A span closed on a note line | Ends at the voice's last event |
| Spans on `dyn:` and `tempo:` lines | Start and end at beat anchors |
| A lyrics line | After its voice's note line in the bar; its syllables go one to each of `syllable_events`, the counts must match |
| An open span at the end of the text | A span with no end |
| `...` before a span open, in a fragment | A span starting at `Anchor::Before` on that line; only before a voice's first event, or at `@1` of the first bar on a beat line |
| A `~` with no event before it, in a fragment | `Event::tied_in` on the next event, which must be its voice's first note or chord |
| A chord's pitches, beat-line items | Kept in one order by the builder ([`model.md`](model.md)) |
| `ext` lines | `Header::extensions`, in the order written. A namespace and key given twice is an error. The `midi` namespace is checked ([`midi.md`](midi.md)); any other is kept unchecked |

Spans are matched by name, most recent first, within a scope: a voice's note
line, a voice's `dyn:` line, or the `tempo:` line. A close with nothing open is
an error, including in fragments, until fragment context (`SPEC.md` section 20)
is decided.

## What it leaves to validation

Durations adding up to the bar, bar order, ties and connectors reaching a note,
beat positions inside the bar, and `R` alone on its line are checked on the
built score by `breve::validate` ([`validation.md`](validation.md)).

The length shorthand `C5:5/8` is spelled into written values as it is built,
by `breve::spell` ([`spelling.md`](spelling.md)).

## Movements

A `movement` line resets the key and meter, so its first bar must state them;
the line after it must be a bar line. A full score numbers movements 1, 2, 3;
a fragment holds one, of any number. Validation checks bar order and pickups
per movement, and refuses ties, connectors and spans that cross from one
movement to the next.
