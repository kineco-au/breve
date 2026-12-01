# Repeats: how many times, and which ending on which pass?

**Decided 2026-11-30: A**, with `repeats=N` for a count without endings and `passes=` for endings. Repeats do not nest.

A repeated section can be played more than twice, and its endings say which
passes they belong to. Two repeats here:

- bars 1–4: played five times; bar 3 is the ending for passes 1 to 4, bar 4 for
  pass 5;
- bars 5–6: played three times in all, with no endings.

Whatever is written must be something notation can draw: a count ("Play 3
times") and endings labelled with pass numbers ("1.–4.", "5."). Option B's
conditions are therefore limited to comparisons of `n` with a number, which
reduce to such lists; "odd passes only" would have no printed form.

Both use words on the bar line, as in the [barlines demo](barlines).

## A — Pass lists, a count only without endings

The number of passes is said once. With endings, `passes=` on each ending bar lists its passes, and the highest pass is the count: `1-4` and `5` make five. Without endings, `repeats=3` on the bar where the repeat ends says the section is played three times in all, matching the printed "Play 3 times"; it stands for `repeat=end`, which alone is two plays. Endings must cover passes 1 to N with no gap or overlap, and `repeats=` is an error where there are endings, so the two can never disagree.

```breve
bar 1 key=C meter=4/4 repeat=start
Vn: C5/4 D5 E5 F5

bar 2
Vn: G5/2 E5

bar 3 repeat=end passes=1-4
Vn: F5/2 D5

bar 4 passes=5 barline=double
Vn: D5/2 B4

bar 5 repeat=start
Vn: E5/4 G5 E5 C5

bar 6 repeats=3
Vn: D5/2 G4

bar 7 barline=final
Vn: C5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1" left="rptstart"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/></layer></staff></measure><measure n="2"><staff n="1"><layer n="1"><note pname="g" oct="5" dur="2"/><note pname="e" oct="5" dur="2"/></layer></staff></measure><ending n="1" label="1.–4."><measure n="3" right="rptend"><staff n="1"><layer n="1"><note pname="f" oct="5" dur="2"/><note pname="d" oct="5" dur="2"/></layer></staff></measure></ending><ending n="2" label="5."><measure n="4" right="dbl"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="2"/><note pname="b" oct="4" dur="2"/></layer></staff></measure></ending><measure n="5" left="rptstart"><staff n="1"><layer n="1"><note pname="e" oct="5" dur="4"/><note pname="g" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="c" oct="5" dur="4"/></layer></staff></measure><measure n="6" right="rptend"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="2"/><note pname="g" oct="4" dur="2"/></layer></staff><dir staff="1" tstamp="4" place="above">Play 3 times</dir></measure><measure n="7" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## B — A pass counter with conditions

`n=1` at the start names the pass counter. The end repeats `while=n<5`, and each ending is played `when=` its condition holds. It reads as the performer's logic, but the same repeat can be written several ways (`n<5`, `n<=4`, `n!=5`), so the printer has to pick one, and the conditions must be checked to reduce to pass numbers.

```breve
bar 1 key=C meter=4/4 repeat=start n=1
Vn: C5/4 D5 E5 F5

bar 2
Vn: G5/2 E5

bar 3 repeat=end while=n<5 when=n<5
Vn: F5/2 D5

bar 4 when=n=5 barline=double
Vn: D5/2 B4

bar 5 repeat=start n=1
Vn: E5/4 G5 E5 C5

bar 6 repeat=end while=n<3
Vn: D5/2 G4

bar 7 barline=final
Vn: C5/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1" left="rptstart"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="4"/><note pname="d" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="f" oct="5" dur="4"/></layer></staff></measure><measure n="2"><staff n="1"><layer n="1"><note pname="g" oct="5" dur="2"/><note pname="e" oct="5" dur="2"/></layer></staff></measure><ending n="1" label="1.–4."><measure n="3" right="rptend"><staff n="1"><layer n="1"><note pname="f" oct="5" dur="2"/><note pname="d" oct="5" dur="2"/></layer></staff></measure></ending><ending n="2" label="5."><measure n="4" right="dbl"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="2"/><note pname="b" oct="4" dur="2"/></layer></staff></measure></ending><measure n="5" left="rptstart"><staff n="1"><layer n="1"><note pname="e" oct="5" dur="4"/><note pname="g" oct="5" dur="4"/><note pname="e" oct="5" dur="4"/><note pname="c" oct="5" dur="4"/></layer></staff></measure><measure n="6" right="rptend"><staff n="1"><layer n="1"><note pname="d" oct="5" dur="2"/><note pname="g" oct="4" dur="2"/></layer></staff><dir staff="1" tstamp="4" place="above">Play 3 times</dir></measure><measure n="7" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

