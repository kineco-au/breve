# 042 — The title block

**Epic:** E — Notation output · **Priority:** should · **Size:** M
**Depends on:** 040

## Story

As a composer, I want the title, composer and instrument names from the header
printed on the score, so that the output looks like a score and not a sketch.

## Context

Section 4 of the spec gives `title`, `composer` and instrument names;
abbreviated names for later systems are not yet specified, and this story
specifies them. Story 040 already draws the title and the full names on the
first system, since Verovio builds a page header from the MEI header.

## Acceptance criteria

- [x] Title and composer print on the first page.
- [x] Full instrument names print on the first system.
- [x] The instrument line names with keyed attributes:
      `instrument Vn name="Violin" abbr="Vln." clef=treble`. `name=` is
      required in a full score; `abbr=` prints on later systems, and without
      it later systems carry no name.
- [x] Pages after the first carry the page number and the title.

## Decisions

Taken 2026-11-30:

- **Keyed names** (the user's proposal): the full name moves from the
  positional quoted string to `name="Violin"`, beside `abbr="Vln."`, so every
  property of an instrument is a `key=value`. Values are always quoted, as
  `title` is, since names have spaces and non-ASCII characters; `name=` is
  required in a full score, as the quoted name is now. This replaces
  `instrument Vn name="Violin"` throughout: the language is an unreleased draft.
- **`abbr=`** names the instrument on later systems. The user's idea was a
  display-name attribute; `abbr=` was chosen over `display=` and `short=`,
  which read as the full name or the bar-line short name. The short name
  (`Vn`) stays an identifier and is never printed by surprise.
- **Without `abbr=`**, later systems carry no name, over falling back to the
  short name.
- **Later pages** carry the page number at the outer edge and the title,
  small, over the number alone or nothing.

## Plan

### Language

- `SPEC.md` section 4: `name=` and `abbr=` with quoted text; canonical order
  (section 21) `name=`, `abbr=`, `staves=`, `clef=`, `sounds=`; appendix A's
  `InstrumentLine` and `InstrumentAttr`; every example in the spec and the
  demos rewritten; the "Not yet covered: abbreviated names" line goes; the
  CHANGELOG lists the change.
- A positional quoted name is an error that shows the new form (`write
  name="Violin"`), so old files say how to fix them.
- Every `.breve` fixture and expected file is rewritten (the spec fixtures by
  `spec-fixtures`, the read expectations by their bless scripts, the rest by
  a one-off script), and the README and docs examples updated.
- A demo, `docs/demos/abbreviated-names.md`, renders a score long enough for
  two systems with and without `abbr=`, for the look to be confirmed.

### Model, parser, printer

- `Instrument::abbr: Option<String>`; `ScoreBuilder::abbr(short, text)`.
- The parser reads `name="…"` and `abbr="…"` with the usual escapes; the
  printer writes them first, in canonical order.

### Writers

- MEI: `labelAbbr` beside `label` in the instrument's `staffDef`, or in the
  `staffGrp` of a multi-staff instrument. MusicXML: `part-abbreviation` from
  `abbr`, no longer from the short name. The MusicXML reader reads
  `part-abbreviation` into `abbr` as well as making the short name from it.
- The running header: MEI `pgHead2` with the title and the page number
  (`<num label="page">`), drawn by Verovio from page 2. Checked first with a
  spike that Verovio places them as wanted; the composer's placement on page
  1 is checked in the same spike.

### Tests

- Parse, print and round trip of `name=` and `abbr=`, including quotes and
  escapes; a missing `name=` in a full score and the old positional form are
  errors with their messages.
- MEI and MusicXML golden files re-blessed; `labelAbbr` and
  `part-abbreviation` asserted.
- A render fixture long enough for two pages: the second system shows the
  abbreviations, a score without `abbr=` shows none, page 2 has the page
  number and title, and page 1 the title and composer, reviewed as images
  with `render-review` and `pdf-fixtures`.

## As built

2026-11-30.

- **Language:** `name=` and `abbr=` in `SPEC.md` section 4, the grammar,
  canonical order and CHANGELOG. Every instrument line in the repository was
  rewritten by a one-off script (221 files: spec, docs, demos, fixtures,
  expected files and test strings). The old form is an error that shows the
  new one; a full score's instrument without `name=` is an error.
- **Model:** `Instrument::abbr`, `ScoreBuilder::abbr`.
- **MEI:** `labelAbbr` beside `label`; page headers as `pgHead func="first"`
  and `func="all"`, and the renderer sets Verovio's `header` to `encoded`.
  A spike against Verovio 6.4.1 found that `alt1`/`alt2` (the outer-edge
  number) are not drawn, so the page number is on the right on every page,
  and that its page number substitution needs `num label="page"` holding
  `#`.
- **MusicXML:** `part-abbreviation` is the `abbr=`, else the short name; the
  reader turns an abbreviation that differs from the short name it makes into
  `abbr=`, so seven suite files and two read tests now carry abbreviations.
- **Demo:** the demo pages draw one system, so the look of later systems was
  confirmed from the `title-block` render fixture (two pages) as images, not
  a demo page.
- **Tests:** parser unit tests and `instruments_are_named_with_attributes`,
  `names_and_page_heads` in the MEI tests, the `title-block` fixture and its
  snapshots; `labelAbbr` joined the render test's definitions, since Verovio
  draws it under its own IDs on each later system.
