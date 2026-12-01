# 031 — MIDI reads as Breve

**Epic:** D — Open formats · **Priority:** could · **Size:** L
**Depends on:** 013, 014

## Story

As a user with a MIDI file, I want it read into Breve, so that a performance or
a sequenced part can be read and edited as notation.

## Context

MIDI has sounding lengths and no spelling. Rhythm needs quantising and spelling
(story 014); pitch needs spelling from the key signature event or a guessed key.

## Acceptance criteria

- [x] Notes are quantised to a grid the caller sets (1/16 by default, 1/32 or
      finer when asked) and spelled as written values.
- [x] Where a beat fits a triplet grid better, it is written as a `3:2` tuplet;
      the caller can turn this off.
- [x] Velocities become dynamics, written where a voice's level changes.
- [x] Pitches are spelled from the key signature, with accidentals chosen by
      documented rules.
- [x] Overlapping notes in one track are split into voices or chords.
- [x] What could not be expressed is reported (story 024).

## Decisions

- **midly** reads the file, as in story 030. 2026-11-30.
- **Velocity → dynamics** by reversing story 030's table, written only where
  a voice's level changes. 2026-11-30.
- **Quantising** to a plain grid plus triplets, both set by the caller: a
  grid of 1/32 for finer rhythms, triplets off for straight music.
  2026-11-30.

## Plan

### API

```rust
pub fn read(bytes: &[u8], options: &ReadOptions) -> Result<Import, ReadError>;
pub struct ReadOptions { pub grid: Fraction, pub triplets: bool } // 1/16, true
```

`Import` and `Skipped` move from `musicxml` to a shared `breve::import`
module, so both importers return the same report for story 024 to shape.
`ReadError` covers bytes that are not a MIDI file, a type 2 file, and a file
with no notes.

### Reading

- **Tracks:** a type 1 file gives one instrument per track with notes; a type 0
  file is split by channel. A track on channel 10 is drums, which Breve cannot
  write yet (section 20), and is skipped.
- **Names:** the track name, else the General MIDI name of its first program;
  short names are made and kept unique as in story 021. Track 0's name is the
  title.
- **Staves and clefs:** one staff per track, treble or bass by its median
  pitch. A piano (programs 1–8) whose notes reach both sides of middle C is
  split into `R` and `L` at C4, treble and bass.
- **Bars:** time signature events set the meter, 4/4 by default; each change
  starts a bar. Bars run from tick 0, so a pickup reads as a full bar of rest
  first.
- **Notes:** note on and off are paired per channel and pitch, first in first
  out; a velocity of 0 is an off.
- **Quantising:** onsets and ends snap to the grid. With triplets on, each beat
  is also snapped to a third of a beat (and each half beat to a sixth), and the
  triplet grid wins only if it is clearly closer, by a documented margin. A
  note that quantises to nothing gets one grid step. A SMPTE-timed file is
  read as if at 120 bpm.
- **Chords and voices:** notes with the same quantised onset and end on one
  staff are a chord. The rest are given to voices: each note to the
  lowest-numbered voice free at its onset, up to four. A fifth overlapping
  line is cut short to fit, and reported. Gaps are rests; a voice appears only
  in bars where it has notes; a bar with no notes on a staff is `R`.
- **Durations:** split at barlines and tied, then spelled by story 014's
  `spell`; inside a triplet, against the tuplet's own grid.
- **Pitch spelling,** in `docs/midi.md`:
  1. Notes in the key are spelled as the key spells them.
  2. In a minor key, the raised sixth and seventh are spelled on their degree
     (G♯ in A minor, never A♭).
  3. Other chromatic notes follow the line: rising, the sharp of the note
     below; falling, the flat of the note above.
  4. Otherwise sharps in sharp keys and C, flats in flat keys.
  5. In a chord, two notes are never spelled on the same letter.
- **Key:** from key signature events, each change starting at its bar. Without
  one, the key is guessed from the whole file's pitch-class durations with the
  Krumhansl–Schmuckler profiles.
- **Dynamics:** each voice's velocities fall into the bands of story 030's
  table, split halfway between its values. The median band of a voice in a bar
  is its level, and a dynamic is written on the voice's first note of a bar
  where the level differs from the last one written; the first note always
  gets one. Hairpins and accents are not inferred.
- **Tempo:** tempo events go on the `tempo:` line at their quantised beat, in
  whole quarter notes per minute. A change of less than 2 bpm from the tempo in
  force is dropped, so a played performance does not get a tempo on every
  beat.
- **Pedal:** CC64 at 64 or above is down; each down–up pair is a `ped(` span on
  the track's lowest staff.
- **Sounds:** each instrument's first program goes on an `ext midi program`
  line (story 030), so a file read and written back keeps its sounds.
- **Techniques:** a change to program 46 is `<pizz>`, and back to the track's
  program `<arco>`. Other program changes are reported.
- **Lyrics:** lyric meta events at a note's onset become its syllables, a
  trailing `-` joining them, so story 030's output reads back.
- **Reported:** other controllers, pitch bend, aftertouch, sysex, text and
  marker events, drums, and notes cut to fit four voices. The result passes
  `validate`.

### Tests

- **Round trips:** scores in `tests/fixtures/midi/roundtrip/` (straight
  rhythms, triplets, chords, two voices, ties across bars, key and meter
  changes, pedal, lyrics) are written by story 030 and read back to the same
  Breve, apart from the losses `docs/midi.md` lists (marks become lengths and
  velocities).
- **Real files:** sequenced public-domain files from the Mutopia Project,
  plus at least one played performance supplied by the user, each with an
  expected Breve file in `tests/fixtures/midi/read/` blessed by a new
  `midi-read-fixtures` script, the way 021's are.
- **Unit tests:** quantising with and without triplets and at 1/32,
  pitch-spelling rules 1–5, the key guess, voice assignment, the piano split,
  velocity bands and type 0 files.

## As built

2026-11-30. `breve::midi::read`, in `crates/breve/src/midi/read.rs`; the rules
are in [`docs/midi.md`](../../midi.md).

- **Shared report:** `Import` and `Skipped` moved to `breve::import`;
  `breve::musicxml` and `breve::midi` both re-export them.
- **Errors:** `ReadError` is `NotMidi`, `Sequential` (type 2), `Empty`, `Grid`
  (a grid that is not a value from 1/1 to 1/128) and `Invalid`, which names
  the bar.
- **Ends of notes:** played notes end early, so an end snaps forward to the
  next onset, beat or barline when it is close enough (half a grid step, or a
  quarter of the note). A small overlap into the next onset is cut back.
  Rounding to a triplet grid stays inside its beat.
- **Instruments:** neighbouring tracks named "Piano R" and "Piano L" on one
  channel are one instrument, which is how story 030 writes a multi-staff
  instrument. Pedal and lyrics are gathered from all of its tracks. An
  unnamed track takes its program's General MIDI name, its last word as the
  short name.
- **Tests:** `crates/breve/tests/midi_read.rs`. Six Breve files in
  `tests/fixtures/midi/roundtrip/` are written by story 030 and read back
  unchanged. Three public-domain files from the Mutopia Project are in
  `tests/fixtures/midi/read/` with their expected Breve, rewritten by the new
  `midi-read-fixtures` script. Hand-built files cover the grid, triplets on
  and off, type 0, the piano split, dynamics, the key guess, what is reported
  and the errors. Unit tests cover spelling rules 1–5, keys, bands and voices.
- **Played performance:** `burton-aprivito-15.mid`, a live improvisation
  (CC BY 4.0, from Zenodo), reads as a valid score. It led to two changes:
  a pedal goes on the lowest staff that has a note in its stretch, and a voice
  with only rests in a triplet beat writes plain rests. With no tempo map its
  rubato reads as fragmented rhythm; tracking the beat would be a story of its
  own.
