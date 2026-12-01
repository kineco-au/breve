# 062 — Lyrics

**Epic:** G — Breve for real scores · **Priority:** should · **Size:** M
**Depends on:** 011

## Story

As a choral composer, I want lyrics with verses and syllables in Breve, so that
vocal music converts with its text.

## Context

Section 20 of the spec: verses, and syllables that span several notes.

## Acceptance criteria

- [x] `SPEC.md` gives syntax for lyric lines, verses, hyphenation and melismas.
- [x] The parser, printer, validation and MEI writer carry them.

MusicXML carries them in stories 020 and 021.

## Decisions

Taken from the [lyrics demo](../../demos/lyrics.md), 2026-11-30: option A.

- A lyrics line per verse under its voice's note line: `Sop lyrics:`,
  `Sop lyrics 2:` for verse 2, `Sop v2 lyrics:` for a second voice.
- Syllables are matched to the voice's notes in order, rests skipped, one per
  note. A syllable ending in `-` is joined to the next by a hyphen; `_` holds
  the previous syllable over the next note (a melisma, with an extender line).
  A syllable containing a space is quoted.
- Too many or too few syllables for a bar's notes is an error naming the bar.

## Plan

### Syntax

A line under its voice: `Sop lyrics:`, `Sop lyrics 2:` (verse 2),
`Sop v2 lyrics:`, `Sop v2 lyrics 2:`. Its words are syllables, separated by
spaces:

- `Twin-`: a syllable joined to the next by a hyphen, across a barline too;
- `_`: no new syllable, the previous one is held over this note (melisma);
- `"New York"`: a syllable containing a space, quoted; quotes also carry a
  syllable that is literally `-` or `_`.

### Matching

Syllables go to the voice's notes and chords in order, skipping rests,
spacers, grace notes and notes tied into from the one before (a tie continues
the syllable). One per note; the wrong number for a bar is an error naming the
bar, the verse and both counts.

### Model

`Event::lyrics: Vec<(u8, Lyric)>`, by verse, with `Lyric::Syllable { text,
joined }` or `Lyric::Hold`.

### Printing

The verses after their voice's note line in order, then the `dyn:` line.

### MEI

`verse n` holding `syl` in each note: `con="d"` for a joined syllable,
`con="u"` on the syllable a hold extends, `wordpos` from the joins.

### Throughout

Each construct goes through the whole chain, as the earlier stories did:
`SPEC.md` (its section, section 16's validation, section 21's canonical form,
appendix A's grammar, `CHANGELOG.md`), the model and `ScoreBuilder` (one form
per printed text), the parser, the printer, validation, and the MEI writer.
Tests per construct; the round-trip generator (`tests/common/generate.rs`)
learns the construct, so print-then-parse and MEI validity are checked on
generated scores; a render fixture in `tests/fixtures/render/` with its SVG
snapshot; the demo's Breve becomes a spec example.

## As built

- `Event::lyrics` with `Lyric::{Syllable { text, joined }, Hold}`;
  `ScoreBuilder::lyric` (notes and chords only, verses 1–9) and
  `syllable_events` on the builder and the score, sharing one rule: notes and
  chords in order, not grace notes, not tied into (from the previous bar too,
  or a fragment's leading `~`).
- Parser: the label takes `lyrics` and an optional verse; syllables bare,
  joined with a trailing `-`, `_` for a hold, quoted with an optional `-`
  after. Errors `LyricsWithoutNotes` and `LyricCount` (at the first extra
  syllable), and a duplicate verse is a duplicate line.
- Printer: verses after the note line, before `dyn:`; quotes only where
  needed; `PrintError::Lyrics` for a verse that does not fit its notes.
- MEI: `verse`/`syl` in the note or chord, `wordpos` and `con` worked out
  along each voice and verse.
- `SPEC.md` sections 5, 6 (rules and the demo as an example), 16, 21,
  appendix A; the changelog. The demo's `barline=final` is left out until 060.
- Tests: line parsing, matching past rests, grace notes and ties, both errors,
  printing round trip, MEI, an invalid fixture, the section 6 example with its
  canonical form, a render fixture checked by eye (hyphens, extenders, two
  verses), generated voices with two verses and every kind of syllable.
