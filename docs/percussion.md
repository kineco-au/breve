# Percussion

Unpitched percussion is written on staff places with fixed drum-set sounds
(spec section 7, stories 119 and 120). This is how the library holds it,
writes it to each format and reads it back.

## The model

- `EventKind::Hit { hits, duration }`: one or more `Hit`s at once, each a
  `Place` (a line or space named as in the treble clef, with its notehead:
  `G5x`), and whether it is an open hi-hat or a ghost note.
- `Clef::Perc` (five lines) and `Clef::Perc1` (one line). A staff is
  percussion when its clef is.
- `Staff::added`: the sounds a `perc` line adds at free places.
  `Score::sound(staff, place)` gives a place's sound: the drum set's
  (`DRUM_SET`) on a five-line staff, else an added one.
- `Sound`: General MIDI's 47 percussion sounds, in its order, so
  `Sound::gm()` is the note number.

Hits are not pitches: transposing leaves them, the validator refuses pitched
markings on them (glissandos, trills, ottavas, `sounds=`), and a tie joins
hits at the same place.

## Writing

| Format | A hit |
|---|---|
| MEI | `staffDef clef.shape="perc"` with `lines` 5 or 1; a `note` with `loc` (staff steps from the bottom line, or from the one line), `head.shape` (`x`, `diamond`, `isotriangle`), `head.mod="paren"` for a ghost note, `artic="open"` for an open hi-hat |
| MusicXML | The `percussion` clef and `staff-lines`; a `score-instrument` and `midi-instrument` per sound used (`midi-channel` 10, `midi-unpitched` its note number plus one); `unpitched` with the place's `display-step` and `display-octave`, `instrument`, `notehead` (`parentheses="yes"` for a ghost), `technical/open` |
| MIDI | Channel 10, no program change; each hit its sound's note number, an open hi-hat as `open-hi-hat`; a ghost note at half velocity. `PerformedStaff::percussion` tells an audio renderer |

Drum notes beam as notes do.

## Reading

Every reader fills the shared timeline (`timeline.rs`) with each note's
sound, where the source drew it and its notehead (`percussion::HitIn`).
Stage 2 places each staff's sounds once (`percussion::kit`):

- **One sound** is a one-line `perc1` staff with every note at `B4`; the
  source's places are reported as layout.
- **More** is a drum set: a sound with a fixed place is drawn there whatever
  the source does; another keeps the source's place and notehead when it is
  free, otherwise takes the next free place above the staff (`B5`, `C6`, …),
  in order of first use, a cymbal with an x notehead. A sound moved from the
  source's place is reported as layout.
- **A sound** is told from MIDI (`midi-unpitched`, the note number), then
  the instrument's or part's name (a table in English, Italian, German and
  French: "Snare", "Piatti", "Becken", "Tambourin", "B.D." …), then, on a
  five-line staff, a drum-set place. A note none of these tells is a rest,
  reported.

| Reader | What is read |
|---|---|
| MusicXML | `unpitched`, its `instrument` (the part's only one if none), `notehead` and `parentheses`, `technical/open`; the `percussion` clef and `staff-details/staff-lines`. Pitched notes on a percussion staff are read at their places |
| LilyPond | `\drummode` and `\drums` with LilyPond's drum names, short and long (`bd`, `sn`, `hh`, `hho`, `cymc`, `tomh`, `bassdrum` …), in chords too; `DrumStaff`, `DrumVoice`, `RhythmicStaff` (one line) and `\clef percussion`, whose pitched notes are read at their places. Music after `\new DrumStaff s4` goes on in that staff, as in LilyPond |
| MIDI | Channel 10 is one drum-set staff, hands in voice 1 and feet (bass drums, pedal hi-hat) in voice 2. A hit lasts to the next in its voice, at most a beat, and a note held longer in the file keeps its length up to the next hit (a gong, a cymbal left to ring); what is left of a hit's length is rest, never a tie. Notes outside General MIDI's map are reported |

A part file's `\header { instrument = … }` names its part ahead of
Mutopia's `mutopiainstrument` list.

### What a round trip keeps

Breve, MEI and MusicXML keep every hit, notehead, ghost and open hi-hat.
MIDI keeps the sounds and their places, but not ghost notes (velocity is
read as dynamics) or noteheads of added sounds, which come back by the rule
above.

## Fixtures

- `crates/breve/tests/percussion.rs`: the language, writers and round trips.
- `tests/fixtures/midi/roundtrip/drums.breve`; `tests/fixtures/midi/read/gmd-*`,
  real drummers from the Groove MIDI Dataset.
- The library's percussion pieces (`library/README.md`), also the LilyPond
  reader's fixtures.

## Not yet

Two- and three-line staves, sticking, choked cymbals, slash and rhythm
notation, and reading MEI's percussion (story 033).
