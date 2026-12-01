# 030 — Breve writes MIDI

**Epic:** D — Open formats · **Priority:** should · **Size:** M
**Depends on:** 011

## Story

As a composer, I want a Breve score exported to a Standard MIDI File, so that I
can hear it and use it in a DAW.

## Context

Principle 6: every named marking prints and plays. MIDI export is where that is
tested: dynamics, hairpins, tempo changes, fermatas, articulations, ties, trills
and pedal all affect what is played.

## Acceptance criteria

- [x] Writes a type 1 SMF with one track per staff and the tempo map on its own
      track.
- [x] Dynamics map to velocity, hairpins interpolate it, and `rit(`/`accel(`
      interpolate tempo towards `to=`.
- [x] Articulations change note length (staccato, tenuto) or velocity (accent,
      marcato) by documented amounts.
- [x] Ties sound as one note; grace notes take time from the note they decorate;
      `ped(` writes CC64.
- [x] Repeats and jumps play in the order `Score::play_order()` gives.
- [x] Each instrument plays the General MIDI program the score's
      `ext midi program` line gives it, else one the caller gives, else one a
      documented name table picks, piano when nothing matches.
- [x] `ext` lines (spec): a namespace a reader knows is checked; one it does
      not is kept unchanged through a read and a print.

## Decisions

- **midly** (pure Rust, no dependencies) writes the file, with default
  features off so that it builds for wasm without rayon. 2026-11-30.
- **Sounds** are saved in the score as an extension line, `ext midi program
  Vn=41 Pf=1`: option F of the
  [Score settings proposal](../../proposals/score-settings.md), over a package
  file or a sidecar. The viewer's Sounds menu edits that line (story 084).
  2026-11-30.
- **A performance, not only the markings** (2026-12-01): the output sounded
  mechanical. Two additions were chosen, phrasing and expression
  controllers, over beat weight, voicing, room and humanising. They are on
  by default; `MidiOptions::literal` (`--literal` on the command line)
  writes the markings alone, as before, for round trips and anyone who
  wants plain notes. Not built here: moved to story 089 when this story
  closed.

## Plan

### Extensions

- Spec: a new subsection of section 4. `ext`, a namespace and a key (lowercase
  words), then words, quoted text or `name=value` pairs, in the header after
  the `group` lines. A namespace and key appear once. A reader that knows a
  namespace checks its lines; one that does not keeps them unchanged. Grammar,
  canonical form (in the order written, after `subgroup` lines) and the
  CHANGELOG.
- Model: `Header::extensions: Vec<Extension>`, with `Extension { namespace,
  key, args }`.
- Parser and printer carry every extension. The parser checks the `midi`
  namespace: its only key is `program`, each name an instrument, each value
  1–128.

### API

```rust
pub fn write(score: &Score, options: &MidiOptions) -> Vec<u8>;
pub struct MidiOptions { pub programs: BTreeMap<String, u8> } // instrument short name → GM program, 1–128
pub fn default_program(instrument: &Instrument) -> u8;
pub fn program_for(score: &Score, options: &MidiOptions, instrument: usize) -> u8;
```

`program_for(score, instrument)` gives what plays: the `ext midi program`
entry, else `MidiOptions::programs`, else `default_program`, which is public so
the viewer's menu can show the default. A range of bars (story 078) is exported
from the whole score, so that its extensions apply.

### File

- Type 1, 480 ticks per quarter. Track 0 holds the title, tempo map, time and
  key signatures, and a marker for each rehearsal mark and `label=`.
- One track per staff, named after the instrument (and staff: "Piano R").
  One channel per instrument, so a piano's staves share one, skipping channel
  10. Past 15 instruments, instruments with the same program share a channel.
- Pitches are concert pitch already, and notes under an ottava are written at
  sounding pitch, so neither changes anything.
- Lyrics are lyric meta events on their staff's track. Chord symbols and quoted
  text never play.

### Time

- Bars are laid end to end in `play_order()`. `play_order` becomes public.
- `tempo=` sets quarter notes per minute; 120 until the first. `rit(`/`accel(`
  write a tempo event on every beat, linear to `to=`, or to 75% and 125% of the
  tempo without it; the reached tempo holds until `tempo=` or `a-tempo`.
- A fermata, on a note or on the `tempo:` line, halves the tempo for the length
  of the event it falls on. A caesura adds a quarter note's rest; a breath
  shortens the note before it by a quarter of its length, no more than an
  eighth.

### Notes

| Marking | Plays as |
|---|---|
| Dynamics | Velocity: pppp 16, ppp 24, pp 36, p 48, mp 64, mf 80, f 96, ff 112, fff 120, ffff 127; mf before the first |
| `fp` | f on its note, p after |
| `sf`, `sfz`, `fz`, `rfz` | ff on that note only |
| `cresc(`, `dim(` | Velocity moves linearly to the next dynamic after the close, or one step without one |
| Default length | 90% of the written length; 100% under a slur or `ten` |
| `!stacc`, `!stacciss` | 50%, 25% |
| `!acc`, `!marc` | +16 and +24 velocity; `marc` also 75% length |
| Ties | One note, the lengths added |
| Grace notes | Take their time from the start of the note they decorate: slashed 1/32 each, unslashed half the note (a third if dotted), shared between the group |
| `!tr`, `tr(` | 32nds alternating with the diatonic note above, in the key, from the main note |
| `!turn` | Above, main, below, main, in four equal parts |
| `!mord` | Main, below, main as 32nds, then the main note |
| `!arp` | Notes start 30 ms apart from the bottom |
| `~port` | The note is held into the next |
| `~gliss` | Plain notes |
| `ped(` … `ped)` | CC64 127 then 0 |
| `<pizz>` / `<arco>` | Program 46 (pizzicato strings), then back |
| `<mute=on>` | Program 60 (muted trumpet) for a trumpet; no change elsewhere |

These amounts are documented in `docs/midi.md` and are a starting point to
tune by ear.

### Name table

A case-insensitive match of the instrument's name, then its short name, against
words: "violin" 41, "viola" 42, "cello" 43, "bass"/"contrabass" 44, "flute" 74,
"piccolo" 73, "oboe" 69, "clarinet" 72, "bassoon" 71, "horn" 61, "trumpet" 57,
"trombone" 58, "tuba" 59, "harp" 47, "organ" 20, "guitar" 25, "voice",
"soprano", "alto", "tenor", "baritone" 53, and so on for the GM melodic set;
piano 1 otherwise. Program numbers in these docs and in `MidiOptions` are
General MIDI's 1–128, written to the file as 0–127.

### Tests

- Every spec example writes a file midly reads back.
- The written file is decoded to a readable text dump (one line per event),
  compared with golden files in `tests/fixtures/midi/written/`, blessed by a new
  `midi-fixtures` script, the way the MEI and MusicXML goldens are.
- Unit tests decode events for each row of the table above, rit/accel, repeats
  and jumps, programs and channels.
- The user listens to the spec's complete example in a DAW before the story
  closes.

## As built

2026-11-30. `breve::midi::write`, in `crates/breve/src/midi/`; the mapping is
in [`docs/midi.md`](../../midi.md).

- **Extensions:** `SPEC.md` section 4 has an Extensions subsection, principle 5
  a sentence on keeping unknown extensions, appendix A `ExtLine`, section 21
  the canonical order, and the CHANGELOG an entry. The model has
  `Header::extensions` (`Extension`, `ExtArg`, `ExtValue`), plus `Header::new`
  and `Header::extension`. The parser checks `ext midi program` (instrument
  names, programs 1–128, each instrument once) and a namespace and key given
  twice; the printer writes every extension. No demo: an extension line has no
  visible effect.
- **API:** `write(&Score, &MidiOptions)`, `program_for`, `score_programs`,
  `program_extension`, and `default_program(name, short)`, which takes names
  rather than an `Instrument` so that the reader can use it. `GM_NAMES` lists
  the 128 programs.
- **Tempo:** the curve of `tempo=`, `a-tempo` and rit./accel. ramps is built
  first, then fermatas halve it for their length, so a fermata inside a rit.
  halves the slowing tempo. Repeated tempo events at one tick are merged.
- **Caesura** moves everything after it a quarter note later, in every track.
- **Pedal** releases at the end of the note `ped)` closes on.
- **Model additions:** `Step::ALL`, `Fraction::to_f64`.
- **Tests:** `crates/breve/tests/midi.rs`, with golden dumps of every spec
  example and render fixture in `tests/fixtures/midi/written/`. The new
  `midi-fixtures` script rewrites them, with a `.mid` of each to listen to.
  Unit tests cover the sound table, key signatures, time signatures and
  channels.
- **After listening** (2026-11-30): the user found the trill too slow and the
  glissando inaudible. Trill and mordent notes are now a fixed length
  whatever the tempo, chosen over 64ths: first 70 ms, then 100 ms, because a
  sampled violin's notes ring on for about 250 ms and blurred a faster trill
  into a chord. `~gliss` was first a pitch-bend slide, which
  sounded like a synth on the General MIDI violin even when made late and
  curved, so it is now a chromatic run into the next note, the user's
  choice. At 40 ms a note a long run smeared back into a slide, so the run has
  at most five notes, spread evenly over a wider interval, each 70 ms, in at
  most half the note.
- **Audio check:** the dev image has FluidSynth, the MuseScore General
  SoundFont (FluidR3 first; its violin blurred short notes) and SoX, and the `midi-audio` script renders each written fixture to a WAV and a
  spectrogram in `out/` (not committed), so a change can be checked by eye and
  ear. The spectrogram of the complete example shows the run, the trills and the
  fermata.
- **Note lengths:** the user found the strings mechanical. Bowed strings,
  voices, brass and winds now play notes full length by default, so they
  join; keyboards and plucked instruments, and strings under `<pizz>`, keep
  90%. Articulations shorten both alike.

- **Trills** (2026-12-01): a trill note was a fixed 100 ms, and the user
  found it mechanical.
  - **Chosen:** a trill speeds up through its first beat, from about 3 notes
    to the beat to 32nd notes. The first beat holds an even number of notes,
    so the main note returns on the next beat. From the second beat it plays
    32nd notes, in time with the beat.
  - **Tried on the way:** beat-locked trills at about 100 ms, 80 ms and
    16 to the beat; a fixed 55 ms; a speed-up through the whole trill; a
    ±15% drift. Several of these were heard from a stale cached file in
    Apple's Music player, so some verdicts may have been on older renders.
  - **The mordent** uses 50 ms notes.
- **Sound:** the SoundFont was what sounded synthetic, not the MIDI. Story
  088 plays scores with recorded instruments (VSCO 2 CE and sfizz).

## Closed

2026-12-01. The user listened to the renders with the trill as it now
stands and closed the story.
- **Trills:** chosen as described under As built.
- **The upper note:** played lighter (version 10).
- **Sound:** the synthetic sound is the SoundFont's, not the MIDI's, and is
  story 088.
- **Performed MIDI** (phrasing and expression controllers) is story 089.
- **`midi-audio`** now takes `SOUNDFONT`, `IN` and `OUT`, to render with
  another font or from another folder.
