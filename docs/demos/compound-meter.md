# Compound meters: may a note cross a beat without lasting whole beats?

When a length is spelled as written values (`C5:1/2`, or a MIDI import), Breve
takes the longest value that crosses a level of the bar only where it starts on
that level ([`docs/spelling.md`](../spelling.md)). In 6/8, 9/8 and 12/8 the beat
is a dotted quarter, and there is one more question: may a value that crosses a
beat last something other than whole beats?

**Decided 2026-11-30: A.** A value that crosses a beat in a compound meter
lasts whole beats.

Each bar below is one case, labelled with the length and the beat it starts on. Cases the two rules spell the same
are left out. Rests are spelled the same way under both.

## A — It must last whole beats (as built)

A value crossing a beat lasts one, two or more dotted beats, so the tie always
falls on a beat and every beat of the bar shows.

```breve
bar 1 key=C meter=6/8
Vn: ^"four eighths, beat 1" C5/4.~ C5/8 r/4

bar 2
Vn: ^"five eighths, beat 1" C5/4.~ C5/4 r/8

bar 3 meter=9/8
Vn: ^"four eighths, beat 2" r/4. C5~ C5/8 r/4

bar 4 meter=12/8
Vn: ^"four eighths, beat 1" C5/4.~ C5/8 r/4 r/2.

bar 5
Vn: ^"five eighths, beat 3" r/2. C5/4.~ C5/4 r/8
```

## B — Any value that starts on a beat

The same rule as simple meters: a value may cross a beat if it starts on one.
Fewer ties, but a half note hides where the next dotted beat falls.

```breve
bar 1 key=C meter=6/8
Vn: ^"four eighths, beat 1" C5/2 r/4

bar 2
Vn: ^"five eighths, beat 1" C5/2~ C5/8 r/8

bar 3 meter=9/8
Vn: ^"four eighths, beat 2" r/4. C5/2 r/4

bar 4 meter=12/8
Vn: ^"four eighths, beat 1" C5/2 r/4 r/2.

bar 5
Vn: ^"five eighths, beat 3" r/2. C5/2~ C5/8 r/8
```
