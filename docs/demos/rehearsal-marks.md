# Rehearsal marks: are they labels?

**Decided 2026-11-30: B**, rehearsal marks are their own key: `rehearsal=A`.

Jumps use labels (`label=segno`, `goto=segno`; the [jumps demo](jumps)).
Rehearsal marks are the boxed letters or numbers that let players find a place:
"from B". The question is whether they are the same thing as labels.

The notation is the same in every option: boxed A at bar 1, B at bar 5.

My recommendation is A: one name per place, used both to find it and to jump
to it, which is how lead sheets work ("back to B").

## A — A label is a rehearsal mark

Every `label=` prints boxed, except `segno` and `coda`, which print as their signs. Any labelled bar can be jumped to: `goto=B` prints "to B". One kind of name, so a place has one name. A label meant only as a jump target, not printed, would need a way to hide it; I'd leave that out until a score needs it.

```breve
bar 1 key=C meter=4/4 label=A
Vn: C5/4 D5 E5 F5

bar 2
Vn: G5/2 E5

bar 3
Vn: F5/4 E5 D5 C5

bar 4 barline=double
Vn: D5/1

bar 5 label=B
Vn: E5/4 G5 C6/2

bar 6
Vn: B5/2 G5

bar 7
Vn: A5/4 F5 D5/2

bar 8 barline=final
Vn: C5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/></layer></staff><reh staff="1" tstamp="1" place="above"><rend rend="box">A</rend></reh></measure><measure n="2"><staff n="1"><layer n="1"><note pname="g" oct="5" dur="2"/><note pname="e" oct="5" dur="2"/></layer></staff></measure><measure n="3"><staff n="1"><layer n="1"><note pname="f" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="c" oct="5" dur="4"/></layer></staff></measure><measure n="4" right="dbl"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="1"/></layer></staff></measure><measure n="5"><staff n="1"><layer n="1"><note pname="e" oct="5" dur="4"/><note pname="g" oct="5" dur="4"/><note pname="c" oct="6" dur="2"/></layer></staff><reh staff="1" tstamp="1" place="above"><rend rend="box">B</rend></reh></measure><measure n="6"><staff n="1"><layer n="1"><note pname="b" oct="5" dur="2"/><note pname="g" oct="5" dur="2"/></layer></staff></measure><measure n="7"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/><note pname="d" oct="5" dur="2"/></layer></staff></measure><measure n="8" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## B — Rehearsal marks are their own key

`rehearsal=A` prints the box; `label=` stays for jump targets and prints only as `segno` and `coda`. Two kinds of name, kept apart: a jump cannot target a rehearsal mark, and a bar can carry both.

```breve
bar 1 key=C meter=4/4 rehearsal=A
Vn: C5/4 D5 E5 F5

bar 2
Vn: G5/2 E5

bar 3
Vn: F5/4 E5 D5 C5

bar 4 barline=double
Vn: D5/1

bar 5 rehearsal=B
Vn: E5/4 G5 C6/2

bar 6
Vn: B5/2 G5

bar 7
Vn: A5/4 F5 D5/2

bar 8 barline=final
Vn: C5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/></layer></staff><reh staff="1" tstamp="1" place="above"><rend rend="box">A</rend></reh></measure><measure n="2"><staff n="1"><layer n="1"><note pname="g" oct="5" dur="2"/><note pname="e" oct="5" dur="2"/></layer></staff></measure><measure n="3"><staff n="1"><layer n="1"><note pname="f" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="c" oct="5" dur="4"/></layer></staff></measure><measure n="4" right="dbl"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="1"/></layer></staff></measure><measure n="5"><staff n="1"><layer n="1"><note pname="e" oct="5" dur="4"/><note pname="g" oct="5" dur="4"/><note pname="c" oct="6" dur="2"/></layer></staff><reh staff="1" tstamp="1" place="above"><rend rend="box">B</rend></reh></measure><measure n="6"><staff n="1"><layer n="1"><note pname="b" oct="5" dur="2"/><note pname="g" oct="5" dur="2"/></layer></staff></measure><measure n="7"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/><note pname="d" oct="5" dur="2"/></layer></staff></measure><measure n="8" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## C — Rehearsal marks numbered for you

`rehearsal` with no value takes the next letter in order (A, B, C…); `rehearsal=bar` would print the bar number instead. Nothing to keep in order by hand, but inserting a section re-letters everything after it, and the letters are not in the text to read.

```breve
bar 1 key=C meter=4/4 rehearsal
Vn: C5/4 D5 E5 F5

bar 2
Vn: G5/2 E5

bar 3
Vn: F5/4 E5 D5 C5

bar 4 barline=double
Vn: D5/1

bar 5 rehearsal
Vn: E5/4 G5 C6/2

bar 6
Vn: B5/2 G5

bar 7
Vn: A5/4 F5 D5/2

bar 8 barline=final
Vn: C5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/></layer></staff><reh staff="1" tstamp="1" place="above"><rend rend="box">A</rend></reh></measure><measure n="2"><staff n="1"><layer n="1"><note pname="g" oct="5" dur="2"/><note pname="e" oct="5" dur="2"/></layer></staff></measure><measure n="3"><staff n="1"><layer n="1"><note pname="f" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="c" oct="5" dur="4"/></layer></staff></measure><measure n="4" right="dbl"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="1"/></layer></staff></measure><measure n="5"><staff n="1"><layer n="1"><note pname="e" oct="5" dur="4"/><note pname="g" oct="5" dur="4"/><note pname="c" oct="6" dur="2"/></layer></staff><reh staff="1" tstamp="1" place="above"><rend rend="box">B</rend></reh></measure><measure n="6"><staff n="1"><layer n="1"><note pname="b" oct="5" dur="2"/><note pname="g" oct="5" dur="2"/></layer></staff></measure><measure n="7"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/><note pname="d" oct="5" dur="2"/></layer></staff></measure><measure n="8" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

