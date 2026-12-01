# Instrument grouping: brackets and braces

**Decided 2026-11-30: A**, with the level as the keyword: `group` (bracket) and `subgroup` (sub-bracket); braces only from multi-staff instruments.

An orchestral score groups its staves: a bracket for each family, here the
woodwinds and the strings, and inside the strings a thin sub-bracket joining
the two violin sections. A brace joins the staves of one player, such as harp
or a two-piano reduction (a piano's own two staves get one already). Groups
nest but never overlap, and only join instruments next to each other.

My recommendation is A.

## A — Group lines naming their instruments

After the instruments, `group Fl Ob` joins instruments with a bracket and `subgroup Vn1 Vn2` with a sub-bracket inside a group: the keyword gives the level and the level gives the symbol, as engraving convention has it. One line per group, the instrument lines unchanged; a subgroup outside a group, and overlapping or non-adjacent groups, are errors. Braces need no line: a multi-staff instrument gets one from `staves=`.

```breve
breve 0.1
instrument Fl name="Flute"
instrument Ob name="Oboe"
instrument Vn1 name="Violin I"
instrument Vn2 name="Violin II"
instrument Va name="Viola"
instrument Vc name="Cello"

group Fl Ob
group Vn1 Vn2 Va Vc
subgroup Vn1 Vn2

bar 1 key=C meter=4/4
Fl: <clef=treble> C5/1
Ob: <clef=treble> E5/1
Vn1: <clef=treble> G5/1
Vn2: <clef=treble> E5/1
Va: <clef=alto> C4/1
Vc: <clef=bass> C3/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffGrp symbol="bracket" bar.thru="true"><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Flute</label></staffDef><staffDef n="2" lines="5" clef.shape="G" clef.line="2"><label>Oboe</label></staffDef></staffGrp><staffGrp symbol="bracket" bar.thru="true"><staffGrp symbol="bracketsq" bar.thru="true"><staffDef n="3" lines="5" clef.shape="G" clef.line="2"><label>Violin I</label></staffDef><staffDef n="4" lines="5" clef.shape="G" clef.line="2"><label>Violin II</label></staffDef></staffGrp><staffDef n="5" lines="5" clef.shape="C" clef.line="3"><label>Viola</label></staffDef><staffDef n="6" lines="5" clef.shape="F" clef.line="4"><label>Cello</label></staffDef></staffGrp></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff><staff n="2"><layer n="1"><note pname="e" oct="5" dur="1"/></layer></staff><staff n="3"><layer n="1"><note pname="g" oct="5" dur="1"/></layer></staff><staff n="4"><layer n="1"><note pname="e" oct="5" dur="1"/></layer></staff><staff n="5"><layer n="1"><note pname="c" oct="4" dur="1"/></layer></staff><staff n="6"><layer n="1"><note pname="c" oct="3" dur="1"/></layer></staff></measure><measure n="2" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff><staff n="2"><layer n="1"><note pname="e" oct="5" dur="1"/></layer></staff><staff n="3"><layer n="1"><note pname="g" oct="5" dur="1"/></layer></staff><staff n="4"><layer n="1"><note pname="e" oct="5" dur="1"/></layer></staff><staff n="5"><layer n="1"><note pname="c" oct="4" dur="1"/></layer></staff><staff n="6"><layer n="1"><note pname="c" oct="3" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## B — Named groups, joined from each instrument

Groups are declared with a name and kind, nested with `in=`, and each instrument says which group it is in. Reorder-proof, but every instrument line grows, and the shape of the grouping is spread across the header.

```breve
breve 0.1
group winds bracket
group strings bracket
group violins sub-bracket in=strings

instrument Fl name="Flute" group=winds
instrument Ob name="Oboe" group=winds
instrument Vn1 name="Violin I" group=violins
instrument Vn2 name="Violin II" group=violins
instrument Va name="Viola" group=strings
instrument Vc name="Cello" group=strings

bar 1 key=C meter=4/4
Fl: <clef=treble> C5/1
Ob: <clef=treble> E5/1
Vn1: <clef=treble> G5/1
Vn2: <clef=treble> E5/1
Va: <clef=alto> C4/1
Vc: <clef=bass> C3/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffGrp symbol="bracket" bar.thru="true"><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Flute</label></staffDef><staffDef n="2" lines="5" clef.shape="G" clef.line="2"><label>Oboe</label></staffDef></staffGrp><staffGrp symbol="bracket" bar.thru="true"><staffGrp symbol="bracketsq" bar.thru="true"><staffDef n="3" lines="5" clef.shape="G" clef.line="2"><label>Violin I</label></staffDef><staffDef n="4" lines="5" clef.shape="G" clef.line="2"><label>Violin II</label></staffDef></staffGrp><staffDef n="5" lines="5" clef.shape="C" clef.line="3"><label>Viola</label></staffDef><staffDef n="6" lines="5" clef.shape="F" clef.line="4"><label>Cello</label></staffDef></staffGrp></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff><staff n="2"><layer n="1"><note pname="e" oct="5" dur="1"/></layer></staff><staff n="3"><layer n="1"><note pname="g" oct="5" dur="1"/></layer></staff><staff n="4"><layer n="1"><note pname="e" oct="5" dur="1"/></layer></staff><staff n="5"><layer n="1"><note pname="c" oct="4" dur="1"/></layer></staff><staff n="6"><layer n="1"><note pname="c" oct="3" dur="1"/></layer></staff></measure><measure n="2" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff><staff n="2"><layer n="1"><note pname="e" oct="5" dur="1"/></layer></staff><staff n="3"><layer n="1"><note pname="g" oct="5" dur="1"/></layer></staff><staff n="4"><layer n="1"><note pname="e" oct="5" dur="1"/></layer></staff><staff n="5"><layer n="1"><note pname="c" oct="4" dur="1"/></layer></staff><staff n="6"><layer n="1"><note pname="c" oct="3" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## C — Blocks around the instruments

The brackets enclose their instruments, so the nesting is visible as indentation. The clearest picture, but Breve is otherwise one line per statement, with no blocks; this would be the only multi-line construct, and a fragment (no header) never has one to show.

```breve
breve 0.1
bracket {
  instrument Fl name="Flute"
  instrument Ob name="Oboe"
}
bracket {
  sub-bracket {
    instrument Vn1 name="Violin I"
    instrument Vn2 name="Violin II"
  }
  instrument Va name="Viola"
  instrument Vc name="Cello"
}

bar 1 key=C meter=4/4
Fl: <clef=treble> C5/1
Ob: <clef=treble> E5/1
Vn1: <clef=treble> G5/1
Vn2: <clef=treble> E5/1
Va: <clef=alto> C4/1
Vc: <clef=bass> C3/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffGrp symbol="bracket" bar.thru="true"><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Flute</label></staffDef><staffDef n="2" lines="5" clef.shape="G" clef.line="2"><label>Oboe</label></staffDef></staffGrp><staffGrp symbol="bracket" bar.thru="true"><staffGrp symbol="bracketsq" bar.thru="true"><staffDef n="3" lines="5" clef.shape="G" clef.line="2"><label>Violin I</label></staffDef><staffDef n="4" lines="5" clef.shape="G" clef.line="2"><label>Violin II</label></staffDef></staffGrp><staffDef n="5" lines="5" clef.shape="C" clef.line="3"><label>Viola</label></staffDef><staffDef n="6" lines="5" clef.shape="F" clef.line="4"><label>Cello</label></staffDef></staffGrp></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff><staff n="2"><layer n="1"><note pname="e" oct="5" dur="1"/></layer></staff><staff n="3"><layer n="1"><note pname="g" oct="5" dur="1"/></layer></staff><staff n="4"><layer n="1"><note pname="e" oct="5" dur="1"/></layer></staff><staff n="5"><layer n="1"><note pname="c" oct="4" dur="1"/></layer></staff><staff n="6"><layer n="1"><note pname="c" oct="3" dur="1"/></layer></staff></measure><measure n="2" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="1"/></layer></staff><staff n="2"><layer n="1"><note pname="e" oct="5" dur="1"/></layer></staff><staff n="3"><layer n="1"><note pname="g" oct="5" dur="1"/></layer></staff><staff n="4"><layer n="1"><note pname="e" oct="5" dur="1"/></layer></staff><staff n="5"><layer n="1"><note pname="c" oct="4" dur="1"/></layer></staff><staff n="6"><layer n="1"><note pname="c" oct="3" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

