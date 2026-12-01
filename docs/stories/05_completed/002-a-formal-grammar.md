# 002 — A formal grammar

**Epic:** A — Foundations · **Priority:** must · **Size:** M
**Depends on:** —

## Story

As an implementer, I want a formal grammar for Breve, so that the parser has one
source of truth and the questions section 20 leaves open are answered before
code is written.

## Context

Section 20 of [`SPEC.md`](../../../spec/SPEC.md) lists a formal grammar first among
what blocks an implementation, including which characters a staff name may
contain. This is spec work: the deliverable is a grammar in the spec, not code.

## Acceptance criteria

- [x] A grammar (EBNF or PEG) for the header, bar lines, note lines and
      beat-positioned lines is added to `SPEC.md`.
- [x] Staff names, voice suffixes (`v2`) and staff parts (`Pf.R`) have defined
      character sets.
- [x] Every example in `SPEC.md` parses under the grammar.
- [x] Ambiguities found while writing it are resolved in the spec or listed in
      section 20.

## Plan

### Form

- A new section of `SPEC.md`, "Grammar", in W3C EBNF (the notation of the XML
  specification): readable as prose, precise enough to test against.
- Two levels, as Breve is line-oriented:
  1. **Document:** a document is lines; each line is classified by its first
     token: `breve`, `title`, `composer`, `instrument`, `bar`, or a line label
     (`Vn:`, `Pf.R v2:`, `Vn dyn:`, `tempo:`, `chords:`). Blank and comment-only
     lines are skipped.
  2. **Line content:** one production per line type, over a token grammar.
- The grammar describes syntax only. Duration sums, ties, span pairing and
  declared staves stay in section 16 as validation, so the parser can report
  several problems at once (story 012).

### Decisions on syntax

Decided 2026-11-29, question by question.

| # | Question | Decision |
|---|---|---|
| 1 | Staff names | `[A-Za-z][A-Za-z0-9_]*`. A staff of a multi-staff instrument is `Name.Part`, the part in the same form |
| 2 | Voices | `v1`–`v9` after the staff. `v1` may be written or omitted: `Vn:` and `Vn v1:` are the same line |
| 3 | `dyn:` lines | Per voice: `Pf.R v2 dyn:`. `Pf.R dyn:` is voice 1's, as `Pf.R:` is voice 1 |
| 4 | Spacing around attached tokens | Spacing never matters: `C5/4!stacc` and `C5/4 !stacc`, `F#5/2~` and `F#5/2 ~`, `(F#5` and `( F#5` are the same. A mark or connector belongs to the event before it, so one at the start of a line is an error |
| 5 | Span names and parentheses | Spacing allowed here too: a span name followed by `(` or `)`, spaced or not, is a span (`cresc (` is a crescendo). `(` or `)` not preceded by a span name is a slur |
| 6 | Bare `r` and `s` | Allowed: rests and spacers take and set the sticky duration like notes. Tokens are whole words, so `s` is a spacer and `sf` a dynamic |
| 7 | Chord symbols | A closed grammar: root (`A`–`G`, `#`/`b`), a quality from a fixed list, optional alterations (`b9`, `#11`), optional `/bass`; an unknown quality is an error listing the valid ones. A quoted symbol (`"N.C."`) is accepted, printed only and never played |
| 8 | Tuplets | `n:m{…}` always valid; `n{…}` is a shorthand with `m` inferred, meter-independent: `m` is the largest power of two below `n` (`3`→2, `5`/`6`/`7`→4, `9`→8), except `2{…}` = 2:3 and `4{…}` = 4:3. A tuplet starts with a digit, so it never clashes with the `C5:5/8` input shorthand |
| 9 | Text placement | Optional prefix: `^"text"` above, `_"text"` below, unprefixed uses the line's default (below a staff, above `tempo:`). Maps to MEI `@place` and MusicXML `placement`. `%` inside quotes is not a comment |
| 10 | Beat positions | `@2.5` where the decimal is exact; `@1+1/3` (beat plus a fraction of a beat) otherwise |
| 11 | Long lines | One line per voice per bar; no continuation lines |
| 12 | Attributes | `name=value` is one token, with no spaces around `=` or inside the value; `staves=` pairs are joined by commas. Spaces only separate attributes |

Consequences to write into the grammar and spec:

- Section 14's "no space" wording for marks and connectors changes (4), and its
  "slur parentheses may touch" becomes "spacing is free" (4, 5).
- Section 15 gains the mixed-fraction form (10) and per-voice `dyn:` lines (3).
- Section 5's `chords:` gets its own sub-grammar and quality list (7).
- Section 12 gains the `n{…}` shorthand and its inference table (8).
- Sections 14 and 15 gain `^` and `_` on quoted text (9). Whether marks take
  the same prefixes (`!^ferm`) is left for later.
- Section 3 states that a bar's voice is one line (11).

Each answer either goes into the grammar or, where it is a change to the
language, into the relevant section of `SPEC.md` with an example.

### Tests for the grammar

- Every example in `SPEC.md` is extracted (fenced blocks tagged `breve`) into
  `tests/fixtures/spec/`, and story 011's parser must accept each one. Until 011
  exists, they are checked by hand against the grammar.
- A small set of syntactically invalid lines with the expected error position
  goes in `tests/fixtures/invalid/`, for story 012.

### Not in this story

The canonical form (003), pickup bars (004) and the constructs epic G adds.

## As built

- `SPEC.md` appendix A: the grammar in W3C EBNF, at the document level (header,
  bar and content lines, comments, blank lines) and per line type, with three
  rules on top of the productions: longest match, word separation, reserved
  names.
- The twelve decisions above written into the spec: sections 3 (spacing,
  one line per voice), 4 (names, reserved words, clefs, attributes), 5 and 15
  (per-voice `dyn:` lines), 6 (`v1`–`v9`), 9 (bare `r` and `s`), 12 (the `n{…}`
  shorthand and its table, with an example), 14 (marks and connectors after the
  event, spacing around spans and slurs, `^`/`_` text placement), 15 (mixed
  fraction beat positions, the chord-symbol vocabulary and quoted symbols),
  16 (new checks: grammar, a mark with no event, chord quality and clef
  vocabulary, `R` alone).
- Ambiguities found while writing it and resolved in the spec:
  - A sticky duration includes its dots (section 8); this was flagged in 003.
  - Tuplets share the line's sticky duration; a grace group has its own and
    leaves the line's unchanged (section 8).
  - `R` takes no duration and does not change the sticky duration (section 9).
  - The clef vocabulary, which the spec used but never listed: `treble`,
    `bass`, `alto`, `tenor` (section 4).
  - `!` and `~` are part of their token: `C5/4 !stacc` is allowed, `! stacc` is
    not (section 14).
  - `Bb5` on a `chords:` line is a B-flat power chord, by longest match.
- Examples that are complete documents are fenced ` ```breve `; the
  `spec-fixtures` script extracts them into `tests/fixtures/spec/` (8 files).
  Every example in the spec was checked against the grammar by hand; story 011's
  parser makes that check automatic.
- `tests/fixtures/invalid/`: 9 documents that must be rejected, each with the
  expected line, column and reason in its first line, for story 012.
- Unblocks `003` and `010`.
