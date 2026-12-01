# 023 — MusicXML round-trips

**Epic:** C — MusicXML · **Priority:** should · **Size:** M
**Depends on:** 020, 021

## Story

As a maintainer, I want a corpus of scores checked to survive Breve → MusicXML →
Breve unchanged, so that a regression in either direction is caught.

## Context

The loss-free direction is Breve first: anything Breve holds survives the trip.
A MusicXML-first trip is compared only on what Breve can hold.

## Acceptance criteria

- [x] A corpus of Breve fixtures covers every construct in the spec.
- [x] Breve → MusicXML → Breve is the identity on every fixture.
- [x] MusicXML → Breve → MusicXML is compared on notes, rhythms and markings
      Breve holds, for a set of public-domain scores.

## Decisions

- **Information only Breve has** travels in standard MusicXML, read back by
  the reader. There are no hidden Breve hints, so other programs read the
  file as normal.
- **The public-domain set:** the library's 11 OpenScore `.mxl` files (CC0),
  whose sources and licences `library/README.md` already records (decided
  2026-12-01).
- **Where MusicXML has no home** for something Breve holds (staff names,
  `ext` lines, which line a mark sits on, what continues past a fragment's
  edge), it goes in slots other programs pass over: `miscellaneous-field`s
  and `id` attributes. "No hidden hints" became "nothing that changes how
  other programs read the file" (decided 2026-12-01).

## Plan

### Breve first: what is lost today

Running every spec and render fixture through the trip with `breve convert`
(2026-12-01) brought 5 of 45 back unchanged. Each loss and its fix:

| Lost | Fix |
|---|---|
| The instrument label (`Vn` comes back as `Vln`, from the abbreviation) | The part's `id` is the label; the reader takes a valid label from `id` first, then the abbreviation |
| `clef=` dropped from the header of a fragment's instruments | The reader writes the clef it reads in the first measure into the instrument |
| A movement's title (comes back as `^"Allegro"`) | Written as bold, larger `<words>` above the movement's first bar; the reader takes bold words at a movement's start as its title |
| Tempo text (`tempo=72 "Andante"` comes back as words on a voice) | The words and the `<metronome>` in one `<direction>`; the reader joins them into one tempo |
| Reminders (`...cresc(`, `...rit(`, clef reminders) | A written convention the reader recognises, as the bracketed metronome mark already is: reminder words in parentheses; a clef reminder is the clef again with `print-object` unchanged |
| A fermata on the tempo line moves to the note | Written as a `<fermata>` in a direction-free `<barline>`, or on every staff's note at that beat, which the reader puts back on the tempo line |
| Counted repeat words (`^"Play 3 times"`) | The reader drops the words the writer adds beside `times=`, since `times` carries the count |
| Nested tuplets read as a gap (`3{3{…} …}`) | A reader bug: nested `<time-modification>` and `<tuplet>` levels are taken together |

Which of these needs MusicXML evidence and which is a convention goes in
`docs/musicxml.md`, in a new "Round trips" section.

### Breve → MusicXML → Breve

- `crates/breve/tests/musicxml_roundtrip.rs`:
  - **Every fixture:** for each fixture in `spec/`, `render/` and
    `canonical/`, reading the written MusicXML prints the same canonical
    Breve. A fragment is compared bar for bar, without its header.
  - **Generated scores:** a proptest uses the `common::generate` scores. Its
    coverage test already checks that they reach every construct, which
    gives "every construct in the spec". The round trip is the identity on
    300 of them. Any construct the trip can't keep fails here; it is not
    exempted.

### MusicXML → Breve → MusicXML

- **The corpus:** I find candidate public-domain or CC0 MusicXML scores (from
  IMSLP, CPDL, or the music21 Bach chorales), some of them `.mxl`, and
  you approve them before they're added. They go in
  `tests/fixtures/musicxml/corpus/` with a `README.md` giving each score's
  source and licence.
- **Comparison:** a small extractor in the test reads both files with
  roxmltree into a list of events per part:
  - what is compared: a note's pitch, onset and length, its tie, and its
    dynamic and articulation marks;
  - what is not compared: anything the first read reported as skipped
    (story 024's report says what that is).
  
  The original file and the rewritten one must give the same lists.
- **Stability:** reading the rewritten file gives the same Breve as the
  first read.

### Done when

Both tests pass, the corpus README is written, and the losses table above is
emptied into `docs/musicxml.md` as conventions.

## As built

The conventions, each loss's fix, are in `docs/musicxml.md`, "Round trips".

- **Writer:**
  - part `id`s are the instrument labels;
  - `identification` carries `breve-staves`, `breve-inferred-clefs` and
    `breve-ext` fields; `ext midi program` is each part's `<midi-program>`;
  - a score with no bars writes its staves, clefs and transposition in one
    empty measure; a staffless fragment's `tempo:` lines are written, its
    measures filled with `<forward>`;
  - in a score with movements every measure is numbered `M.N`;
  - tempo text shares its metronome's direction;
  - a forced natural is a cautionary natural;
  - `id`s mark tempo-line fermatas (`tempo-`), `dyn:` line directions
    (`dyn-`) and spans continued from before or past a fragment's edge
    (`cont-`); a tempo fermata on no note is a `fermataAbove` symbol;
  - nested tuplets state each level's ratio;
  - a spacer is an invisible rest, not `<forward>`, so a triplet of spacers
    (or a line of nothing else) survives;
  - a bar where a verse is only holds writes them as `extend` lyrics;
  - a direction at a note in a voice other than the staff's first names its
    `<voice>`;
  - a trill line going on past the end marks its last note's `ornaments`
    (`cont-onward`, or `cont-both` with a continued one);
  - a trill line's sign and a `!tr` on its first note are two `trill-mark`s;
  - a continued span or leading tie on a voice starting in a later bar, and
    a span on grace notes, are kept in Breve's own files;
  - a span continued from before is known by where it starts (voice, bar,
    position), and one going on past the end by the stop that says so, in
    whatever bar its voice ends;
  - span `number`s are per element, and reused within a measure only along
    one voice (or one staff's beat-placed directions), since a measure is
    written staff by staff, not in time order;
  - the concert key is read from a part that does not transpose; where all
    do and the key was respelt, a `breve-keys` field gives it;
  - tempo-line text is marked `tempo-`, so it is told from a note's text;
  - every file is signed `<encoding><software>Breve</software>`, so the reader
    trusts its `measure="yes"` (a whole rest filling a 4/4 bar stays `r/1`).
- **Reader:** takes all of that back, and also: movements from `M.N`
  numbers (the movement's title from its bold, large words; the implied
  light-heavy barline dropped; `movement-title` no longer the score's title
  when there are movements); a parenthesised metronome at the first beat, in a
  direction marked `cont-tempo`, as `...tempo=` (unmarked, it is editorial:
  Dvořák's Op. 96 opens with one); `(f)` words there as `...f`; "Play N times" beside `times=`
  dropped; chord symbols sharing a beat all kept (the first part's with any
  there), which `71g` had silently lost; a slur starting and stopping on one note kept; of spans ending
  in a fragment's last bar, the one ending last is the one going on; a clef between grace notes and their note kept there; a tie stop on a voice's first note as `~`; enharmonically written
  transposed parts respelt; technique changes between grace notes and their
  main note kept there.
- **Found by the corpus:** a chord tied in only some notes is reported (Breve
  ties a chord whole); a trill line starting and stopping on one note is
  that note's trill, except in a file Breve wrote; empty words no longer leave stray spaces; a span lost
  across voices is reported at its start's bar.
- **Tests:**
  - `tests/musicxml_roundtrip.rs`: every spec, render and canonical fixture
    (a fragment compared as `print_range` of all its bars, which states what
    is in force at its start), and 300 generated scores;
  - `tests/musicxml_corpus.rs`: the 11 OpenScore files compared on pitch,
    onset, length, tie, articulations and dynamics outside bars with music
    dropped, and read again to the same Breve.
- **Fixtures:** the written goldens re-blessed (ids, fields); read fixtures
  changed where readings improved (`ext midi program` from `52a`, `24e`'s
  staff change after its grace note, `21b` and `11d` reporting partial chord
  ties, `31f` without a stray space, the dropped symbol's glyph named in
  `31a`).
- **Language change (decided 2026-12-01):** the same item twice at one beat
  of a beat line (`@3 !ferm !ferm`) is invalid (spec sections 15 and 16,
  `ProblemKind::Repeated`); the MusicXML reader drops and reports a repeat,
  and the generator no longer makes one.
- **The sweep:** `roundtrip-sweep` runs 5000 generated scores without
  stopping, groups failures by what changed and shrinks one example of each.
  It found 127 failures in 36 kinds; all are fixed, each with a test.
- **Limits kept:** a reminder is read only at a fragment's first beat; an
  `id`-marked convention is only as good as the file keeping its `id`s.
- **Found later, by CI's proptest** (2026-12-01): two texts on one tempo
  beat came back in the other order when the first was placed below
  (`_"rall." "dolce"`). Only a beat's first text shares a tempo's direction,
  and only when it is placed above; every other text has its own.

