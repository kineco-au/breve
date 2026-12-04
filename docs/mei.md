# MEI output

`breve::mei::write(&Score) -> String` writes a score or fragment as MEI 5.1
(story 032). It is how Breve is rendered: Verovio reads MEI natively (the
[rendering proposal](proposals/rendering.md), option B). The XML is written
with `quick-xml`, through a small element tree (`mei/xml`).

Each construct has one encoding, so that the output can later be narrowed to
a profile, if the [MEI parity proposal](proposals/mei-parity.md) chooses one.

## Mapping

| Breve | MEI |
|---|---|
| Header | `meiHead/fileDesc/titleStmt` with `title` and `composer`, and an empty `pubStmt`; a fragment has an empty `title` |
| `sounds=` | Drawn at written pitch by default (`write`; `write_with` and `PitchMode::Concert` for concert pitch): the staff's notes and key move by the inverted interval, the key re-spelled past seven accidentals with its notes following; `staffDef` gets `keysig`, `trans.diat` and `trans.semi` (what sounds), and a key change adds a `staffDef` with the staff's own `keysig` |
| `group`, `subgroup` | Nested `staffGrp symbol="bracket"` and `symbol="bracketsq"`, `bar.thru="true"` |
| Instruments and staves | `scoreDef/staffGrp`; a `staffDef` per staff, numbered in score order, with the instrument's `name=` as `label` and its `abbr=` as `labelAbbr`; a multi-staff instrument is a nested `staffGrp symbol="brace" bar.thru="true"` carrying both |
| Title and composer (story 042) | `pgHead func="first"`: the title centred and large, the composer right; `pgHead func="all"` for the later pages: the title small and centred, the page number right (`num label="page"` holding `#`, which Verovio fills in). MEI's `alt1`/`alt2` would put the number at the outer edge, but Verovio 6.4.1 draws only `first` and `all`. A fragment has neither |
| Clefs | `treble` G2, `bass` F4, `alto` C3, `tenor` C4, in the `staffDef` from the header, or from the clef change opening a fragment's first line; a staff with neither is bass if its notes average below middle C, else treble. A change mid-line is a `clef` element in the layer |
| Key and meter | `keysig` (`0`, `2s`, `3f`) and `meter.count`/`meter.unit` on the first `scoreDef`; a change is a `scoreDef` before its measure |
| A bar | `measure n xml:id="m{index}"`, with `metcon="false"` when it has `len=` |
| Repeats and barlines | `left="rptstart"`; `right="rptend"`, else `dbl`, `dashed` or `end` from `barline=` |
| Endings | Each ending's bars inside `ending n label="1.–4."` in the section, any `scoreDef` change with them |
| Rehearsal marks, labels, exits, jumps, counts | Above staff 1: `reh` with a boxed `rend` at beat 1; `repeatMark func="segno"` or `"coda"` at beat 1; at the last event of the top voice, `repeatMark` "To Coda" or "Fine", `daCapo` or `dalSegno` with "D.C."/"D.S.", "al Coda"/"al Fine", "(con rip.)"; `dir` "Play N times" for a repeat played more than twice |
| A voice | `staff n` / `layer n`; a staff with no line in a bar gets an `mRest` |
| Note, chord, rest, spacer, `R` | `note` (`pname`, `oct`, `dur`, `dots`), `chord` of `note`s, `rest`, `space`, `mRest` |
| Accidentals | `accid` where a sign prints, `accid.ges` where the key, an earlier note in the bar or a tie already gives it; a forced `n` always prints |
| Tuplets, grace notes | `tuplet num numbase`; `grace="acc"`, unslashed: MEI's `unacc` is the slashed acciaccatura. Slashed grace notes (`{/…}`) are story 066 |
| Movements (story 067) | One `mdiv n label` per movement, each with its own `score` and `scoreDef` (key, meter and the clefs in force at its first bar; its IDs suffixed `-m2`, …); the title as a bold `dir` over the movement's first bar, since Verovio draws no heading for an `mdiv`. Page heads only in the first |
| Tremolos | `bTrem unitdur` around a repeated note or chord, `bt{event index}` as its ID; `fTrem unitdur` around two alternating, `ft{first event index}`, never inside a tuplet bracket. Unmeasured: `unitdur="32" form="unmeas"`, drawn with three strokes. Story 091 |
| Beams (derived) | `beam` around each group the rule below finds, inside its `tuplet` where there is one; `b{event index}` as its ID |
| `~` | A `tie` per pitch the next note or chord shares; `tie="i"` on a note tied out of the document, `tie="t"` on one tied into it (`~F#5`) |
| `~gliss`, `~port` | `gliss`, with `type="port"` for a portamento |
| `!stacc` `!stacciss` `!ten` `!acc` `!marc` | `artic` on the note or chord |
| `!ferm` `!tr` `!turn` `!mord` `!arp` | `fermata`, `trill`, `turn`, `mordent`, `arpeg` |
| A dynamic or text before an event | `dynam`, `dir` with `place` from `^` or `_` |
| Lyrics | `verse n` with `syl` in the note or chord; `wordpos` (`i`, `m`, `t`) from the joins along the voice, `con="d"` on a joined syllable, `con="u"` on one a hold extends; a hold writes nothing |
| `<pizz>`, `<arco>`, `<mute=on>`, `<mute=off>` | `dir` above the next event: "pizz.", "arco", "con sord.", "senza sord." |
| `<breath>`, `<caesura>` | `breath`, `caesura` at the end of the event before them (`tstamp`) |
| `<staff=Pf.L>` | `staff` on each following `note` and `chord` of the line |
| Note-line spans | `slur`; `hairpin form="cres|dim"`; `trill extender="true"`; `octave dis="8" dis.place`; `pedal dir="down" form="line"` — all with `startid` and `endid` |
| `dyn:` lines | `dynam` and `hairpin` with `staff`, `layer`, `tstamp` and `tstamp2` |
| `tempo:` line | `tempo` with `midi.bpm`, `mm` and `mm.unit`, holding its text and the mark written out ("Andante ♩ = 72", the note as SMuFL in a `rend`, since Verovio draws only a tempo's text); `tempo` for `a-tempo`; `fermata` on every staff; `dir extender="true"` holding `rit.` or `accel.` |
| `chords:` line | `harm` on the top staff |

IDs are deterministic: `m{bar index}`, `e{event index}`, and
`e{event index}-{n}` for a chord's notes. Control events carry `staff`, and
those placed by beat use `tstamp`: beats of the meter's unit counted from 1, as
Breve's `@` positions are, to four decimal places where they do not terminate.
`tstamp2` is `{bars later}m+{beat}`.

## Beams

Breve has no beaming syntax (`SPEC.md` section 20), so the writer derives
beams from the meter (story 045, `crates/breve/src/beam.rs`), using story
014's levels (`docs/spelling.md`), counted from a pickup's real beats:

1. A note or chord of an eighth or shorter can be beamed. A longer note, a
   rest, a spacer, a bar rest, a tuplet or a grace group breaks a beam.
2. Each beamable note belongs to the beat its onset falls in, and consecutive
   beamable notes in one beat form a run.
3. Neighbouring runs in the same group, the level between bar and beat (half a
   bar of 4/4 or 12/8), join when both hold only plain eighths. So four
   eighths beam across a half bar of 4/4, never across the middle; with
   sixteenths or dotted values the beam stops at the beat. Meters without a
   group (2/4, 3/4, 6/8) beam by the beat.
4. A run of one note keeps its flag.
5. Inside a tuplet, consecutive beamable notes are beamed whatever the beat. A
   grace group of two or more beamable notes is beamed on its own.
6. Clef and staff changes do not break a beam; a beam across staves is drawn
   by Verovio.

A slur whose ends are drawn on different staves (`<staff=…>`) carries
`curvedir`, toward the staff its voice belongs to: `below` for a left hand
reaching into the right, `above` for the reverse. Left to itself, Verovio
draws such a slur across the beam, or above the upper staff where it reads
as a second tie.

The MusicXML writer does not write beams; programs that read MusicXML beam
on their own.

## Parts

`MeiOptions { part: true }` writes a player's part (story 044) from a score cut
down to one instrument by `breve::part`, which keeps that instrument's staves,
the header, the `tempo:` and `chords:` lines, and each `ext` line's values for
it alone. A part differs from a score in three ways:

- **Multi-bar rests:** a run of two or more bars in which every voice is only
  rests (`R` or rests filling the bar, with no mark, dynamic or text) is one
  `measure` holding a `multiRest num="N"`, numbered as its first bar. The first
  bar of a run may carry what starts a bar: a rehearsal mark, a repeat start, a
  label, a tempo or chord. A run stops before a bar that carries any of these
  or changes key or meter, and after a bar that ends with a barline, a repeat
  end, a jump or an exit. Bars in an ending are never combined. Multi-bar rests
  are drawn, never stored.
- **Page heads:** the instrument's name is at the top left of the first page
  and of every later page.
- **No staff label:** the name is in the page heads, so neither `label` nor
  `labelAbbr` is written.

## Breaks

`write_laid_out` takes a layout and writes `<sb/>` or `<pb/>`
before each bar it breaks at, with IDs `sb-{bar}` and `pb-{bar}`. In a part,
a multi-bar rest stops at a break.

## What MEI loses

- `rit( to=56`: the tempo reached is not kept.
- A span continued from before a fragment (`...`) starts at its line's first
  event, or at beat 1 of the first bar on a beat line.
- A span with no end ends at its line's last event, or at the end of the last
  bar.
- A fragment with no staves, such as a `tempo:` line alone, gets one placeholder
  staff to hang its control events on.

Every element written has an `xml:id`: events as above, control events
`c{n}` in document order, and the structure (`mdiv`, `score`, `scoredef`,
`staffdef-{n}`, `m{bar}-s{n}-l{voice}` and so on). Rendering relies on it
([`rendering.md`](rendering.md)).

## Tests

`crates/breve/tests/mei.rs` compares each spec example with its golden file in
`tests/fixtures/mei/` (regenerated by the `mei-fixtures` script, then reviewed),
validates the golden files and MEI written from 50 generated scores against
the MEI 5.1 CMN schema with `xmllint`, and checks each construct's markup.
Whether Verovio draws it correctly is story 040's.
