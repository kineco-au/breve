# Jumps: D.C., D.S., Fine and Coda

**Decided 2026-11-30: B**, labels and go-to (`label=segno`, `exit=coda`, `goto=segno then=coda`, `label=coda`). Repeats inside the section jumped to are not played again unless the jump says `retake=yes`.

Repeats do not nest ([repeats](repeats)); a larger repeat is written with
jumps. This example has several repeats around one jump:

- bars 3–4, a plain repeat, starting at the sign 𝄋;
- bars 5–7, a repeat with first and second endings;
- D.S. al Coda at bar 9, back to the sign, through to "To Coda" in bar 8;
- the coda, bars 10–11, played three times, then bar 12.

The order of play depends on whether repeats are taken again after the D.S.:

| | Order |
|---|---|
| Repeats not taken again (the convention) | 1 2 · 3 4 3 4 · 5 6 5 7 · 8 9 · *D.S.* 3 4 · 5 7 · 8 · *Coda* 10 11 10 11 10 11 · 12 |
| Repeats taken again (`retake=yes`, "con rip.") | 1 2 · 3 4 3 4 · 5 6 5 7 · 8 9 · *D.S.* 3 4 3 4 · 5 6 5 7 · 8 · *Coda* 10 11 10 11 10 11 · 12 |

Without retaking, a repeat with endings jumps straight to its last ending (5 7).
The coda's own repeat is played either way: it was not played before the jump.

The printable signs are fixed: 𝄋, 𝄌, "To Coda", "Fine", and D.C. or D.S.,
each "al Fine" or "al Coda". Whatever Breve writes must come down to these.

My recommendation is A, with the convention as the default.

## A — Named signs and instructions

`mark=` puts a sign on a bar: `segno` and `coda` at its start, `to-coda` and `fine` at its end. `jump=` at the end of a bar is the instruction: `dc`, `ds`, `dc-fine`, `ds-fine`, `dc-coda`, `ds-coda`. One word per printed sign; validation checks that a `ds` has a segno before it, that `-coda` has a `to-coda` and a `coda`, and that `-fine` has a `fine`. Repeats are not taken again after the jump.

```breve
bar 1 key=C meter=4/4
Vn: C5/2 E5

bar 2 barline=double
Vn: G5/1

bar 3 mark=segno repeat=start
Vn: A5/4 G5 F5 E5

bar 4 repeat=end
Vn: D5/2 G5

bar 5 repeat=start
Vn: E5/4 F5 G5 A5

bar 6 repeat=end passes=1
Vn: B5/2 G5

bar 7 passes=2
Vn: A5/2 F5

bar 8 mark=to-coda
Vn: E5/4 D5 C5/2

bar 9 jump=ds-coda barline=double
Vn: D5/1

bar 10 mark=coda repeat=start
Vn: C6/2 G5

bar 11 repeats=3
Vn: E5/2 C5

bar 12 barline=final
Vn: C5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="2"/><note pname="e" oct="5" dur="2"/></layer></staff></measure><measure n="2" right="dbl"><staff n="1"><layer n="1"><note pname="g" oct="5" dur="1"/></layer></staff></measure><measure n="3" left="rptstart"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="4"/><note pname="g" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/></layer></staff><repeatMark func="segno" staff="1" tstamp="1" place="above"/></measure><measure n="4" right="rptend"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="2"/><note pname="g" oct="5" dur="2"/></layer></staff></measure><measure n="5" left="rptstart"><staff n="1"><layer n="1"><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/><note pname="g" oct="5" dur="4"/><note pname="a" oct="5" dur="4"/></layer></staff></measure><ending n="1" label="1."><measure n="6" right="rptend"><staff n="1"><layer n="1"><note pname="b" oct="5" dur="2"/><note pname="g" oct="5" dur="2"/></layer></staff></measure></ending><ending n="2" label="2."><measure n="7"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="2"/><note pname="f" oct="5" dur="2"/></layer></staff></measure></ending><measure n="8"><staff n="1"><layer n="1"><note pname="e" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="c" oct="5" dur="2"/></layer></staff><repeatMark func="coda" staff="1" tstamp="3" place="above">To Coda</repeatMark></measure><measure n="9" right="dbl"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="1"/></layer></staff><repeatMark func="dalSegno" staff="1" tstamp="1" place="above">D.S. al Coda</repeatMark></measure><measure n="10" left="rptstart"><staff n="1"><layer n="1"><note pname="c" oct="6" dur="2"/><note pname="g" oct="5" dur="2"/></layer></staff><repeatMark func="coda" staff="1" tstamp="1" place="above"/></measure><measure n="11" right="rptend"><staff n="1"><layer n="1"><note pname="e" oct="5" dur="2"/><note pname="c" oct="5" dur="2"/></layer></staff><dir staff="1" tstamp="3" place="above">Play 3 times</dir></measure><measure n="12" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## A with retake=yes

The same, with `retake=yes` on the jump: repeats inside the D.S. section are played again, printed "(con rip.)". The only change in the notation is those words.

```breve
bar 1 key=C meter=4/4
Vn: C5/2 E5

bar 2 barline=double
Vn: G5/1

bar 3 mark=segno repeat=start
Vn: A5/4 G5 F5 E5

bar 4 repeat=end
Vn: D5/2 G5

bar 5 repeat=start
Vn: E5/4 F5 G5 A5

bar 6 repeat=end passes=1
Vn: B5/2 G5

bar 7 passes=2
Vn: A5/2 F5

bar 8 mark=to-coda
Vn: E5/4 D5 C5/2

bar 9 jump=ds-coda retake=yes barline=double
Vn: D5/1

bar 10 mark=coda repeat=start
Vn: C6/2 G5

bar 11 repeats=3
Vn: E5/2 C5

bar 12 barline=final
Vn: C5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="2"/><note pname="e" oct="5" dur="2"/></layer></staff></measure><measure n="2" right="dbl"><staff n="1"><layer n="1"><note pname="g" oct="5" dur="1"/></layer></staff></measure><measure n="3" left="rptstart"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="4"/><note pname="g" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/></layer></staff><repeatMark func="segno" staff="1" tstamp="1" place="above"/></measure><measure n="4" right="rptend"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="2"/><note pname="g" oct="5" dur="2"/></layer></staff></measure><measure n="5" left="rptstart"><staff n="1"><layer n="1"><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/><note pname="g" oct="5" dur="4"/><note pname="a" oct="5" dur="4"/></layer></staff></measure><ending n="1" label="1."><measure n="6" right="rptend"><staff n="1"><layer n="1"><note pname="b" oct="5" dur="2"/><note pname="g" oct="5" dur="2"/></layer></staff></measure></ending><ending n="2" label="2."><measure n="7"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="2"/><note pname="f" oct="5" dur="2"/></layer></staff></measure></ending><measure n="8"><staff n="1"><layer n="1"><note pname="e" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="c" oct="5" dur="2"/></layer></staff><repeatMark func="coda" staff="1" tstamp="3" place="above">To Coda</repeatMark></measure><measure n="9" right="dbl"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="1"/></layer></staff><repeatMark func="dalSegno" staff="1" tstamp="1" place="above">D.S. al Coda (con rip.)</repeatMark></measure><measure n="10" left="rptstart"><staff n="1"><layer n="1"><note pname="c" oct="6" dur="2"/><note pname="g" oct="5" dur="2"/></layer></staff><repeatMark func="coda" staff="1" tstamp="1" place="above"/></measure><measure n="11" right="rptend"><staff n="1"><layer n="1"><note pname="e" oct="5" dur="2"/><note pname="c" oct="5" dur="2"/></layer></staff><dir staff="1" tstamp="3" place="above">Play 3 times</dir></measure><measure n="12" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## B — Labels and go-to

Any bar can carry a `label=`; `goto=` jumps to one and `then=` names where to leave for. More general, but notation can only print the labels `segno` and `coda`, so in practice the labels are the same few words with more to write, and a jump written with other labels has no printed form.

```breve
bar 1 key=C meter=4/4
Vn: C5/2 E5

bar 2 barline=double
Vn: G5/1

bar 3 label=segno repeat=start
Vn: A5/4 G5 F5 E5

bar 4 repeat=end
Vn: D5/2 G5

bar 5 repeat=start
Vn: E5/4 F5 G5 A5

bar 6 repeat=end passes=1
Vn: B5/2 G5

bar 7 passes=2
Vn: A5/2 F5

bar 8 exit=coda
Vn: E5/4 D5 C5/2

bar 9 goto=segno then=coda barline=double
Vn: D5/1

bar 10 label=coda repeat=start
Vn: C6/2 G5

bar 11 repeats=3
Vn: E5/2 C5

bar 12 barline=final
Vn: C5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="2"/><note pname="e" oct="5" dur="2"/></layer></staff></measure><measure n="2" right="dbl"><staff n="1"><layer n="1"><note pname="g" oct="5" dur="1"/></layer></staff></measure><measure n="3" left="rptstart"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="4"/><note pname="g" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/></layer></staff><repeatMark func="segno" staff="1" tstamp="1" place="above"/></measure><measure n="4" right="rptend"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="2"/><note pname="g" oct="5" dur="2"/></layer></staff></measure><measure n="5" left="rptstart"><staff n="1"><layer n="1"><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/><note pname="g" oct="5" dur="4"/><note pname="a" oct="5" dur="4"/></layer></staff></measure><ending n="1" label="1."><measure n="6" right="rptend"><staff n="1"><layer n="1"><note pname="b" oct="5" dur="2"/><note pname="g" oct="5" dur="2"/></layer></staff></measure></ending><ending n="2" label="2."><measure n="7"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="2"/><note pname="f" oct="5" dur="2"/></layer></staff></measure></ending><measure n="8"><staff n="1"><layer n="1"><note pname="e" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="c" oct="5" dur="2"/></layer></staff><repeatMark func="coda" staff="1" tstamp="3" place="above">To Coda</repeatMark></measure><measure n="9" right="dbl"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="1"/></layer></staff><repeatMark func="dalSegno" staff="1" tstamp="1" place="above">D.S. al Coda</repeatMark></measure><measure n="10" left="rptstart"><staff n="1"><layer n="1"><note pname="c" oct="6" dur="2"/><note pname="g" oct="5" dur="2"/></layer></staff><repeatMark func="coda" staff="1" tstamp="1" place="above"/></measure><measure n="11" right="rptend"><staff n="1"><layer n="1"><note pname="e" oct="5" dur="2"/><note pname="c" oct="5" dur="2"/></layer></staff><dir staff="1" tstamp="3" place="above">Play 3 times</dir></measure><measure n="12" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

