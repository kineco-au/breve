# 091 — Tremolos

**Epic:** G — Breve for real scores · **Priority:** should · **Size:** M
**Depends on:** 011, 030

## Story

As a composer or arranger, I want to write tremolos, a note or chord repeated
and two notes or chords alternating, so that string and piano writing reads,
draws and plays as written.

## Context

The library (story 090) has hundreds of tremolos: 243 in Debussy's quartet
alone. Until now they were read as plain notes, drawn without strokes and
played held.

The syntax was chosen from the [`tremolo`](../../demos/tremolo.md) demo on
2026-12-01, option A:
- **Repeated:** a mark with the value, `C5/2!trem16`. `!trem8` and
  `!trem32` work the same way, and `!trem` alone is unmeasured.
- **Alternating:** a group, `trem16{G4/2 B4/2}`. Each note is written at the
  value it shows, and the group lasts as long as one of them, like `3{…}`.
  Notes and chords may alternate.

## Acceptance criteria

- [x] `spec/SPEC.md` describes both kinds, with examples and their
      validation rules, and `spec/CHANGELOG.md` lists them.
- [x] Breve parses, validates and prints both in canonical form.
- [x] MEI draws them: `bTrem` and `fTrem`, so Verovio shows the strokes and
      beams.
- [x] MusicXML reads and writes them (`<tremolo>` single, start/stop and
      unmeasured).
- [x] MIDI and audio play them: a measured tremolo as notes of its value, an
      unmeasured one as fast repeated notes.
- [x] The library is regenerated, and its tremolos are kept.

## As built

2026-12-01.

- **Model:**
  - **Repeated:** marks `Trem`, `Trem8`, `Trem16`, `Trem32`, with
    `Mark::tremolo()` and `Event::tremolo()`.
  - **Alternating:** a `Tuplet` with `tremolo: Some(Tremolo)`, always 2:1,
    which is how MusicXML times it too. Timing, beaming and editing treat it
    as any tuplet, with no new code.
  - `Tremolo` is `Measured(Value)` (eighth to thirty-second) or
    `Unmeasured`.
- **Parser and printer:**
  - `trem`, `trem8`, `trem16` and `trem32` are words before `{`, and the
    group's content is a note sequence, as in a tuplet.
  - The builder rejects a group that does not hold two notes or chords of
    one written length (`BuildError::NotTremolo`).
  - Canonical form drops repeated durations as anywhere else:
    `trem16{G4/2 B4}`.
- **Validation:**
  - `TremoloNotOnNote`: a tremolo mark on a rest or grace note, or two on
    one event.
  - `TremoloTooSlow`: a measured value that does not fit the written length
    a whole number of times, at least twice.
- **MEI:** `bTrem` and `fTrem` with `unitdur`. Unmeasured is `unitdur="32"
  form="unmeas"`. An alternating group is never drawn with a tuplet bracket.
  Checked by eye on Debussy's quartet, bars 675–686.
- **MusicXML:** `<tremolo>` `single` (strokes on top of the note's own
  flags), `unmeasured`, and `start`/`stop` with 2:1 time modification, read
  and written. A chord's tremolo is taken from any of its notes. Seven files
  of the LilyPond suite now keep theirs (21g, 23e, 32a, 33a, 33j, 34a, 34b).
- **MIDI and audio:**
  - a measured tremolo plays notes of its value, each held for nine tenths
    of its step;
  - an unmeasured one plays about fifteen notes a second;
  - a group alternates its two notes or chords over its whole length, from
    the first event.
- **Library:** regenerated. It holds 914 repeated tremolos and 193 groups,
  in Beethoven's, Debussy's, Dvořák's and Schubert's quartets, and none is
  left in the skipped lists.
- **Tests:**
  - `crates/breve/tests/tremolo.rs`: parse and print, timing, group and
    validation rules, MEI, MusicXML both ways, and playback;
  - the library tests draw and play the regenerated pieces;
  - random scores leave tremolo marks out, since they have rules of their
    own.
- **Scripts:** `test-lib` runs the library's tests alone.

### Follow-up, not built

- **VSCO's bowed-tremolo recordings** (`SViolinTrem` and the ensemble
  ones) could play unmeasured string tremolos in place of repeated
  sustained notes. They are not in the sample manifest, so using them needs
  a manifest change and a re-lock.
