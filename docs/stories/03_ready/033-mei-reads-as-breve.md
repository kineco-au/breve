# 033 — MEI reads as Breve

**Epic:** D — Open formats · **Priority:** could · **Size:** L
**Depends on:** 013, 067

## Story

As a musicologist, I want an MEI file read into Breve, so that an agent can read
and edit an encoded edition.

## Context

Lossy, as MusicXML import is; dropped elements reported through story 024.

Story 095 makes Breve → MEI → Breve the identity. Run its round-trip tests
from this story's first commit: story 023 found most MusicXML losses in
reader assumptions that only a round trip shows.

Breve's MEI writer (story 032) was built for rendering through Verovio, not
for round trips. `docs/mei.md` lists what it drops:
- `rit( to=`;
- spans continued from before a fragment, or going on past its end;
- the placeholder staff it gives a staffless fragment.

This story reads back exactly everything the writer keeps. Making the writer
lossless is story 095's.

## Acceptance criteria

- [ ] Every MEI CMN element with a Breve equivalent is read, from MEI 4.0
      and 5.x; a 3.0 file is refused with a message.
- [ ] Each `mdiv` is a movement (story 067).
- [ ] Of editorial alternatives, the preferred reading is read and the rest
      reported.
- [ ] What could not be expressed is reported (story 024).
- [ ] The MEI sample encodings read as valid scores, each with its expected
      Breve.
- [ ] Breve's own MEI reads back exactly. Every spec, render and canonical
      fixture written to MEI and read back is the Breve it was, except
      fixtures the writer loses on. Those are listed in the test as known
      losses, each naming the loss, and story 095 empties the list.
- [ ] Generated scores go through the same round trip from the first commit.
      Before 095 it only measures: `roundtrip-sweep` takes `FORMAT=mei` and
      reports the kinds of failure without failing `test`.
- [x] The MusicXML reader's format-neutral half is shared, not copied: its
      read fixtures, round-trip tests and sweep are unchanged by the move.
      Done by story 115 (`crate::timeline`).
- [ ] `import::read` and `breve convert` take `.mei`.
- [ ] Percussion, once story 119 is done: `clef.shape="perc"` staves, `@loc`
      and `@head.shape` as places, each sound from the staff's `instrDef`,
      placed as story 120 places a converted sound.
- [ ] Dropped elements are reported in story 024's shape: music by bar and
      staff, layout counted.

## Decisions

Taken 2026-11-30:

- **MEI 4.0 and 5.x** are read; 3.0 is refused. The elements Breve needs
  barely changed between 4 and 5.
- **Preferred readings:** `lem` (else the first `rdg`), `corr`, `reg`,
  `expan`; every alternative left out is reported with its bar and staff.
- **Movements:** each `mdiv` becomes a movement of one score. The user asked
  for movements in the language rather than reading one `mdiv` at a time, so
  story 067 adds them first.
- **Test files:** the MEI 4.0 and 5.x complete examples and snippets of
  `music-encoding/sample-encodings` (ECL-2.0) are vendored at a pinned
  commit, as story 021 did with the MusicXML suite.

Taken 2026-12-01:

- **Round trip:**
  - The reader reads back exactly what the writer keeps.
  - The writer's losses are listed as known and left to story 095.
  - 095's tests run from this story's first commit, measuring only.
- **Structure:** an MEI reader of its own. MEI's explicit layers, `xml:id`s
  and `@startid` don't fit the MusicXML reader's file stages, which are about
  `backup`/`forward` timing and spans matched by number. What both need moves
  first into a shared module.

Taken 2026-12-06:

- **The reader fills the Timeline,** as the LilyPond reader does (story
  115). MEI's own stage resolves layers, `@tstamp` and `@startid`/`@endid`
  into the Timeline's notes and directions; the Timeline cuts the bars,
  spells values and builds the score. This replaces the 2026-12-01 plan to
  lay out MEI's bars and voices separately: story 115 has already moved the
  shared half into `crate::timeline`, so step 1 below is done.
- **Short names are left to story 095.** The writer keeps writing only
  `name=` as `label` (or the short name when there is no name) and `abbr=`
  as `labelAbbr`. A round trip of an instrument with `name=` reads its short
  name back made from the label, and that is listed once as a known loss.
- **Test files:** the sample repository holds the same 94 pieces in each of
  MEI 3.0, 4.0, 5.0 and 5.1, about 32 MB per version. Vendored: the
  `Musical-features` examples of 4.0 and 5.1 (about 1.1 MB) and about a
  dozen 5.1 `Music` pieces of under 300 KB each, across piano, song,
  chamber, orchestra and early music. The whole of 5.1 `Music` is read by a
  sample script from a checkout at the pinned commit, as story 115's
  `lilypond-sample` reads Mutopia.

## Plan

### API

`breve::mei::read(&str) -> Result<Import, ReadError>`, with the shared
`breve::import::{Import, Skipped}`. `ReadError`:
- not XML;
- not MEI, by root and namespace;
- MEI 3.0 or older, from `@meiversion`;
- no music;
- `Invalid`, naming the bar.

The reader is `crates/breve/src/mei/read.rs`, beside the writer. The writer
moves to `mei/write.rs` unchanged.

### Step 1: the shared half (done)

Story 115 moved the MusicXML reader's score-making half into
`crates/breve/src/timeline.rs`. The MusicXML and LilyPond readers fill its
parts, measures, notes and directions, and its `finish` makes the `Import`.
The MEI reader is the third to fill it. Anything MEI needs that the Timeline
lacks is added there, with the MusicXML and LilyPond fixtures unchanged.

### Step 2: the writer says it wrote the file

`mei::write` adds `meiHead/encodingDesc/appInfo/application` named Breve,
with its version. The reader trusts Breve's own conventions only in such a
file, as the MusicXML reader does with `<encoding>`:
- the `c{n}`, `e{n}` and `m{n}` ids;
- `fTrem` as an alternating tremolo;
- a tempo's `rend` as its written mark.

The MEI goldens are re-blessed.

### Step 3: the reader

It works in two passes over the XML (`quick-xml`, already a dependency):

1. **Ids.** Every `xml:id` mapped to its measure, staff, layer and onset, so
   that `@startid`, `@endid` and `@plist` resolve wherever their target is.
2. **Fill.** Each `measure` becomes a Timeline measure per instrument. Each
   layer's events are placed at onsets counted from its `@dur` values, with
   `tuplet` and `graceGrp` scaling. Control events are placed by `@startid`,
   or by `@tstamp`, converted to an onset by the meter in force.

What it reads:

- **Header:** `title` from `fileDesc/titleStmt/title` (or `work/title`), and
  `composer` from `persName[@role="composer"]` or `composer`.
- **Movements:** each `mdiv` is a movement, nested ones flattened in order.
  It is titled from its `@label`, or from its `score`'s `pgHead` title.
  `section`s and `ending`s inside it are read in order.
- **Instruments:** from `staffGrp`.
  - A group with `@bar.thru`, a brace (`grpSym symbol="brace"` or
    `@symbol`) and one `label` is one instrument with several staves.
  - Otherwise each `staffDef` is an instrument.
  - Names come from `label` and `labelAbbr`, made unique as for MusicXML.
  - Bracketed groups become `group` and `subgroup`.
  - `@trans.diat` and `@trans.semi` become `sounds=`, with the notes moved
    to concert pitch.
- **Clefs, keys, meters:** from `staffDef` and `scoreDef` attributes, or
  their `clef`, `keySig` and `meterSig` children. Changes in a `scoreDef` or
  `staffDef` between measures, and a `clef` inside a layer, become Breve
  changes.
- **Bars:**
  - Each `measure` is a bar, numbered from `@n` when that is numeric and
    increasing within the movement, else counted.
  - `@metcon="false"` is read as `len=`.
  - `@left` and `@right` barlines, repeats and `ending`s become story 060's
    form.
- **Events:**
  - `note`, `chord`, `rest`, `mRest`, `space`, `mSpace`, `multiRest`
    (written out as bar rests).
  - Lengths from `@dur` and `@dots`, or a child `dot`.
  - Pitch from `@pname` and `@oct`; the accidental from `@accid`,
    `@accid.ges` or a child `accid`.
  - `tuplet` and `tupletSpan`; `graceGrp` and `@grace`.
  - `beam` and `beamSpan` are read through: Breve derives beams.
  - `bTrem` and `fTrem`.
  - Ties from `@tie` and `tie`; slurs from `@slur` and `slur`.
  - Layers become voices, numbered by `@n`.
- **Control events:** placed at their `@startid` note, or by `@tstamp` on
  the voice's `dyn:` line or the `tempo:` line:
  - `dynam`, `hairpin`, `tempo`, `fermata`, `trill`, `mordent`, `turn`,
    `arpeg`, `octave`, `pedal`, `breath`, `caesura`, `gliss`;
  - `dir` as text;
  - `harm` as a chord symbol where it parses;
  - `reh` as a rehearsal mark;
  - `repeatMark`, `daCapo` and `dalSegno` as story 060's labels and jumps.
- **Lyrics:** `verse` and `syl`, with `@wordpos` and `@con`, as story 062's
  syllables.
- **Editorial markup:** `app`, `choice`, `subst`, `add`/`del` and their kin
  are resolved to the preferred reading. Each alternative left out is
  reported.
- **Reported:**
  - layout (`pb`, `sb`, `@ho`, `@vo` and the like), counted;
  - facsimile;
  - the header beyond title and composer;
  - unknown elements and control events, by bar and staff;
  - anything that would make the score invalid.

### Step 4: wiring

- `import::Format::Mei` gets a reader, and `import::read` recognises MEI by
  its root element and namespace.
- `.mei` and `application/mei+xml` are its extension and media type.
- `breve convert --from mei` reads it.
- New scripts:
  - `mei-read-fixtures` rewrites the samples' expected Breve;
  - `mei-sample` reads the whole 5.1 `Music` set from a pinned checkout and
    reports the share that reads.
- `roundtrip-sweep` takes `FORMAT` (`musicxml`, the default, or `mei`).
- The round-trip helpers (`trip`, `first_difference`, the sweep's signature
  and shrinking) move to `tests/common`, so both formats share them.

### Order

1. Step 2, the wiring, and a reader of structure only: header, `scoreDef`,
   measures, layers, notes and rests. The round trip runs from here.
2. The reader grows construct by construct, each with its round-trip cases
   and sample fixtures, in this order:
   - tuplets, graces and tremolos;
   - ties and slurs;
   - control events;
   - lyrics;
   - movements and form;
   - transposition;
   - editorial markup.
3. The samples, and the sample script.

### Tests

- **Fixture round trip:** every spec, render and canonical fixture, written
  to MEI, reads back to the Breve it was written from. Known losses are
  listed, each naming its loss: short names, `rit( to=`, and spans
  continued from before a fragment or going past its end.
- **Generated round trip:** 300 generated scores in a proptest, and the sweep
  with `FORMAT=mei`. Both only measure until story 095.
- **Vendored samples:** in `tests/fixtures/mei/samples/`, with their licence
  and commit. Each reads to an expected Breve file, with its report as `%`
  comments.
- **Whole sample set:** `mei-sample` reports the share of 5.1 `Music` that
  reads, recorded in As built.
- **Unit tests:** staff grouping into instruments, transposition, `@tstamp`
  placement, `@startid` resolution, editorial readings, movements, and the
  version check.
