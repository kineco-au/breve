# Edits

`breve::edit` writes Breve bars into a score: `replace`, `insert`, `delete`
and `header`, each returning the new score or the errors, and where each of its
bars came from. A range is given as bars are read: `10-12`, `10`, `2:10-12` in
movement 2. The content is Breve bars as a fragment, with no header (for
`header`, the header alone); its first bar gives its key and meter, as any
fragment does.

## The edits

### `replace`

The content's bars are the target's bars, numbered the same and in order.

- **A staff** named (or every staff, with none named): the content's
  lines become the staff's whole bars. A voice the content leaves out is
  removed.
- **A voice** (`Pf.R v2`): that voice only; the staff's other voices stay.
- Writing every staff may change the bars' key, meter and `len=`, and the
  `tempo:` and `chords:` lines and repeats, endings and barlines come from the
  content. Writing some staves keeps all of these, and the content must give
  the same key, meter and length.
- A line for a staff or voice not named is an error.

Part of a bar cannot be written: the smallest write is one voice's bar.

### `insert`

The content's bars go after the range's last bar: `"0"` before the first
bar, `"2:0"` before movement 2's first. They are numbered from where they go
(after bar 12, `bar 13`); the bars after them in the movement are renumbered.
An insert writes every staff.

### `delete`

Removes the range; the bars after them in the movement are renumbered. A
key or meter change in a deleted bar carries to the next bar that is kept. A
movement keeps at least one bar. A delete or insert that would leave the
repeats, endings or jumps malformed (deleting the bar a repeat starts at, with
its endings kept) is refused with the error, naming the bar.

### `header`

Replaces the score's header (`breve`, `title`, `composer`,
`instrument`, `group` and `ext` lines) with `content`, keeping every bar. It takes no
bar range.

- **Refused** when the score it makes does not read. That covers a
  header that leaves out or renames an instrument the bars use: their lines
  then name a staff that is not declared, and the errors say so. An
  instrument with no music may be dropped.
- **Content** with a `bar` or `movement` line is refused: bars are written
  with `replace`.

## Batches

`breve::edit::batch` applies a list of steps (`Step::Replace`, `Insert`,
`Delete`, `Header`) in order as one edit, all or none.
- Every step names bars, and numbers its content's bars, as they were before
  the first step.
- Both are carried through the earlier steps by where each bar came from, so
  a delete does not move the bars a later step names.
- A bar an earlier step removed, or one it inserted, cannot be named.
- Steps apply in order, so a `header` step placed first lets later steps use
  an instrument it adds.
- A refused batch says which step failed (`BatchError::step`, from 0) with its
  errors.
- `Edited::origin` covers the whole batch: for each bar of the result, the
  bar it came from before the first step.

## Edges

Spans and ties crossing the edge of the bars written follow the content, as a
read prints them (`SPEC.md` section 14):

| The content | A span or tie crossing in | A span crossing out |
|---|---|---|
| `...cresc(` and no close | continues through the bars written | |
| `...cresc(` then `cresc)` | ends where the content closes it | |
| leaves it out | ends at the last event before the bars written | |
| `cresc(` left open | | joins one of the same kind that crossed out, which ends where it ended |
| `~` on a voice's first note | the tie into it is kept; the pitch must match | |
| no `~` | a tie into it is dropped | |
| a last note tied `~` | | must meet the next bar's note, of the same pitch |
| a first event that sounds | a `~gliss` or `~port` into it is kept | |
| a rest first, or no content | a glide into it is dropped | |

A `...` with nothing crossing in, a span left open with nothing crossing out,
and a tie that does not meet its note are errors. For a staff the operation
does not write, nothing crossing it changes, and the content's lines for
what it does not write (the `tempo:` line of a read of some staves) are
context only. A span or tie on a voice the content has no events for is
untouched: a slur over bars in which its voice is silent stays, as does a tie
running off the end of a voice that stops. Bars inserted between two tied
notes cut the tie. A span whose end is deleted ends at the last event before
the deleted bars; one starting in them starts at the first event after.
