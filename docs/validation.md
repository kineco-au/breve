# Validation and errors

Story 012. `SPEC.md` section 16 lists the rules; this is how they are checked
and reported.

## Two places

| Checked by | Rules | Why there |
|---|---|---|
| The parser ([`parser.md`](parser.md)) | The grammar, the first event's duration, marks and connectors without an event, closed vocabularies, spans closed but never opened, undeclared staves, `v1`–`v9` | They are about the text, and the model cannot hold the mistake |
| `breve::validate(&Score)` | Durations adding up, bar order, `R` alone, ties and connectors reaching a note, beat positions inside the bar, no item repeated at one beat (`ProblemKind::Repeated`), and in a full score the form: repeats not nesting and ended, endings covering their passes, labels and exits a jump needs (`ProblemKind::Form`) | They are about the music, so a score imported from another format gets the same checks |

`validate` returns `Problem { site, kind }`. The `Site` is a place in the model:
a bar, a voice in a bar, an event, a beat-line position (`tempo:`, `chords:` or
a voice's `dyn:`, at an offset) or one end of a span. A `Problem` prints on its
own, for callers with no text.

## From problems to errors

`parse` runs `validate` on the score it built. While building, it records the
line and column of each bar line, voice label, event, `@` group and span token
(`Source` in `parse/build`); each `Problem` is placed through it and becomes a
`ParseError` with `ErrorKind::Invalid`.

A bar with a syntax or build error is not validated: its skipped line would
otherwise also show up as a voice that is too short.

## What an error carries

`ParseError { line, column, bar, token, kind }`:

- `bar` is the number of the bar the line is in, `None` in the header;
- `token` is the text from the column to the next space;
- `kind` is the `ErrorKind`, structured for tools, and `Display` words it:
  `3:9: bar 1: unknown mark "staccato", did you mean "stacc"? Valid: …`.

Every error in a document is returned, sorted by line and column.

## Valid words and suggestions

An unknown word lists its vocabulary, taken from the model (`Mark::NAMES`,
`Dynamic::NAMES`, `Quality::NAMES`, `Clef::NAMES`, `Key::COMMON`) or from the
lists in `parse/words` for line types and note-line, `dyn:` and `tempo:` words.
A test checks those lists hold every dynamic.

The suggestion is the valid word nearest by edit distance: within two edits,
one for a word of two or three letters, none for a single letter; on a tie, the
one reached by deleting letters (`mmp` → `mp`). Failing that, the longest valid
word the unknown one starts with (`staccato` → `stacc`). A chord symbol's
quality is matched on its own and the symbol respelled (`Dmin7` → `Dm7`). An
undeclared staff suggests the nearest declared one.

## Names and line types

Names start with a capital letter and every keyword is lowercase, so a line's
first word gives its type without context: `tmepo:` is an unknown line type in a
fragment too, where any capitalised label is a staff.
