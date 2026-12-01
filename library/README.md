# The library

Scores the server imports the first time it starts with them (story 090),
and the test set for real music: every piece is read, validated, written in
every format, drawn and played by the tests. The OpenScore `.mxl` sources are
also the MusicXML-first round-trip corpus (story 023).

All the music is long out of copyright. Each encoding's licence is below:
- **CC0** (public domain) for OpenScore;
- **public domain** for the Mutopia pieces.

None is under a share-alike licence, so the converted Breve carries no terms.

| File | Piece | Source | Licence |
|---|---|---|---|
| `haydn-op76-3` | Haydn, String Quartet in C major, Op. 76 No. 3 "Emperor" | [OpenScore String Quartets](https://github.com/OpenScore/StringQuartets) | CC0 |
| `mozart-k387` | Mozart, String Quartet No. 14 in G major, K. 387 | OpenScore String Quartets | CC0 |
| `beethoven-op18-1` | Beethoven, String Quartet No. 1, Op. 18 No. 1 | OpenScore String Quartets | CC0 |
| `schubert-d810` | Schubert, String Quartet in D minor, D. 810 "Death and the Maiden" | OpenScore String Quartets | CC0 |
| `dvorak-op96` | Dvořák, String Quartet No. 12, Op. 96 "American" | OpenScore String Quartets | CC0 |
| `debussy-op10` | Debussy, String Quartet in G minor, Op. 10 | OpenScore String Quartets | CC0 |
| `schubert-gretchen` | Schubert, Gretchen am Spinnrade, D. 118 | [OpenScore Lieder](https://github.com/OpenScore/Lieder) | CC0 |
| `schubert-forelle` | Schubert, Die Forelle, D. 550 | OpenScore Lieder | CC0 |
| `schubert-lindenbaum` | Schubert, Der Lindenbaum, from Winterreise, D. 911 | OpenScore Lieder | CC0 |
| `schubert-staendchen` | Schubert, Ständchen, from Schwanengesang, D. 957 | OpenScore Lieder | CC0 |
| `schumann-widmung` | Schumann, Widmung, from Myrthen, Op. 25 | OpenScore Lieder | CC0 |
| `bach-invention-5` | Bach, Invention No. 5, BWV 776 | [Mutopia 55](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=55) | Public domain |
| `chopin-op28-4` | Chopin, Prelude in E minor, Op. 28 No. 4 | [Mutopia 468](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=468) | Public domain |
| `chopin-op28-6` | Chopin, Prelude in B minor, Op. 28 No. 6 | [Mutopia 469](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=469) | Public domain |
| `beethoven-fur-elise` | Beethoven, Für Elise, WoO 59 | [Mutopia 931](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=931) | Public domain |
| `mozart-nachtmusik-1` | Mozart, Eine kleine Nachtmusik, K. 525: I. Allegro | [Mutopia 900](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=900) | Public domain |
| `bach-brandenburg-5-3` | Bach, Brandenburg Concerto No. 5, BWV 1050: III. Allegro | [Mutopia 548](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=548) | Public domain |
| `beethoven-symphony-7-2` | Beethoven, Symphony No. 7, Op. 92: II. Allegretto | [Mutopia 595](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=595) | Public domain |
| `beethoven-symphony-5-1` | Beethoven, Symphony No. 5, Op. 67: I. Allegro con brio | [Mutopia 941](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=941) | Public domain |

## How it is made

- **`sources/`** holds each original, as downloaded on 2026-12-01:
  - OpenScore's compressed MusicXML (`.mxl`), from the corpora's `main`
    branches;
  - Mutopia's MIDI (`.mid`), made by LilyPond from its engravings;
    Brandenburg No. 5's is the `score.mid` of its `-mids.zip`.
- **`{name}.header`** gives a piece's title and composer where its file has
  none (MIDI) or names its collection rather than the song.
- **The `library` script** writes `{name}.breve` from each source:
  - it converts with `breve convert`;
  - it puts in the header's title and composer, where there is a header.

  It also writes what each conversion could not hold to
  `skipped/{name}.txt`. Re-run it after changing a source, a header or the
  readers, and review the diff.

## What the conversions leave out

- **MusicXML:**
  - **Page and system layout** (`print`): most of each skipped list.
  - **Unusual dynamics and technical marks**, and slurs that cross voices.
- **MIDI:** notes, tempo, key and meter only. There are no dynamics,
  articulations or slurs beyond what the velocities and lengths give, and
  the instruments are named by their General MIDI programs.
- **Beethoven's Symphony No. 7:** the MIDI plays its horns as English horn
  (program 70), so they are named that way.

Two OpenScore songs first chosen, Schubert's *Erlkönig* and Schumann's *Im
wunderschönen Monat Mai*, were replaced. Their voice part is encoded as
"Clarinet in C".
