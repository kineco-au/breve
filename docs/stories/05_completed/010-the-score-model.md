# 010 — The score model

**Epic:** B — Core · **Priority:** must · **Size:** L
**Depends on:** 001, 002

## Story

As an implementer of a converter, I want one in-memory model of a score that
every format reads into and writes from, so that each format is written once
against the model rather than once per pair of formats.

## Context

Every conversion goes format → model → format. The model holds what Breve holds
(instruments, staves, bars, voices, events, marks, spans, beat-positioned items)
with written values, not sounding durations (principle 1). It holds exactly
what Breve can express and grows with the spec (decided 2026-11-29): anything
else is dropped on import and reported (story 024), and preserving it is the
application's stored score's job.

## Acceptance criteria

- [x] Types for score, instrument, staff, bar, voice, event (note, chord, rest,
      spacer, whole-bar rest), grace group, tuplet, mark, span and beat item.
- [x] Spans are stored with a start and end event reference, so they can cross
      bars and overlap.
- [x] Key and meter are resolved per bar, so any bar can be read without walking
      from the start.
- [x] Derived timing (each event's onset and sounding length as a rational) is
      available without changing the written values.
- [x] Unit tests build the complete example of section 19 by hand and check its
      derived timing.
- [x] Exact fractions use the library's own `Fraction` type; the core crate has no
      runtime dependencies.
- [x] `docs/model.md` describes the model and how each spec construct maps onto
      it.

## Plan

All in `crates/breve/src/model/`, re-exported as `breve::model`.

### Types

| Module | Holds |
|---|---|
| `fraction` | `Fraction`: `i64` numerator and denominator, always reduced, denominator positive. `Add`, `Sub`, `Mul`, `Div` by an integer, `Ord`, `Display` (`3/8`), `FromStr`. Operators panic on overflow; `checked_*` versions for values that come from input |
| `pitch` | `Step` (`A`–`G`), `Accidental` (`Sharp`, `Flat`, `DoubleSharp`, `DoubleFlat`, `Natural` for a forced `n`), `Pitch { step, accidental: Option<Accidental>, octave: u8 }`. The accidental is kept as written; `semitone()` gives a number for ordering and playback |
| `duration` | `Value` (`Whole` … `Hundred28th`), `Duration { value, dots: u8 }` with `length() -> Fraction` in whole notes |
| `event` | `Event { kind, marks, connector, dynamic, texts, at }`. `EventKind`: `Note(Pitch, Duration)`, `Chord(Vec<Pitch>, Duration)`, `Rest(Duration)`, `Spacer(Duration)`, `BarRest`. Marks are a set in table order; `at` is the event's bar, staff and voice |
| `voice` | `VoiceItem`: `Event(EventId)`, `Tuplet { ratio: (u32, u32), items: Vec<VoiceItem> }`, `Grace(Vec<EventId>)`. `Voice { number: 1..=9, items, dynamics: Vec<(Fraction, Dynamic)> }`, the last being its `dyn:` line |
| `span` | `Span { kind, start: Option<Anchor>, end: Option<Anchor> }`; `Anchor` is `Event(EventId)` or `Beat { bar, offset, scope }`, scope being the score (`tempo:`) or a voice (`dyn:`). A missing end or start is a span open beyond the document's bars, as a fragment can have. `SpanKind` covers slur, hairpins, trill line, ottavas, pedal, and `rit`/`accel` with their `to=` |
| `beat` | Items on `tempo:` and `chords:` lines, each at an offset: `TempoItem` (`Tempo(u32)`, `Text`, `ATempo`, `Fermata`), `ChordItem` (`Symbol(ChordSymbol)` with root, quality, alterations and bass; or quoted `Text`) |
| `score` | `Score { header: Option<Header>, instruments, staves, bars, events, spans }`. `Instrument { short, name: Option<String>, staves }`, `Staff { instrument, part, clef: Option<Clef> }`, `Bar { number, key, meter, len, tempo, chords, voices }`. Name and clef are optional because a fragment's instruments are inferred (story 011). Every type derives `PartialEq`, so a parsed score can be compared with a built one |

### Representation

- **Events live in one arena,** `Score::events: Vec<Event>`, and `EventId` is an
  index into it. Voices and tuplets hold `EventId`s, so a span refers to its ends
  by ID, crossing bars and overlapping freely, and an event's place (`at`) is one
  lookup. IDs are only stable within one `Score` value; stable identity across
  edits is the application's.
- **Staves are a flat list** with `StaffId`; `Score::staff("Pf.R")` resolves a
  label.
- **Every bar stores its key and meter in force,** not only where they change, so
  any bar reads on its own. The printer works out where they changed.
- **Beat positions are stored as offsets in whole notes from the bar's start,**
  not as beats, so the model doesn't depend on the proposed beat definition in
  section 15. The parser and printer convert.
- **Sticky durations are resolved:** every event holds its own duration.
- **A header-less fragment** has `header: None`; its instruments are still
  listed (the parser infers them).
- The model checks only what its types promise (octave 0–9, voice 1–9, a
  positive denominator). Musical checks such as durations adding up are
  story 012's.

### Derived timing

- `Score::timing() -> Timing`, computed in one pass and never stored in the
  events: for each event, its onset from the bar's start and from the score's
  start, and its sounding length, all as `Fraction`s of a whole note.
- Sounding length is the written length times the ratio of every enclosing
  tuplet. A grace note has length zero and the onset of the event it precedes.
- `Bar::length()` is `len` if given, otherwise the meter.
- Ties are not merged: each tied note keeps its own onset and length. Joining
  them is playback's job (story 030).

### Building scores

- `FromStr` for `Pitch`, `Duration`, `Key`, `Meter` and `Fraction`: token-level
  parsing, reused by story 011's parser.
- A `ScoreBuilder` with a fluent API (`instrument`, `bar`, `voice`, `note`,
  `chord`, `tuplet`, `span_open`/`span_close`), used by the tests here and by the
  parser, so both build scores the same way.

### Tests

- `Fraction`: reduction, ordering, arithmetic, overflow detection.
- `Pitch`, `Duration`, `Key`, `Meter`: parse and display every form in sections
  5, 7 and 8; reject the invalid ones.
- Section 19 built with `ScoreBuilder`: bar onsets 0, 1, 2, 3; each event's onset
  and length (e.g. bar 9 `Vn`: `A4/2` at 0 for 1/2, `B4/4` at 1/2, `C#5` at 3/4);
  the crescendo from `D5` in bar 10 to `F#5` in bar 11; the pedal from `A2` to
  `F#2`; the `rit` from bar 10 offset 1/2 to bar 12 offset 0, `to=56`.
- Section 12's tuplets: `3{B4/8 C#5 D5}` sounds 1/12 each; the 5:4 group 1/20
  each; the bar sums to 1.
- Section 13's grace notes: length zero, onset of the next note.
- Section 5's pickup: `bar 0` with `len=1/4` has length 1/4.

### Decisions

- **Scope:** exactly what Breve expresses (decided 2026-11-29).
- **Fractions:** our own type, no dependency (decided 2026-11-29).
- **Arena of events with IDs**, rather than a nested tree with paths: proposed,
  since spans need cheap references across bars. Open to change.
- **No `serde` yet:** proposed. The WebAssembly bindings will need a wire format
  for the model, which is a decision for when they do.

## As built

- `crates/breve/src/model/`, re-exported as `breve::model`: `fraction`, `pitch`,
  `duration`, `signature` (key, meter, clef), `event`, `voice`, `span`, `beat`
  (tempo items, chord symbols), `score`, `timing`, `builder`.
- Closed vocabularies (marks, dynamics, chord qualities and alterations) come
  from one `vocabulary!` macro: an enum, its words in table order as `ALL`,
  `Display` and `FromStr`, so story 012 can list the valid words.
- `FromStr` for `Fraction`, `Pitch`, `Duration`, `Key`, `Meter`, `Clef`,
  `ChordSymbol` and each vocabulary, with a shared `TokenError`. Chord symbols
  read by longest match.
- `ScoreBuilder` checks what the types can't: instrument and staff names,
  voice 1–9, open tuplets and grace groups at a bar or build, only notes and
  chords in a grace group, no `R` in a group, valid anchors, a span closed once.
- `Score` derives `PartialEq`; the section 19 score is built in
  `crates/breve/tests/common/mod.rs` for story 011 to compare against.
- 43 tests in the crate: 32 unit (fractions, pitches, durations, keys, meters,
  clefs, chord symbols, vocabularies, builder rules) and 11 integration
  (section 19's structure, timing, spans and markings; section 12's tuplets and
  nested tuplets; grace notes; a pickup bar; a whole-bar rest; a fragment).
- `docs/model.md`: the model's shape, decisions and how each construct of the
  spec maps onto it.
- No dependencies. Unblocks `011`, `013` and `014`.
