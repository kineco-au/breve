# LilyPond

`breve::lilypond` reads a LilyPond file into the score model (story 115): the
part of the language engraved scores use, from LilyPond 2.6 on. It writes
nothing: LilyPond is read only. There is no new dependency.

```rust
pub fn read(text: &str) -> Result<Import, ReadError>;
pub fn read_with(text: &str, includes: &dyn Fn(&str) -> Option<String>) -> Result<Import, ReadError>;
```

`read_with` reads each file the text includes by name through `includes`;
`read` finds none. The command line reads them from beside the input file:
`breve convert piece.ly piece.breve --from lilypond --to breve`. Through
`import::read_with`, `Format::LilyPond` and the `.ly` extension do the same.

`ReadError` is one of:

| Error | When |
|---|---|
| `Syntax(ParseError)` | The file does not parse: its file (for an included one), line, column and why |
| `Version(v)` | `\version` is before 2.6 |
| `Empty` | No music in it |
| `Invalid(why)` | The score read is not valid Breve |

What Breve cannot hold, and what the reader passes over, is in
`Import::skipped`, as for MusicXML and MIDI: music as `Kind::Music`, layout
(`\override`, `\stemUp`, `\paper`, Scheme that only sets out the page) as
`Kind::Layout`.

## How it reads

`crates/breve/src/lilypond/` reads in four stages:

1. **Scanner** (`scan.rs`): characters, `%` and `%{ %}` comments, names,
   strings, numbers; a `#` Scheme datum skipped whole, `#{ … #}` included.
2. **Parser** (`parse.rs`, `ast.rs`, `pitch.rs`): LilyPond's own tree.
   Variables are kept as they are assigned and used in place; durations
   carry over in the order written; note names are read in the file's
   language (`\language`, or the `\include "english.ly"` of older files).
   Anything else, an unknown command or a Scheme expression, is kept as
   *skipped* with what it was, to be reported.
3. **Evaluator** (`eval.rs`): the tree walked in time. `\relative` and
   `\transpose` give each note its pitch; contexts become parts, staves and
   voices; notes and directions land at moments from the start; the bars
   are cut from `\time`, `\partial`, cadenzas and repeats.
4. **Timeline** (`crates/breve/src/timeline.rs`): the evaluator fills the
   notated timeline the MusicXML reader also fills, whose second stage
   spells values, splits notes across barlines and makes the score. So a fix
   to either reader's second half is a fix to both.

## What is read

| LilyPond | Breve |
|---|---|
| `\header`: `title`, `opus`, `composer`; a `\score`'s `piece` | `title` (with the opus after a comma), `composer`; a movement's title |
| Several `\score`s | Movements, in order |
| `\score` with `\midi` and no `\layout` | Passed over (a score to play) |
| A `\score` in an included file | Passed over when the main file has its own |
| Pitches, absolute, `\relative` (with or without a pitch), `\fixed`, `=` octave checks | As spelled; a failed check corrects the octave and is reported |
| `\transpose`, `\transposition` | Pitches moved; a transposing instrument's `sounds=`, its notes at concert pitch |
| Durations, dots, `*n/m`, `\breve` | Lengths, spelled as written values |
| `r`, `R` (`R1*4`), `s`, `\skip` | Rests, bar rests, time with nothing written |
| `< >`, `q` | Chords |
| `~`, `( )`, `\( \)` | Ties, slurs, phrasing slurs; `^` and `_` give a slur's side |
| `\p` … `\ffff`, `\sf`, `\fp` and the like | Dynamics |
| `\<`, `\>`, `\!`, `\cresc`, `\dim`, and before 2.8 `\cr`, `\decr`, `\rc` | Hairpins |
| `-.`, `->`, `-^`, `--`, `-!`, `\fermata`, `\trill`, `\turn`, `\mordent`, `\arpeggio`, `\portato` | Marks (`\portato` as tenuto and staccato) |
| `^"text"`, `_\markup { … }` | Text above or below; markup's words joined |
| `\grace`, `\acciaccatura`, `\appoggiatura`, `\slashedGrace`, `\afterGrace` | Grace notes (after-grace notes at the end of the note) |
| `\tuplet a/n`, `\times n/a`, `\tuplet … group`, `\tupletSpan`, `tupletSpannerDuration` | Tuplets; a long run of one value is bracketed a group at a time |
| `\repeat volta n` with `\alternative` | Repeats and endings |
| `\repeat unfold`, `percent` | Written out; each pass reads the written music again, so `\relative` gives every pass the same pitches |
| `\repeat tremolo` | A one-note or two-note tremolo |
| `\key`, `\time`, `\partial`, `\clef`, `\bar`, `\tempo`, `\mark` | Key, meter, pickup, clef, barline, tempo, rehearsal mark |
| `\cadenzaOn` … `\cadenzaOff`, `measurePosition` set below 0 | A longer bar; the barline moved |
| `\ottava`, `\sustainOn`/`Off`, `\glissando`, `\startTrillSpan`, `\breathe` | Octave lines, pedal, glissando, trill line, breath mark |
| `\new Staff`, `\context Staff = "x"` | A part, or a staff of one |
| `PianoStaff`, `GrandStaff` | One instrument of several staves; a group of instruments when two or more of its staves name their own |
| `StaffGroup`, `ChoirStaff` | `group`, and inside one `subgroup` |
| `Voice`, named or not; `<< … \\ … >>` | Voices |
| `\change Staff` | Cross-staff notes |
| `instrumentName`, `shortInstrumentName`, before 2.10 `instrument`, `instr` | The instrument's name and label |
| `\lyricmode`, `\addlyrics`, `\lyricsto`, lyrics timed by their own durations | Lyrics, with hyphens, extenders, skips and verses; melismas under slurs, ties and `\melisma` |
| `\tag`, `\keepWithTag`, `\removeWithTag` | Music kept or left out by tag |
| A music function the file defines whose body is `#{ … #}` | Expanded, its arguments in place of its parameters |
| `\include` | LilyPond's own files passed over (a language file sets the language); others read through `includes` |

### How things are named and placed

- **Voices.** Music side by side in `<< >>`: the first part with notes keeps
  the voice in force, each later one is a voice of its own, named by its
  staff and place as LilyPond's are, so the same `<< \\ >>` written again
  uses the same voices. A part with no notes, such as `\global` or a line of
  dynamics, shares the voice in force.
- **Spacers.** A spacer's dynamics, hairpins and text are directions at its
  moment, on a voice of the staff that starts a note there; `s1*0^"dolce"`
  hangs text on a moment of no length.
- **Instruments with no name.** When no staff names its instrument, the
  instruments Mutopia's `mutopiainstrument` lists (`Voice, Piano`) name them
  in order if there is one each; otherwise an unnamed piano staff is
  `Piano`.
- **Defaults.** A staff with no clef is treble, the first bar is 4/4 in C
  major unless the music says otherwise, and text with no side is above.
- **Rehearsal marks.** `\mark \default` letters A, B, … in time order,
  without I unless `markFormatter` is an alphabet one; `\mark #n` sets the
  count. A mark or tempo written in every part is one.
- **Bars.** A bar ends where the music ends, so a piece that starts with a
  pickup ends with the short bar that balances it.

## Versions

Files from LilyPond 2.6 on are read, which is about 97% of Mutopia. The old
forms they use are read too: `\times`, old repeat bar names (`"|:"`,
`":|"`), the `instrument` property, `\setTextCresc`, `\cr` and `\decr`,
`\simultaneous` and `\sequential`, `\tupletSpan`. A file whose `\version` is
2.4 or earlier is refused, naming its version. A file with no `\version` is
read as current LilyPond.

## What is skipped

Breve has no place for these, and each is reported:

- Scheme expressions, and music functions whose body is Scheme (their music
  arguments are read in turn).
- Layout: `\override`, `\set` of a layout property, `\once`, `\tweak`,
  `\shape`, stem and tie directions, `\paper`, `\layout`.
- Chord names and figured bass (`\chordmode`, `\figuremode`, and their
  contexts). Drum notation is read ([percussion](percussion.md)).
- Quarter tones, read as the nearest semitone; an octave clef (`"G_8"`),
  read without its octave; `\pitchedTrill`'s second pitch; ornaments Breve
  has no mark for, such as `\prall`.

## Tests

`crates/breve/tests/lilypond_read.rs` has a test for each form above. The
library's LilyPond pieces (`library/sources/{name}.ly`, or
`library/sources/{name}/` with its `{name}.ly` and the files it includes)
are the fixtures: each reads as `tests/fixtures/lilypond/{name}.breve`, its
skipped list as comments at the top. `cargo run-script lilypond-fixtures`
rewrites them; review the diff.

`cargo run-script lilypond-sample` reads the 200 Mutopia pieces listed in
`tests/fixtures/lilypond-sample.txt`, drawn at random from Mutopia's 2,049,
from a checkout at the listed commit (fetched into `out/mutopia`, or
`MUTOPIA`). It writes what each read as, refused or skipped to
`out/lilypond-sample.txt`, and fails if fewer than 80% read.
