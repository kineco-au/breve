# MIDI fixtures

| Folder | What |
|---|---|
| `written/` | The writer's output for each spec example and render fixture: a readable dump (`.txt`) compared by the tests, and the file itself (`.mid`) to listen to. `midi-fixtures` rewrites both |
| `roundtrip/` | Breve that the writer writes and the reader reads back unchanged |
| `read/` | Real files and what each reads as: what was skipped as `%` comments, then the Breve (`midi-read-fixtures` rewrites the `.breve` files). Add any `.mid` here, run the script, and review its Breve |

Three files in `read/` are sequenced from engraved scores, from the
[Mutopia Project](https://www.mutopiaproject.org), each in the public domain:

| File | Piece | Mutopia id |
|---|---|---|
| `bach-bwv691.mid` | J. S. Bach, chorale prelude "Wer nur den lieben Gott läßt walten", BWV 691 | 1616 |
| `schubert-d120.mid` | F. Schubert, "Trost in Thränen", D 120 | 1578 |
| `mozart-k183-2.mid` | W. A. Mozart, Symphony No. 25, K. 183, second movement | 1381 |

`burton-aprivito-15.mid` is a played performance: "Aprivito No. 15", a live,
unedited piano improvisation by Alex Burton, from
[Zenodo record 19884052](https://zenodo.org/records/19884052), licensed
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). It is unchanged. Its
rubato has no tempo map, so it shows how a performance reads without beat
tracking.
