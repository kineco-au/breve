# 032 — Breve writes MEI

**Epic:** D — Open formats · **Priority:** must · **Size:** M
**Depends on:** 011

## Story

As a musicologist, I want a Breve score exported to MEI, so that it can be used
with scholarly editions and tools that read MEI.

## Context

MEI is Verovio's native input and the route to rendering (the
[rendering proposal](../../proposals/rendering.md), option B, accepted
2026-11-30), so this comes before the other converters.

## Acceptance criteria

- [x] Writes MEI 5 that validates against the MEI CMN schema.
- [x] Every construct in sections 4–15 of the spec is written.

## Plan

### Decisions (2026-11-30)

- **MEI 5.1, the CMN schema.** One encoding per construct (below), so that
  narrowing to a profile later, if the MEI parity proposal chooses one, is a check
  rather than a rewrite.
- **Validation with `xmllint`** (libxml2), no Java. Tried on the MEI 5.1 CMN
  schema before deciding: a hand-written score validated, eight files with
  planted errors were each rejected at the right line, and a 300-bar score
  validated in under a second.
- **`quick-xml`** writes the XML: the library's first dependency.

### API

`breve::mei::write(&Score) -> String`: a whole score, or a fragment as it
stands. Infallible: everything the model holds has a place in MEI, or a
documented loss (below).

### Mapping

| Breve | MEI |
|---|---|
| Header | `meiHead/fileDesc/titleStmt` with `title` and `composer`; an empty `pubStmt`. A fragment gets an empty `title` |
| Instruments and staves | `scoreDef/staffGrp`; one `staffDef` per staff with `label`; a multi-staff instrument is a nested `staffGrp symbol="brace" bar.thru="true"` |
| Clefs | `treble` G2, `bass` F4, `alto` C3, `tenor` C4. An inferred staff with no clef gets bass if its notes average below middle C, else treble |
| Key and meter | `keysig` (`2s`, `3f`, `0`) and `meter.count`/`meter.unit` on the first `scoreDef`; a change is a new `scoreDef` before its measure |
| A bar | `measure n=… xml:id="m…"`; `metcon="false"` with `len=` |
| A voice | `staff n` / `layer n`; a staff with no line in a bar gets `mRest` |
| Note, chord, rest, spacer, `R` | `note` (`pname`, `oct`, `dur`, `dots`), `chord` of `note`s, `rest`, `space`, `mRest` |
| Accidentals | `accid` where a sign prints, `accid.ges` where the key or an earlier note in the bar already gives it; Breve's forced `n` prints |
| Tuplets, grace notes | `tuplet num numbase`; `note grace="unacc"` (section 13 leaves slashed grace notes open) |
| `~`, `~gliss`, `~port` | `tie`, `gliss`, `gliss type="port"` with `startid`/`endid`; a chord ties note by note, for each pitch the next chord shares |
| `!stacc` `!stacciss` `!ten` `!acc` `!marc` | `artic` on the note or chord |
| `!ferm` `!tr` `!turn` `!mord` `!arp` | `fermata`, `trill`, `turn`, `mordent`, `arpeg` with `startid` |
| Dynamic and text before an event | `dynam` and `dir` (`place` from `^`/`_`) with `startid` |
| Spans on note lines | `slur`, `hairpin form="cres|dim"`, `trill` with `extender`, `octave dis="8" dis.place="above|below"`, `pedal` — `startid`/`endid` |
| `dyn:` lines | `dynam` and `hairpin` with `tstamp`, `tstamp2` (`"1m+3"` across bars), `staff`, `layer` |
| `tempo:` line | `tempo` (`midi.bpm`, its text), `tempo` for `a-tempo`, `fermata` on every staff, `dir` with `extender` for `rit`/`accel` |
| `chords:` line | `harm` with `tstamp` on the top staff |

IDs are deterministic, so output is stable: `m{bar}`, `e{event}`,
`e{event}-{n}` for a chord's notes. Positions become `tstamp` beats counted
from 1 in the meter's unit, as Breve's `@` positions are.

Losses, written up in `docs/mei.md`: `rit( to=56`'s target tempo is not kept;
a span continued from before a fragment (`...`) starts at its line's first
event; a span with no end ends at the last event of its line; a note tied in
(`~`) gets `tie="t"`.

### Dev image and scripts

- `libxml2-utils` added to `docker/dev.Dockerfile`.
- The schema copied to `tests/schemas/mei-CMN-5.1.rng`, with its ECL-2.0
  licence beside it and the source it was taken from.

### Tests

- Golden files: each `tests/fixtures/spec/` file written to
  `tests/fixtures/mei/` under the same name, reviewed once, compared exactly.
- Validation: a test runs `xmllint --relaxng` on every golden file and on MEI
  written from 50 generated scores (story 013's generator, moved into
  `tests/common/` to share it).
- Unit tests per construct: key signatures from keys, displayed against implied
  accidentals within a bar and after a tie, chord ties, tuplet and grace
  markup, `tstamp`/`tstamp2` across bars and in 6/8, clef inference.

Whether Verovio draws it all correctly is story 040's check.

## As built

- `breve::mei::write` in `crates/breve/src/mei/` (`mod`, `accidentals`, `xml`),
  as planned; the mapping and its losses are in
  [`docs/mei.md`](../../mei.md). `quick-xml` 0.37 is the library's first
  dependency.
- The dev image has `libxml2-utils`; `tests/schemas/mei-CMN-5.1.rng` is the
  MEI 5.1 CMN schema with its ECL-2.0 licence and source.
- Decisions taken while building it, beyond the plan:
  - a fragment with no staves, such as a `tempo:` line alone, gets one
    placeholder staff, since MEI needs one;
  - a tie into or out of the document is `@tie` on the note (`t` or `i`), as
    the plan said for ties in, since a `tie` element needs both ends;
  - the tempo line's text and `tempo=` at one position become one `tempo`.
- Story 013's generator moved to `crates/breve/tests/common/generate.rs`, shared
  by the round-trip and MEI tests.
- Tests: 9 in `crates/breve/tests/mei.rs` (golden files for all 10 spec
  examples, those files and 50 generated scores validated with `xmllint`,
  structure, notes and groups, ties at the edges, `tstamp`s in 6/8, key and
  meter changes and `len=`, clef inference); unit tests for key signatures,
  decimals, escaping and accidentals (against the key, a new bar, a tie, a
  forced natural). A `mei-fixtures` script regenerates the golden files.
- Unblocks `040`.
- Fixed 2026-11-30, found by the grace-notes demo: grace notes were written
  `grace="unacc"`, which MEI defines as the slashed acciaccatura, so every
  grace note was drawn slashed. They are now `grace="acc"`, unslashed.
