# Dynamics among notes: how does a reader tell them apart?

**Decided 2026-12-02: B**, dynamics in angle brackets, and pitches and chord
symbols in either case. Breve 0.2; story 106.

In Breve 0.1 a dynamic was a bare word among the notes, and only case told
them apart: `F4` a pitch, `f` a dynamic. A line such as `ff F4/4 f F4` was
hard to read. All three options below are the same music: a phrase marked
*mp*, then *ff*, with a crescendo between.

## A — Bare words (Breve 0.1)

The old form. In 0.2 it is an error that names the bracketed form, shown here
where its notation would be.

```breve
bar 1 key=G meter=4/4
chords: @1 G @3 D/F#
Vn: mp G4/4 A4 cresc( B4 C5

bar 2
chords: @1 Em
Vn: D5/2 cresc) ff G5
```

## B — Angle brackets, like the other changes in a line

A dynamic holds from a point, as `<pizz>` and `<clef=bass>` do, and is
written as they are: `<mp>`, `<ff>`, `<sfz>`. A reminder in a fragment is
`...<f>`.

```breve
bar 1 key=G meter=4/4
chords: @1 G @3 D/F#
Vn: <mp> G4/4 A4 cresc( B4 C5

bar 2
chords: @1 Em
Vn: D5/2 cresc) <ff> G5
```

## B, typed in lowercase

With dynamics bracketed, case no longer tells anything apart, so pitches and
chord symbols may be typed in either case. The accidental and the chord
quality keep theirs: `bb4` is B flat, `em` is E minor. Breve is printed with
capitals, so this prints as B above, and draws the same.

```breve
bar 1 key=G meter=4/4
chords: @1 g @3 d/f#
Vn: <mp> g4/4 a4 cresc( b4 c5

bar 2
chords: @1 em
Vn: d5/2 cresc) <ff> g5
```
