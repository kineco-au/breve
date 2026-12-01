# 012 — Errors name the bar, line and token

**Epic:** B — Core · **Priority:** must · **Size:** M
**Depends on:** 011

## Story

As an agent writing Breve, I want every invalid bar rejected with the bar, line
and token named and, for an unknown word, the valid ones listed, so that I can
correct it without guessing.

## Context

Section 16 of [`SPEC.md`](../../../spec/SPEC.md) lists the checks; principle 5 says
an unknown mark lists the valid ones.

## Acceptance criteria

- [x] Each rule in section 16 has a test that triggers it and checks the
      message.
- [x] Errors carry bar number, line, column and token as structured data as well
      as text.
- [x] An unknown mark, span, dynamic or line type lists the valid ones.
- [x] All errors in a document are reported, not just the first.

## Plan

### Decisions (2026-11-30)

- **Checks on the score live in `breve::validate`.** It takes a `&Score` and
  reports problems by model location, so a score imported from MusicXML or MIDI
  gets the same checks as one parsed from text. `parse` keeps a source map from
  the model back to the text and adds line, column and token to each problem.
- **`parse` stays all or nothing:** `Result<Score, Vec<ParseError>>`, with every
  error in the document in the `Err`.
- **Names start with a capital letter** (option 1 of three). Instrument and staff
  names are `[A-Z][A-Za-z0-9_]*`. Every line keyword is lowercase, so a line's
  first word says its type with no context: `tmepo:` is an unknown line type in
  a fragment as well as in a full score. The reserved-word list goes, since no
  keyword can be a name.

### Spec changes

- Section 4: a name is an ASCII capital letter followed by letters, digits or
  `_`. The reserved-word sentence is replaced by this.
- Section 5, line types: a line starting with a lowercase word is a keyword line;
  one starting with a capital is a staff line.
- Section 16: "a staff or voice is not declared" becomes "a staff is not
  declared, or a voice is outside `v1`–`v9`" (voices are not declared). Each
  rule gets the wording of its message.
- Section 16 gains what the rules mean where the spec is silent:
  - a tie needs at least one pitch, spelled the same, in the next event of its
    voice; a tie into a rest, spacer or `R` is an error. A tie or connector on
    the last event of a document ties out of it and is allowed (fragments).
  - `~gliss` and `~port` need a note or chord next.
  - "a bar numbered below 1 is not the first bar" means only `bar 0`, and only
    first.
- Appendix A: `Name ::= [A-Z] [A-Za-z0-9_]*`, without the `[Reserved]`
  constraint.

No spec example changes: every name in them already starts with a capital.

### Errors

`ParseError` gains the bar and the token:

```rust
pub struct ParseError {
    pub line: usize,
    pub column: usize,
    pub bar: Option<u32>,   // the bar number in force, None in the header
    pub token: String,      // the text at the column, "" at the end of a line
    pub kind: ErrorKind,
}
```

- `Display` is `line:column: bar N: message`, with `bar N` left out in the
  header.
- `ErrorKind::Unknown { what, word, valid: &'static [&'static str] }` for marks,
  span names, dynamics, chord qualities, clefs, keys and line types; the valid
  lists come from the model's vocabularies (`Mark::ALL` and so on), so they
  cannot drift. The message lists them and, when one is within two edits of the
  word, suggests it: `unknown mark "staccato", did you mean "stacc"? Valid: stacc,
  stacciss, …`.
- Line types are listed as `breve`, `title`, `composer`, `instrument`, `bar`,
  `tempo:`, `chords:`, `Staff:`, `Staff dyn:`; an undeclared staff lists the
  declared ones.
- `ErrorKind::Reserved` is removed; a lowercase name is
  `Expected { expected: "a name starting with a capital letter" }`.
- `BuildError`'s `Display` gets real messages in place of `Debug`.
- Validation problems are a new `ErrorKind::Invalid(Problem)`.

### Validation

`crates/breve/src/validate.rs`:

```rust
pub fn validate(score: &Score) -> Vec<Problem>;

pub struct Problem { pub at: Site, pub kind: ProblemKind }

pub enum Site {
    Bar(usize),                                // a bar, by index
    Voice { bar: usize, staff: StaffId, voice: u8 },
    Event(EventId),
    Beat { bar: usize, line: BeatLine, index: usize }, // a tempo:, chords: or dyn: item
    SpanEnd(usize),                            // a span, by index
}
```

| Rule (section 16) | `ProblemKind` | Site |
|---|---|---|
| Durations add up to `len=` or the meter | `WrongLength { found, expected }` | Voice |
| Bar numbers increase; only the first bar may be `bar 0` | `BarOrder { previous }` | Bar |
| `R` alone on its line | `BarRestNotAlone` | Event (the `R`) |
| A tie joins the same pitch | `TieMismatch` / `TieToRest` | Event (the tied one) |
| `~gliss` and `~port` reach a note | `ConnectorToRest` | Event |
| A beat position inside the bar | `BeatOutsideBar { beat }` | Beat or span anchor |

Grace notes take no time; tuplets count by their factor; spacers count; a voice
holding only `R` is the bar's length. `Problem` has a `Display` of its own, for
callers with no source text.

The rules the parser already enforces stay there, now with the bar, token and
valid lists: grammar, the first event's duration, marks without an event,
vocabularies, spans closed but never opened, undeclared staves, `v1`–`v9`.

### Source map

The build pass records, as it adds things to the model, the line and column of
each bar line, voice label, event, beat-line item and span anchor
(`parse/source.rs`, private). `parse` runs `validate` on the built score and
maps each `Problem` through it into a `ParseError`.

All errors are reported: syntax errors in every line, build errors, and
validation problems. A bar with a syntax or build error is not validated, so a
skipped line does not also report its voice as too short; `validate` skips the
bars the parser marks as failed.

### Tests

- `crates/breve/tests/validate.rs`: each rule on a score built with
  `ScoreBuilder` (no text), checking the `ProblemKind` and its `Site`; and the
  passing cases — tuplets, grace notes, `len=`, `R`, a tie out of the document.
- One fixture in `tests/fixtures/invalid/` per section 16 rule, its first line
  the exact message: `% expect 3:9 bar 1: unknown mark "staccato", …`. The
  fixture test compares `Display` exactly, and `bar-rest-not-alone` and
  `pickup-length-mismatch` come off its skip list. New fixtures: bars out of
  order, tie to a different pitch, tie to a rest, beat outside the bar, span
  never opened, undeclared staff, missing first duration, unknown dynamic, span,
  clef and line type (`tmepo:` in a fragment). `reserved-name` becomes
  `lowercase-name`.
- A document with errors in three different bars, mixing syntax, build and
  validation errors, reports all three in order, and a bar with a syntax error
  reports no length problem.
- Unit tests: the edit-distance suggestion, `Display` with and without a bar,
  each valid-word list.

### Docs

`docs/validation.md`: the rules, the `Site`s and how the source map ties them
to the text. `docs/parser.md` loses its "left to validation" section and points
there.

## As built

- `breve::validate(&Score) -> Vec<Problem>` in `crates/breve/src/validate.rs`:
  wrong length, bar order, `bar 0` not first, `R` not alone, tie mismatch, tie
  to a rest, `~gliss`/`~port` to a rest, beat outside the bar. Each `Problem`
  has a `Site` in the model and prints on its own.
- `parse` builds the score as far as it can despite errors, validates it, and
  places each problem through a source map (`Source` in `parse/build`). Bars
  with a syntax or build error are not validated. All errors are returned,
  sorted by line and column.
- `ParseError` gained `bar` and `token`; `Display` is
  `line:column: bar N: message`.
- `ErrorKind::Unknown` gained `valid` and `suggestion`; `UnknownStaff` lists the
  declared staves; `Reserved` is gone; `Invalid(Box<Problem>)` is new.
  `BuildError` has real messages.
- Vocabularies gained `NAMES` (`Mark`, `Dynamic`, `Quality`, `Alteration`);
  `Clef::NAMES` and `Key::COMMON` were added; `ScoreBuilder::staff_labels` and
  `SpanRef::index` too. Line types and line-specific word lists are in
  `parse/words`.
- Suggestions: within two edits (scaled down for short words, ties broken
  towards a deletion), else the longest valid prefix; chord qualities matched on
  their own (`Dmin7` → `Dm7`).
- Names start with a capital letter, as decided: `SPEC.md` sections 4, 5 and
  appendix A. Section 16 gained the tie, connector, `bar 0` and reporting rules
  and two example messages.
- Decisions taken while building it, beyond the plan:
  - a voice with a `dyn:` line but no note line in a bar is not checked for
    length (it is silent);
  - the parser's `Result` carries a large error, so `clippy::result_large_err`
    is allowed in `parse`.
- Tests: 24 fixtures in `tests/fixtures/invalid/`, one per rule, each compared
  against its exact message; 9 tests in `crates/breve/tests/validate.rs`
  (each rule on built scores, passing cases, a document with errors in four
  bars of three kinds, header errors without a bar); unit tests for the
  suggestions and word lists. Docs: [`docs/validation.md`](../../validation.md).
- Unblocks `050`.
