# 119 — Percussion is written on staff places

**Epic:** G — Breve for real scores · **Priority:** should · **Size:** L
**Depends on:** 011, 030

## Story

As someone writing or converting a score with drums or other unpitched
percussion, I want its notes written where they are drawn and played as the
sounds they are, so that a drum part reads, prints and plays like any other
instead of being dropped.

## Context

Breve 0.3 had no unpitched percussion (section 20). The MIDI reader drops
channel 10 and the LilyPond reader `\drummode`. Other formats write either
the place on the staff, looking the sound up elsewhere (MusicXML's
`unpitched` with an `instrument`, MEI's `@loc` with an `instrDef`, ABC's
`%%percmap`), or the sound, looking the place up (LilyPond's `bd sn hh` with
its `drumStyleTable`). Pitched percussion (timpani, marimba) is an ordinary
instrument already.

## Acceptance criteria

- [x] Demo [`percussion`](../../demos/percussion.md): three options, the
      decision recorded.
- [x] The spec: `clef=perc` and `clef=perc1`, places with noteheads (`G5x`,
      `F5d`, `E5t`), the fixed drum-set table, `perc` header lines that add
      sounds, `<B5x=splash>` in a fragment, `!open` and `!ghost` (also on one
      note of a chord), validation, canonical form and grammar (sections 4,
      7, 14, 16, 20, 21 and appendix A). Breve 0.4 in the changelog.
- [x] The model keeps a percussion staff, its added sounds, and each hit's
      place, notehead, `open` and `ghost`; the parser reads them, the printer
      writes them in canonical form, and validation makes section 16's checks.
- [x] The language is 0.4: the printer writes `breve 0.4`, `breve upgrade`
      takes 0.3, and the checked-in files and fixtures are upgraded.
- [x] Pitch operations leave percussion alone: transposing, respelling,
      scaling, quantising, copying and editing keep hits as they are, and a
      copy between a pitched and a percussion staff is refused.
- [x] MEI draws it: `clef.shape="perc"`, `lines`, `@loc`, `@head.shape`, a
      ghost note's brackets, `artic="open"`.
- [x] MIDI plays it: hits on channel 10 at their sound's General MIDI note,
      a ghost note softer.
- [x] MusicXML writes it: `unpitched` with `display-step` and
      `display-octave`, `notehead`, a `score-instrument` and `midi-unpitched`
      per sound, the percussion clef and `staff-lines`.
- [x] Tests for each, a canonical fixture and a render fixture with a drum
      set and a one-line staff.

Reading percussion from MusicXML, MIDI and LilyPond is story 120.

Breve 0.4 must not be released before this story is done: the next release
dates the changelog's newest heading (story 118).

## Decisions

- **2026-12-08, staff places, not sound names.** Option B (LilyPond's sound
  names) keeps a token's meaning fixed but does not read as the staff does;
  places read as the page.
- **2026-12-08, a fixed drum set, sounds only added** (option A of the demo,
  over C, where the header maps every place): a token never changes meaning
  between scores. The usual drum-set places mean the same sound everywhere; a
  score adds sounds at other places, and a fragment states what it adds after
  its clef, so a place without a sound is an error, never the wrong sound. An
  imported score that draws a drum elsewhere is moved to the standard place,
  reported as layout.
- **2026-12-08, details settled with the decision:** a one-line staff is its
  own clef, `perc1`, with nothing fixed, so that a fragment's clef says which
  table applies; the open hi-hat is `G5x!open`, drawn with a circle, as drum
  parts show it; sounds are General MIDI's percussion map, named in words;
  noteheads `x`, `d`, `t`.
- **2026-12-08, a hit is its own kind of event**, `EventKind::Hit`, not a
  `Note` whose pitch is a place: pitch code (transposing, spelling,
  accidentals) cannot reach a drum by mistake, and each format adds one arm.
- **2026-12-08, the readers are story 120**, so that 0.4 can be released
  once Breve reads, prints, draws and plays percussion.
- **2026-12-08, for story 120:** a converted sound with no fixed place keeps
  the source's place and notehead when it is free, otherwise the next free
  place above the staff (`B5`, `C6`, …), in order of first use, reported.

## Plan

1. **Model** (`model/percussion.rs`, re-exported):
   - `Head` (`x`, `d`, `t`); `Place { step, octave, head }`, parsed and
     shown as `G5x`; `Sound`, a `vocabulary!` of the 47 sounds with
     `gm()` (35–81); `DRUM_SET`, the 13 fixed places.
   - `Hit { place, open, ghost }` and `EventKind::Hit { notes: Vec<Hit>,
     duration }`, one or several (a chord). `duration()` and `is_sounding()`
     cover it.
   - `Clef::Perc` and `Clef::Perc1`, with `is_percussion()` and `lines()`.
   - `Staff::added: Vec<(Place, Sound)>`, and `Score::sound(staff, place)`
     looking in `DRUM_SET` (on `perc`) and then `added`.
   - `ScoreBuilder` adds sounds and hits, refusing what section 16 refuses
     where the builder can tell (a fixed place added, a place twice).
2. **Parser:**
   - Header: `perc Staff place=sound …`; `clef=perc` and `clef=perc1`.
   - A note line knows whether its staff is percussion from the header, or
     in a fragment from the clef its first line states. There a note token
     is read as a `Place` and a chord's members may carry `!open` and
     `!ghost`; elsewhere a notehead suffix is an error.
   - `<B5x=splash>` in a fragment, after the clef.
   - Errors name what to write: `Gx5` names `G5x`, an unknown sound lists
     the 47, a place with no sound lists the places that have one.
3. **Validation** (`validate.rs`): section 16's new checks: spans, marks and
   connectors a percussion staff refuses, `sounds=` on one, a clef change to
   or from percussion, `!open` off the hi-hat, markers outside a fragment's
   start. Ties between hits need the same place.
4. **Printer:** `perc` lines after the instruments, places lowest first;
   hits as `G5x`, chord members in staff order with `!open` and `!ghost`
   after them; a fragment's markers after its clef.
5. **Version 0.4:** `language_version()`; `upgrade` takes `breve 0.3`; the
   checked-in `.breve` files upgraded, then `spec-fixtures` and the other
   fixture scripts run and their diffs reviewed.
6. **Everything that matches on events:** `transpose`, `spell`, `scale`,
   `quantise`, `copy`, `edit`, `rebuild`, `beam`, `timeline::pitches` and the
   accidentals pass take the new kind, keeping hits as they are; `copy` and
   `edit` refuse a hit onto a pitched staff and a note onto a percussion one.
7. **MEI** (`mei/mod.rs`): the staff's `clef.shape="perc"` and `lines`;
   `<note loc=…>` from the place (lines counted from `E4` on five lines,
   `B4` on one), `head.shape`, the ghost note's brackets (`head.mod` or
   `enclose`, whichever Verovio draws), `<artic artic="open"/>`. A render
   fixture checked by eye, as in the demo.
8. **MIDI** (`midi/write.rs`): a percussion staff's hits on channel 10, each
   at `Sound::gm()`, no program change; a ghost note at a lower velocity.
   Other instruments already skip channel 10.
9. **MusicXML** (`musicxml/write.rs`): a `score-instrument` and
   `midi-instrument` (channel 10, `midi-unpitched` the GM note + 1) per sound
   a part uses; each hit `unpitched` with its place, `<instrument id>`,
   `<notehead>` (with `parentheses="yes"` for a ghost), `<technical><open/>`;
   the clef `percussion` and `staff-lines` 1 for `perc1`.
10. **Docs:** `docs/musicxml.md`, `docs/midi.md` and the rendering doc gain
    their percussion rows; the README if a script or module is added.

## As built

- **Model** (`model/percussion.rs`): `Head`, `Place`, `Sound` (General
  MIDI's 47, `gm()` and `from_gm()`, `is_foot()`, `rings()`), `DRUM_SET`
  with `drum_set_sound` and `drum_set_place`, `Hit`. `EventKind::Hit { hits,
  duration }`; `Clef::Perc` and `Clef::Perc1`; `Staff::added`,
  `Score::percussion_clef` and `Score::sound`. `ScoreBuilder::add_sound`
  refuses a staff that is not percussion (`NotPercussion`), a fixed place
  (`FixedPlace`) and a place twice (`PlaceTwice`), and sorts a chord's hits
  lowest first.
- **Parser:** a note token takes a notehead suffix only when no letter or
  digit follows (`G5x/8`, not `G5xx`). A fragment's staff is percussion by
  the `<clef=…>` its first voice-1 line states. Errors:
  `PercussionAccidental` (names the place meant), `NoSound` (lists the places
  that sound), `PercussionOnly`, `PercussionMarkOnChord`, `OpenOffHiHat`,
  `SoundNotAtStart`.
- **Validation:** `WrongStaffKind`, `NoSound`, `NotOnPercussion` (glissando,
  portamento, `!tr`, `!turn`, `!mord`, `!arp`, ottavas, `sounds=`, a clef
  change to or from percussion). Ties compare places.
- **Pitch operations:** beaming, quantising, scaling and re-timing take
  hits as notes; transposing and respelling leave them.
- **MEI:** Verovio draws the ghost note's brackets from `head.mod="paren"`
  (not `enclose`). **MusicXML:** helpers in `xml.rs` (`push_opt`,
  `replace_child`, `insert_after`, `insert_before_any`, `prepend_to`) put
  the unpitched note's parts in schema order. **MIDI:** a staff whose
  instrument is all percussion plays on channel 9 without using up a free
  channel; `PerformedStaff::percussion` is new public API for an audio
  renderer.
- **Version 0.4:** the checked-in files moved by their version line only;
  `breve upgrade` takes 0.1, 0.2 and 0.3.
- **Tests:** `crates/breve/tests/percussion.rs` (reading, printing, a
  fragment's sounds, every error, validation, ties, transposing, MEI, MIDI,
  MusicXML), the spec example `section-07-1`, and `percussion.rs`'s unit
  tests. How each format writes it is in [`docs/percussion.md`](../../percussion.md).
- **Bugs found while building:** drum eighths were not beamed (`beam.rs`
  matched notes and chords only); an edit rebuilt the header without the
  sounds a `perc` line adds, so replacing a bar of a drum part failed.
