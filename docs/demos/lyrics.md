# Lyrics: syllables, hyphens, melismas and verses

**Decided 2026-11-30: A**, a lyrics line per verse (`Sop lyrics:`, `Sop lyrics 2:`, `Sop v2 lyrics:`), syllables in note order.

Two verses of a soprano line. A syllable ending in `-` is joined to the next by
a hyphen; `_` holds the previous syllable over another note (a melisma), drawn
as an extender line. "star" and "high" are each sung over two notes.

The marks inside the syllables (`-`, `_`) are the same in every option; the
question is where the syllables go and how they meet their notes.

My recommendation is A.

## A — A lyrics line per verse, syllables in note order

`Sop lyrics:` under the note line, `Sop lyrics 2:` for verse 2, `Sop v2 lyrics:` for a second voice. Syllables are matched to the voice's notes in order, rests skipped, one per note, `_` filling a melisma. Each verse reads as a line of text, as in LilyPond and ABC; a syllable with a space is quoted (`"New York"`). The count must match: too many or too few syllables is an error naming the bar.

```breve
bar 1 key=C meter=4/4
Sop: <clef=treble> C5/4 C5 G5 G5
Sop lyrics: Twin- kle, twin- kle,
Sop lyrics 2: Up a- bove the

bar 2 barline=final
Sop: A5/4 A5 G5 F5
Sop lyrics: lit- tle star, _
Sop lyrics 2: world so high, _
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Soprano</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="4"><verse n="1"><syl wordpos="i" con="d">Twin</syl></verse><verse n="2"><syl>Up</syl></verse></note><note pname="c" oct="5" dur="4"><verse n="1"><syl wordpos="t">kle,</syl></verse><verse n="2"><syl wordpos="i" con="d">a</syl></verse></note><note pname="g" oct="5" dur="4"><verse n="1"><syl wordpos="i" con="d">twin</syl></verse><verse n="2"><syl wordpos="t">bove</syl></verse></note><note pname="g" oct="5" dur="4"><verse n="1"><syl wordpos="t">kle,</syl></verse><verse n="2"><syl>the</syl></verse></note></layer></staff></measure><measure n="2" right="end"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="4"><verse n="1"><syl wordpos="i" con="d">lit</syl></verse><verse n="2"><syl>world</syl></verse></note><note pname="a" oct="5" dur="4"><verse n="1"><syl wordpos="t">tle</syl></verse><verse n="2"><syl>so</syl></verse></note><note pname="g" oct="5" dur="4"><verse n="1"><syl con="u">star,</syl></verse><verse n="2"><syl con="u">high,</syl></verse></note><note pname="f" oct="5" dur="4"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## B — A lyrics line by beat

Each syllable carries its position, like `dyn:`. Alignment survives editing notes without recounting, but every syllable needs an `@`, which doubles the line, and a syllable on a note off the beat needs `@2.5` or `@1+1/3`.

```breve
bar 1 key=C meter=4/4
Sop: <clef=treble> C5/4 C5 G5 G5
Sop lyrics: @1 Twin- @2 kle, @3 twin- @4 kle,
Sop lyrics 2: @1 Up @2 a- @3 bove @4 the

bar 2 barline=final
Sop: A5/4 A5 G5 F5
Sop lyrics: @1 lit- @2 tle @3 star, _
Sop lyrics 2: @1 world @2 so @3 high, _
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Soprano</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="4"><verse n="1"><syl wordpos="i" con="d">Twin</syl></verse><verse n="2"><syl>Up</syl></verse></note><note pname="c" oct="5" dur="4"><verse n="1"><syl wordpos="t">kle,</syl></verse><verse n="2"><syl wordpos="i" con="d">a</syl></verse></note><note pname="g" oct="5" dur="4"><verse n="1"><syl wordpos="i" con="d">twin</syl></verse><verse n="2"><syl wordpos="t">bove</syl></verse></note><note pname="g" oct="5" dur="4"><verse n="1"><syl wordpos="t">kle,</syl></verse><verse n="2"><syl>the</syl></verse></note></layer></staff></measure><measure n="2" right="end"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="4"><verse n="1"><syl wordpos="i" con="d">lit</syl></verse><verse n="2"><syl>world</syl></verse></note><note pname="a" oct="5" dur="4"><verse n="1"><syl wordpos="t">tle</syl></verse><verse n="2"><syl>so</syl></verse></note><note pname="g" oct="5" dur="4"><verse n="1"><syl con="u">star,</syl></verse><verse n="2"><syl con="u">high,</syl></verse></note><note pname="f" oct="5" dur="4"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## C — Syllables on the notes

Each note carries its syllables in single quotes, verses split by `|`. Nothing to count, but the note line gets long, a third verse makes every quote longer, and the words cannot be read as text.

```breve
bar 1 key=C meter=4/4
Sop: <clef=treble> C5/4 'Twin-|Up' C5 'kle,|a-' G5 'twin-|bove' G5 'kle,|the'

bar 2 barline=final
Sop: A5/4 'lit-|world' A5 'tle|so' G5 'star,_|high,_' F5
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef keysig="0" meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="G" clef.line="2"><label>Soprano</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><note pname="c" oct="5" dur="4"><verse n="1"><syl wordpos="i" con="d">Twin</syl></verse><verse n="2"><syl>Up</syl></verse></note><note pname="c" oct="5" dur="4"><verse n="1"><syl wordpos="t">kle,</syl></verse><verse n="2"><syl wordpos="i" con="d">a</syl></verse></note><note pname="g" oct="5" dur="4"><verse n="1"><syl wordpos="i" con="d">twin</syl></verse><verse n="2"><syl wordpos="t">bove</syl></verse></note><note pname="g" oct="5" dur="4"><verse n="1"><syl wordpos="t">kle,</syl></verse><verse n="2"><syl>the</syl></verse></note></layer></staff></measure><measure n="2" right="end"><staff n="1"><layer n="1"><note pname="a" oct="5" dur="4"><verse n="1"><syl wordpos="i" con="d">lit</syl></verse><verse n="2"><syl>world</syl></verse></note><note pname="a" oct="5" dur="4"><verse n="1"><syl wordpos="t">tle</syl></verse><verse n="2"><syl>so</syl></verse></note><note pname="g" oct="5" dur="4"><verse n="1"><syl con="u">star,</syl></verse><verse n="2"><syl con="u">high,</syl></verse></note><note pname="f" oct="5" dur="4"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

