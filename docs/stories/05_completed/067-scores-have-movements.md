# 067 — Scores have movements

**Epic:** G — Breve for real scores · **Priority:** should · **Size:** L
**Depends on:** 011, 013

## Story

As a composer or editor, I want one Breve score to hold a work in several
movements, so that a sonata or a symphony is one score rather than one file
per movement, and so that an MEI or MusicXML file with several movements reads
as one score.

## Context

Asked for while planning story 033: MEI files often hold several `mdiv`s. The
syntax was chosen on 2026-11-30 from three options (a `movement` line, bar
numbers carrying the movement as `bar 2.15`, and continuous numbering with a
`movement=` attribute).

```breve
breve 0.1
title "Sonatina"

instrument Vn name="Violin" clef=treble

movement 1 "Allegro"

bar 1 key=D meter=4/4
Vn: D5/1

movement 2 "Andante"

bar 1 key=G meter=3/4
Vn: G4/2.
```

## Acceptance criteria

- [x] `movement N "Title"` starts a movement; the title is optional, numbers
      run 1, 2, 3 in order. A score with no `movement` line is one movement,
      as now.
- [x] Instruments and groups are declared once in the header and shared; an
      instrument with no line in a movement rests through it.
- [x] Bar numbers restart in each movement and increase within it; a pickup
      `bar 0` may start any movement. Key and meter are stated again on a
      movement's first bar.
- [x] Bars are addressed as movement and bar, `2:15`, where a score has more
      than one movement; `15` alone means movement 1. A fragment of a later
      movement starts with its `movement` line.
- [x] Spans, ties and repeats do not cross a movement boundary; one that does is
      an error naming both bars.
- [x] The spec (sections 4, 5, 16, 21 and appendix A), the model, parser,
      printer and validation; the MEI writer (`mdiv` per movement), MusicXML
      writer (one `score-partwise` per movement, or the first with the rest
      reported, decided in this story), MIDI writer (movements one after
      another) and renderer (a movement title above its first system, a new
      system at each movement).
- [x] A demo in `docs/demos/` shows a score with two movements rendered, for the
      layout to be confirmed.

## Decisions

- **Syntax:** `movement` lines (2026-11-30), over `bar 2.15` and continuous
  numbering.
- **MusicXML:** all movements joined in one `score-partwise` (2026-11-30): each
  starts on a new system, after a final barline, with its title as words and
  key, meter and clefs restated. Chosen over the first movement alone and over
  one file per movement.

## Plan

### Language (`SPEC.md`)

- Section 5 gains "Movements": `movement N` with an optional quoted title,
  after the header and before a movement's first bar; numbers run 1, 2, 3;
  no `movement` line means one movement. A movement's first bar states key
  and meter; each staff's clef carries on unless changed.
- Addresses: `N:B` for bar B of movement N wherever bars are named (fragments,
  operations, the CLI's and server's `bars`); `B` means movement 1.
- A fragment of a later movement starts with its `movement N` line; a fragment
  never spans two movements.
- Section 16: movement numbers in order; bar numbers increase within a
  movement and may restart; a span, tie, gliss or repeat crossing a movement
  boundary, and a jump to a label in another movement, are errors naming both
  bars.
- Section 21 and appendix A: `MovementLine ::= 'movement' S Digits (S
  String)?`, a blank line before and after it. The CHANGELOG.

### Model

- `Score::movements() -> &[Movement]`, `Movement { number, title, bars:
  Range<usize> }` over the flat `bars` list, so bar indexes, timing and
  everything keyed by index stay as they are. A score with no `movement`
  lines has one movement with no title.
- `Score::bar_at(movement, number)` alongside `bar_by_number` (movement 1).
- `play_order` runs each movement's form on its own and concatenates them.
- `ScoreBuilder::movement(number, title)` before a movement's first bar.

### Parser, printer, validation

- The parser reads `movement` lines and rejects them inside a bar's lines or
  out of order; validation applies the section 16 rules per movement.
- The printer writes the lines; `print_bars` takes a movement
  (`print_range(score, movement, bars)`, `print_bars` keeping movement 1).

### Writers and the renderer

- MEI: one `mdiv n="N" label="Title"` per movement, each with its own
  `scoreDef` restating keys, meters and clefs.
- MusicXML: as decided above, one `score-partwise`; `movement-title` is the
  first movement's title.
- MIDI: movements one after another, a marker with each title, a tempo and
  time signature restated at each.
- Renderer: Verovio draws a new `mdiv` on a new system; the movement title is
  drawn above it. How Verovio 6.4.1 draws an `mdiv`'s label, or whether a
  `pgHead`-like heading per `mdiv` is needed, is found with a spike first.
- The MusicXML and MIDI readers still give one movement.

### Demo and tests

- `docs/demos/movements.md`: a two-movement score rendered, to confirm the
  look of the movement title and break (with a long-enough score drawn as an
  image if the demo page's single system cannot show it, as in story 042).
- Parser and printer round trips; each section 16 error with its message;
  `play_order` across movements; MEI with two `mdiv`s validated against the
  schema; MusicXML joined and valid; MIDI markers; a render fixture with two
  movements and its snapshots.

## As built

2026-11-30.

- **Language:** `SPEC.md` section 5 "Movements" (with its example, now
  `section-05-2`; the later section 5 fixtures shifted by one), section 16's
  rules, section 21 and appendix A's `Movement` and `MovementLine`, and the
  CHANGELOG.
- **Model:** `Movement` as a range over the flat bars; `movements`,
  `movement_ranges`, `movement_of`, `starts_movement`, `bar_at`; `BarRange`
  for `9-12` and `2:9-12`. Repeats, jumps and order of play run per movement
  (`score_repeats`, `score_jumps`).
- **Parser and printer:** `movement` lines, `MovementOrder` and
  `MovementInFragment` errors, key and meter required on a movement's first
  bar; validation per movement and `CrossesMovement` for ties, connectors and
  spans; `print_range`.
- **Writers:** MEI `mdiv` per movement, with the title as a bold `dir` (a
  spike found Verovio draws neither an `mdiv` label nor a `pgHead` in a later
  `scoreDef`, and renders only the first `mdiv` unless `mdivAll` is set).
  MusicXML joined in one file; MIDI markers and restated signatures.
  A first version suffixed every ID in later movements, breaking `startid`
  references; only the per-movement definitions are suffixed now, and a test
  checks every reference resolves.
- **Addresses:** `breve-render --bars 2:9-12` and `POST /render` `"bars":
  "2:9-12"` through `breve_render::fragment_of` and `Renderer::range`.
- **Demo:** as in story 042, the demo pages draw one system, so the layout was
  confirmed from the `movements` render fixture as an image
  (`out/render/movements-1.png`): the titles bold over each movement's first
  bar, movement 2 on a new system with its key and meter.
- **Build:** the dev profile now keeps line tables only
  (`[profile.dev] debug = "line-tables-only"`): linking the Verovio test
  binaries ran the dev container out of memory three times; they fell from
  about 220 MB to 90 MB each.
- **Tests:** parse and print round trips and every error, play order across
  movements, MEI `mdiv`s with all references resolving, MusicXML joined and
  valid against the XSD, MIDI markers, the CLI and server with `2:` ranges,
  and the `movements` render fixture's snapshot.
