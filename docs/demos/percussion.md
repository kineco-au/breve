# How is percussion written?

A percussion note has a sound (what is struck), a place on the staff and a
notehead. MusicXML, MEI and ABC write the place and look the sound up
elsewhere; LilyPond writes the sound (`bd`, `sn`, `hh`) and looks up the
place. Breve's notes should keep one meaning everywhere: in every score, and
in a fragment read without its header.

Every option below is drawn the same. A drum set, hands in voice 1 and feet
in voice 2: bar 1 a rock beat, hi-hat in eighths, snare on 2 and 4 (the
second a ghost note), the hi-hat opened at the end; bar 2 a crash, a fill on
the toms, a snare and a splash. Under it a triangle on a one-line staff. Only
the Breve differs.

## A — Staff places, a fixed drum set, added sounds

Notes are written where they are drawn, `F4` the bass drum's space, with a
suffix for a notehead that is not the normal one: `G5x` a cross, `F5d` a
diamond, `E5t` a triangle. On a five-line `perc` staff the usual drum-set
places have fixed sounds (`F4` bass drum, `C5` snare, `G5x` hi-hat, `A5x`
crash and so on), which no score changes. A `perc` header line adds sounds
at other places, `B5x=splash`; a one-line `perc1` staff has none fixed. A
fragment states what it adds after its clef, `<B5x=splash>`, so a place
without a sound is an error, never the wrong sound. Reads as the page does;
an unusual layout is moved to the standard place on import.

```breve
breve 0.4

instrument Dr name="Drum Set" clef=perc
instrument Tri name="Triangle" clef=perc1
perc Dr B5x=splash
perc Tri B4=open-triangle

bar 1 key=C meter=4/4
Dr v1: G5x/8 G5x [C5 G5x] G5x G5x G5x [C5!ghost G5x] G5x!open
Dr v2: F4/4 r F4 F4
Tri: B4/2 B4

bar 2
Dr v1: A5x/4 E5/8 E5 D5 D5 [C5 B5x]/4
Dr v2: F4/4 r F4 r
Tri: B4/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="perc" clef.line="3"><label>Drum Set</label></staffDef><staffDef n="2" lines="1" clef.shape="perc" clef.line="1"><label>Triangle</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><beam><note loc="9" dur="8" head.shape="x" stem.dir="up"/><note loc="9" dur="8" head.shape="x" stem.dir="up"/><chord dur="8" stem.dir="up"><note loc="5"/><note loc="9" head.shape="x"/></chord><note loc="9" dur="8" head.shape="x" stem.dir="up"/></beam><beam><note loc="9" dur="8" head.shape="x" stem.dir="up"/><note loc="9" dur="8" head.shape="x" stem.dir="up"/><chord dur="8" stem.dir="up"><note loc="5" enclose="paren"/><note loc="9" head.shape="x"/></chord><note loc="9" dur="8" head.shape="x" stem.dir="up"><artic artic="open" place="above"/></note></beam></layer><layer n="2"><note loc="1" dur="4" stem.dir="down"/><rest dur="4"/><note loc="1" dur="4" stem.dir="down"/><note loc="1" dur="4" stem.dir="down"/></layer></staff><staff n="2"><layer n="1"><note loc="0" dur="2"/><note loc="0" dur="2"/></layer></staff></measure><measure n="2" right="end"><staff n="1"><layer n="1"><note loc="10" dur="4" head.shape="x" stem.dir="up"/><beam><note loc="7" dur="8" stem.dir="up"/><note loc="7" dur="8" stem.dir="up"/><note loc="6" dur="8" stem.dir="up"/><note loc="6" dur="8" stem.dir="up"/></beam><chord dur="4" stem.dir="up"><note loc="5"/><note loc="11" head.shape="x"/></chord></layer><layer n="2"><note loc="1" dur="4" stem.dir="down"/><rest dur="4"/><note loc="1" dur="4" stem.dir="down"/><rest dur="4"/></layer></staff><staff n="2"><layer n="1"><note loc="0" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## B — Sound names

Notes are named for their sound, as LilyPond's drum mode has them; a
built-in table gives each a place and notehead, which a header line may
move. Every token says what it plays, and a fragment reads on its own, but
the names do not read as the staff does.

```breve
breve 0.4

instrument Dr name="Drum Set" clef=perc
instrument Tri name="Triangle" clef=perc1

bar 1 key=C meter=4/4
Dr v1: hh/8 hh [sn hh] hh hh hh [sn!ghost hh] hh!open
Dr v2: bd/4 r bd bd
Tri: tri/2 tri

bar 2
Dr v1: crash/4 tomh/8 tomh tomm tomm [sn splash]/4
Dr v2: bd/4 r bd r
Tri: tri/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="perc" clef.line="3"><label>Drum Set</label></staffDef><staffDef n="2" lines="1" clef.shape="perc" clef.line="1"><label>Triangle</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><beam><note loc="9" dur="8" head.shape="x" stem.dir="up"/><note loc="9" dur="8" head.shape="x" stem.dir="up"/><chord dur="8" stem.dir="up"><note loc="5"/><note loc="9" head.shape="x"/></chord><note loc="9" dur="8" head.shape="x" stem.dir="up"/></beam><beam><note loc="9" dur="8" head.shape="x" stem.dir="up"/><note loc="9" dur="8" head.shape="x" stem.dir="up"/><chord dur="8" stem.dir="up"><note loc="5" enclose="paren"/><note loc="9" head.shape="x"/></chord><note loc="9" dur="8" head.shape="x" stem.dir="up"><artic artic="open" place="above"/></note></beam></layer><layer n="2"><note loc="1" dur="4" stem.dir="down"/><rest dur="4"/><note loc="1" dur="4" stem.dir="down"/><note loc="1" dur="4" stem.dir="down"/></layer></staff><staff n="2"><layer n="1"><note loc="0" dur="2"/><note loc="0" dur="2"/></layer></staff></measure><measure n="2" right="end"><staff n="1"><layer n="1"><note loc="10" dur="4" head.shape="x" stem.dir="up"/><beam><note loc="7" dur="8" stem.dir="up"/><note loc="7" dur="8" stem.dir="up"/><note loc="6" dur="8" stem.dir="up"/><note loc="6" dur="8" stem.dir="up"/></beam><chord dur="4" stem.dir="up"><note loc="5"/><note loc="11" head.shape="x"/></chord></layer><layer n="2"><note loc="1" dur="4" stem.dir="down"/><rest dur="4"/><note loc="1" dur="4" stem.dir="down"/><rest dur="4"/></layer></staff><staff n="2"><layer n="1"><note loc="0" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```

## C — Staff places, every sound declared

As A, but the header maps each place to its sound, standard places
included, and may map one elsewhere. Any layout is kept exactly, but `A5x`
is a crash in one score and a china in another, and a fragment read without
its header may play the wrong sound.

```breve
breve 0.4

instrument Dr name="Drum Set" clef=perc
instrument Tri name="Triangle" clef=perc1
perc Dr F4=bass-drum C5=snare D5=high-mid-tom E5=high-tom G5x=closed-hi-hat A5x=crash B5x=splash
perc Tri B4=open-triangle

bar 1 key=C meter=4/4
Dr v1: G5x/8 G5x [C5 G5x] G5x G5x G5x [C5!ghost G5x] G5x!open
Dr v2: F4/4 r F4 F4
Tri: B4/2 B4

bar 2
Dr v1: A5x/4 E5/8 E5 D5 D5 [C5 B5x]/4
Dr v2: F4/4 r F4 r
Tri: B4/1
```

```mei
<mei xmlns="http://www.music-encoding.org/ns/mei" meiversion="5.1"><meiHead><fileDesc><titleStmt><title/></titleStmt><pubStmt/></fileDesc></meiHead><music><body><mdiv><score><scoreDef meter.count="4" meter.unit="4"><staffGrp><staffDef n="1" lines="5" clef.shape="perc" clef.line="3"><label>Drum Set</label></staffDef><staffDef n="2" lines="1" clef.shape="perc" clef.line="1"><label>Triangle</label></staffDef></staffGrp></scoreDef><section><measure n="1"><staff n="1"><layer n="1"><beam><note loc="9" dur="8" head.shape="x" stem.dir="up"/><note loc="9" dur="8" head.shape="x" stem.dir="up"/><chord dur="8" stem.dir="up"><note loc="5"/><note loc="9" head.shape="x"/></chord><note loc="9" dur="8" head.shape="x" stem.dir="up"/></beam><beam><note loc="9" dur="8" head.shape="x" stem.dir="up"/><note loc="9" dur="8" head.shape="x" stem.dir="up"/><chord dur="8" stem.dir="up"><note loc="5" enclose="paren"/><note loc="9" head.shape="x"/></chord><note loc="9" dur="8" head.shape="x" stem.dir="up"><artic artic="open" place="above"/></note></beam></layer><layer n="2"><note loc="1" dur="4" stem.dir="down"/><rest dur="4"/><note loc="1" dur="4" stem.dir="down"/><note loc="1" dur="4" stem.dir="down"/></layer></staff><staff n="2"><layer n="1"><note loc="0" dur="2"/><note loc="0" dur="2"/></layer></staff></measure><measure n="2" right="end"><staff n="1"><layer n="1"><note loc="10" dur="4" head.shape="x" stem.dir="up"/><beam><note loc="7" dur="8" stem.dir="up"/><note loc="7" dur="8" stem.dir="up"/><note loc="6" dur="8" stem.dir="up"/><note loc="6" dur="8" stem.dir="up"/></beam><chord dur="4" stem.dir="up"><note loc="5"/><note loc="11" head.shape="x"/></chord></layer><layer n="2"><note loc="1" dur="4" stem.dir="down"/><rest dur="4"/><note loc="1" dur="4" stem.dir="down"/><rest dur="4"/></layer></staff><staff n="2"><layer n="1"><note loc="0" dur="1"/></layer></staff></measure></section></score></mdiv></body></music></mei>
```
