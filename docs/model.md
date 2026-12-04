# The score model

Every conversion goes format → model → format. The model, `breve::model`, holds
exactly what Breve can express (story 010) and grows with the spec. Anything a
format holds beyond that is dropped on import and reported (story 024);
preserving it is the job of the program that keeps the score.

The model stores **written values**, as Breve does (principle 1). Sounding
lengths and onsets are derived on demand by `Score::timing()`.

## Shape

```
Score
 ├─ header: Option<Header>           none for a fragment
 ├─ instruments: [Instrument]        short name, name, abbr, its staves
 ├─ staves: [Staff]                  flat, in score order; StaffId indexes it
 ├─ bars: [Bar]
 │   ├─ number, key, meter, len      key and meter as in force, on every bar
 │   ├─ tempo: [(offset, TempoItem)]
 │   ├─ chords: [(offset, ChordItem)]
 │   └─ voices: [Voice]              staff, number 1–9, items, dyn: line
 │        └─ items: [VoiceItem]      Event(EventId) | Tuplet | Grace([EventId])
 ├─ events: [Event]                  one arena; EventId indexes it
 └─ spans: [Span]                    a start anchor, and an end unless it runs past the document
```

### Decisions

- **One arena of events.** Voices, tuplets and grace groups hold `EventId`s,
  and spans refer to their ends by ID, so they cross bars and overlap freely.
  An event knows its bar, staff and voice (`Event::at`). IDs are only stable
  within one `Score` value; identity across edits belongs to the application.
- **Every bar stores the key and meter in force,** so any bar reads on its own.
  The printer (story 013) works out where they change.
- **Positions are offsets in whole notes** from the start of the bar, not beats.
  The model doesn't depend on section 15's proposed beat definition; the parser
  and printer convert.
- **Sticky durations are resolved.** Every event holds its own written duration.
- **Exact fractions** are the library's own `Fraction`: `i64` parts, always
  reduced. The core crate has no dependencies.
- **Types check only what they promise:** octave 0–9, voice 1–9, up to two dots,
  a key's accidental a sharp or flat. Musical checks, such as durations adding
  up to the bar, are story 012's.
- **Built through `ScoreBuilder`,** in document order, which keeps every ID and
  anchor valid. The parser (story 011) and the tests use it the same way, so a
  parsed score compares equal to one built by hand.
- **One form for one text** (story 013), so that printing then parsing gives
  the same model back. The builder keeps marks in table order, a chord's pitches
  in ascending order, and each bar's `tempo:` and `chords:` items and each
  voice's `dyn:` items in canonical order: by offset, then by kind (`tempo=`,
  text, `a-tempo`, `!ferm`; symbols before text). Equal keys keep the order
  they were added in.

## From the spec to the model

| Spec | Model |
|---|---|
| Header (section 4) | `Header { version, title, composer, extensions }`; `None` in a fragment. `extensions` holds the `ext` lines in the order written, as `Extension { namespace, key, args }`, known or not |
| `sounds=-M2` | `Instrument::sounds: Option<Interval>`; `Interval` has `steps()`, `semitones()`, `inverted()`; `Pitch::transpose` and `Key::transpose` move by it, re-spelling keys past seven sharps or flats; `breve::transpose` moves a score ([`transpose.md`](transpose.md)). Events stay at concert pitch |
| `group Fl Ob`, `subgroup Vn1 Vn2` | `Score::groups`: `Group { level, instruments: Range<usize> }`, groups then subgroups in score order |
| `instrument Vn name="Violin" abbr="Vln." clef=treble` | `Instrument { short: "Vn", name: Some("Violin"), abbr: Some("Vln.") }` and one `Staff { part: None, clef: Some(Treble) }`; `ScoreBuilder::abbr` sets the abbreviation |
| `staves=R,L clef=treble,bass` | One `Staff` per entry, `part: Some("R")` and `Some("L")` |
| An instrument inferred in a fragment | `name: None`, and its staves `clef: None`; a fragment's clefs are changes opening each staff's first line |
| `bar 9 key=D meter=4/4` | `Bar { number: 9, key, meter, len: None }` |
| `len=1/4` (section 5) | `Bar::len = Some(1/4)`; `Bar::length()` uses it over the meter |
| `repeat=`, `repeats=`, `passes=`, `barline=`, `label=`, `exit=`, `goto=`, `then=`, `retake=`, `rehearsal=` (section 5) | `Bar::form: BarForm { repeat_start, repeat_end: Option<plays>, passes, barline, label, exit, jump: Option<Jump { target, then, retake }>, rehearsal }`, set with `ScoreBuilder::form`. `Score::play_order()` gives the bar indexes in the order they sound (`model/form.rs`): repeats with their endings, jumps taken once on their last pass, repeats after a jump played once (straight to the last ending) unless `retake`; a fragment, or a form that does not check, plays straight through |
| `Staff:`, `Staff vN:` (section 6) | `Voice { staff, number }` |
| A pitch (section 7) | `Pitch { step, accidental, octave }`; the accidental as written, `n` as `Natural` |
| A duration (section 8) | `Duration { value, dots }`; `length()` in whole notes |
| `r`, `s`, `R` (section 9) | `EventKind::Rest`, `Spacer`, `BarRest` |
| `[C4 E4 G4]/2` (section 10) | `EventKind::Chord { pitches, duration }` |
| `~`, `~gliss`, `~port` (section 11) | `Event::connector` |
| A fragment's leading `~F#5` | `Event::tied_in`; only on a voice's first note or chord |
| `3:2{…}`, `3{…}` (section 12) | `VoiceItem::Tuplet { actual: 3, normal: 2 }` |
| `C5/2!trem16` (section 14) | `Mark::Trem16` on the event; `Event::tremolo()` gives `Tremolo::Measured(Value::Sixteenth)` |
| `trem16{G4/2 B4/2}` (section 14) | `VoiceItem::Tuplet { actual: 2, normal: 1, tremolo: Some(..) }`: timed as a 2:1 tuplet, as MusicXML times it |
| `{C#5/8}`, `{/C#5/8}` (section 13) | `VoiceItem::Grace(GraceGroup { events, slashed })` before the event it decorates |
| `<clef=tenor>` (section 14) | `VoiceItem::Marker(Marker::Clef(Tenor))` between events; takes no time. The parser drops a change that repeats the clef in force |
| `<pizz>`, `<arco>`, `<mute=on>`, `<breath>`, `<caesura>`, `<staff=Pf.L>` | `Marker::Technique`, `Mute`, `Breath`, `Caesura`, `Staff(StaffId)`; techniques and mutes repeating what is in force are dropped |
| Dynamics and text before a note (section 14) | `Event::dynamic`, `Event::texts` |
| `Sop lyrics 2: Twin- kle _` (section 6) | `Event::lyrics: Vec<(verse, Lyric)>`, `Lyric::Syllable { text, joined }` or `Lyric::Hold`; `Score::syllable_events` and `ScoreBuilder::syllable_events` give the notes of a bar's voice that take one |
| `^"solo"`, `_"…"` | `Text { placement: Some(Above) }`, `Some(Below)` |
| `!stacc` and other marks | `Event::marks`, a set in table order |
| `(`…`)`, `cresc(`…`cresc)` and other spans | `Span { kind, start: Anchor::Event, end: Anchor::Event }` |
| `tempo:` line items (section 15) | `Bar::tempo`: `Tempo(72)`, `Text`, `ATempo`, `Fermata` |
| `rit( to=56` … `rit)` | `Span { kind: Rit { to: Some(56) } }` with `Anchor::Beat { scope: Score }` ends |
| `chords:` line | `Bar::chords`: `ChordItem::Symbol(ChordSymbol)` or quoted `Text` |
| `Staff dyn:` line | `Voice::dynamics`; its hairpins are spans with `Anchor::Beat { scope: Voice }` ends |
| A fragment's `...cresc(` (section 14) | `start: Anchor::Before(SpanLine::Notes { staff, voice })`; `Dyn` or `Tempo` on those lines |
| A span open past the end of the document | `end: None` |

## Timing

`Score::timing()` walks every voice once and returns, for each event:

- `onset`, from the start of its bar, and `score_onset`, from the start of the
  first bar;
- `length`: the written length times the factor (`normal / actual`) of every
  enclosing tuplet, so tuplets nest by multiplying.

A grace note has length zero and the onset of the event it precedes. `R` lasts
its bar's length. Tied notes keep their own onsets and lengths; joining them is
playback's job (story 030).

## Movements

`movement` lines (story 067) become `Score::movements()`: `Movement { number,
title, bars }`, each a range over the one flat list of bars, so bar indexes,
timing and everything keyed by them are unchanged. A score without
`movement` lines has none; `movement_ranges()` then gives the whole score as
one. `bar_at(movement, number)` finds a bar, `starts_movement(index)` marks a
movement's first bar (a pickup may start any), and `play_order()` plays each
movement's repeats and jumps within it, then the next. `BarRange` parses
`9-12` and `2:9-12`.
