# MIDI

`breve::midi` writes a Standard MIDI File (story 030) and reads one back (story
031). The writer is `midi/write.rs`, the reader `midi/read.rs`, the General MIDI
names and the name table `midi/sounds.rs`; both use `midly`.

```rust
pub fn write(score: &Score, options: &MidiOptions) -> Vec<u8>;
pub fn read(bytes: &[u8], options: &ReadOptions) -> Result<Import, ReadError>;
pub fn program_for(score: &Score, options: &MidiOptions, instrument: usize) -> u8;
pub fn default_program(name: Option<&str>, short: &str) -> u8;
```

Programs are General MIDI's 1–128 everywhere in Breve, and 0–127 in the file.

## Sounds: `ext midi program`

What each instrument plays is a header extension (`SPEC.md` section 4):

```breve
ext midi program Vn=41 Pf=1
```

Its only key is `program`. Each value is an instrument's short name and a
program from 1 to 128; an instrument may appear once. The parser checks these.
An instrument plays, in order of preference:

1. its entry on the `ext midi program` line;
2. its entry in `MidiOptions::programs`, given by the caller;
3. the program its name suggests: `default_program` matches words of the full
   name (two-word names such as "English Horn" and "Alto Saxophone" first),
   then the short name as an abbreviation (`Vn`, `Vc2`, `Hn`), then the short
   name's words. A singer's name ("Soprano", "Choir") is Choir Aahs (53); a
   lone "Bass" is a voice when the score has other singers, else Contrabass;
4. Acoustic Grand Piano (1).

A program that lets its user choose the sounds edits the `ext` line, so the
choice is kept with the score.

## Writing

`midi::perform` gives what `write` plays before it is a file: each staff's
notes, with how each is played and a trill's lighter notes marked, for an
audio renderer to play. `write` is that
performance written out, byte for byte as before.

| Breve | MIDI |
|---|---|
| File | Type 1, 480 ticks per quarter |
| Track 0 | The title as its name; tempo, time and key signatures; a marker for each rehearsal mark and `label=` |
| A staff | A track, named after the instrument, and the staff when there are several ("Piano R"); its program at tick 0 |
| Instrument | One channel, skipping channel 10, which a percussion instrument takes ([percussion](percussion.md)). Past 15 instruments, one with the same program shares its channel, else they wrap |
| Bars | In `Score::play_order()`: repeats, endings and jumps are played out, each movement after the last |
| Movements | A marker with each movement's title; time and key signatures restated at each |
| `len=` bars | Their own time signature (1/4 for a quarter-note pickup), then the meter again |
| Pitch | Concert pitch, as written; ottavas are written at sounding pitch already |
| Lyrics | Verse 1, as lyric events at each syllable's note; a joined syllable ends in `-` |
| Chord symbols, quoted text | Not played |

### Time

- `tempo=` sets quarter notes per minute; 120 until the first.
- `rit(` and `accel(` write a tempo on every quarter note, moving in a straight
  line to `to=`, or to 75% (rit.) and 125% (accel.) of the tempo without it.
  The tempo reached holds until `tempo=` or `a-tempo`, which returns to the
  last `tempo=`.
- A fermata, on a note or on the `tempo:` line, halves the tempo for the
  length of the event it falls on (the longest starting there, or a beat).
- `<caesura>` adds a quarter note's silence; everything after it moves later.

### Notes

| Marking | Plays as |
|---|---|
| Dynamics | Velocity: pppp 16, ppp 24, pp 36, p 48, mp 64, mf 80, f 96, ff 112, fff 120, ffff 127; mf before the first |
| `fp` | f on its note, p after |
| `sf`, `sfz`, `fz`, `rfz` | ff on that note, then the level before |
| `cresc(`, `dim(` | The notes inside move in a straight line from the level at the open to the next dynamic after the close, or one step of the table without one |
| Length | Full length for instruments whose notes join: bowed strings, voices, brass and winds (General MIDI 41–80, but for pizzicato strings, harp and timpani), and anything under `<pizz>` counts as plucked. Others, such as keyboards and plucked strings, play 90% of the written length, 100% under a slur (but its last note) or with `!ten` |
| `!stacc`, `!stacciss` | 50%, 25% |
| `!acc`, `!marc` | +16 and +24 velocity; `!marc` also 75% length |
| Ties | One note, the lengths added, across bars in order of play |
| Tremolos | `!trem16` plays the note or chord as sixteenths for its length, each sounding nine tenths of its step; `trem16{G4/2 B4}` alternates the two over the group's length. Unmeasured, `!trem` and `trem{…}`, about fifteen notes a second (65 ms each), at least two |
| Grace notes | Take their time from the start of the note they decorate: slashed 1/32 each, unslashed half the note (a third if it is dotted), shared between the group, never more than half |
| `!tr`, `tr(` | The main note alternating with the note a step above in the key, from the main note, in time with the beat. Through its first beat it speeds up from about 3 notes to the beat toward 32nd notes (8 to the beat), easing in: each note shorter than the last in proportion, by less each time, so it glides into the held speed. The first beat holds the even number of notes that fill it whose first is nearest 3 to the beat, so the main note returns on the next beat (at ♩ = 72: 112, 93, 79, 70, 64, 61 ticks); from there it plays 32nd notes (104 ms at ♩ = 72). A trill of a beat or less only speeds up. The upper note plays 6 velocity lighter, as a finger hammered onto the string sounds lighter than the stopped note. The last note takes what is left |
| `!turn` | Above, main, below, main, in four equal parts |
| `!mord` | Main, below, main as 50 ms notes, then the main note |
| `!arp` | Notes start 30 ms apart from the bottom |
| `~port` | Full length |
| `~gliss` | To a single note: the note is held, then a run of up to five notes between it and the next fills its end: every semitone when there are five or fewer, otherwise five spread evenly. Each is 70 ms, and the run never takes more than half the note. Chords play plainly |
| `<breath>` | The note before is shortened by a quarter of its length, at most an eighth |
| `ped(` … `ped)` | CC64 127 at the first note, 0 at the end of the last |
| `<pizz>` / `<arco>` | Pizzicato Strings (46), then the instrument's program |
| `<mute=on>` / `<mute=off>` | On a trumpet (57), Muted Trumpet (60) and back; no change elsewhere |

These amounts are a starting point to tune by ear.

## Reading

A type 0 or type 1 file is read; type 2 is refused.

- **Tracks:** each track with notes is an instrument; a type 0 file is split
  by channel. Channel 10 is one drum-set staff, hands over feet
  ([percussion](percussion.md)). Neighbouring tracks named "Piano R", "Piano L" on one channel are
  one instrument with those staves, so the writer's files read back.
- **Names:** the track name, else the program's General MIDI name, its last
  word as the short name (`Piano`). Track 0's name is the title when it has no
  notes.
- **Staves and clefs:** treble or bass by the median pitch, below middle C
  bass. A piano (programs 1–8) with notes on both sides of middle C is split
  there into `R` and `L`.
- **Bars:** time signatures set the meter, 4/4 by default; a change part-way
  through a bar ends that bar with `len=`. A signature that lasts one bar
  shorter than the meter around it is a pickup (`bar 0`) or a `len=` bar of
  that meter.
- **Key:** from key signatures, each from the bar it falls in. Without any,
  the key is guessed from how long each pitch class sounds, with the
  Krumhansl–Schmuckler profiles.
- **Sounds:** each instrument's first program goes on `ext midi program`,
  unless it is the one its name suggests.

### Quantising

`ReadOptions { grid, triplets }`: the grid is a plain value, 1/16 by default,
1/32 or finer for faster music; triplets are on by default.

- **Triplets:** each beat of a simple meter is also tried against a grid a
  third finer (1/24 for a 1/16 grid). The beat is read as a `3:2` tuplet when
  its onsets are less than half as far, in total, from that grid as from the
  plain one. A voice with only rests in that beat writes them as plain rests.
- **Onsets** snap to the grid of their beat, counted from the bar's start.
- **Ends:** played notes end early, so an end snaps forward to the next onset,
  beat or barline when it falls short of it by no more than half a grid step
  or a quarter of the note's length; otherwise it snaps to the grid. An end
  that overlaps the next onset by a grid step or less is cut back to it. A
  note left with no length gets one grid step.
- **Durations** are split at barlines and at the edges of triplet beats and
  tied, then spelled by story 014's rule; inside a triplet, as plain values.

### Chords and voices

- Notes on a staff with the same onset and end are a chord.
- Each chord goes to the lowest-numbered voice free at its onset, higher
  chords first, up to four voices. Past four, the note that ends first is cut
  short at the new onset, or the new notes join it if it starts there too; each
  cut is reported.
- Gaps are rests. A voice is written only in bars where it has notes; a staff
  with none in a bar is `R`.

### Pitch spelling

1. A pitch in the key is spelled as the key spells it.
2. In a minor key, the raised sixth and seventh are spelled on their degree:
   F♯ and G♯ in A minor, never G♭ or A♭.
3. Otherwise the line decides: rising from the voice's previous note, the sharp
   of the note below; falling, the flat of the note above.
4. Otherwise a natural if it is one, else sharps in C and sharp keys, flats in
   flat keys.
5. In a chord, two pitches are never spelled on the same letter: the upper is
   respelled on the next letter.

A chord is spelled once, so the notes tied from it keep their spelling.

### Dynamics, tempo and the rest

- **Dynamics:** each voice's median velocity in a bar is matched to the
  nearest level of the writer's table. A dynamic is written on the voice's
  first note of a bar where that level changes, and on its first note.
  Hairpins and accents are not inferred.
- **Tempo:** tempo changes go on the `tempo:` line at the grid position, in
  whole quarter notes per minute. A change of less than 2 bpm from the tempo
  in force is dropped, so a played performance does not get a tempo on every
  beat.
- **Pedal:** CC64 at 64 or above is down. Each down–up pair is `ped(` from the
  first note at or after the press to the last before the release, on the
  instrument's lowest staff with a note in that stretch.
- **Techniques:** a change to Pizzicato Strings (46) is `<pizz>`, and back to
  the first program `<arco>`. Other program changes are reported.
- **Lyrics:** lyric events at a note's onset become its verse 1 syllables, a
  trailing `-` joining them; the bar's other notes get holds.

### Reported

What is dropped is listed in `Import::skipped` with its bar and staff, as the
MusicXML reader does, and shaped into a report (story 024), where all of it
is music: controllers other than pedal, volume, pan, bank select and the
pitch-bend range; pitch bend; aftertouch; sysex; text, marker and copyright
events; drum notes outside General MIDI's map; program changes other than pizz. and arco;
notes cut to fit four voices; pedals and lyrics with no note to attach to.

## What a round trip keeps

Breve written by the writer and read back is the same Breve when it holds
only what the reader can infer: notes, chords, rests, ties, voices, triplets,
keys, meters, pickups, tempo, dynamics at bar starts, pedal, pizz. and arco,
verse 1 lyrics and sounds. The tests in `tests/fixtures/midi/roundtrip/`
check this. What does not come back:

- marks, which become lengths and velocities; ornaments, which become notes;
  hairpins and accents, which become velocities; rit., accel. and fermatas,
  which become tempo changes;
- short names (the reader makes them from the full name), alto and tenor
  clefs, spacers, and repeats, which are played out;
- voices that share an onset and end, which become one chord.

## Known limits

- Files made by LilyPond name track 0 "control track", which becomes the
  title, and often play every note at full velocity, so everything reads as
  `ffff`.
- Ornaments and grace notes in a sequenced file come back as short notes.
- Slightly overlapping notes in a played line can make short second voices.
- A file timed in SMPTE frames is read as if at 120 bpm.
- A played performance with no tempo map (rubato against the file's fixed
  tempo) quantises into fragmented rhythms and ties: the beat is not tracked.
  Story 031's `burton-aprivito-15` fixture shows this.

## Listening

`midi-audio` renders every file in `tests/fixtures/midi/written/` with
FluidSynth and the MuseScore General SoundFont (MIT), chosen over FluidR3
whose violin blurred short notes, to
`out/midi-audio/{name}.wav`, and SoX draws a spectrogram of each, 0–3 kHz, as
`{name}.png`. The output is not committed. A spectrogram shows what can be
checked by eye: a glissando is a short staircase into its note, a trill a
tight ripple, a fermata or rit. a stretched bar. Whether it sounds musical is still
for a listener to judge.

