# 020 — Breve writes MusicXML

**Epic:** C — MusicXML · **Priority:** must · **Size:** L
**Depends on:** 011

## Story

As a composer, I want a Breve score exported to MusicXML, so that I can open it
in Sibelius, Dorico, Finale, MuseScore or any notation program.

## Context

MusicXML 4.0 partwise is the target; it is the format every notation program
imports. Every Breve construct has a MusicXML equivalent, so export is lossless
for what Breve holds.

## Acceptance criteria

- [x] Writes MusicXML 4.0 `score-partwise` that validates against the official
      XSD.
- [x] Every construct in sections 4–15 of the spec is written, including spans
      across bars, tuplets, grace notes, voices and multi-staff instruments.
- [x] Named markings that play (`rit(`, `accel(`, `tempo=`) also write the
      `<sound>` element.
- [x] Fixtures for each construct, compared against expected XML.
- [x] Also written, once their stories ship: repeats, endings, jumps and
      rehearsal marks (060), clef changes (061), lyrics (062), `<transpose>`
      (063), `<part-group>` (064), the note-line markers (065) and slashed
      grace notes (066).

## Decisions

Taken 2026-11-30:

- **Schema:** the W3C MusicXML 4.0 XSD is vendored in `tests/schemas/musicxml-4.0/`
  with local copies of `xlink.xsd` and `xml.xsd` and the W3C licence, and
  checked with `xmllint --schema`, already in the dev image. This is the same
  pattern as the MEI RNG, with no network and no Java.
- **Writing** reuses the MEI writer's element builder: `mei/xml.rs` moves to a
  shared `crate::xml`.

## Plan

### API and layout

`breve::musicxml::write(&Score) -> String`, in `crates/breve/src/musicxml/`
(`mod.rs`, `write.rs`, `read/` for story 021). The command line (051) and the
server (077) call it later; nothing else is exposed here.

### Document

- `score-partwise version="4.0"`: `work/work-title` and `identification/creator
  type="composer"` from the header; no `defaults`, `credit` or layout.
- `part-list`: one `score-part` per instrument, with `part-name` (the full name)
  and `part-abbreviation` (the short name). `group` and `subgroup` become
  `part-group` start/stop with `group-symbol` `bracket` and `square`, and
  `group-barline yes`.
- A multi-staff instrument is one part with `<staves>`; each note carries
  `<staff>`.
- `divisions`: one value for the whole score, the smallest that makes every
  duration (tuplets included) a whole number of divisions per quarter.

### Measures

- `measure number` is the bar number; `bar 0` is `implicit="yes"`. A bar with
  `len=` keeps its real duration, and nothing else marks it.
- `attributes` in the first measure, and wherever they change: `key` (`fifths`,
  `mode minor`), `time`, `staves`, `clef number=` per staff (061's changes go
  mid-measure, before their note), and `transpose` for `sounds=` (063). The
  part's notes are written at written pitch, as MusicXML stores them, using the
  same transposed copy as the MEI writer.
- Voices: each staff's voice *v* is MusicXML voice `(staff − 1) × 4 + v`, the
  usual convention, written one after another with `backup` between them.
  Cross-staff notes (065) keep their voice and take the `staff` they are drawn
  on.

### Notes

| Breve | MusicXML |
|---|---|
| Pitch as spelled | `pitch` (`step`, `alter`, `octave`); `accidental` where the score prints one (the MEI writer's accidental rules) |
| Duration | `duration`, `type`, `dot` |
| Chord | Later notes with `<chord/>` |
| `r`, `s`, `R` | `rest`; `forward`; `rest measure="yes"` for the whole bar |
| Tuplet | `time-modification` on each note, `notations/tuplet` start/stop with the bracket |
| Grace group | `grace` with `slash="yes"` when slashed (066), no `duration` |
| `~`, `~gliss`, `~port` | `tie` plus `notations/tied`; `glissando`; `slide` |
| Marks | `articulations` (`staccato`, `staccatissimo`, `tenuto`, `accent`, `strong-accent`), `fermata`, `ornaments` (`trill-mark`, `turn`, `mordent`), `arpeggiate` |
| Slurs | `notations/slur` numbered start/stop |
| Lyrics (062) | `lyric number` with `syllabic` from the joins, `text`, `extend` for holds |
| `<breath>`, `<caesura>` (065) | `articulations/breath-mark`, `caesura` |

### Directions

A direction goes in the voice's stream before the note that starts at or after
its position, with `offset` for any remainder.

- Dynamics and texts on notes or `dyn:` lines: `dynamics` and `words` with
  `placement`.
- Spans: `cresc(`/`dim(` as `wedge` start/stop; `8va`/`8vb` as `octave-shift`;
  `ped` as `pedal` start/stop; `tr(` as `ornaments/wavy-line`.
- `tempo:` line: `metronome` with `sound tempo=`; `rit(`/`accel(` as `words`
  with `dashes`, and `sound tempo` at the close when `to=` is given; `a-tempo`
  as words with `sound tempo` back to the tempo before the change.
- `chords:` line: `harmony` (`root`, `kind`, `degree`, `bass`); quoted text as
  `harmony` with `kind text=` and `none`.
- `<pizz>`, `<arco>`, `<mute=…>` (065): `words` with `sound pizzicato=`; mutes
  as words "con sord."/"senza sord.".

### Form (060)

`barline` elements: `repeat direction="forward"/"backward" times=`, `ending
number= type="start"/"stop"/"discontinue"` (the last ending with no repeat is
`discontinue`), `bar-style` `light-light`, `dashed`, `light-heavy`. Labels as
`segno`/`coda` directions with `sound segno=`/`coda=`; exits as words "To
Coda"/"Fine" with `sound tocoda=`/`fine=`; jumps as words "D.S. al Coda"… with
`sound dalsegno=`/`dacapo=`; rehearsal marks as `rehearsal enclosure="square"`;
counts above 2 as words "Play N times" plus `times`.

### Tests

- A golden file per construct: each render fixture and spec example written to
  `tests/fixtures/musicxml/written/`, compared like the MEI goldens. A new
  `musicxml-fixtures` script blesses them.
- Every golden file, and every generated score of the round-trip property
  test, validates against the XSD.
- Unit tests for divisions, voice numbering, the accidentals shown, and the
  form's barline elements.

## As built

- `breve::musicxml::write` in `crates/breve/src/musicxml/write.rs`; the
  mapping is in [`docs/musicxml.md`](../../musicxml.md). The MEI writer's
  element builder moved to `crate::xml`, which gained a `DOCTYPE`. Its
  transposed copy (`written_shift`, `transposed`, `staff_key`), accidental
  rules and syllable positions are shared with the MusicXML writer.
- Directions at a position (`dyn:`, `tempo:` and `chords:` lines, the form)
  are written after a measure's voices, reached with `backup` and `forward`.
  Directions on notes go in the voice before or after their note.
- The W3C MusicXML 4.0 XSD is in `tests/schemas/musicxml-4.0/`, its imports
  pointed at the local copies.
- Tests:
  - a golden file for every spec example and render fixture
    (`musicxml-fixtures`);
  - XSD validation of the goldens and of 50 generated scores;
  - targeted tests for divisions and voice numbering, `transpose` at written
    pitch, and the form's barlines and sounds.
- Checked by eye through Verovio's MusicXML import: section 19, repeats and
  jumps, lyrics, markers and cross-staff notes, transposition, tuplets, grace
  notes and spans.
- Found on the way, fixed in the lyrics of story 062: a tie into a grace note
  now counts when deciding which notes take a syllable.

## MuseScore check dropped

2026-11-30: the hand check in MuseScore was removed from the criteria; the
project does not test against MuseScore. The output is checked against the
MusicXML 4.0 XSD and by eye through Verovio's MusicXML import.
