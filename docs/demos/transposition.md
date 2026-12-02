# Transposing instruments: how is the transposition declared?

**Decided 2026-11-30: B**, the interval it sounds at (`sounds=-M2`), kept over semitones; full scores drawn transposed by default, concert pitch as an option.

Breve is written at concert pitch, what sounds (`SPEC.md` section 7): the
clarinet and the violin below play the same notes, and are written the same.
A clarinet in B♭ sounds a major second below what its player reads, so its
part is printed a tone higher, in D major here. The header has to say so.

Two questions:

1. **How the header says it** (options A and B, both drawn as the player
   reads them).
2. **How a full score is drawn by default:** transposed, as the players read
   (the tradition, and how most published scores look), or at concert pitch
   (common in modern and film scores). The last column shows the concert view.
   A part is always drawn transposed. I suggest transposed by default, with a
   render option for concert pitch.

My recommendation for 1 is B: an interval says exactly what happens, including
the octave instruments, which a key name alone cannot.

## A — The key the instrument is in

`transpose=Bb`: the name players use ("Clarinet in B♭"). Short, but the key does not say which octave: a bass clarinet and a soprano clarinet are both in B♭ and sound a ninth and a second below, so octave instruments need more (`transpose=Bb-8`), as do piccolo and guitar, which are "in C" but sound an octave away.

```breve
breve 0.2
instrument Cl name="Clarinet in B♭" transpose=Bb
instrument Vn name="Violin"

bar 1 key=C meter=4/4
Cl: <clef=treble> C5/4 D5 E5 F5
Vn: <clef=treble> C5/4 D5 E5 F5

bar 2 barline=final
Cl: G5/1
Vn: G5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2" keysig="2s"><label>Clarinet in B♭</label></staffDef><staffDef n="2" lines="5" clef.shape="G" clef.line="2" keysig="0"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4" accid.ges="s"/><note pname="g" oct="5" dur="4"/></layer></staff><staff n="2"><layer n="1"><note pname="c" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/></layer></staff></measure><measure n="2" right="end"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="1"/></layer></staff><staff n="2"><layer n="1"><note pname="g" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## B — The interval it sounds at

`sounds=-M2`: sounds a major second below written. Every case is the same form: bass clarinet `-M9`, horn in F `-P5`, alto sax `-M6`, piccolo `+P8`, guitar `-P8`. Needs the interval names (P, M, m, A, d and a number), which every orchestrator knows.

```breve
breve 0.2
instrument Cl name="Clarinet in B♭" sounds=-M2
instrument Vn name="Violin"

bar 1 key=C meter=4/4
Cl: <clef=treble> C5/4 D5 E5 F5
Vn: <clef=treble> C5/4 D5 E5 F5

bar 2 barline=final
Cl: G5/1
Vn: G5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2" keysig="2s"><label>Clarinet in B♭</label></staffDef><staffDef n="2" lines="5" clef.shape="G" clef.line="2" keysig="0"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4" accid.ges="s"/><note pname="g" oct="5" dur="4"/></layer></staff><staff n="2"><layer n="1"><note pname="c" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/></layer></staff></measure><measure n="2" right="end"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="1"/></layer></staff><staff n="2"><layer n="1"><note pname="g" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## Either, drawn as a concert-pitch score

The same Breve under either option, with the score shown at concert pitch: the clarinet in C major with the violin. Parts would still be transposed.

```breve
breve 0.2
instrument Cl name="Clarinet in B♭" sounds=-M2
instrument Vn name="Violin"

bar 1 key=C meter=4/4
Cl: <clef=treble> C5/4 D5 E5 F5
Vn: <clef=treble> C5/4 D5 E5 F5

bar 2 barline=final
Cl: G5/1
Vn: G5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2" keysig="0"><label>Clarinet in B♭ (concert pitch)</label></staffDef><staffDef n="2" lines="5" clef.shape="G" clef.line="2" keysig="0"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/></layer></staff><staff n="2"><layer n="1"><note pname="c" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/></layer></staff></measure><measure n="2" right="end"><staff n="1"><layer n="1"><note pname="g" oct="5" dur="1"/></layer></staff><staff n="2"><layer n="1"><note pname="g" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

