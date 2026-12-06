# 115 — LilyPond reads as Breve

**Epic:** D — Open formats · **Priority:** could · **Size:** L
**Depends on:** 013, 014, 067

## Story

As someone with music engraved in LilyPond, I want a `.ly` file read into
Breve, so that the large public body of LilyPond scores, the Mutopia
Project's above all, can be read, edited and converted like any other.

## Context

Story 034 writes LilyPond; nothing reads it. Mutopia's roughly 2,100 pieces
are LilyPond source, and today only their MIDI files can be read (the
library's Mutopia pieces are MIDI), which keeps notes, tempo, key and meter
but loses dynamics, articulations, slurs, lyrics and the written spelling.

LilyPond input is a programming language: variables, music functions,
`\include`, and Scheme anywhere. A full reader would be LilyPond itself.
This story reads the part of the language engraved scores use, measured
against Mutopia's files, and reports what it skips, as the MusicXML and MIDI
readers do. Mutopia's files span many LilyPond versions.

## Acceptance criteria

- [x] Reads `\version`, `\header` (title, composer, opus), and the music:
      absolute and `\relative` pitches, durations and dots, rests and
      multi-bar rests, ties, slurs and phrasing slurs, chords (`< >`),
      `\key`, `\time`, `\clef`, `\partial`, `\bar`, `\tempo`.
- [x] Dynamics, hairpins, articulations and ornaments, `\markup` text over
      or under a note, and `\grace`, `\acciaccatura`, `\appoggiatura`.
- [x] `\tuplet` and `\times`, `\repeat volta` with `\alternative`, and
      `\repeat tremolo`, as Breve's repeats, endings and tremolos.
- [x] Staves and voices: `\new Staff`, `PianoStaff`, `GrandStaff`,
      `ChoirStaff`, `StaffGroup`, `<< \\ >>` and named `Voice`s, with
      instrument names from `instrumentName` and transposing instruments
      from `\transposition`.
- [x] Lyrics: `\lyricmode`, `\addlyrics` and `\lyricsto`.
- [x] Variables (`melody = \relative c'' { … }`) are expanded where used;
      `\transpose` is applied; `\include` of LilyPond's own files is
      ignored, of a file beside it read.
- [x] What it cannot read (Scheme expressions, `\override` and other layout,
      unknown music functions) is skipped and reported, as `--verbose`
      reports for the other readers; a file it cannot make a score of is
      refused with the line and column.
- [x] `breve convert --from lilypond`, `.ly` by extension, and
      `import::read`.
- [x] About 15 named Mutopia pieces, public domain or CC BY, across piano,
      song, string quartet, choir and orchestra, read and are kept as
      fixtures with their expected Breve (`lilypond-fixtures` re-records
      them), and are added to `library/` from their `.ly` sources.
- [x] The eight pieces `library/` reads from Mutopia's MIDI are read from
      their `.ly` sources instead, under the same file names.
- [x] Files from LilyPond 2.6 on are read, with the old forms they use
      (`\times`, old repeat bar names such as `"|:"`, the `instrument`
      property, `\setTextCresc`); 2.4 and earlier are refused, naming their
      version.
- [x] A sample script fetches a listed random sample of about 200 Mutopia
      pieces and reports the share that reads and what each skipped; at
      least 80% read without being refused, and the share is recorded in As
      built.

## Plan

A module `crates/breve/src/lilypond/`, with no new dependency, in four
stages:

1. **Lexer:** notes, durations, commands, strings, `%` comments; `#` Scheme
   skipped as a balanced s-expression and reported.
2. **Parser:** LilyPond's own tree: assignments, `{ }` and `<< >>`,
   `\new`/`\context`, `\relative`, `\transpose`, `\repeat`,
   `\tuplet`/`\times`, `\grace`, lyric modes, `\header`, `\score`; `\layout`
   and `\paper` skipped as layout.
3. **Evaluator:** variables expanded, `\relative` octaves resolved,
   `\transpose` applied, into staves → voices → events at moments, with key,
   meter and clef changes; contexts LilyPond makes implicitly are made here.
4. **Timeline:** bars cut from `\time` and `\partial`, written values kept
   (a value crossing a barline split with `spell::spell`), into the notated
   timeline the MusicXML reader also fills, whose stage makes the score and
   the `Import` with its skipped list.

A LilyPond `^`/`_` on a slur or hairpin becomes its side (story 117).
Built in the order of the criteria, each with unit tests, then the
fixtures, the library pieces and the sample.

## Decisions

- **2026-12-06, one story,** not split, built in the order of the criteria.
- **2026-12-06, done when** about 15 named pieces read, kept as fixtures and
  added to `library/`, and at least 80% of a ~200-piece random sample reads.
- **2026-12-06, the library's Mutopia pieces re-read from `.ly`,** keeping
  their names, so they gain dynamics, slurs, articulations and spelling.
- **2026-12-06, LilyPond 2.6 and later,** replacing the first choice of
  2.14 once Mutopia was measured: of its 2,049 pieces 42% are 2.14 or later,
  43% 2.10–2.13 and 13% older, and three of the library's eight (2.11, 2.10,
  2.6) fall below 2.14. The older files differ in a few forms only. 2.6 and
  later is about 97% of Mutopia.
- **2026-12-06, the score-making stage shared with MusicXML:** the MusicXML
  reader's measure structures become a crate-internal notated timeline that
  both readers fill, and one stage makes the score from it, so LilyPond
  gets every fix MusicXML gets. Not a builder of its own (more code, the
  same logic twice), nor MusicXML text read back (skips named as MusicXML,
  errors without LilyPond's line and column).
- **2026-12-06, fixtures public domain or CC BY,** as `library/` takes them,
  with CC BY credits in the library's README.
- **2026-12-06, the LilyPond sources kept once,** in `library/sources/`
  (`{name}.ly`, or `{name}/` with the main file renamed `{name}.ly` and the
  files it includes); the fixture test reads them there, and only the
  expected Breve is in `tests/fixtures/lilypond/`.

## As built

- **`crates/breve/src/lilypond/`:** `scan.rs`, `parse.rs` with `ast.rs` and
  `pitch.rs`, and `eval.rs`, which fills `crate::timeline::Timeline`. The
  MusicXML reader's second half moved there (`timeline.rs`), and both
  readers make their score through it. How it reads, what it reads and what
  it skips are in [`docs/lilypond.md`](../../lilypond.md).
- **API:** `lilypond::read` and `read_with` (includes found by a callback);
  `import::Format::LilyPond`, `.ly` by extension, and `import::read_with`.
  `import::Format::writer()` replaces `From<import::Format> for
  export::Format`, as LilyPond is read and not written.
- **Command line:** `breve convert --from lilypond`, its includes read from
  beside the input.
- **Library:** 16 Mutopia pieces from their `.ly`: the eight that were read
  from MIDI (55, 468, 469, 931, 900, 548, 595, 941, their `.mid` removed),
  and Schumann's *Ich grolle nicht* (309), Schubert's *An die Musik* (1001)
  and Quartettsatz (1196), Beethoven's Op. 18 No. 4 Menuetto (792) and Ode
  to Joy (528), Bach's chorale *Nun komm* (982), Brahms's *In stiller Nacht*
  (1709, CC BY 4.0) and Tallis's *O nata lux* (949). They are the fixtures:
  `tests/fixtures/lilypond/{name}.breve`, rewritten by `lilypond-fixtures`.
  The `library` script reads `.ly` files and `{name}/` folders.
- **Sample:** `lilypond-sample` reads the 200 pieces of
  `tests/fixtures/lilypond-sample.txt`, drawn at random (seed 115) from
  Mutopia's 2,049 at commit `2144afd`: **196 of 200 read (98%)**. Two
  of the four refused have no music the reader reaches: Couperin's *Salve
  Regina* makes its scores with a Scheme function (`\includeScore`), and
  Hanon's *Virtuoso Pianist* is not yet looked into. The other two, Matiegka
  (1082) and Chopin's Ballade No. 1 (1959), make a score with a tuplet
  inside a grace group, which Breve does not allow; where it comes from is
  not yet traced (a tuplet written inside `\grace` is read without its
  bracket).
- **Found and fixed while building it:**
  - `\relative` inside `\repeat unfold`, percent repeats and tremolos is
    resolved from the written music on each pass, as LilyPond does, not
    carried on from the pass before.
  - Rehearsal marks are lettered in time order across all parts, without
    I unless `markFormatter` says otherwise; `\mark #n` resets the count.
  - Voices are named by staff and place, so a piece may have more than ten.
  - A two-note `\repeat tremolo` is written as MusicXML holds one: each
    note the pair's whole length, in a 2:1 tuplet.
  - `\tag #'a \tag #'b` tags its music with both.
  - `\include` inside music reads the file's music in place (Handel's
    HWV 197 and *Gloria* include each voice so).
  - Spacers carry their dynamics, hairpins and text as directions; no
    hidden notes are written.
