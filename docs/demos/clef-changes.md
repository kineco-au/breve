# Clef changes: how are they written in the note line?

**Decided 2026-11-30: B, as a general form.** `<…>` puts anything that is not a note into a note line: `<name>` or `<name=value>`. Clefs are `<clef=bass>` (shorthand `<bass>` accepted, printed in full). Revised the same day: the header gives each staff's default clef with the same word, `clef=bass` (`staves=R,L clef=treble,bass`), and a `<clef=…>` in a note line overrides it from that point; a fragment starts each staff's first line with its clef. Also adopted: `<pizz>`, `<arco>`, `<mute=on>`, `<mute=off>`, `<breath>`, `<caesura>`, `<staff=Pf.L>`.

A cello part moves into tenor clef at beat 3 of bar 1 and back to bass at the
start of bar 3. The clef goes in the note line, where it happens (decided);
the question is how it is written there, without a `key=value` pair.

Clefs are only in the note lines here: the header names the instrument and no
clef, and each staff's first line in the document starts with its clef. A full
score and a fragment then say the clef the same way: whatever bar a read
starts at, its first line for each staff begins with the clef in force. A clef
belongs to the staff, so it is written in voice 1's line.

My recommendation is A.

## A — A bare word, like a dynamic

`tenor` between two events changes the clef from the next one on, as `mp` starts a dynamic there. Lowercase words on a note line are already markings that start at a note (dynamics, span names, `r`, `s`); the four clef names clash with none, and a misspelt one lists the valid words.

```breve
breve 0.2
instrument Vc name="Cello"

bar 1 key=C meter=4/4
Vc: bass C3/4 E3 tenor D4 E4

bar 2
Vc: F4/2 G4

bar 3 barline=final
Vc: bass C3/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="F" clef.line="4"><label>Cello</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="3" dur="4"/><note pname="e" oct="3" dur="4"/><clef shape="C" line="4"/><note pname="d" oct="4" dur="4"/><note pname="e" oct="4" dur="4"/></layer></staff></measure><measure n="2"><staff n="1"><layer n="1"><note pname="f" oct="4" dur="2"/><note pname="g" oct="4" dur="2"/></layer></staff></measure><measure n="3" right="end"><staff n="1"><layer n="1"><clef shape="F" line="4"/><note pname="c" oct="3" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## B — In angle brackets

`<tenor>`: marked out as a change of state rather than something played. `<` and `>` are unused so far, so nothing clashes; a new symbol to learn, and `<`/`>` could otherwise have gone to hairpins.

```breve
breve 0.2
instrument Vc name="Cello"

bar 1 key=C meter=4/4
Vc: <bass> C3/4 E3 <tenor> D4 E4

bar 2
Vc: F4/2 G4

bar 3 barline=final
Vc: <bass> C3/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="F" clef.line="4"><label>Cello</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="3" dur="4"/><note pname="e" oct="3" dur="4"/><clef shape="C" line="4"/><note pname="d" oct="4" dur="4"/><note pname="e" oct="4" dur="4"/></layer></staff></measure><measure n="2"><staff n="1"><layer n="1"><note pname="f" oct="4" dur="2"/><note pname="g" oct="4" dur="2"/></layer></staff></measure><measure n="3" right="end"><staff n="1"><layer n="1"><clef shape="F" line="4"/><note pname="c" oct="3" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## C — With a sigil

`&tenor`, like `!stacc` for a mark. Also unambiguous, but `&` has no musical meaning and reads oddly; marks with `!` attach to the event before, a clef applies from the next one, so sharing a sigil style could mislead.

```breve
breve 0.2
instrument Vc name="Cello"

bar 1 key=C meter=4/4
Vc: &bass C3/4 E3 &tenor D4 E4

bar 2
Vc: F4/2 G4

bar 3 barline=final
Vc: &bass C3/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="F" clef.line="4"><label>Cello</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="3" dur="4"/><note pname="e" oct="3" dur="4"/><clef shape="C" line="4"/><note pname="d" oct="4" dur="4"/><note pname="e" oct="4" dur="4"/></layer></staff></measure><measure n="2"><staff n="1"><layer n="1"><note pname="f" oct="4" dur="2"/><note pname="g" oct="4" dur="2"/></layer></staff></measure><measure n="3" right="end"><staff n="1"><layer n="1"><clef shape="F" line="4"/><note pname="c" oct="3" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## B, as a general form: `<…>` for what is not a note

Angle brackets become the one way to put something other than a note into a
note line, holding from that point: `<name>` for a state or event with no
value, `<name=value>` for one with a value. Clefs are `<clef=bass>`, with
`<bass>` accepted as shorthand and printed in full. The same form covers more
of section 20's list:

- `<pizz>`, `<arco>`: playing technique until changed;
- `<mute=on>`, `<mute=off>`: con sord., senza sord.;
- `<breath>`, `<caesura>`: between two notes, attached to neither;
- `<staff=Pf.L>`: cross-staff notes, until `<staff=Pf.R>`.

Dynamics stay bare words (`mp`), and layout stays out of Breve.

```breve
breve 0.2
instrument Vc name="Cello"

bar 1 key=C meter=4/4
Vc: <clef=bass> <pizz> C3/4 E3 <clef=tenor> D4 E4 <breath>

bar 2
Vc: <arco> F4/2 G4

bar 3 barline=final
Vc: <clef=bass> C3/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="F" clef.line="4"><label>Cello</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="3" dur="4" xml:id="a1"/><note pname="e" oct="3" dur="4"/><clef shape="C" line="4"/><note pname="d" oct="4" dur="4"/><note pname="e" oct="4" dur="4" xml:id="a4"/></layer></staff><dir staff="1" startid="#a1" place="above">pizz.</dir><breath staff="1" tstamp="4.9"/></measure><measure n="2"><staff n="1"><layer n="1"><note pname="f" oct="4" dur="2" xml:id="b1"/><note pname="g" oct="4" dur="2"/></layer></staff><dir staff="1" startid="#b1" place="above">arco</dir></measure><measure n="3" right="end"><staff n="1"><layer n="1"><clef shape="F" line="4"/><note pname="c" oct="3" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## B, the same with the clef shorthand

What the parser would also read; the printer writes the form above.

```breve
breve 0.2
instrument Vc name="Cello"

bar 1 key=C meter=4/4
Vc: <bass> <pizz> C3/4 E3 <tenor> D4 E4 <breath>

bar 2
Vc: <arco> F4/2 G4

bar 3 barline=final
Vc: <bass> C3/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="F" clef.line="4"><label>Cello</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="3" dur="4" xml:id="a1"/><note pname="e" oct="3" dur="4"/><clef shape="C" line="4"/><note pname="d" oct="4" dur="4"/><note pname="e" oct="4" dur="4" xml:id="a4"/></layer></staff><dir staff="1" startid="#a1" place="above">pizz.</dir><breath staff="1" tstamp="4.9"/></measure><measure n="2"><staff n="1"><layer n="1"><note pname="f" oct="4" dur="2" xml:id="b1"/><note pname="g" oct="4" dur="2"/></layer></staff><dir staff="1" startid="#b1" place="above">arco</dir></measure><measure n="3" right="end"><staff n="1"><layer n="1"><clef shape="F" line="4"/><note pname="c" oct="3" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

