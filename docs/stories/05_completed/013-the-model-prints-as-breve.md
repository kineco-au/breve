# 013 — The model prints as Breve

**Epic:** B — Core · **Priority:** must · **Size:** L
**Depends on:** 003, 010

## Story

As a user importing from another format, I want the score model printed as
canonical Breve, so that anything read into the model can be read as Breve.

## Context

The printer is the write side of every import. It is canonical (story 003), so
printing a parsed document gives back the canonical form of the input.

## Acceptance criteria

- [x] A whole score prints with its header; a range of bars prints as a
      self-contained fragment, stating key and meter in its first bar.
- [x] Parse then print is the identity on canonical input, for every example in
      `SPEC.md`.
- [x] Print then parse is the identity on the model, tested on generated models.
- [x] A fragment marks spans and ties that began before it, with `...` and a
      leading `~`, so printing a range of bars loses nothing.

## Plan

### Decisions (2026-11-30)

- **Continuation markers.** A fragment shows what is cut at its start:
  - `...` before a span open: the span was opened before the fragment.
    `...cresc(`, `...(F#5`, `tempo: @1 ...rit(`.
  - `~` before an event: the event is tied from a note before the fragment.
    `~F#5/2`, `~[D4 F#4]/2`.

  Nothing is lost in printing a range, and 011's rule still holds: a close with
  no open is an error, since a continued span's close matches its `...` open.
  `...` was chosen over `_`, which already places text below.
- **A span cut at the end of a range** is printed open with no close, as the
  parser already accepts.
- **Generated models:** `proptest` as a dev-dependency of `breve`. The library
  itself keeps no dependencies.

Ties are part of fragment context (section 20); clef, dynamic and tempo in
force stay open there.

### Spec changes

- Section 11: a fragment's voice may start with `~` before its first event, a
  note or chord tied from before the fragment.
- Section 14, spans: in a fragment, `...` before a span open continues a span
  opened before it. It is written before the first event of its voice on a note
  line, or at `@1` of the first bar on a `dyn:` or `tempo:` line. Its close is
  written as usual, or left out if the span runs past the fragment.
- Section 16: `...` or a leading `~` in a full score, or anywhere but the first
  of its line kind for that voice, is an error.
- Section 20: fragment context narrows to the clef, dynamic and tempo in force.
- Section 21:
  - a range of bars prints as a fragment: key and meter on its first bar,
    `...` and `~` where something is cut at its start, opens without closes
    where something is cut at its end;
  - "text placement only where it differs from the line's default" becomes "text
    placement as written": no default is defined, and the model keeps `^` or `_`
    when given;
  - token order: a `...` open sits with the other span opens before the event;
    a leading `~` comes first, before them.
- Appendix A: `ContinuedOpen ::= '...' SpanOpen`, `TieIn ::= '~'`, both allowed
  only at the start of a note line's content (and `ContinuedOpen` in a `@1`
  group). `...` has no meaning anywhere else, so it cannot clash with dots.

### Model changes

- `Anchor::Before(SpanLine)`, with `SpanLine` one of `Notes { staff, voice }`,
  `Dyn { staff, voice }` or `Tempo`: a span opened before the document, on that
  line. `Span::start` stops being an `Option`: a start with no line could not be
  written, and an importer always knows the line from the span's end.
- `Event::tied_in: bool`: tied from a note before the document. The builder
  allows it only on a note or chord that is the first event of its voice.
- The model has one form, so print then parse can be the identity. The builder
  already keeps marks in table order; it will also keep a chord's pitches in
  ascending order (`cmp_pitch`), and each bar's `tempo:` and `chords:` items and
  each voice's `dyn:` items in section 21's order, by offset then kind.

### Parser changes

- `...` before a span open, and `~` before the first event, on a note line;
  `...` before a span open at `@1` on `dyn:` and `tempo:` lines.
- Either one in a document with a header, or after its line has already had an
  event (or, on a beat line, after the first bar), is an error with its column.
- `docs/parser.md` gains both.

### API

```rust
pub fn print(score: &Score) -> Result<String, PrintError>;
pub fn print_bars(score: &Score, bars: RangeInclusive<u32>) -> Result<String, PrintError>;

pub enum PrintError {
    NoBars(RangeInclusive<u32>),
    /// A header instrument the grammar cannot write: no full name, or a staff
    /// of a multi-staff instrument with no clef.
    Unprintable { instrument: String, reason: &'static str },
    /// A full score with an `Anchor::Before` span or a `tied_in` event.
    ContinuedInFullScore,
}
```

- `print` writes the header when the score has one, then every bar. A score
  with no header prints as a fragment, markers included.
- `print_bars` takes bar numbers, both ends included, and always prints a
  fragment: no header, `key=` and `meter=` on its first bar, staff labels as in
  the score. A span starting before the range prints as `...`; a tie from the
  bar before the range marks the voice's first event in it `~`.
- Printing never respells or validates: a voice that does not add up prints as
  it is. A missing full name or clef is an error rather than a guess.

### Modules

`crates/breve/src/print/`:

| Module | Does |
|---|---|
| `mod` | `print`, `print_bars`, `PrintError`, the header and bar lines |
| `notes` | Note lines: sticky durations through tuplets and grace groups, the tokens before and after an event in section 21's order, `n{…}` or `n:m{…}`, a leading `~` |
| `beat` | `tempo:`, `chords:` and `dyn:` lines: groups by position, item order, positions as shortest decimal or mixed fraction |
| `spans` | Which span tokens go before and after each event and in each beat group, for the bars being printed, with `...` for a span cut at the start |

Spans are indexed once per print, by start and end anchor, so each event and
beat group looks up its opens and closes. A note-line span prints on its voice's
note line, a `dyn:` hairpin on its voice's `dyn:` line, and `rit` and `accel`
on `tempo:`. A continued note-line span goes before the voice's first event in
the range, whichever bar that is in; a continued beat-line span goes at `@1` of
the range's first bar, adding the line if the bar has none.

### Tests

- Every `tests/fixtures/spec/` file, parsed and printed, gives its
  `canonical/` counterpart byte for byte; every `canonical/` file prints back
  unchanged.
- `print_bars` on section 19:
  - bars 10–11: `key=D meter=4/4` on bar 10, `cresc(`…`cresc)` and
    `ped(`…`ped)` whole, `rit(` open with no close;
  - bar 11 alone: `tempo: @1 ...rit( @4 !ferm`, `Vn: ...cresc( F#5/2. cresc)
    …`, `Pf.L: ...ped( F#2/2. ped) A2/4`;
  - a tie across the range's start prints `~` on the first note.
  
  Each printed fragment parses, and printing the parse gives it back.
- Parser: `...` and `~` in each allowed place, and the errors for each place they
  are not allowed, including a full score.
- Property tests (`crates/breve/tests/roundtrip.rs`, proptest): generated scores
  print, and parse back equal to the model. The generator builds through
  `ScoreBuilder` in document order: header or fragment, one to three
  instruments with one or two staves, one to four bars with key, meter and
  occasional `len=` changes, voices of notes, chords, rests, spacers, `R`,
  tuplets (nested once), grace groups, marks, connectors, dynamics, text,
  spans across bars on each kind of line, and, in fragments, continued spans
  and tied-in first events. Durations need not add up: printing does not
  validate.
- A second property: `print_bars` of any range of a generated full score parses.
- Unit tests: sticky durations through tuplets and after grace groups, `v1`
  only with a second voice, token order before and after an event, position
  formatting, `n{…}` against `n:m{…}`, each `PrintError`.

### Docs

- `docs/printer.md`: the API, how ranges are cut and marked, and what the
  model's one form means for builders.
- `docs/model.md`: `Anchor::Before`, `tied_in`, and the orders the builder keeps.
- README lists `print` among the crate's entry points.

## As built

- `breve::print` and `breve::print_bars` in `crates/breve/src/print/`
  (`mod`, `notes`, `beat`, `spans`), returning `PrintError` for what the grammar
  cannot write. How it works: [`docs/printer.md`](../../printer.md).
- Model: `Anchor::Before(SpanLine)` and `SpanLine`; `Span::start` is no longer
  an `Option`; `Event::tied_in` with `EventSpec::tied_in`; `SpanKind::rank`. The
  builder keeps chord pitches ascending and beat-line items in canonical order,
  rejects `tied_in` off a voice's first note or chord (`NotFirstEvent`) and a
  `Before` end (`BeforeAsEnd`), and gained `current_voice`.
- Parser: `...` before a span open on note, `dyn:` and `tempo:` lines, and a
  leading `~`, with `ContinuedInFullScore` and `ContinuedNotFirst` errors.
- `SPEC.md`: sections 11, 14, 16, 20, 21 and appendix A, as planned.
- Decisions taken while building it, beyond the plan:
  - a leading `~` touches its event, after any slur `(`: `(~F#5`, rather than
    standing first before the span opens; it reads as part of the note;
  - continued opens come first, on note lines and in `@` groups, so a span cut
    at a fragment's start can close at its `@1` (`@1 ...cresc( cresc)` would
    otherwise print the close before its open);
  - a `~` with no event before it is a tie-in unless it is `~gliss` or `~port`;
  - a grace note can carry no marking of its own (the grammar has no place for
    one); the first of a group takes what is written before the `{`.
- Tests: 7 in `crates/breve/tests/print.rs` (every spec example prints as its
  canonical fixture byte for byte, canonical fixtures print back unchanged,
  section 19 built by hand, ranges with cut spans and ties, errors); 3 in
  `crates/breve/tests/roundtrip.rs` (print then parse is the identity on 300
  generated scores, any range of a generated score parses, and the generator
  reaches every construct); parser tests for the markers, their errors and
  chord order. `proptest` 1.6 is a dev-dependency of `breve` only.
- Unblocks `033` and `035`; `021` and `031` also wait on `014`.
