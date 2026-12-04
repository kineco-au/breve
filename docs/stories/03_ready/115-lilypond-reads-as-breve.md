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

- [ ] Reads `\version`, `\header` (title, composer, opus), and the music:
      absolute and `\relative` pitches, durations and dots, rests and
      multi-bar rests, ties, slurs and phrasing slurs, chords (`< >`),
      `\key`, `\time`, `\clef`, `\partial`, `\bar`, `\tempo`.
- [ ] Dynamics, hairpins, articulations and ornaments, `\markup` text over
      or under a note, and `\grace`, `\acciaccatura`, `\appoggiatura`.
- [ ] `\tuplet` and `\times`, `\repeat volta` with `\alternative`, and
      `\repeat tremolo`, as Breve's repeats, endings and tremolos.
- [ ] Staves and voices: `\new Staff`, `PianoStaff`, `GrandStaff`,
      `ChoirStaff`, `StaffGroup`, `<< \\ >>` and named `Voice`s, with
      instrument names from `instrumentName` and transposing instruments
      from `\transposition`.
- [ ] Lyrics: `\lyricmode`, `\addlyrics` and `\lyricsto`.
- [ ] Variables (`melody = \relative c'' { … }`) are expanded where used;
      `\transpose` is applied; `\include` of LilyPond's own files is
      ignored, of a file beside it read.
- [ ] What it cannot read (Scheme expressions, `\override` and other layout,
      unknown music functions) is skipped and reported, as `--verbose`
      reports for the other readers; a file it cannot make a score of is
      refused with the line and column.
- [ ] `breve convert --from lilypond`, `.ly` by extension, and
      `import::read`.
- [ ] Measured on a sample of Mutopia's files across composers and
      instruments, kept as fixtures with their expected Breve; the share
      that read is recorded in As built.

## Open decisions

- How much of Mutopia must read for the story to be done: a share of a
  sample, or named pieces.
- Whether to read old syntax (`\times` is still read; `\octave`,
  pre-2.12 forms) or only what current LilyPond accepts.

## As built

Not started.
