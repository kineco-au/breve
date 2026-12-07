# 120 — Percussion reads as Breve

**Epic:** G — Breve for real scores · **Priority:** should · **Size:** M
**Depends on:** 119

## Story

As someone converting a score with a drum part, I want its percussion read
as Breve's, so that MusicXML, MIDI and LilyPond drum parts are kept instead
of dropped.

## Context

Story 119 adds percussion to the language and writes it. The readers still
pass it over: MusicXML's `unpitched` notes, MIDI's channel 10 and
LilyPond's `\drummode` are reported as skipped. MEI's percussion is read
with the MEI reader, story 033.

## Acceptance criteria

- [x] MusicXML: a part whose notes are `unpitched`, or whose clef is
      `percussion`, is a percussion staff (`perc1` with one staff line). Each
      note's sound is its instrument's `midi-unpitched`, or failing that its
      instrument's name; its place is its `display-step` and
      `display-octave`, its notehead `notehead`, a bracketed notehead a ghost
      note, `<open/>` an open hi-hat.
- [x] MIDI: channel 10 is one drum-set staff, each note number a sound;
      hands in voice 1 and feet (bass drums, pedal hi-hat) in voice 2. A hit
      lasts until the next in its voice, at most a beat, a rest filling the
      rest; a note held past a beat in the file (a gong, a cymbal left to
      ring) keeps its held length, up to the next hit.
- [x] LilyPond: `\drummode`, `\drums`, `DrumStaff`, `DrumVoice` and
      `RhythmicStaff` read, each drum name its sound (`bd`, `sn`, `hh`, `hho`,
      `cymc`, `tomh` …); a `RhythmicStaff` is `perc1`, its sound from
      `midiInstrument` or its instrument's name.
- [x] Placing (decided 2026-12-08 in story 119): a sound with a fixed place
      is drawn there whatever the source does; another sound keeps the
      source's place and notehead when it is free, otherwise the next free
      place above the staff (`B5`, `C6`, …), in order of first use. A sound
      moved from its source's place is reported as layout.
- [x] The timeline (`timeline.rs`) carries hits, so the MusicXML and
      LilyPond readers share the work.
- [x] A part with one sound is a one-line `perc1` staff, every note at `B4`,
      the source's places reported as layout.
- [x] A sound is told from MIDI (`midi-unpitched`, the note number), then
      the instrument's or part's name (a table of names and abbreviations in
      English, Italian, German and French: "Snare", "Cymbals", "Piatti",
      "Becken", "Triangle", "B.D." …), then, on a five-line staff, a fixed
      drum-set place. A note none of these tells is a rest, reported.
- [x] The library gains percussion (story 115's layout): see the plan.
- [x] Fixtures for each reader; the import docs updated.

## Decisions

- **2026-12-08, in story 119:** a sound with no fixed place keeps the
  source's place when free, otherwise the next free place above the staff.
- **2026-12-08, a part with one sound is `perc1`**, as orchestral parts
  draw a single instrument; its five-line places are not kept.
- **2026-12-08, an unknown sound:** a fixed drum-set place on a five-line
  staff tells it; otherwise the note is a rest, reported.
- **2026-12-08, MIDI lengths:** to the next hit, at most a beat, except
  that a note held longer in the file keeps its length, since some
  instruments ring (gongs, cymbals).
- **2026-12-08, while building: the Hall march is its drum part.** Its band
  score writes the wind parts with `\changePitch`, which the LilyPond reader
  cannot expand; Mutopia's drum part file reads whole.

## Plan

1. **Shared:** `percussion::sound_named(name)`, the name table, and
   `percussion::place_for(staff, sound, source_place)`, the placing rule,
   used by every reader. Unit tests for both.
2. **Timeline** (`timeline.rs`): `NoteIn` gains `hit: Option<HitIn>` (sound,
   source place, notehead, ghost, open); `PartIn` a percussion flag and line
   count. Stage 2 groups a part's hits into `EventKind::Hit` chords, places
   each sound once per staff, chooses `perc` or `perc1`, and fills
   `Staff::added`.
3. **MusicXML** (`musicxml/read.rs`): `score-instrument` and
   `midi-unpitched` per part; `unpitched`, `<instrument id>`, `notehead`
   (and `parentheses`), `<open/>`, the `percussion` clef and `staff-lines`
   into the timeline. 73a reads with its cymbals and triangle.
4. **LilyPond** (`lilypond/parse.rs`, `eval.rs`): drum mode parsed as music
   (its names read as drum notes, durations as elsewhere), the drum contexts
   evaluated as staves into the timeline.
5. **MIDI** (`midi/read.rs`): channel 10 kept as a source, split into hands
   and feet, lengths by the rule above, written as hits.
6. **Library and fixtures:**
   - From Mutopia, read by the LilyPond reader and kept as library pieces:
     - Arbeau, *Belle qui tiens ma vie* (public domain): voices with a
       tambour on a `RhythmicStaff`, a `perc1` staff;
     - Hall, *The Tenth Regiment March* (public domain): band score with a
       `DrumStaff` of snare, bass drum and cymbals;
     - Tchaikovsky, *Danse napolitaine* from *Swan Lake* (public domain): a
       tambourine on a `RhythmicStaff`;
     - Szervác, *Tritto* (GPLv3 or CC BY-SA 3.0, credited as the Brahms is):
       a drum set in `\drummode`, hi-hat triplets.
     - Dvořák's Symphony 9 (triangle, cymbals) is a candidate once the
       library takes multi-file symphonies (story 116).
   - MusicXML: the test suite's 73a, already a fixture.
   - MIDI: a few grooves from Magenta's Groove MIDI Dataset (CC BY 4.0,
     credited), real drummers' playing, for the voice split and lengths.
   - Each as a fixture beside its kind (`tests/fixtures/lilypond`,
     `musicxml/read`, `midi/read`), and the Mutopia sample's percussion
     refusals rechecked.
7. **Docs:** `docs/musicxml.md`, `docs/midi.md` and `docs/lilypond.md`
   move percussion from skipped to read; `library/README.md` lists and
   credits the new pieces.

## As built

- **Shared** (`src/percussion.rs`): `sound_named` (the name table, timpani
  excluded), `HitIn`, `kit` (the placing rule, as `Kit`: clef, each
  sound's place, the sounds added, those moved) and `Kit::hit`. A placed
  cymbal with no source notehead takes an x.
- **Timeline:** `NoteIn::hit` and `drawn`, `PartIn::sounds`,
  `Timeline::percussion` and `staff_lines`. `place_percussion` runs first
  in stage 2: it tells each staff's sounds (instrument, then the part's
  name, then a drum-set place on five lines), places them, and sets the
  staff's clef. A staff is percussion only from its start: a percussion clef
  later in a part is reported (`percussion clef after the start`), and
  unpitched notes on a pitched staff are rests, reported.
- **MusicXML:** `score-instrument` sounds from `midi-unpitched`, else the
  instrument's name; `display-step` and `display-octave` inside `unpitched`
  are read, not counted as layout; `staff-details` is still reported on a
  pitched staff.
- **LilyPond:** `\drummode`/`\drums` parse as music in a drum mode
  (`EventKind::Drums`, names in `pitch::drum_name`); `DrumStaff`,
  `DrumVoice`, `RhythmicStaff` and `\clef percussion`. Two fixes found on
  the Mutopia pieces: music after `\new DrumStaff \with{…} s4` goes on in
  that staff rather than a new one (*Tritto*), and a part file's `\header {
  instrument = … }` names its part ahead of `mutopiainstrument` (Hall).
- **MIDI:** channel 10 is kept (`drum note with no General MIDI sound`
  replaces `drums` in reports, and a file of drums alone now reads);
  `drum_voices` splits hands from feet and applies the length rule; the
  remainder of a split hit is rest, never a tie. **Bug found while
  building:** the key was guessed from drum note numbers; drums no longer
  count.
- **Library:** `arbeau-belle-qui-tiens` (a one-line snare, told from
  "Tambour"), `tchaikovsky-danse-napolitaine` (a one-line tambourine),
  `hall-tenth-regiment-drums` (snare tremolos over bass drum) and
  `szervac-tritto` (a one-line hi-hat in two movements), each also a
  LilyPond reader fixture. The existing library and reader fixtures changed
  only by their version line, apart from the suite files with percussion:
  `73a` now reads its cymbals and triangle, `41c` its percussion note.
- **Fixtures:** `tests/fixtures/midi/read/gmd-{rock-92,jazz-180,country-fill-114}`
  from the Groove MIDI Dataset (CC BY 4.0); `tests/fixtures/midi/roundtrip/drums.breve`;
  MIDI tests for the voice split and lengths.
- **Docs:** [`docs/percussion.md`](../../percussion.md), linked from the
  MusicXML, MIDI and LilyPond docs; `library/README.md` credits the pieces,
  *Tritto*'s Breve shared under CC BY-SA 3.0.
