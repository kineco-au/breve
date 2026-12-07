# MIDI fixtures

| Folder | What |
|---|---|
| `written/` | The writer's output for each spec example and render fixture: a readable dump (`.txt`) compared by the tests, and the file itself (`.mid`) to listen to. `midi-fixtures` rewrites both |
| `roundtrip/` | Breve that the writer writes and the reader reads back unchanged, a drum set among it |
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

The `gmd-*.mid` files are drummers' performances from Magenta's
[Groove MIDI Dataset](https://magenta.tensorflow.org/datasets/groove)
(Gillick et al., 2019), licensed
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), unchanged but
renamed: `gmd-rock-92` is `drummer3/session2/23_rock_92_beat_4-4`,
`gmd-jazz-180` is `drummer1/session1/76_jazz-mediumfast_180_beat_4-4` and
`gmd-country-fill-114` is `drummer1/session2/26_country_114_fill_4-4`. They
show channel 10 read as a drum set (story 120).
