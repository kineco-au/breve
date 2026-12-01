# How are tremolos written?

Two kinds, both common in string and piano writing (the library's Debussy
quartet has 243, Schubert's *Erlkönig* 506), and both read today as plain
notes:

- **Repeated:** strokes through a note's stem mean "repeat it". Measured
  strokes give a value (one stroke eighths, two sixteenths, three
  thirty-seconds); three strokes usually mean "as fast as possible",
  unmeasured.
- **Alternating** (fingered): two notes, or chords, alternate, drawn with
  beams between them. The pair lasts as long as *one* of them: two half
  notes in a fingered tremolo fill a half note.

Every option below is drawn the same. Bar 1: C5 as sixteenths, then E5
unmeasured. Bar 2: G4 and B4 alternating in sixteenths for a half note, then
octave Gs repeated as eighths. Only the Breve differs.

## A — A mark with the value, a group for two notes

`!trem16` repeats a note in sixteenths, the value named as durations are
(`!trem8`, `!trem32`); `!trem` alone is unmeasured. `trem16{G4/2 B4/2}` is
two notes alternating, written at the value each shows, the group lasting
one of them, like the `3{…}` tuplet. Reads as what is played; the group
makes the shared duration explicit.

```breve
bar 1 key=C meter=4/4
Vn: C5/2!trem16 E5/2!trem

bar 2
Vn: trem16{G4/2 B4/2} [G4 G5]/2!trem8
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><bTrem unitdur="16"><note pname="c" oct="5" dur="2"/></bTrem><bTrem><note pname="e" oct="5" dur="2" stem.mod="3slash"/></bTrem></layer></staff></measure><measure n="2" right="end"><staff n="1"><layer n="1"><fTrem unitdur="16"><note pname="g" oct="4" dur="2"/><note pname="b" oct="4" dur="2"/></fTrem><bTrem unitdur="8"><chord dur="2"><note pname="g" oct="4"/><note pname="g" oct="5"/></chord></bTrem></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## B — Strokes counted, a connector for two notes

`!trem2` gives two strokes, as engraved (`!trem1`, `!trem3`, with three
meaning unmeasured by convention). Two notes alternate through a connector,
`G4/2~trem2 B4/2`, which then share one half note's time. Matches what the
page shows, but the stroke count must be read as a value, and a connector
that halves both notes' durations is new.

```breve
bar 1 key=C meter=4/4
Vn: C5/2!trem2 E5/2!trem3

bar 2
Vn: G4/2~trem2 B4/2 [G4 G5]/2!trem1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><bTrem unitdur="16"><note pname="c" oct="5" dur="2"/></bTrem><bTrem><note pname="e" oct="5" dur="2" stem.mod="3slash"/></bTrem></layer></staff></measure><measure n="2" right="end"><staff n="1"><layer n="1"><fTrem unitdur="16"><note pname="g" oct="4" dur="2"/><note pname="b" oct="4" dur="2"/></fTrem><bTrem unitdur="8"><chord dur="2"><note pname="g" oct="4"/><note pname="g" oct="5"/></chord></bTrem></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## C — Unmeasured only

One mark, `!trem`, and one group, `trem{G4/2 B4/2}`, always as fast as
possible. Shortest, but measured tremolos (a quaver pulse in an
accompaniment) cannot be told from unmeasured ones, and play wrongly.

```breve
bar 1 key=C meter=4/4
Vn: C5/2!trem E5/2!trem

bar 2
Vn: trem{G4/2 B4/2} [G4 G5]/2!trem
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><bTrem unitdur="16"><note pname="c" oct="5" dur="2"/></bTrem><bTrem><note pname="e" oct="5" dur="2" stem.mod="3slash"/></bTrem></layer></staff></measure><measure n="2" right="end"><staff n="1"><layer n="1"><fTrem unitdur="16"><note pname="g" oct="4" dur="2"/><note pname="b" oct="4" dur="2"/></fTrem><bTrem unitdur="8"><chord dur="2"><note pname="g" oct="4"/><note pname="g" oct="5"/></chord></bTrem></layer></staff></measure></section></score></mdiv></body></music></mei>
```
