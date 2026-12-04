# Slurs and hairpins above or below: how is the side written?

**Decided 2026-12-04: A, optional.** `^` or `_` before the opening; without
one a hairpin is below the staff and a slur is the engraver's choice. Story
117.

Text already takes a side: `^"solo"` above, `_"sotto voce"` below. Slurs and
hairpins do not, so the engraver chooses, and among notes crossing from the
other staff it chooses badly. Schumann's *Widmung*, bar 40: the source places
the right hand's hairpins and its slur above the staff; without that they are
drawn below it, among the left hand's notes, and the slur loops under the
bass. Decided 2026-12-04 that the language records the side (not a rule in
the writer); this demo is the syntax.

## Today — no side

The engraver's choice.

```breve
breve 0.2
instrument Piano name="Piano" staves=R,L clef=treble,bass

bar 1 key=Ab meter=3/2
Piano.R: Ab4/2 cresc( "ritard." (G4/4 Ab4 cresc) dim( Cn5/4. Bb4/8) dim)
Piano.L v1: (D3/8 Ab3 <staff=Piano.R> Cb4 D4) <staff=Piano.L> (Db3 Ab3 <staff=Piano.R> Bb3 Db4) <staff=Piano.L> (Db3 G3 <staff=Piano.R> Db4 Eb4)
Piano.L v2: F2/2 Fb2 Eb2
```

## A — `^` or `_` before the opening, as text has it

`^(` opens a slur drawn above, `_(` one below; `^cresc(`, `_dim(` for
hairpins. Only the opening carries the side; the close is unchanged. The
same marks mean the same thing on text, so there is one rule to learn.

```breve
breve 0.2
instrument Piano name="Piano" staves=R,L clef=treble,bass

bar 1 key=Ab meter=3/2
Piano.R: Ab4/2 ^cresc( "ritard." ^(G4/4 Ab4 cresc) ^dim( Cn5/4. Bb4/8) dim)
Piano.L v1: (D3/8 Ab3 <staff=Piano.R> Cb4 D4) <staff=Piano.L> (Db3 Ab3 <staff=Piano.R> Bb3 Db4) <staff=Piano.L> (Db3 G3 <staff=Piano.R> Db4 Eb4)
Piano.L v2: F2/2 Fb2 Eb2
```

```mei
<?xml version="1.0" encoding="UTF-8"?>
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1">
  <meiHead>
    <fileDesc>
      <titleStmt>
        <title/>
      </titleStmt>
      <pubStmt/>
    </fileDesc>
  </meiHead>
  <music>
    <body>
      <mdiv xml:id="mdiv">
        <score xml:id="score">
          <scoreDef xml:id="scoredef" keysig="4f" meter.count="3" meter.unit="2">
            <pgHead func="first"/>
            <pgHead func="all">
              <rend halign="right" valign="top">
                <num label="page">#</num>
              </rend>
            </pgHead>
            <staffGrp xml:id="staffgrp">
              <staffGrp xml:id="staffgrp-1" symbol="brace" bar.thru="true">
                <label xml:id="label-grp-1">Piano</label>
                <staffDef xml:id="staffdef-1" n="1" lines="5" clef.shape="G" clef.line="2"/>
                <staffDef xml:id="staffdef-2" n="2" lines="5" clef.shape="F" clef.line="4"/>
              </staffGrp>
            </staffGrp>
          </scoreDef>
          <section xml:id="section">
            <measure n="1" xml:id="m0">
              <staff xml:id="m0-s1" n="1">
                <layer xml:id="m0-s1-l1" n="1">
                  <note xml:id="e0" pname="a" oct="4" accid.ges="f" dur="2"/>
                  <note xml:id="e1" pname="g" oct="4" dur="4"/>
                  <note xml:id="e2" pname="a" oct="4" accid.ges="f" dur="4"/>
                  <note xml:id="e3" pname="c" oct="5" accid="n" dur="4" dots="1"/>
                  <note xml:id="e4" pname="b" oct="4" accid.ges="f" dur="8"/>
                </layer>
              </staff>
              <staff xml:id="m0-s2" n="2">
                <layer xml:id="m0-s2-l1" n="1">
                  <beam xml:id="b5">
                    <note xml:id="e5" pname="d" oct="3" accid="n" dur="8"/>
                    <note xml:id="e6" pname="a" oct="3" accid.ges="f" dur="8"/>
                    <note xml:id="e7" pname="c" oct="4" accid="f" dur="8" staff="1"/>
                    <note xml:id="e8" pname="d" oct="4" accid="n" dur="8" staff="1"/>
                  </beam>
                  <beam xml:id="b9">
                    <note xml:id="e9" pname="d" oct="3" accid="f" dur="8"/>
                    <note xml:id="e10" pname="a" oct="3" accid.ges="f" dur="8"/>
                    <note xml:id="e11" pname="b" oct="3" accid.ges="f" dur="8" staff="1"/>
                    <note xml:id="e12" pname="d" oct="4" accid="f" dur="8" staff="1"/>
                  </beam>
                  <beam xml:id="b13">
                    <note xml:id="e13" pname="d" oct="3" accid.ges="f" dur="8"/>
                    <note xml:id="e14" pname="g" oct="3" dur="8"/>
                    <note xml:id="e15" pname="d" oct="4" accid.ges="f" dur="8" staff="1"/>
                    <note xml:id="e16" pname="e" oct="4" accid.ges="f" dur="8" staff="1"/>
                  </beam>
                </layer>
                <layer xml:id="m0-s2-l2" n="2">
                  <note xml:id="e17" pname="f" oct="2" dur="2"/>
                  <note xml:id="e18" pname="f" oct="2" accid="f" dur="2"/>
                  <note xml:id="e19" pname="e" oct="2" accid.ges="f" dur="2"/>
                </layer>
              </staff>
              <dir staff="1" startid="#e1" xml:id="c0">ritard.</dir>
              <hairpin form="cres" place="above" staff="1" startid="#e1" endid="#e2" xml:id="c1"/>
              <slur staff="1" startid="#e1" curvedir="above" endid="#e4" xml:id="c2"/>
              <hairpin form="dim" place="above" staff="1" startid="#e3" endid="#e4" xml:id="c3"/>
              <slur staff="2" startid="#e5" curvedir="below" endid="#e8" xml:id="c4"/>
              <slur staff="2" startid="#e9" curvedir="below" endid="#e12" xml:id="c5"/>
              <slur staff="2" startid="#e13" curvedir="below" endid="#e16" xml:id="c6"/>
            </measure>
          </section>
        </score>
      </mdiv>
    </body>
  </music>
</mei>
```

## B — `^` or `_` after the opening

`(^G4`, `cresc(^`: the side follows the bracket it belongs to. Unlike text,
and a `(^` reads less clearly against a note.

```breve
breve 0.2
instrument Piano name="Piano" staves=R,L clef=treble,bass

bar 1 key=Ab meter=3/2
Piano.R: Ab4/2 cresc(^ "ritard." (^G4/4 Ab4 cresc) dim(^ Cn5/4. Bb4/8) dim)
Piano.L v1: (D3/8 Ab3 <staff=Piano.R> Cb4 D4) <staff=Piano.L> (Db3 Ab3 <staff=Piano.R> Bb3 Db4) <staff=Piano.L> (Db3 G3 <staff=Piano.R> Db4 Eb4)
Piano.L v2: F2/2 Fb2 Eb2
```

```mei
<?xml version="1.0" encoding="UTF-8"?>
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1">
  <meiHead>
    <fileDesc>
      <titleStmt>
        <title/>
      </titleStmt>
      <pubStmt/>
    </fileDesc>
  </meiHead>
  <music>
    <body>
      <mdiv xml:id="mdiv">
        <score xml:id="score">
          <scoreDef xml:id="scoredef" keysig="4f" meter.count="3" meter.unit="2">
            <pgHead func="first"/>
            <pgHead func="all">
              <rend halign="right" valign="top">
                <num label="page">#</num>
              </rend>
            </pgHead>
            <staffGrp xml:id="staffgrp">
              <staffGrp xml:id="staffgrp-1" symbol="brace" bar.thru="true">
                <label xml:id="label-grp-1">Piano</label>
                <staffDef xml:id="staffdef-1" n="1" lines="5" clef.shape="G" clef.line="2"/>
                <staffDef xml:id="staffdef-2" n="2" lines="5" clef.shape="F" clef.line="4"/>
              </staffGrp>
            </staffGrp>
          </scoreDef>
          <section xml:id="section">
            <measure n="1" xml:id="m0">
              <staff xml:id="m0-s1" n="1">
                <layer xml:id="m0-s1-l1" n="1">
                  <note xml:id="e0" pname="a" oct="4" accid.ges="f" dur="2"/>
                  <note xml:id="e1" pname="g" oct="4" dur="4"/>
                  <note xml:id="e2" pname="a" oct="4" accid.ges="f" dur="4"/>
                  <note xml:id="e3" pname="c" oct="5" accid="n" dur="4" dots="1"/>
                  <note xml:id="e4" pname="b" oct="4" accid.ges="f" dur="8"/>
                </layer>
              </staff>
              <staff xml:id="m0-s2" n="2">
                <layer xml:id="m0-s2-l1" n="1">
                  <beam xml:id="b5">
                    <note xml:id="e5" pname="d" oct="3" accid="n" dur="8"/>
                    <note xml:id="e6" pname="a" oct="3" accid.ges="f" dur="8"/>
                    <note xml:id="e7" pname="c" oct="4" accid="f" dur="8" staff="1"/>
                    <note xml:id="e8" pname="d" oct="4" accid="n" dur="8" staff="1"/>
                  </beam>
                  <beam xml:id="b9">
                    <note xml:id="e9" pname="d" oct="3" accid="f" dur="8"/>
                    <note xml:id="e10" pname="a" oct="3" accid.ges="f" dur="8"/>
                    <note xml:id="e11" pname="b" oct="3" accid.ges="f" dur="8" staff="1"/>
                    <note xml:id="e12" pname="d" oct="4" accid="f" dur="8" staff="1"/>
                  </beam>
                  <beam xml:id="b13">
                    <note xml:id="e13" pname="d" oct="3" accid.ges="f" dur="8"/>
                    <note xml:id="e14" pname="g" oct="3" dur="8"/>
                    <note xml:id="e15" pname="d" oct="4" accid.ges="f" dur="8" staff="1"/>
                    <note xml:id="e16" pname="e" oct="4" accid.ges="f" dur="8" staff="1"/>
                  </beam>
                </layer>
                <layer xml:id="m0-s2-l2" n="2">
                  <note xml:id="e17" pname="f" oct="2" dur="2"/>
                  <note xml:id="e18" pname="f" oct="2" accid="f" dur="2"/>
                  <note xml:id="e19" pname="e" oct="2" accid.ges="f" dur="2"/>
                </layer>
              </staff>
              <dir staff="1" startid="#e1" xml:id="c0">ritard.</dir>
              <hairpin form="cres" place="above" staff="1" startid="#e1" endid="#e2" xml:id="c1"/>
              <slur staff="1" startid="#e1" curvedir="above" endid="#e4" xml:id="c2"/>
              <hairpin form="dim" place="above" staff="1" startid="#e3" endid="#e4" xml:id="c3"/>
              <slur staff="2" startid="#e5" curvedir="below" endid="#e8" xml:id="c4"/>
              <slur staff="2" startid="#e9" curvedir="below" endid="#e12" xml:id="c5"/>
              <slur staff="2" startid="#e13" curvedir="below" endid="#e16" xml:id="c6"/>
            </measure>
          </section>
        </score>
      </mdiv>
    </body>
  </music>
</mei>
```
