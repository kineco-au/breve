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
- [ ] The MusicXML reader's format-neutral half is shared, not copied: its
      read fixtures, round-trip tests and sweep are unchanged by the move.
- [ ] `import::read` and `breve convert` take `.mei`.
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

## Plan

### API

`breve::mei::read(&str) -> Result<Import, ReadError>`, with the shared
`breve::import::{Import, Skipped}`. `ReadError`: not XML, not MEI (root and
namespace), MEI 3.0 or older (`@meiversion`), no music, and `Invalid` naming
the bar.

### Reading

The reader follows the MusicXML reader's three stages (`docs/musicxml.md`):
read the XML into plain structs, lay out bars and voices, then build with
`ScoreBuilder` and validate. Only the first two are its own.

### Step 1: share the format-neutral half

Move out of `musicxml/read.rs` into `import::plan` (a new module beside
`import`):
- the planned score: `Planned`, `Item`, `BarOut`, `End`;
- what turns it into a `Score`: `build` and `items`, the tremolo forms,
  `check_connectors`, `drop_repeats`, `voice_order`, and the onward and
  continued span bookkeeping;
- the helpers both formats use: `concert`, `respelled`, `exact_duration`,
  `with_duration`, `pitches`, `span_tag`/`span_name`;
- the import-and-validate tail of `read`: retry without the form, and the
  `Invalid` error.

No behaviour changes. The MusicXML read fixtures, round-trip tests and sweep
must pass unchanged before the next step.

### Step 2: the writer says it wrote the file

`mei::write` adds `meiHead/encodingDesc/appInfo/application` named Breve,
with its version. The reader trusts Breve's own conventions only in such a
file, as story 023's reader does with MusicXML's `<encoding>`. The MEI
goldens are re-blessed.

### Step 3: the reader

- **Header:** `title` from `fileDesc/titleStmt/title` (or `work/title`),
  `composer` from `persName[@role="composer"]` or `composer`.
- **Movements:** each `mdiv` (nested ones flattened in order) is a movement,
  titled from its `@label` or its `score`'s `pgHead` title; `section`s and
  `ending`s are read in order inside it.
- **Instruments:** from `staffGrp`: a group with `@bar.thru` and a brace
  (`grpSym symbol="brace"` or `@symbol`) and one `label` is one instrument with
  several staves (`R`, `L`, or `S1`…); otherwise one instrument per
  `staffDef`. Names from `label`/`labelAbbr`, made unique as in story 021.
  Bracketed groups become `group`/`subgroup`; `@trans.diat`/`@trans.semi`
  become `sounds=`, with notes moved to concert pitch.
- **Clefs, keys, meters:** from `staffDef`/`scoreDef` attributes or child
  `clef`, `keySig`, `meterSig` elements; changes in a `scoreDef` or
  `staffDef` between measures, and `clef` inside a layer, as Breve clef
  changes.
- **Bars:** each `measure` is a bar, numbered from `@n` when numeric and
  increasing within its movement, else counted; `@metcon="false"` as `len=`;
  `@left`/`@right` barlines, repeats and `ending`s as story 060's form.
- **Events:** `note`, `chord`, `rest`, `mRest`, `space`, `mSpace`, with
  `@dur`, `@dots` (or child `dot`), pitch from `@pname`, `@oct`, and the
  accidental from `@accid`, `@accid.ges` or child `accid`. `tuplet` and
  `tupletSpan`, `beam` (dropped, beams are derived), `graceGrp` and `@grace`.
  `@tie` and `tie`, `@slur` and `slur`.
- **Control events** anchored by `@startid` attach to their note; those with
  `@tstamp` go on the voice's `dyn:` line or the `tempo:` line: `dynam`,
  `hairpin`, `tempo`, `fermata`, `trill`, `mordent`, `turn`, `arpeg`,
  `octave`, `pedal`, `dir` (as text), `harm` (as a chord symbol where it
  parses), `breath`, `caesura`, `gliss`.
- **Lyrics:** `verse`/`syl` with `@wordpos` and `@con` as story 062's
  syllables.
- **Editorial markup:** `app`, `choice`, `subst`, `add`/`del` and their kin
  are resolved to the preferred reading; each alternative left out is
  reported.
- **Reported:** layout (`pb`, `sb`, `@ho`, `@vo` and the like), facsimile,
  the header beyond title and composer, unknown control events, and
  anything that would make the score invalid.

### Step 4: wiring

- `import::Format::Mei` gets a reader.
- `import::read` recognises MEI by its root element and namespace.
- `.mei` and `application/mei+xml` are its extension and media type.
- `breve convert` reads `.mei`.
- `mei-read-fixtures` is a new script.
- `roundtrip-sweep` takes `FORMAT` (`musicxml`, the default, or `mei`).
- The round-trip helpers (`trip`, `first_difference`, the sweep's signature
  and shrinking) move to `tests/common`, so both formats share them.

### Order

Step 1 lands green on its own. Then steps 2 and 4's wiring go in with a
reader that reads only structure (header, `scoreDef`, measures, layers,
notes and rests), so the round trip runs from the start. Then the rest of the
reader grows construct by construct, each with its round-trip cases and
sample fixtures: tuplets and graces, ties and slurs, control events, lyrics,
movements and form, editorial markup.

### Tests

- Every spec, render and canonical fixture, written to MEI, reads back to the
  Breve it was written from, except the listed known losses.
- 300 generated scores in the round-trip proptest, measuring only until story
  095, and the sweep with `FORMAT=mei`.
- The vendored samples, in `tests/fixtures/mei/samples/` with their licence and
  commit, each read to an expected Breve file with its report as `%` comments,
  rewritten by a new `mei-read-fixtures` script.
- Unit tests for staff grouping into instruments, transposition, `tstamp`
  placement, editorial readings, movements, and the version check.
