# Grace notes: slashed or not?

**Decided 2026-11-30: A**, `{/C#5/8}` is slashed, plain braces unslashed. The MEI writer's swapped values were fixed the same day. Story 066.

A grace note with a slash through its stem (an acciaccatura) is played as
quickly as possible, before the beat; one without (an appoggiatura) leans on
the beat and takes time from the main note. `SPEC.md` section 13 does not say
which `{…}` means. Here: a slashed C♯, an unslashed F♯, and a slashed group of
two.

Today every grace note is written to MEI as slashed, because the MEI writer
mixed up MEI's two values (`unacc` is the slashed one); that is fixed with this
decision.

My recommendation is A.

## A — A slash after the brace

`{/C#5/8}` is slashed, `{F#5/8}` is not. The same mark as ABC uses, and it looks like what it draws. After `{` a `/` cannot be a duration (there is no note yet), so nothing clashes.

```breve
bar 1 key=C meter=4/4
Vn: <clef=treble> {/C#5/8} D5/4 {F#5/8} G5 {/C#5/16 D#5} E5/2
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="8" grace="unacc" accid="s"/><note pname="d" oct="5" dur="4"/><note pname="f" oct="5" dur="8" grace="acc" accid="s"/><note pname="g" oct="5" dur="4"/><beam><note pname="c" oct="5" dur="16" grace="unacc" accid="s"/><note pname="d" oct="5" dur="16" grace="unacc" accid="s"/></beam><note pname="e" oct="5" dur="2"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## B — A word after the brace

`{acc C#5/8}` for an acciaccatura; plain braces are unslashed. Names the ornament, but `acc` is already the accent mark (`!acc`), and the word must be learned.

```breve
bar 1 key=C meter=4/4
Vn: <clef=treble> {acc C#5/8} D5/4 {F#5/8} G5 {acc C#5/16 D#5} E5/2
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="8" grace="unacc" accid="s"/><note pname="d" oct="5" dur="4"/><note pname="f" oct="5" dur="8" grace="acc" accid="s"/><note pname="g" oct="5" dur="4"/><beam><note pname="c" oct="5" dur="16" grace="unacc" accid="s"/><note pname="d" oct="5" dur="16" grace="unacc" accid="s"/></beam><note pname="e" oct="5" dur="2"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## C — Slashed unless marked

Plain braces are slashed, the more common case for a single quick grace note, and `<app>` (the not-a-note form) marks an appoggiatura. Shortest for the common case, but a group of grace notes is more often unslashed, and the default is then the less common one for groups.

```breve
bar 1 key=C meter=4/4
Vn: <clef=treble> {C#5/8} D5/4 {<app> F#5/8} G5 {C#5/16 D#5} E5/2
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Violin</label></staffDef></staffGrp></scoreDef><section><measure n="1" right="end"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="8" grace="unacc" accid="s"/><note pname="d" oct="5" dur="4"/><note pname="f" oct="5" dur="8" grace="acc" accid="s"/><note pname="g" oct="5" dur="4"/><beam><note pname="c" oct="5" dur="16" grace="unacc" accid="s"/><note pname="d" oct="5" dur="16" grace="unacc" accid="s"/></beam><note pname="e" oct="5" dur="2"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

