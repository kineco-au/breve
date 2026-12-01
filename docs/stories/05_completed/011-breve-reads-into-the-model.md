# 011 — Breve reads into the model

**Epic:** B — Core · **Priority:** must · **Size:** L
**Depends on:** 002, 010

## Story

As a user of any conversion from Breve, I want Breve text parsed into the score
model, so that it can be checked, converted and rendered.

## Context

Follows the grammar from 002. Fragments without a header (section 4 of
[`SPEC.md`](../../../spec/SPEC.md)) are parsed too; their staves are taken from the
bar lines.

## Acceptance criteria

- [x] Every construct in sections 4–15 is parsed.
- [x] A fragment without a header parses, with its staves inferred.
- [x] Sticky durations, `@n` beat positions and spans across bars are resolved
      into the model.
- [x] Every example in `SPEC.md` parses, and its model is checked in a test.
- [x] The syntax fixtures in `tests/fixtures/invalid/` fail at the line and
      column their first line expects.
- [x] The parser has no dependencies.

## Plan

### Shape

A hand-written parser in `crates/breve/src/parse/` (decided 2026-11-29), in two
passes:

1. **Syntax:** each line is lexed and parsed on its own into a private syntax
   tree that keeps every token's line and column. Lines are independent, so an
   error skips its line and parsing continues: every syntax error in a document
   is reported, not just the first.
2. **Build:** the syntax tree is walked in order and turned into a `Score`
   through 010's `ScoreBuilder`, resolving everything the text leaves implicit.

Public API: `breve::parse(text: &str) -> Result<Score, Vec<ParseError>>`.
`ParseError { line, column, kind }`, with `kind` an enum so 012 and the CLI can
word messages and list valid alternatives. Columns count characters, not bytes,
so text in quotes doesn't shift them.

### Modules

| Module | Does |
|---|---|
| `parse/lexer` | Splits a line into tokens with columns: words, punctuation, strings, comments. Applies [Separation]: two adjacent words are an error at the second |
| `parse/syntax` | The syntax tree: header lines, bar lines, and one node per line type |
| `parse/line` | Classifies a line by its first token (`breve`, `title`, `composer`, `instrument`, `bar`, `tempo`, `chords`, or a staff label) and parses it per appendix A |
| `parse/note` | Note-line items: events, chords, tuplets (with the `n{…}` inference of section 12), grace groups, marks, connectors, dynamics, text, spans and slurs. Longest match for marks and dynamics |
| `parse/beat` | `tempo:`, `chords:` and `dyn:` lines, positions (`@2.5`, `@1+1/3`) and chord symbols (longest match for qualities) |
| `parse/build` | The build pass, below |

### What the build pass resolves

- **Key, meter and `len=`:** carried forward per bar; the first bar must state
  key and meter, or there is no model to build (an error at the bar line).
- **Sticky durations:** per line, through tuplets, with grace groups in their own
  scope (section 8). The first event on a note line without a duration is an
  error.
- **Positions:** `@n` becomes an offset in whole notes, `(n − 1) / denominator`,
  using the meter in force.
- **Staves:** from the header when there is one; in a fragment, inferred in order
  of first appearance, `Pf.R` giving instrument `Pf` with a staff `R`. An
  inferred instrument has no full name and its staves no clef, so 010's model
  makes both optional.
- **Starts at a note:** dynamics and text before an event attach to it; before a
  tuplet or grace group, to its first event.
- **Marks and connectors** attach to the event before them; none before is an
  error.
- **Spans:** opens and closes matched by name within a scope, across bars:
  - a voice's note line: slurs, hairpins, trill lines, ottavas, pedal;
  - a voice's `dyn:` line: hairpins, separately from its note line (decided
    2026-11-29): a `cresc(` opened on one closes on the same kind of line;
  - the `tempo:` line: `rit` and `accel`, across the score.
  A close with no open is an error, also in fragments, until fragment context
  (section 20) is decided (decided 2026-11-29). An open still open at the end
  of the document becomes a span with no end.
- **Duration shorthand** `C5:5/8` is parsed and then rejected with "not supported
  yet" at its position (decided 2026-11-29); story 014 replaces the error with
  spelling.

What the build pass does not check is left to 012: durations adding up, ties
between different pitches, beat positions inside the bar, `R` alone on its line,
undeclared staves in a full score.

### Spec change

Section 15 gains the hairpin rule: a hairpin opened on a note line closes on a
note line of the same voice, and one opened on a `dyn:` line closes on that
voice's `dyn:` line.

### Tests

- Each `tests/fixtures/spec/` file parses. Section 19's result equals the score
  010's tests build by hand (`Score` derives `PartialEq`, and the builder assigns
  IDs in document order, as the parser does).
- The other spec fixtures are checked on what they show: the section 6 voices,
  section 12 tuplet ratios (`3{` → 3:2, `5:4{`), section 15 positions and span
  ends, section 5's `len=`.
- Each syntax fixture in `tests/fixtures/invalid/` fails at its `% expect` line
  and column. A test reads the expectation from the file, so adding a fixture
  adds a test. `bar-rest-not-alone` and `pickup-length-mismatch` are 012's and
  are skipped here, by a list in the test.
- Unit tests per module: each token kind, each line type, longest match,
  separation, tuplet inference, position forms, span matching across bars,
  inferred staves, an error in one line not stopping the next.

## As built

- `crates/breve/src/parse/`: `cursor` (a character cursor with 1-based
  columns), `line` (classification, header, bar lines, labels), `note`,
  `beat`, `syntax`, `build`. `breve::parse` is re-exported at the crate root.
  How it works is in [`docs/parser.md`](../../parser.md).
- Hand-written, no dependencies. Every syntax error in a document is reported,
  one per line; build errors are collected likewise.
- `ParseError { line, column, kind }`, with 22 `ErrorKind`s, each with a
  `Display` message; wording and valid-word lists are 012's to refine.
- `SPEC.md` section 15: the hairpin rule (note-line and `dyn:` hairpins are
  matched separately), as decided.
- Decisions taken while building it, beyond the plan:
  - A mark after a connector, a mark on a spacer and a connector on a rest are
    errors, following appendix A's order (marks, then the connector).
  - Two dynamics before one event are an error.
  - `@0` and positions below beat 1 are syntax errors; positions beyond the bar
    are left to 012.
  - A header line before `breve`, a content line before the first bar and a
    header line after it are errors.
  - An instrument with no `staff=` or `staves=` gets one staff with no clef.
- 82 tests in the crate, 39 of them new: 18 unit tests across `line`, `note`
  and `beat`, and 21 in `crates/breve/tests/parse.rs`:
  - every spec fixture parses, and section 19 equals the score built by hand;
  - **every `canonical/` fixture parses to the same score as its `spec/`
    counterpart**, which checks 003's fixtures against the parser;
  - the section 4, 5, 6, 12 and 15 examples, checked on what they show;
  - the 8 syntax fixtures in `tests/fixtures/invalid/` fail at their expected
    line and column (the other 2 are 012's);
  - sticky durations, dynamics, spans across bars and nesting, span errors,
    structure errors, keys and meters carried forward, positions under 6/8,
    comments.
- Unblocks `012`, `020`, `030`, `032`, `034` and `060`–`064`.
