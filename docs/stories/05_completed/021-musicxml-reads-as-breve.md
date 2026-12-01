# 021 — MusicXML reads as Breve

**Epic:** C — MusicXML · **Priority:** must · **Size:** L
**Depends on:** 013, 014

## Story

As a user with an existing score, I want a MusicXML file read into Breve, so
that an agent can read and edit music written in any notation program.

## Context

Import is lossy: MusicXML holds layout and many markings Breve does not (section
20 of the spec). What is dropped is reported (story 024), never silently lost.

## Acceptance criteria

- [x] Reads `score-partwise`; `score-timewise` is converted to partwise first.
- [x] Every MusicXML element that has a Breve equivalent is read.
- [x] Pitches are read as spelled; durations from `<type>`, `<dot>` and
      `<time-modification>`, falling back to spelling (story 014) only when
      `<type>` is missing.
- [x] Tested on files exported from another notation program: Sibelius (the
      suite's `99a` and `99b`, exported with Dolet 3).
- [x] Also read, once their stories ship: repeats, endings, jumps and rehearsal
      marks (060), clef changes (061), lyrics (062), transposing parts to
      concert pitch (063), part groups (064), the note-line markers (065) and
      slashed grace notes (066).

## Decisions

Taken 2026-11-30:

- **Reading** uses `roxmltree`, a small read-only DOM (MIT/Apache, no
  dependencies) pinned in the workspace. MusicXML is read by walking the tree.
- **What Breve cannot hold** is collected, not dropped: `read` returns the score
  with a plain list of what it skipped (element, bar, staff). Story 024 turns
  the list into the grouped, structured report with a summary.
- **Test files:** the LilyPond MusicXML test suite (Reinhold Kainhofer, MIT) is
  vendored in `tests/fixtures/musicxml/suite/` with its licence and the commit
  it came from. Its `99a` and `99b` files are real exports from Sibelius (Dolet
  3). Exports from other programs can be added to
  `tests/fixtures/musicxml/exports/`, which the tests read. MuseScore is not
  tested against (2026-11-30). The
  musicxml.com Finale samples carry no licence and are not used.

## Plan

### API

`breve::musicxml::read(&str) -> Result<Import, ReadError>`, with `Import {
score, skipped: Vec<Skipped> }`. `Skipped { element, bar: Option<u32>, staff:
Option<String> }` is the list 024 builds on. `ReadError` covers text that is
not XML, XML that is not MusicXML, and nothing readable (no parts).

### Reading

- `score-timewise` is read through the same walk with parts and measures
  swapped. Nothing is rewritten.
- Header: title from `work-title`, else `movement-title`; composer from
  `creator type="composer"`.
- Instruments: one per `score-part`. The short name comes from
  `part-abbreviation`, else `part-name`, made into a Breve name (capital first,
  letters and digits) and kept unique (`Vn`, `Vn2`). Staves are named `R`,`L`
  for two staves and `S1`…`Sn` for more; clefs come from the first
  `attributes`. `part-group` becomes `group` and `subgroup`, and `transpose`
  becomes `sounds=`, with notes moved to concert pitch.
- Measures: the bar number comes from `number` when it is numeric and
  increasing, else the measures are numbered in order. An `implicit="yes"`
  first measure is `bar 0` with `len=`, and any other measure whose length
  differs from its meter gets `len=`.
- Durations: from `type`, `dot` and `time-modification`, checked against
  `duration` and `divisions`. Without `type`, the length is spelled from the
  duration by story 014's rule.
- Voices: notes are grouped by staff and MusicXML voice, with time kept
  through `backup` and `forward`. Each staff's voices become `v1`, `v2`, … in
  order of first appearance. Gaps become spacers so that every voice fills its
  bar. A note on another staff than its voice's first note gets `<staff=…>`.
- Notes, chords, rests, measure rests, ties (`tie`, or `tied` when there is no
  `tie`), tuplets (from `tuplet` start/stop, else from runs of
  `time-modification`), grace notes with `slash`, the articulations, ornaments
  and connectors of story 020, slurs, lyrics and breath marks are read back by
  the same table. A tie on only some notes of a chord ties the whole chord when
  every following note matches, and is skipped otherwise.
- Directions: a dynamic or words at a note's start attach to that note.
  Elsewhere, dynamics and wedges go on the voice's `dyn:` line and words are
  skipped. `metronome` and `sound tempo` go on the `tempo:` line, `harmony` on
  the `chords:` line, and repeats, endings, segno, coda, D.C./D.S. (from
  `sound`) and rehearsal marks on the bar line. A form that fails validation
  is read without its form and reported.
- Anything else (layout, `print`, `defaults`, `credit`, cue notes, unknown
  notations) goes into `skipped`.
- The result passes `validate`. Anything that would fail is repaired (spacers)
  or reported, never returned invalid.

### Tests

- Each suite file has an expected Breve file in
  `tests/fixtures/musicxml/read/`, blessed by a new `musicxml-read-fixtures`
  script, plus its expected `skipped` list. A suite file Breve cannot read at
  all is listed with the reason.
- The Sibelius exports (`99a`, `99b`) and every file in `exports/` must read
  with a valid score.
- Unit tests for divisions and durations, voice mapping across `backup` and
  `forward`, transposition to concert pitch, name making, and timewise files.
- Round trips (Breve → MusicXML → Breve) are story 023.

## As built

- `breve::musicxml::read` → `Import { score, skipped }`, in
  `crates/breve/src/musicxml/read.rs`; the rules are in
  [`docs/musicxml.md`](../../musicxml.md).
- The result always passes `validate`:
  - a form that does not check is dropped and reported;
  - a voice whose bar cannot be spelled is read as `R` and reported;
  - ties, glissandos and spans that Breve cannot place are dropped and
    reported;
  - anything still invalid is `ReadError::Invalid`, which no suite file hits.
- All 165 `.xml` files of the LilyPond MusicXML test suite read and print. Each
  has an expected Breve file in `tests/fixtures/musicxml/read/`, what was
  skipped listed as comments; the files all parse back. The Sibelius exports
  `99a` and `99b` read as valid scores.
- Every MusicXML file the writer produces reads back as a valid score.
- Unit tests:
  - voices and staves through `backup` and `forward`;
  - transposition to concert pitch;
  - timewise files;
  - name making;
  - the read errors.
- Changes outside the reader:
  - `Interval::from_steps` and `Fraction`'s `Default`;
  - story 060's form code no longer loops on an ending that starts a repeat
    (found with `45e-Repeats-Combination`).
- Not read, by design: `.mxl` (story 022). The report of what was skipped is
  story 024.

## MuseScore check dropped

2026-11-30: MuseScore exports were removed from the criteria; the project does
not test against MuseScore. Sibelius exports, in the suite, meet the criterion.
