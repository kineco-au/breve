# Fragment context: what is in force at a fragment's first bar?

**Decided 2026-11-30: A**, `...` reminders where each belongs: `...<f>` before a staff's first note, `...tempo=72` at `@1` of the tempo line.

A read of bars 10–11 of a score. Earlier bars set the tempo (72) and the
violin's dynamic (f); nothing in bars 10–11 repeats them. A fragment already
states the key and meter on its first bar, each staff's clef on its first line
(`<clef=…>`), and spans and ties cut at its start (`...cresc(`, `~F#5`). The
question is the rest: the dynamic and tempo in force.

Whatever is written as context is a reminder, not a marking: writing the
fragment back does not add a new f at bar 10, and drawn, it shows as a courtesy
mark in brackets. Leaving it out loses it from previews and from the agent
reading the fragment.

My recommendation is A.

## A — `...` reminders where each belongs

`...<f>` before the violin's first note and `...tempo=72` at `@1` of the tempo line: the same `...` that already marks a span continued from before (`...cresc(`), so one sign means "in force from before the fragment". Each reminder sits on the line it belongs to.

```breve
bar 10 key=D meter=4/4
tempo: @1 ...tempo=72
Vn: <clef=treble> ...<f> A4/2 B4/4 C#5

bar 11 barline=final
Vn: D5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="2s" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="10"><staff n="1"><layer n="1"><note pname="a" oct="4" dur="2"/><note pname="b" oct="4" dur="4"/><note pname="c" oct="5" dur="4" accid.ges="s"/></layer></staff><tempo staff="1" tstamp="1" mm="72" mm.unit="4" midi.bpm="72" place="above">(<rend glyph.auth="smufl">&#xE1D5;</rend> = 72)</tempo><dynam staff="1" tstamp="1" place="below">(f)</dynam></measure><measure n="11" right="end"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## B — A context line

One `context:` line after the first bar line lists everything in force: `tempo=72 Vn=f`. All of it in one place and plainly not music, but a new line type, staff names repeated inside it, and a second way to say what spans and clefs already say in place.

```breve
bar 10 key=D meter=4/4
context: tempo=72 Vn=f
Vn: <clef=treble> A4/2 B4/4 C#5

bar 11 barline=final
Vn: D5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="2s" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="10"><staff n="1"><layer n="1"><note pname="a" oct="4" dur="2"/><note pname="b" oct="4" dur="4"/><note pname="c" oct="5" dur="4" accid.ges="s"/></layer></staff><tempo staff="1" tstamp="1" mm="72" mm.unit="4" midi.bpm="72" place="above">(<rend glyph.auth="smufl">&#xE1D5;</rend> = 72)</tempo><dynam staff="1" tstamp="1" place="below">(f)</dynam></measure><measure n="11" right="end"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## C — Leave it out

A fragment gives key, meter, clefs and cut spans, and nothing else. Simplest, but a preview of bar 10 shows no dynamic or tempo, and an agent editing it does not see that the violin is playing loudly.

```breve
bar 10 key=D meter=4/4
Vn: <clef=treble> A4/2 B4/4 C#5

bar 11 barline=final
Vn: D5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="2s" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="10"><staff n="1"><layer n="1"><note pname="a" oct="4" dur="2"/><note pname="b" oct="4" dur="4"/><note pname="c" oct="5" dur="4" accid.ges="s"/></layer></staff></measure><measure n="11" right="end"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

