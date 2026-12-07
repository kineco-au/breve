# MusicXML

`breve::musicxml` writes MusicXML 4.0 `score-partwise` (story 020) and reads
`score-partwise` or `score-timewise` (story 021). The writer is
`musicxml/write.rs`, the reader `musicxml/read.rs`; both share the XML
builder in `crate::xml` (writing) and use `roxmltree` (reading).

## Writing

| Breve | MusicXML |
|---|---|
| Header | `work/work-title`, `identification/creator type="composer"`; a `DOCTYPE` for the 4.0 partwise DTD |
| Movements (story 067) | One `score-partwise`: `movement-title` from the first; each later movement opens with `print new-system`, a bold title as words in the first part, and key, time and clefs restated, after a light-heavy barline. Its measures are numbered `2.1`, `2.2`… with `text` the bar's own number |
| Instrument | One `score-part` and `part`: `part-name` the `name=`, `part-abbreviation` the `abbr=`, else the short name |
| `staves=R,L` | One part with `staves`, `part-symbol brace`, `clef number=`; every note carries `staff` |
| `group`, `subgroup` | `part-group` start and stop, numbers 1 and 2, `group-symbol` `bracket` and `square`, `group-barline yes` |
| `sounds=` | Notes and keys at written pitch (a copy moved by `breve::transpose`'s walk, [`transpose.md`](transpose.md)); `transpose` with `diatonic`, `chromatic`, `octave-change` |
| Divisions | One value per score: the least that makes every length and position a whole number per quarter |
| Bar | `measure number=`; `bar 0` with `len=` is `implicit="yes"`; `attributes` in the first measure and where key or meter change |
| Voice *v* of staff *s* | MusicXML voice `(s − 1) × 4 + v` (`100 s + v` above 4), one after another with `backup` |
| A staff with no line in a bar | A measure rest |
| Note, chord, rest, `R`, spacer | `note` with `pitch` (as spelled), `<chord/>`, `rest`, `rest measure="yes"`; a rest with `print-object="no"`, so a spacer keeps its type and tuplet |
| Accidentals | `accidental` where the score prints one, by the MEI writer's rules |
| Tuplet | `time-modification` (product of nested ratios); `notations/tuplet` start and stop, numbered by depth |
| Grace group | `grace`, `slash="yes"` when slashed; no `duration` |
| `~`, `~gliss`, `~port` | `tie` and `tied` per matching pitch; `glissando line-type="wavy"`; `slide` |
| Marks | `articulations`, `ornaments`, `fermata`, `arpeggiate` on every note of a chord |
| `<breath>`, `<caesura>` | `articulations/breath-mark`, `caesura` on the event before |
| `<pizz>`, `<arco>`, `<mute=…>` | `direction` words before the next event; `sound pizzicato=` |
| `<clef=…>` | `attributes/clef` before the next event; a staff's opening clef goes in the first `attributes` |
| `<staff=…>` | `staff` on the following notes |
| Lyrics | `lyric number=` with `syllabic` from the joins, `text`, `extend` where a hold follows |
| Dynamics, text | `direction` before the note: `dynamics` below, `words` with the written placement |
| Slur | `notations/slur` numbered start and stop |
| `cresc(`, `dim(` | `wedge` start and stop |
| `8va(`, `8vb(` | `octave-shift` `down` and `up`, size 8 |
| `ped(` | `pedal` start and stop, `line="yes"` |
| `tr(` on notes | `ornaments/trill-mark` and `wavy-line` start and stop |
| `rit(`, `accel(` | `words` with `dashes`; `sound tempo=` at the close when `to=` is given |
| `tempo:` line | In the first part: `metronome` with `sound tempo=`; text as `words`; `a-tempo` as words with the tempo before; `!ferm` as a `fermata` on every event starting there |
| `chords:` line | `harmony` above, in the first part: `root`, `kind` (with its Breve name as `text`), `bass`, alterations as `degree`; quoted text as `kind none` |
| `dyn:` line | `direction` at its position: `forward` from the bar's start after the voices |
| Repeats, endings, barlines | `barline` left and right: `repeat forward`/`backward times=` (above 2), `ending number= type=` start, stop or discontinue, `bar-style` |
| Labels, exits, jumps, rehearsal marks, counts | In the first part: `segno`, `coda` with `sound segno=`/`coda=`; words "To Coda", "Fine", "D.S. al Coda"… with `sound tocoda=`, `fine=`, `dalsegno=`, `dacapo=`; `rehearsal enclosure="square"`; words "Play N times" |

Golden files are in `tests/fixtures/musicxml/written/` (the `musicxml-fixtures`
script rewrites them), and they and generated scores are checked against the
MusicXML 4.0 XSD in `tests/schemas/musicxml-4.0/`.

## Breaks

Breve holds no system or page breaks; a score's layout (`breve::layout`)
is kept beside it. `read` returns an imported file's breaks in
`Import::layout`, from `<print new-system="yes">` and `new-page="yes"` in any
part (a page break wins); other content of `<print>` is skipped as
`print layout`. `write_laid_out` writes them back as `<print>` at the start of
the bar in every part. A break before the first bar is not kept.

## Reading

A `part-abbreviation` that differs from the short name made from it is read as `abbr=`, so an export's "Vln." prints on later systems.


The reader works in three steps: the file into plain records per part and
measure; those laid out as Breve bars and voices; the score built with
`ScoreBuilder` and checked with `validate`.

- **Parts.** One instrument each. The short name comes from the
  abbreviation, else the name, made into a Breve name and kept unique
  (`Vln. I` → `VlnI`, `2nd` → `P3`). Two staves are `R` and `L`, more
  `S1`…`Sn`. `part-group` becomes `group`, and one nested inside it becomes
  `subgroup`. A group Breve cannot draw, such as one of a single part, is
  skipped.
- **Pitch.** As spelled. A part with `transpose` gets `sounds=` and is moved
  to concert pitch, its key too.
- **Bars.** The key comes from the first part, the meter from the first part
  that states one (4/4 if none does). The length is the longest voice of any
  part, and becomes `len=` when it differs from the meter. Measure numbers
  are kept when they are numeric and increasing, else the measures are
  numbered in order, from 0 when the first is a short `implicit` measure.
- **Voices.** MusicXML voices become Breve voices on the staff of their first
  note, numbered in order of appearance. Time is kept through `backup` and
  `forward`; gaps and short voices are filled with spacers spelled by story
  014's rule; a rest with `print-object="no"` is a spacer. A note on another
  staff gets `<staff=…>`.
- **Durations.** From `type` and `dot`. A note without a usable `type` is
  spelled from its duration, as tied values when it needs more than one. A
  voice whose bar cannot be spelled exactly (256ths, tuplets that do not add
  up) is read as a whole-bar rest, and reported.
- **Tuplets.** From `tuplet` start and stop, the ratio from `tuplet-actual`
  and `tuplet-normal` or the notes' `time-modification`. Without `tuplet`
  notations, a run of notes with the same `time-modification` makes one.
- **Ties and connectors.** A tie on any note of a chord ties the chord. A
  tie or glissando with no matching note after it, or on a grace note, is
  dropped and reported.
- **Marks.** The writer's table read back; a trill line on one note is `!tr`.
- **Directions.**
  - A dynamic or words at a note's onset attach to that note. Other dynamics
    go on the voice's `dyn:` line; other words are skipped.
  - Words "pizz.", "arco", "con sord." and "senza sord." become markers.
  - `metronome` becomes `tempo=`, with any words in the same direction as
    tempo text. "a tempo" becomes `a-tempo`, and "rit."/"accel." with
    `dashes` become spans on the `tempo:` line.
  - Wedges, octave shifts and pedals go on the voice's notes when a note
    starts and ends them; wedges otherwise go on the `dyn:` line.
- **Form.** Barlines, endings, `segno`, `coda` and the `sound` attributes
  become the bar line's form. A form that fails validation is dropped and
  reported, and the score is read without it.
- **Lyrics.** Numbers or names become verses 1–9 in order of appearance.
  `begin` and `middle` syllables are joined. A note that takes a syllable but
  has none in a verse its bar sings gets a hold.
- **Tremolos** (story 091). `<tremolo type="single">` strokes add to the
  note's own flags, so two strokes on a half note are `!trem16` and one on an
  eighth is also `!trem16`. Past thirty-seconds, and `type="unmeasured"`,
  are `!trem`. `start` and `stop` on two notes timed 2:1 are a group,
  `trem16{…}`, its beams giving the value. They are written back the same
  way, the group without a tuplet bracket.
- **Percussion.** `unpitched` notes, their instruments and noteheads, and
  the `percussion` clef ([percussion](percussion.md)).
- **Text.** Line breaks inside names, words and lyrics become spaces.

Everything else — layout (`print`, `defaults`, `credit`), technical marks,
figured bass, microtones, unknown chord kinds — goes in
`Import::skipped`, with its bar and part where known. Story 024 turns that
list into a report.

The tests read every file of the LilyPond MusicXML test suite and of
`tests/fixtures/musicxml/exports/` and compare the result with
`tests/fixtures/musicxml/read/`. Each expected file is the printed Breve with
what was skipped as `%` comments above it, so it is itself valid Breve. The
`musicxml-read-fixtures` script rewrites them.

## What a read drops

Story 024. Nothing in a file is passed over silently: each element is read,
reported, or about the file. `Import::report()` shapes what was dropped.
- **Music** (`Kind::Music`): what sounds or is read, such as a wedge with no
  end, a microtone, a cue note, a chord diagram, a cautionary accidental or a
  notehead shape. Grouped by element, in the order first met, with each place.
- **Layout** (`Kind::Layout`): placement and display only, counted. The list
  is `read::LAYOUT`: `defaults`, `credit`, `print` and its children, stems,
  beams, name displays, group symbols, multi-bar rest display, key
  cancellation, a rest's display position, and how tuplets are drawn.
- **About the file** (`read::FILE`): encoding, source, miscellaneous fields and
  the playback set-up (`score-instrument`, `midi-instrument`, `midi-device`,
  `player`). Neither kept nor reported.
- Each container's reader reports any child it does not read, so an element
  added to a file later is reported, not lost.
- `tests/musicxml_coverage.rs` walks every element of every suite file and
  requires it to be named by the reader, reported in that file's report (or
  inside an element that is), or about the file. Layout must be counted to
  pass, not merely listed.
- A chord symbol with a subtracted degree is reported, not read as an added
  one.

## Round trips

Story 023. Breve → MusicXML → Breve is the identity: `tests/musicxml_roundtrip.rs`
checks every spec, render and canonical fixture and 300 generated scores. What
Breve holds travels in standard MusicXML; where MusicXML has a home for it, that
is used, and where it has none, Breve uses slots other programs pass over, so
they read the file as normal.

| Breve | In MusicXML |
|---|---|
| An instrument's label (`Vn`) | The part's `id`; the reader takes an `id` that is a Breve name and not a generic `P1` |
| Staff names (`staves=R,L`, a fragment's lone `Pf.R`) | `<miscellaneous-field name="breve-staves">Pf=R,L</miscellaneous-field>` |
| A fragment staff whose clef was never stated | The inferred clef, written, and the staff listed in `breve-inferred-clefs` |
| `ext midi program Vn=41` | Each part's `<midi-instrument><midi-program>`; any other `ext` line in a `breve-ext` field |
| A score with no bars | One empty measure, with the staves, clefs and transposition |
| Movements | Every measure numbered `M.N` with `text` the bar's number; a movement's title as bold, large words at its first measure |
| Tempo text with a tempo | The words and the metronome in one `<direction>` |
| `...tempo=72` | A metronome in parentheses, at a fragment's first beat, its direction marked `id="cont-tempo"` (a parenthesised metronome alone is editorial, as at the top of Dvořák's Op. 96) |
| `...<f>` | Words `(f)` at a fragment's first beat |
| A forced natural, `Fn5` | `<accidental cautionary="yes">natural</accidental>` |
| Text on the tempo line (`tempo: @1 "dolce"`) | Words above the top staff marked `id="tempo-…"`; unmarked, they are the note's there |
| `!ferm` on the tempo line | A fermata on every staff's note at that beat, marked `id="tempo-…"`; with no note there, `<symbol>fermataAbove</symbol>` in a direction |
| A `dyn:` line's dynamics and hairpins | Their directions marked `id="dyn-…"` |
| A span continued from before a fragment (`...cresc(`) | Its opening marked `id="cont-…"` (a trill line's `<ornaments>`, since `wavy-line` takes no `id`) |
| A span going on past a fragment's end | Its closing marked `id="cont-…"`; a trill line's `<ornaments>` `cont-onward-…`, or `cont-both-…` on a note that also continues one |
| `~` on a voice's first note | The tie stop it already has |
| Nested tuplets | Each level's `<tuplet-actual>` and `<tuplet-normal>` |
| A key every part writes enharmonically (`key=F#` for a cello sounding a ninth down, written Ab) | A `breve-keys` field, `bar=key` by bar index; elsewhere the concert key comes from a part that does not transpose |
| `!tr` on a note that opens a trill line | Two `trill-mark`s, the line's and the note's |
| A dynamic, text or span at a second voice's note | Its direction names the `<voice>`; one at a first voice's note does not, as readers take that |
| A bar where a verse is only holds (`lyrics 2: _ _`) | Each hold a lyric of `<extend type="continue"/>` alone; elsewhere holds are left to the reader, which fills them around a verse's syllables |
| `r/1` filling a bar, beside `R` | Every file signed `<encoding><software>Breve</software></encoding>`; in a file so signed only `measure="yes"` makes a bar rest, while elsewhere a lone rest filling the bar is one too |
| A part with no staves (a fragment of `tempo:` lines) | Its measures filled with `<forward>`, its directions written |

The reader also:
- drops the "Play N times" words written beside `times=`;
- drops the light-heavy barline at a movement's end;
- respells a transposing part whose written key had to be spelt
  enharmonically (C# major for a B♭ clarinet is written in E♭);
- keeps a technique change between grace notes and their main note there.

MusicXML → Breve → MusicXML is checked on the library's OpenScore files
(`tests/musicxml_corpus.rs`): each note's pitch, onset, length and tie, its
articulations, and the dynamics come back the same, except in bars where the
first read reported dropping music; and the rewritten file reads as the same
Breve. Two readings that test found are now reported: a chord tied only in
some of its notes (Breve ties a chord as a whole), and a trill line starting
and stopping on one note, which is that note's trill.

## Compressed MusicXML

Story 022. An `.mxl` is a zip; `breve::musicxml::mxl` reads and writes it.
- **Reading:** `META-INF/container.xml` names the score: the first
  `rootfile` whose `media-type` is `application/vnd.recordare.musicxml+xml`,
  or has none. Without a container, the one `.musicxml` or `.xml` at the top
  of the zip. That file is read as any MusicXML.
- **Writing:** `mimetype` first, stored, holding
  `application/vnd.recordare.musicxml`; then the container naming
  `score.musicxml`; then the score, deflated.
- Zipped bytes given as MusicXML are read as `.mxl`, so a zipped `.xml` reads.
- Zip comes from the `zip` crate, deflate only, which builds for WebAssembly.
