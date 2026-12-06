# The library

Scores the server imports the first time it starts with them (story 090),
and the test set for real music: every piece is read, validated, written in
every format, drawn and played by the tests. The OpenScore `.mxl` sources are
also the MusicXML-first round-trip corpus (story 023).

All the music is long out of copyright. Each encoding's licence is below:
- **CC0** (public domain) for OpenScore;
- **public domain** for the Mutopia pieces, but for Brahms's *In stiller
  Nacht*, which is **CC BY 4.0**: its credit is in the table below and
  stays with the converted Breve.

None is under a share-alike licence, so the converted Breve carries no terms
beyond that credit.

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
| `schumann-ich-grolle-nicht` | Schumann, Ich grolle nicht, from Dichterliebe, Op. 48 | [Mutopia 309](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=309) | Public domain |
| `schubert-an-die-musik` | Schubert, An die Musik, D. 547 | [Mutopia 1001](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=1001) | Public domain |
| `brahms-in-stiller-nacht` | Brahms, In stiller Nacht, WoO 33 No. 42, for choir | [Mutopia 1709](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=1709), encoded by Klaus Rettinghaus | CC BY 4.0 |
| `tallis-o-nata-lux` | Tallis, O nata lux de lumine, for choir | [Mutopia 949](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=949) | Public domain |
| `bach-nun-komm` | Bach, chorale Nun komm, der Heiden Heiland (371 Chorales, No. 28) | [Mutopia 982](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=982) | Public domain |
| `beethoven-ode-to-joy` | Beethoven, Ode to Joy, a hymn setting from Symphony No. 9 | [Mutopia 528](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=528) | Public domain |
| `schubert-d703` | Schubert, String Quartet No. 12 in C minor, D. 703 "Quartettsatz" | [Mutopia 1196](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=1196) | Public domain |
| `beethoven-op18-4-3` | Beethoven, String Quartet in C minor, Op. 18 No. 4: III. Menuetto | [Mutopia 792](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=792) | Public domain |

## How it is made

- **`sources/`** holds each original, as downloaded on 2026-12-01:
  - OpenScore's compressed MusicXML (`.mxl`), from the corpora's `main`
    branches;
  - Mutopia's LilyPond source, as of 2026-12-06: `{name}.ly` when it is
    one file, else `{name}/` with the main file renamed `{name}.ly` and the
    files it includes. These are also the LilyPond reader's fixtures
    (story 115).
- **`{name}.header`** gives a piece's title and composer where its file has
  none or names its collection, edition or arranger rather than the piece.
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
- **LilyPond:** layout (overrides, stem and tie directions, page breaks),
  Scheme, figured bass, and slurs on grace notes. The Mutopia pieces were
  first read from Mutopia's MIDI, and since story 115 from their LilyPond
  source, which keeps their dynamics, articulations, slurs and names.

Two OpenScore songs first chosen, Schubert's *Erlkönig* and Schumann's *Im
wunderschönen Monat Mai*, were replaced. Their voice part is encoded as
"Clarinet in C".
