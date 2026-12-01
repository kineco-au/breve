# 024 — An import says what it dropped

**Epic:** C — MusicXML · **Priority:** must · **Size:** M
**Depends on:** 021

## Story

As a user importing a score, I want a report of everything the import could not
express in Breve, by bar, so that I know what the Breve view leaves out.

## Context

Principle 5 says nothing is silently ignored; that applies to import too. The
same report serves MIDI (031) and MEI (033) import.

## Acceptance criteria

- [x] Every unread element is reported with its bar and staff, grouped by kind.
- [x] The report is structured data, with a readable summary.
- [x] Layout-only elements (page and system breaks, spacing) are counted but not
      listed one by one.

## Decisions

- The report is returned when the file is imported. Story 093 also stores
  it with the score, as the flat `skipped` list, for the web app's *Import
  report* link; this story gives the stored report its final shape too.

## Plan

### What exists

Each importer (MusicXML and MIDI) already returns `Import::skipped`: a flat
list of `Skipped { element, bar, staff }`. The CLI prints one line per
entry.

### Library

- Each `Skipped` gains a `kind: Kind`:
  - `Music`: something that sounds or is read, such as a wedge with no end,
    a microtone or a cue note;
  - `Layout`: placement and spacing only, such as `<print>`, `<defaults>`,
    `<credit>` placement, `default-x`/`relative-x`, stem direction, `<beam>`
    when Breve beams by meter, `staff-layout`, `system-layout` and
    `page-layout`.
  
  Page and system breaks are counted here even though story 076 now keeps
  them as layout.
- `breve::import::Report` is built from `Import` by `Import::report()`:
  - `groups: Vec<Group { element, count, places: Vec<Place { bar, staff }> }>`
    for music, in the order each was first met;
  - `layout: Vec<(element, count)>`, counted only.

  `Report::summary()` gives a few lines of text, such as
  `3 wedges (bars 4, 9, 12 on Vn); 1 microtone (bar 7, Fl); 41 layout
  elements not kept`. When nothing was dropped it says so.
- **Audit:** every `_ => {}` in `musicxml/read.rs` that drops an element
  silently is either:
  - handled;
  - reported as music or layout; or
  - listed as read elsewhere, for elements another pass reads (e.g.
    `divisions`).
  
  A test walks every element of every suite file, takes the elements the
  reader uses plus those it reports, and requires that together they cover
  everything in the file. That way nothing is silently ignored.
- **MIDI:** its skipped events get a kind as well (all music except text
  meta events used for layout), so story 031 and story 033 share the same
  report.

### Command line

`breve convert` prints the summary to stderr, not one line per element, and
`--verbose` lists every place. `--strict` still fails on any music skipped;
layout alone doesn't fail it.

### Tests

- **Report shaping:**
  - grouping;
  - order;
  - layout counted, not listed;
  - the summary wording, for none, some, and layout only.
- **Suite fixtures:** the `read/` fixtures' `%` comment header becomes the
  summary, rewritten by `musicxml-read-fixtures`.
- **Coverage:** the element-coverage test above.
- **CLI:** `--strict` with layout only passes; with music skipped it fails;
  `--verbose` lists the places.

## As built

- **Library:**
  - `Skipped.kind: Kind { Music, Layout }`; `import::Report { groups,
    layout }` with `Report::of`, `music()`, `layout_count()` and
    `summary()` (`3 × wedge (bars 4, 9 on Vn); 41 layout elements not
    kept`; five bars, then "N more"); `Import::report()`.
  - **MusicXML audit:** `read::LAYOUT` (counted) and `read::FILE` (about the
    file, passed over) are public. Each container reports any child it does
    not read through `unread()`: the score root, `work`, `identification`
    (creators other than the composer as `creator (lyricist)`; `rights`),
    `score-part`, `part-group`, `attributes`, `measure-style`, and the note
    (cautionary accidentals, notehead shapes, everything unknown). `print`'s
    children, stems and beams count as layout; display-only elements deep
    inside read ones (`cancel`, rest display position, tuplet display) are
    counted by one walk. Chord diagrams (`frame`), dual time signatures and
    unknown dynamics are reported.
  - **A bug found by the audit:** a chord with a subtracted degree was read
    as an added one; it is now reported.
  - **MIDI:** everything it drops is music.
- **Coverage test** `tests/musicxml_coverage.rs`: every element of every
  suite file is named by the reader, reported in that file's report or
  inside a reported element, or about the file. Layout must actually be
  counted; being on the list is not enough.
- **Fixtures:** each `read/` fixture starts `% report: SUMMARY`, re-blessed by
  `musicxml-read-fixtures`. Seven also gained the tremolos story 091 reads
  (`21g`, `23e`, `32a`, `33a`, `33j`, `34a`, `34b`); the source files have
  them, but why the old fixtures had matched was not found.
- **Command line:** `convert` prints the summary; `--verbose` lists each
  music place and each layout count; `--strict` fails on music only.
  `breve-render` prints the summary. The `library` script uses `--verbose`
  for `library/skipped/`, whose lists shrank (layout is one line per element).
- **Tests:** report shaping and summaries; the coverage test; the CLI's
  summary, `--verbose` and `--strict` with layout only.
