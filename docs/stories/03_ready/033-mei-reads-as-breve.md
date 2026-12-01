# 033 — MEI reads as Breve

**Epic:** D — Open formats · **Priority:** could · **Size:** M
**Depends on:** 013, 067

## Story

As a musicologist, I want an MEI file read into Breve, so that an agent can read
and edit an encoded edition.

## Context

Lossy, as MusicXML import is; dropped elements reported through story 024.

Story 095 makes Breve → MEI → Breve the identity. Run its round-trip tests
from this story's first commit: story 023 found most MusicXML losses in
reader assumptions that only a round trip shows.

## Acceptance criteria

- [ ] Every MEI CMN element with a Breve equivalent is read, from MEI 4.0
      and 5.x; a 3.0 file is refused with a message.
- [ ] Each `mdiv` is a movement (story 067).
- [ ] Of editorial alternatives, the preferred reading is read and the rest
      reported.
- [ ] What could not be expressed is reported (story 024).
- [ ] The MEI sample encodings read as valid scores, each with its expected
      Breve.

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

## Plan

### API

`breve::mei::read(&str) -> Result<Import, ReadError>`, with the shared
`breve::import::{Import, Skipped}`. `ReadError`: not XML, not MEI (root and
namespace), MEI 3.0 or older (`@meiversion`), no music, and `Invalid` naming
the bar.

### Reading

The reader follows the MusicXML reader's three stages (`docs/musicxml.md`):
read the XML into plain structs, lay out bars and voices, then build with
`ScoreBuilder` and validate.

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

### Tests

- Every MEI golden file of the writer (spec examples and render fixtures) reads
  back to the Breve it was written from.
- The vendored samples, in `tests/fixtures/mei/samples/` with their licence and
  commit, each read to an expected Breve file with its report as `%` comments,
  rewritten by a new `mei-read-fixtures` script.
- Unit tests for staff grouping into instruments, transposition, `tstamp`
  placement, editorial readings, movements, and the version check.
