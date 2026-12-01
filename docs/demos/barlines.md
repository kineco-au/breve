# Barlines and repeats: where are they written?

**Decided 2026-11-30: A**, words on the bar line, with the feature as the key: `repeat=start`, `repeat=end` (or `repeat=start-end` for a one-bar repeat) and `barline=double`, `barline=dashed`, `barline=final` for the bar's closing barline.

Repeat signs and barline types (double, dashed, final) belong to the whole
score, not to one staff, and Breve addresses everything by bar. The question is
how a bar says what its barlines are. The music is the same in every option:
a repeated two bars, then a double, a dashed and a final barline.

Endings, D.C./D.S./coda and rehearsal marks come in the next demos; they build
on whichever form is chosen here.

My recommendation is A: it reads like `key=` and `meter=`, says what it
means in words, and has one place per bar, so staves cannot disagree.

## A — Words on the bar line

`repeat=` says where a repeat starts and ends (`start`, `end`, `start-end`); `barline=` gives the bar's closing barline (`double`, `dashed`, `final`). The key names the feature, as in `key=` and `meter=`. Unambiguous; longer to type.

```breve
bar 1 key=C meter=4/4 repeat=start
Vn: C5/4 D5 E5 F5

bar 2 repeat=end
Vn: G5/2 G5

bar 3 barline=double
Vn: A5/4 A5 A5 A5

bar 4 barline=dashed
Vn: F5/2 E5

bar 5 barline=final
Vn: C5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title></title></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1" left="rptstart"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/></layer></staff></measure><measure n="2" right="rptend"><staff n="1"><layer n="1"><note pname="g" oct="5" dur="2"/><note pname="g" oct="5" dur="2"/></layer></staff></measure><measure n="3" right="dbl"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="4"/><note pname="a" oct="5" dur="4"/><note pname="a" oct="5" dur="4"/><note pname="a" oct="5" dur="4"/></layer></staff></measure><measure n="4" right="dashed"><staff n="1"><layer n="1"><note pname="f" oct="5" dur="2"/><note pname="e" oct="5" dur="2"/></layer></staff></measure><measure n="5" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## B — Signs on the bar line

Barline signs after the bar number: `|:` starts a repeat, `:|` ends one, `||` double, `|.` final; a sign's shape says which side it is on. Compact and familiar from ABC and LilyPond; a dashed barline needs a sign of its own (`|-|` here), and the signs must be learned.

```breve
bar 1 key=C meter=4/4 |:
Vn: C5/4 D5 E5 F5

bar 2 :|
Vn: G5/2 G5

bar 3 ||
Vn: A5/4 A5 A5 A5

bar 4 |-|
Vn: F5/2 E5

bar 5 |.
Vn: C5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title></title></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1" left="rptstart"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/></layer></staff></measure><measure n="2" right="rptend"><staff n="1"><layer n="1"><note pname="g" oct="5" dur="2"/><note pname="g" oct="5" dur="2"/></layer></staff></measure><measure n="3" right="dbl"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="4"/><note pname="a" oct="5" dur="4"/><note pname="a" oct="5" dur="4"/><note pname="a" oct="5" dur="4"/></layer></staff></measure><measure n="4" right="dashed"><staff n="1"><layer n="1"><note pname="f" oct="5" dur="2"/><note pname="e" oct="5" dur="2"/></layer></staff></measure><measure n="5" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## C — Signs in the note lines

The signs sit in each staff's line where they fall. Close to how a score looks, but every staff repeats them, a score with twenty staves writes each twenty times, and the staves can disagree (an error to check). A dashed barline needs a sign of its own (`|-|` here).

```breve
bar 1 key=C meter=4/4
Vn: |: C5/4 D5 E5 F5

bar 2
Vn: G5/2 G5 :|

bar 3
Vn: A5/4 A5 A5 A5 ||

bar 4
Vn: F5/2 E5 |-|

bar 5
Vn: C5/1 |.
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title></title></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1" left="rptstart"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/></layer></staff></measure><measure n="2" right="rptend"><staff n="1"><layer n="1"><note pname="g" oct="5" dur="2"/><note pname="g" oct="5" dur="2"/></layer></staff></measure><measure n="3" right="dbl"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="4"/><note pname="a" oct="5" dur="4"/><note pname="a" oct="5" dur="4"/><note pname="a" oct="5" dur="4"/></layer></staff></measure><measure n="4" right="dashed"><staff n="1"><layer n="1"><note pname="f" oct="5" dur="2"/><note pname="e" oct="5" dur="2"/></layer></staff></measure><measure n="5" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

