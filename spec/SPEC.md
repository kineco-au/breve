# Breve

**Status:** draft 0.4, 2026-12-08. Everything here is changeable. Sections marked _Proposed_ are a first answer to a question that is still open; section 20 lists what is not specified at all. Appendix A is the formal grammar.

Breve is a plain-text notation for music, written and read a bar at a time. It is designed for agents and people to read and write fragments of a score: the content of an edit, the result of a query, the preview of a spoken command.

---

## 1. Scope

Breve is a **view** of a score, not the score itself.

| Layer | Form | Holds |
|---|---|---|
| The score as a program keeps it | The program's own, such as MEI | Everything, including layout and anything Breve cannot express |
| A request to read or change it | The program's own, such as JSON | What to read or change, and where |
| Musical content | **Breve** | The notes and markings of a range of bars |

Consequences:

- Breve does not describe page layout, system breaks or spacing.
- A program that keeps more than Breve can express keeps it through a read and write of the same bar, unless the edit replaces it.
- Column alignment never carries meaning. A printer may align lines for display; a parser ignores it. The canonical form (section 21) is never aligned.

---

## 2. Principles

1. **Written values, not sounding durations.** A note says which symbol it is: a quarter, dotted, tied, inside a triplet. Playback is derived from the symbols. (Section 17 gives a duration shorthand for input only.)
2. **Pitches are always spelled in full.** The key signature never alters what a token means.
3. **Everything is addressed by bar.** One line per voice of a staff, per bar.
4. **One timing model per line.** Lines that contain notes attach markings to notes. Lines without notes position markings by beat.
5. **Closed vocabulary.** An unknown mark, span or dynamic is an error that lists the valid ones. Nothing is silently ignored: an extension a reader does not know is kept, not dropped (section 4).
6. **Every named marking prints and plays.** `rit(` prints "rit." and slows the tempo. Only quoted text is print-only.

---

## 3. Lexical basics

- UTF-8 text; all syntax is ASCII.
- Tokens are separated by spaces or tabs. Runs of them are equivalent to one space.
- Two words must be separated: `C5/4 D5` is two notes, `C5/4D5` is an error. Around punctuation — `(` `)` `[` `]` `{` `}` `!` `~` `^` `_` `"` — spacing is free: `C5/4!stacc` and `C5/4 !stacc` are the same, as are `(F#5` and `( F#5`, `cresc(` and `cresc (`.
- Keywords are lowercase and names start with a capital. Pitches and chord symbols may be written in either case: `F4` and `f4` are the same note. A dynamic is always in angle brackets, `<f>`, so it is never mistaken for one.
- `%` starts a comment that runs to the end of the line. Inside quoted text it is an ordinary character.
- Quoted text uses double quotes; `\"` and `\\` are the only escapes.
- A blank line separates bars for readability and has no meaning.
- A voice's content for a bar is one line. There are no continuation lines.

---

## 4. Score header

_Proposed._ The header declares what the bar lines refer to. A fragment read from an existing score omits it.

```breve
breve 0.4
title "Sonatina"
composer "A. Composer"

instrument Fl name="Flute"   clef=treble
instrument Vn name="Violin"  clef=treble
instrument Pf name="Piano"   staves=R,L clef=treble,bass
instrument Vc name="Cello"   clef=bass
```

- The first word after `instrument` is the short name used on bar lines. It is never printed.
- `name="Violin"` is the full name, printed beside the first system; every instrument of a full score has one. `abbr="Vln."` is printed beside later systems; without it they carry no name. Both are quoted text.
- A name is an ASCII capital letter followed by letters, digits or `_`: `Vn`, `Vln1`, `Hn_2`. Every keyword is lowercase, so no name can be one.
- A multi-staff instrument names its staves, `staves=R,L`; they are addressed as `Pf.R` and `Pf.L`. A staff's name has the same form.
- `clef=` gives each staff's starting clef, one per staff in the order of `staves=`: `clef=treble,bass`. Clefs: `treble`, `bass`, `alto`, `tenor`, and for unpitched percussion `perc` (five lines) and `perc1` (one line), section 7. A clef changes within a staff's line with `<clef=…>` (section 14), and a fragment, which has no header, states each staff's clef at the start of its first line.
- `sounds=` makes an instrument transposing: the interval its notes sound at from what the player reads. Breve is written at concert pitch whatever the instrument; a score is drawn at written pitch unless concert pitch is asked for, and the key signature moves with the notes, re-spelled when it would pass seven sharps or flats.
- An interval is a sign, a quality and a number: `-M2` sounds a major second lower. Qualities are `P` (perfect), `M` (major), `m` (minor), `A` (augmented) and `d` (diminished). Perfect is for unisons, fourths, fifths, octaves and their compounds, major and minor for the rest; numbers run from 1 to 22, above 8 for compound intervals: clarinet in B♭ `-M2`, bass clarinet `-M9`, horn in F `-P5`, alto sax `-M6`, piccolo `+P8`, guitar `-P8`.
- Attributes are written `key=value` with no spaces around `=`; a list is joined with commas, and quoted text may hold spaces.
- Instrument order in the header is score order.
- A `perc` line adds sounds to a percussion staff, after the instruments: `perc Dr B5x=splash` (section 7, Percussion).
- `group` joins neighbouring instruments with a bracket, and `subgroup` joins instruments inside a group with a sub-bracket. They come after the instruments, list them in score order, and never overlap at one level. A multi-staff instrument's own staves get a brace without being grouped.

```breve
breve 0.4

instrument Fl name="Flute"      clef=treble
instrument Ob name="Oboe"       clef=treble
instrument Vn1 name="Violin I"  clef=treble
instrument Vn2 name="Violin II" clef=treble
instrument Va name="Viola"      clef=alto
instrument Vc name="Cello"      clef=bass

group Fl Ob
group Vn1 Vn2 Va Vc
subgroup Vn1 Vn2
```

```breve
breve 0.4

instrument Fl name="Flute"              clef=treble
instrument Cl name="Clarinet in B♭"     clef=treble  sounds=-M2
instrument Hn name="Horn in F"          clef=treble  sounds=-P5

bar 1 key=F meter=4/4
Fl: F5/4 A5 C6 A5
Cl: A4/4 C5 F5 C5
Hn: F4/2 C4
```

### Extensions

An `ext` line carries a setting that is not notation, such as the sound a part plays, so that it travels with the score. It names a namespace and a key, then its values.

```breve
breve 0.4

instrument Vn name="Violin" clef=treble
instrument Pf name="Piano"  staves=R,L clef=treble,bass

ext midi program Vn=41 Pf=1
```

- `ext` lines come last in the header, after the `perc`, `group` and `subgroup` lines. A namespace and a key are lowercase words, letters, digits and `-`, starting with a letter; each pair appears once in a score.
- Values are words, quoted text or `name=value` pairs, separated by spaces. A word is letters, digits and `_ . + # -`.
- A namespace is defined outside this document. A reader that knows it checks its lines and reports errors in them as for any other line; a reader that does not keeps them unchanged through a read and a write. An extension never changes what the notation means.
- A fragment has no header, so no extensions.


---

## 5. Bars

A bar opens with a `bar` line and holds any number of content lines.

```breve
bar 9  key=D  meter=4/4
tempo:   @1 tempo=72 "Andante"
chords:  @1 D  @3 G/B
Vn:      <mp> "dolce" A4/2!tr B4/4!turn C#5
Pf.R:    [D4 F#4 A4]/2 [D4 G4 B4]
Pf.L:    D3/2 B2
```

- `key=` and `meter=` stay in force until a later bar changes them.
- The first bar of any fragment states the key and meter in force, so a fragment is self-contained.
- `key=` takes a major key (`D`, `Bb`, `F#`) or a minor key with `m` (`Bm`, `F#m`).
- A staff with no line in a bar is silent for that bar.
- Bar numbers are labels. They increase through a movement but need not be consecutive, so a fragment can start at any bar.

### Movements

A score in several movements starts each with a `movement` line, its number and an optional title. Bar numbers start again in each movement.

```breve
breve 0.4
title "Sonatina"

instrument Vn name="Violin" clef=treble

movement 1 "Allegro"

bar 1 key=D meter=4/4
Vn: D5/2 F#5

movement 2 "Andante"

bar 1 key=G meter=3/4
Vn: G4/2.
```

- Movements are numbered 1, 2, 3 in order. A score with no `movement` line is one movement.
- Instruments, groups and extensions are declared once in the header for every movement; an instrument with no line in a movement rests through it.
- A movement's first bar states key and meter; clefs carry on unless changed. A movement may start with a pickup, `bar 0`.
- Ties, connectors, spans, repeats and jumps stay within their movement.
- Where a score has movements, a bar is addressed as movement and bar, `2:15`; `15` alone is bar 15 of movement 1.
- A fragment holds bars of one movement, and starts with that movement's line when the score has movements.

### Pickup and irregular bars

A bar whose length differs from its meter gives its length with `len=`, as a fraction of a whole note:

```breve
bar 0  key=G  meter=3/4  len=1/4
Vn:    D5/4

bar 1
Vn:    G5/4 A5 B5
```

- `len=` applies to its bar only; unlike `key=` and `meter=`, it does not carry forward.
- Every voice in the bar adds up to `len=` instead of the meter. `R` fills the bar's actual length.
- Beat positions count from the start of the bar, and none may fall at or beyond its length.
- A pickup is numbered `bar 0`, the only number that may come before `bar 1`. Other short or long bars, such as a cadenza bar, are numbered as usual.
- The length is always written, never inferred from the notes, so a short bar is never a silent mistake.

### Repeats, endings, jumps and barlines

The form of a piece is written on its bar lines, each feature as `name=value`:

| Attribute | Values | Meaning |
|---|---|---|
| `repeat=` | `start`, `end`, `start-end` | Repeat signs at the bar's start, its end, or both: a one-bar repeat |
| `repeats=` | 3 or more | Ends a repeat played that many times in all, printed "Play 3 times"; stands for `repeat=end` |
| `passes=` | `1-4`, `5`, `1,3` | The bar is an ending for those passes |
| `barline=` | `double`, `dashed`, `final` | The bar's closing barline |
| `label=` | `segno`, `coda` | A place to jump to, printed as its sign at the bar's start |
| `exit=` | `coda`, `fine` | At the bar's end, after a jump: "To Coda", or "Fine" |
| `goto=` | `start`, `segno` | At the bar's end: D.C. or D.S. |
| `then=` | `coda`, `fine` | Where the jump leaves: "al Coda", "al Fine" |
| `retake=yes` | | On a jump: repeats are played again ("con rip.") |
| `rehearsal=` | letters and digits | A boxed rehearsal mark at the bar's start |

```breve
breve 0.4

instrument Vn name="Violin" clef=treble

bar 1 key=C meter=4/4 rehearsal=A
Vn: C5/2 E5

bar 2 barline=double
Vn: G5/1

bar 3 label=segno repeat=start
Vn: A5/4 G5 F5 E5

bar 4 repeat=end
Vn: D5/2 G5

bar 5 rehearsal=B repeat=start
Vn: E5/4 F5 G5 A5

bar 6 repeat=end passes=1
Vn: B5/2 G5

bar 7 passes=2
Vn: A5/2 F5

bar 8 exit=coda
Vn: E5/4 D5 C5/2

bar 9 goto=segno then=coda barline=double
Vn: D5/1

bar 10 label=coda repeat=start
Vn: C6/2 G5

bar 11 repeats=3
Vn: E5/2 C5

bar 12 barline=final
Vn: C5/1
```

- A repeat runs from its `repeat=start` to its end. An end with no start repeats from the start of the score, or from the end of the repeat before.
- `repeat=end` plays a section twice; `repeats=N` plays it N times and stands for `repeat=end`. A count of 2 is written `repeat=end`.
- Repeats do not nest. A repeat inside a repeat is written with a jump.
- Endings are bars with `passes=`; consecutive bars with the same passes are one ending. A repeat's endings cover passes 1 to N, once each and in order of their first pass, and N is how many times the section is played. Every ending but the last ends with `repeat=end`. `repeats=` on a repeat with endings is an error: its passes count it.
- A jump is taken once, the last time its bar is played. `goto=start` goes back to the first bar; `goto=segno` to the bar with `label=segno`, which comes before it.
- After a jump, `then=coda` leaves at the bar with `exit=coda`, between the jump's target and the jump, for the bar with `label=coda`, after the jump; `then=fine` stops at the bar with `exit=fine`. Without `then=`, play runs to the end.
- After a jump, repeats are played once, a repeat with endings going straight to its last ending, unless the jump has `retake=yes`. A repeat first reached after the jump, like the coda's above, is played in full.
- A score has at most one `label=segno` and one `label=coda`. Rehearsal marks are not jump targets; a bar can carry both.
- A bar ending a repeat has the repeat barline, so it cannot also have `barline=`.
- In order of play, the example is 1 2, 3 4 3 4, 5 6 5 7, 8 9, then from the segno 3 4, 5 7, 8, then the coda 10 11 10 11 10 11, and 12.
- A fragment can cut a repeat or a jump, so these rules apply to full scores only.

### Line types

| Line | Holds | Positioned by |
|---|---|---|
| `Staff:` or `Staff vN:` | Notes, rests and their markings | Sequence of durations |
| `Staff dyn:` or `Staff vN dyn:` | Dynamics that fall inside a note of that voice | Beat |
| `Staff lyrics:`, `Staff lyrics N:`, `Staff vN lyrics N:` | A verse's syllables for that voice | One per note, in order |
| `tempo:` | Tempo, tempo changes, whole-score fermatas | Beat |
| `chords:` | Chord symbols | Beat |

A line's first word says its type: a lowercase word is a keyword (`bar`, `tempo:`, `chords:`, or a header keyword), a capital starts a staff label. Any other lowercase word is an unknown line type, in a fragment as in a full score.

---

## 6. Voices

A voice is one independent rhythmic line on a staff, numbered `v1` to `v9`. `Staff:` means voice 1, and may also be written `Staff v1:`. A staff that splits writes each voice on its own line:

```breve
bar 1  key=C  meter=4/4
Pf.R v1: s/2 [C5 E5 G5]/2
Pf.R v2: [C4 E4 G4]/1
```

Voice 1 is drawn stems up and voice 2 stems down when both are present.

### Lyrics

A voice's words are written one verse to a line, after its note line in the same bar: `Sop lyrics:` for verse 1, `Sop lyrics 2:` for verse 2, `Sop v2 lyrics:` for a second voice. Verses run from 1 to 9.

```breve
bar 1 key=C meter=4/4
Sop: C5/4 C5 G5 G5
Sop lyrics: Twin- kle, twin- kle,
Sop lyrics 2: Up a- bove the

bar 2
Sop: A5/4 A5 G5 F5
Sop lyrics: lit- tle star, _
Sop lyrics 2: world so high, _
```

- Syllables are separated by spaces and go to the voice's notes and chords in order, one to each. Rests, spacers, grace notes and notes tied into from the note before take none: a tie continues the syllable.
- A syllable ending in `-` is joined to the next by a hyphen, across a bar line too.
- `_` sings no new syllable: the one before is held over this note, drawn with an extender line.
- A syllable containing a space, or one that is literally `_` or ends in `-`, is quoted: `"New York"`. A quoted syllable is joined with a `-` after the quote: `"a"-`.
- The count must match: a verse with more or fewer syllables than the bar has notes for them is an error.

---

## 7. Pitch

```
C4      middle C
F#5     F sharp
Bb3     B flat
Fx5     F double sharp
Ebb4    E double flat
Gn4     G natural, forcing the sign to print
```

- Letter `A`–`G`, in either case, optional accidental, octave number: `c#5` is `C#5`, and `bb3` is B flat. The octave is never omitted. Breve is printed with capitals.
- Accidentals: `#`, `b`, `x`, `bb`, `n`.
- In D major, F sharp is still written `F#5`. The key signature only decides which signs are printed.
- Pitches are at concert pitch. A transposing instrument (section 4, `sounds=`) is transposed only where it is drawn.

### Percussion

A staff whose clef is `perc` or `perc1` is a percussion staff. Its notes are not pitches but places on the staff, each a sound: a letter and an octave naming the line or space it is drawn on, as in the treble clef, then the notehead when it is not the normal one.

```
F4      the bottom space, a normal notehead: bass drum
G5x     the space above the staff, a cross: closed hi-hat
F5d     the top line, a diamond: ride bell
```

- Noteheads: `x` a cross, `d` a diamond, `t` a triangle. A place never takes an accidental: `Gx5` on a percussion staff is an error that names `G5x`.
- On a `perc` staff, five lines, these places are the drum set. They mean the same sound in every score, and no score changes them:

| Place | Sound | Place | Sound |
|---|---|---|---|
| `D4x` | `pedal-hi-hat` | `C5x` | `side-stick` |
| `F4` | `bass-drum` | `D5` | `high-mid-tom` |
| `G4` | `low-floor-tom` | `E5` | `high-tom` |
| `A4` | `high-floor-tom` | `F5x` | `ride` |
| `B4` | `low-mid-tom` | `F5d` | `ride-bell` |
| `C5` | `snare` | `G5x` | `closed-hi-hat` |
| | | `A5x` | `crash` |

- A score adds sounds at other places with a `perc` line in the header, after the instruments: `perc Dr E5t=cowbell B5x=splash`. A `perc1` staff is one line, drawn where `B4` is; nothing on it is fixed, so every sound it uses is added: `perc Tri B4=open-triangle`. A place of the table above cannot be added, a place is added once, and a note at a place with no sound is an error that lists the places that have one.
- Sounds are those of the General MIDI percussion map: `acoustic-bass-drum`, `bass-drum`, `side-stick`, `snare`, `hand-clap`, `electric-snare`, `low-floor-tom`, `closed-hi-hat`, `high-floor-tom`, `pedal-hi-hat`, `low-tom`, `open-hi-hat`, `low-mid-tom`, `high-mid-tom`, `crash`, `high-tom`, `ride`, `china`, `ride-bell`, `tambourine`, `splash`, `cowbell`, `crash-2`, `vibraslap`, `ride-2`, `high-bongo`, `low-bongo`, `mute-high-conga`, `open-high-conga`, `low-conga`, `high-timbale`, `low-timbale`, `high-agogo`, `low-agogo`, `cabasa`, `maracas`, `short-whistle`, `long-whistle`, `short-guiro`, `long-guiro`, `claves`, `high-wood-block`, `low-wood-block`, `mute-cuica`, `open-cuica`, `mute-triangle`, `open-triangle`.
- A fragment has no header, so it states the sounds its staff adds at the start of the staff's first line, after its clef: `Dr: <clef=perc> <B5x=splash> A5x/4 …` (section 14).
- `!open` plays the closed hi-hat open, drawn with a small circle above it; `!ghost` plays a note softly, its notehead drawn in brackets. Each belongs to one note, so in a chord it is written after the note it marks: `[C5!ghost G5x]`.
- Chords, ties, rests, tremolos (a roll: `C5/2!trem32`), grace notes (a flam: `{C5/8} C5/4`), dynamics and voices are written as on any staff. A drum set usually writes the hands in voice 1, stems up, and the feet in voice 2.
- A percussion staff has no key signature and no `sounds=`, and its clef does not change. `~gliss`, `~port`, `8va(`, `8vb(`, `!tr`, `!turn`, `!mord` and `!arp` are not written on it.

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

---

## 8. Duration

| Written | Value |
|---|---|
| `/1` | whole note |
| `/2` | half |
| `/4` | quarter |
| `/8` | eighth |
| `/16` | sixteenth |
| `/32`, `/64` | and so on |

- A trailing `.` dots the value; `..` double-dots it: `A5/4.`
- **Durations are sticky within a line.** `D5/4 F#5 A5` is three quarters. A sticky duration includes its dots: `D5/4. E5` is two dotted quarters. The first event on every note line must carry a duration.
- A sticky duration can also be a length given with `:` (section 17), spelled at each event that takes it.
- Notes, chords, rests and spacers all take and set the sticky duration. Events inside a tuplet share the line's sticky duration. A grace group has its own: its first note carries a duration, and the group leaves the line's sticky duration unchanged.
- A value longer than a whole note is written as tied notes.

---

## 9. Rests

```
r/4     quarter rest
s/2     spacer: takes up time, never printed
R       whole-bar rest, whatever the meter
```

`r` and `s` follow the sticky-duration rule like notes: `C5/8 r D5 r` is four eighths. `R` takes no duration, does not change the sticky duration, and must be the only event on its line.

---

## 10. Chords

Notes that share a stem are bracketed. The duration and any marks go on the bracket:

```
[C4 E4 G4]/2
[D4 F#4 A4]/1!arp
```

Notes with different rhythms are separate voices (section 6), not a chord.

---

## 11. Ties and connectors

A connector follows a note and joins it to the next event in the same voice.

| Token | Meaning |
|---|---|
| `~` | Tie to the next note of the same pitch, including across a barline |
| `~gliss` | Glissando line to the next note |
| `~port` | Portamento to the next note |

```
F#5/2~ F#5/8        tie
D5/4~gliss A5/4     glissando from D to A
```

On a chord, `~` ties every note that recurs in the next chord.

In a fragment, a `~` before a voice's first note or chord marks it as tied from a note before the fragment: `~F#5/2`, `~[D4 F#4]/2`. It is only allowed there; anywhere else a `~` belongs to the event before it.

---

## 12. Tuplets

```
3:2{B4/8 C#5 D5}        three eighths in the time of two
5:4{C4/16 D4 E4 F4 G4}  five sixteenths in the time of four
```

Durations inside are the written values. Tuplets may nest.

The common ratios have a shorthand: `n{…}` with the second number inferred, the same in every meter.

| Written | Means |
|---|---|
| `2{…}` | 2:3 |
| `3{…}` | 3:2 |
| `4{…}` | 4:3 |
| `5{…}`, `6{…}`, `7{…}` | 5:4, 6:4, 7:4 |
| `n{…}`, any other `n` | `n`:`m`, where `m` is the largest power of two below `n` |

```breve
bar 1  key=C  meter=4/4
Vn: 3{B4/8 C#5 D5} 5:4{C5/16 D5 E5 F5 G5} A5/2
```

A tremolo group, `trem16{G4/2 B4/2}`, is timed as 2:1: its two notes last as long as one of them (section 14, Tremolos).

---

## 13. Grace notes

_Proposed._ Grace notes are braced and placed before the note they decorate. They take no time in the bar.

```
{C#5/8} D5/4
{C#5/16 D#5} E5/2
```

A `/` straight after the brace makes the group slashed, an acciaccatura, played as quickly as possible; without it the group is unslashed, an appoggiatura. After `{` a `/` cannot be a duration, since no note has come yet.

```
{/C#5/8} D5/4       slashed
{F#5/8} G5/4        unslashed
```

---

## 14. Markings on note lines

Every marking is one of four kinds.

| Kind | Syntax | Placed |
|---|---|---|
| Starts at a note | bare token | Before the note |
| Mark on one note | `!name` | After the note |
| Connector | `~`, `~name` | After the note (section 11) |
| Span | `name(` … `name)` | Open before the first event covered; close after the last |

A mark or connector belongs to the event before it, so one with no event before it on the line is an error. The `!` and `~` are part of the token: `!stacc` and `~gliss`, never `! stacc`.

### Starts at a note

- Dynamics, in angle brackets like the changes below: `<pppp>` `<ppp>` `<pp>` `<p>` `<mp>` `<mf>` `<f>` `<ff>` `<fff>` `<ffff>` `<fp>` `<sf>` `<sfz>` `<fz>` `<rfz>`. A bare `f` is an error that names `<f>`.
- Printed text: `"dolce"`, `"espressivo"`

Text is printed below the staff unless placed: `^"solo"` prints above, `_"sotto voce"` below.

### Marks

| Mark | Meaning |
|---|---|
| `!stacc` | Staccato |
| `!stacciss` | Staccatissimo |
| `!ten` | Tenuto |
| `!acc` | Accent |
| `!marc` | Marcato |
| `!ferm` | Fermata |
| `!tr` | Trill |
| `!turn` | Turn |
| `!mord` | Mordent |
| `!arp` | Arpeggiated chord |
| `!trem8` `!trem16` `!trem32` | Tremolo: repeated in eighths, sixteenths, thirty-seconds |
| `!trem` | Tremolo, unmeasured: repeated as fast as possible |
| `!open` | Hi-hat played open, on a percussion staff's `G5x` (section 7) |
| `!ghost` | Ghost note, played softly and drawn in brackets, on a percussion staff (section 7) |

Marks combine: `C5/4!stacc!acc`. On a percussion staff, `!open` and `!ghost` mark one note of a chord, written inside the brackets after it: `[C5!ghost G5x]`.

### Tremolos

A note or chord repeated is written at its full length with a tremolo mark, which names the value it is repeated in: `C5/2!trem16` is a half note played as eight sixteenths. `!trem` alone is unmeasured, as fast as possible.

Two notes or chords alternating are a tremolo group: `trem16{G4/2 B4/2}`. Each is written at the value it is drawn with, and the group lasts as long as one of them, so this one fills a half note, alternating G and B in sixteenths. `trem{…}` alternates as fast as possible. Notes and chords may alternate: `trem8{C4/2 [E4 G4]/2}`.

```breve
bar 1 key=C meter=4/4
Vn: C5/2!trem16 E5/2!trem

bar 2
Vn: trem16{G4/2 B4/2} [G4 G5]/2!trem8
```

- A tremolo mark goes on a note or chord, not on a rest or grace note, and an event takes one at most.
- A tremolo group holds two notes or chords of the same written length. Changes such as `<staff=Pf.R>` may stand between them, but nothing else that takes time: no rests, tuplets or grace notes. Neither may carry a tremolo mark.
- A measured tremolo's value must fit into the written length of the note it repeats, or of each note in a group, a whole number of times, at least twice: `C5/8!trem8` is rejected. Only written values are compared: a tuplet scales the note and its tremolo alike.
- The group's marks, dynamics, slurs and ties are written on its notes as anywhere else: `trem16{<p> G4/2( B4/2)}`.

### Spans

| Span | Meaning |
|---|---|
| `(` … `)` | Slur |
| `cresc(` … `cresc)` | Crescendo hairpin |
| `dim(` … `dim)` | Diminuendo hairpin |
| `tr(` … `tr)` | Trill with an extension line |
| `8va(` … `8va)` | Ottava alta |
| `8vb(` … `8vb)` | Ottava bassa |
| `ped(` … `ped)` | Sustain pedal |

- A span may open in one bar and close in a later one.
- Spans close by name because they overlap freely.
- A span's name followed by `(` or `)`, with or without a space, is that span: `cresc (` is a crescendo. A `(` or `)` with no span name before it is a slur.
- Slur parentheses may touch the notes they enclose or be spaced: `(F#5/8 E5 D5 C#5)`.
- Pitches under an ottava are written at sounding pitch.
- A slur or hairpin may be placed above or below the staff with `^` or `_` before its opening, as text is: `^(F#5/8 E5 D5)`, `_cresc(`, `^dim(`. Only the opening carries it; no other span takes one. Unplaced, a hairpin is drawn below the staff, and a slur on the side away from its notes' stems, or, when its notes are on two staves, curving toward the staff of its voice.
- In a fragment, `...` before an open continues a span opened before the fragment: `...cresc(`, `...(F#5`, with its side after the dots: `...^cresc(`. It is written before the voice's first event in the fragment, and its close is written as usual, or left out if the span runs past the fragment. On a `dyn:` or `tempo:` line it goes at `@1` of the first bar: `tempo: @1 ...rit( to=56`.

#### What is in force at a fragment's start

A fragment of a longer score states what is in force where it starts, so that it reads, plays and draws as it sounds there. Key and meter are on its first bar (section 5), each staff's clef starts its first line, and spans and ties cut at its start are marked with `...` and `~`. The rest:

- The dynamic in force: `...<f>` before the voice's first event, unless that event, or the voice's `dyn:` line at its position, states a dynamic. `<fp>` leaves `<p>` in force; `<sf>`, `<sfz>`, `<fz>` and `<rfz>` leave the dynamic before them.
- The tempo in force: `@1 ...tempo=72` on the first bar's `tempo:` line, unless `@1` sets a tempo.
- A technique or mute in force: `<pizz>` or `<mute=on>` at the start of the voice's first line, unless the line starts by changing it.

```breve
bar 10 key=D meter=4/4
tempo: @1 ...tempo=72
Vn: <clef=treble> <pizz> ...<f> A4/2 B4/4 C#5
```

A reminder is not a marking. It is drawn as a courtesy mark in brackets, "(f)", "(♩ = 72)", plays as the starting level and tempo, and is dropped when the fragment is written back into its score. Like `...` before a span, it appears only in a fragment and only where the fragment starts; what is in force is taken from earlier bars of the same movement.

```
Vn:  cresc( D5/4~gliss A5/4 G5/2!tr
Vn:  F#5/2. cresc) <f> E5/4
```

### Changes in the line: `<…>`

Something that is not a note and holds from a point in the line on is written in angle brackets: `<name>`, or `<name=value>`. Dynamics are written the same way (see above): `<mp> A4/2 <ff> B4`.

```breve
bar 1 key=C meter=4/4
Vc: <clef=bass> C3/4 E3 <clef=tenor> D4 E4

bar 2
Vc: F4/2 G4
```

- `<clef=treble>`, `<clef=bass>`, `<clef=alto>`, `<clef=tenor>` change the staff's clef from the next event on; the clef name alone, `<tenor>`, is the same and prints in full. A clef belongs to the staff, so it is written in voice 1's line.
- At the start of a line, a clef states the clef in force; a fragment starts each staff's first line with one. A clef that repeats the one in force is dropped.
- `<pizz>` and `<arco>` change the playing technique, `<mute=on>` and `<mute=off>` put a mute on or take it off ("con sord.", "senza sord."); each holds until changed, is printed above the next event, and needs an event after it in the line. One that repeats what is in force is dropped.
- `<breath>` and `<caesura>` mark a breath or a caesura after the event before them, attached to neither event; they need an event before them in the line.
- `<staff=Pf.L>` draws the voice's following events on another staff of the same instrument, until the next `<staff=…>` or the end of the line: cross-staff notes in a piano part.
- `<B5x=splash>` states a sound a percussion staff adds (section 7). It is written only in a fragment, at the start of the staff's first voice-1 line, after its clef; a score adds sounds in its header.
- An unknown name is an error that lists the valid ones.

```breve
bar 1 key=C meter=4/4
Vc: <clef=bass> <pizz> C3/4 E3 G3 <breath> <arco> C4
```

A slur and hairpins placed above the right hand, where the left hand's notes cross into its staff, and a slur left to its default:

```breve
bar 1 key=Ab meter=3/2
Pf.R: Ab4/2 ^cresc( ^(G4/4 Ab4 cresc) ^dim( C5/4. Bb4/8) dim)
Pf.L: (D3/8 Ab3 <staff=Pf.R> Cb4 D4) <staff=Pf.L> (Db3 Ab3 <staff=Pf.R> Bb3 Db4) <staff=Pf.L> (Db3 G3 <staff=Pf.R> Db4 Eb4)
```

---

## 15. Beat-positioned lines

`tempo:`, `chords:` and `Staff dyn:` hold no notes, so their contents are placed by beat. `@n` sets the position for the tokens that follow it.

_Proposed:_ a beat is one unit of the meter's denominator. In 4/4, `@3` is the third quarter. In 6/8, `@4` is the fourth eighth.

Different items may share a beat, but the same item twice at one beat is an error (section 16).

A position between beats is written as a decimal where that is exact, `@2.5`, and otherwise as a beat plus a fraction of a beat: `@1+1/3` is the second note of a triplet that starts on beat 1.

### `tempo:`

| Token | Meaning |
|---|---|
| `tempo=72` | Quarter notes per minute |
| `"Andante"` | Printed tempo text |
| `rit(` … `rit)` | Ritardando; `rit( to=56` names the tempo reached |
| `accel(` … `accel)` | Accelerando; takes `to=` likewise |
| `a-tempo` | Return to the last `tempo=` |
| `!ferm` | Fermata on every staff at this beat |

Text on a `tempo:` line is printed above the score; `_` places it below.

```breve
bar 10  key=D  meter=4/4
tempo:  @3 rit( to=56

bar 11
tempo:  @4 !ferm

bar 12
tempo:  @1 rit) a-tempo
```

### `chords:`

Chord symbols are annotations, not sounding notes. They belong to the score, not to a staff.

```
chords:  @1 D  @3 G/B
```

A chord symbol is a root, a quality, any alterations and an optional bass, with no spaces: `D`, `Bbm7`, `G7b9/B`, `Csus4`.

- Root and bass: a letter `A`–`G`, in either case, with an optional `#` or `b`: `g/b` is `G/B`, `bb7` is `Bb7`, and `am` is `Am`. The quality keeps its case: `m` is minor and `M` in `mMaj7` major.
- Qualities: none (major), `m`, `dim`, `aug`, `6`, `m6`, `7`, `maj7`, `m7`, `mMaj7`, `dim7`, `aug7`, `m7b5`, `9`, `maj9`, `m9`, `11`, `m11`, `13`, `maj13`, `m13`, `sus2`, `sus4`, `5`.
- Alterations, after the quality: `b5`, `#5`, `b9`, `#9`, `#11`, `b13`, `add9`, `add11`, `add13`, `sus2`, `sus4`.
- Where a quality and a quality plus alteration spell the same letters, the longest quality is read: `m7b5` is half-diminished.

An unknown quality or alteration is an error that lists the valid ones. Anything else is written as quoted text — `@1 "N.C."` — which prints and never plays.

A bar without a `chords:` line prints nothing new.

### `Staff dyn:`

Dynamics normally sit on the note line. The `dyn:` line is for a dynamic that begins or ends inside a note. Each voice has its own: `Pf.R v2 dyn:` belongs to voice 2, and `Pf.R dyn:` to voice 1.

```breve
bar 12  key=D  meter=4/4
Vn:      D5/1
Vn dyn:  @1 <p> cresc(  @3 cresc) dim(

bar 13
Vn:      R
Vn dyn:  @1 dim)
```

It accepts dynamics in angle brackets, `cresc(` … `cresc)` and `dim(` … `dim)`. A hairpin opened on a `dyn:` line closes on the same voice's `dyn:` line, and one opened on a note line closes on a note line: the two are matched separately.

---

## 16. Validation

A bar is rejected, with the bar, line, column and token named, when:

- a line does not match the grammar (appendix A)
- a voice's durations do not add up to the bar's length: its `len=` if given, otherwise its meter
- bar numbers do not increase within a movement, or `bar 0` is not a movement's first bar
- `movement` lines are not numbered 1, 2, 3 in order, a fragment has more than one, a line other than a bar line follows one, or a movement's first bar leaves out its key or meter
- a tie, connector or span starts in one movement and ends in another, or a repeat or jump leaves its movement
- the first event on a line has no duration
- a mark or connector has no event before it
- a mark, span, dynamic, chord quality, clef, key or line type is not in the vocabulary; the error lists the valid words and suggests the nearest
- `R` shares its line with another event
- a tie does not reach a note of the same pitch: the next event in the voice, across barlines, must hold at least one of the tied pitches, spelled the same (`Fb5~ E5` is rejected), and must not be a rest, spacer or `R`
- `~gliss` or `~port` reaches a rest, spacer or `R`
- a span is closed that was never opened
- `...` or a leading `~` appears in a full score, or anywhere but before a voice's first event in the document (on a beat line, at `@1` of the first bar)
- a beat position falls at or beyond the end of the bar
- the same item appears twice at one beat of a `tempo:`, `chords:` or `dyn:` line (`@3 !ferm !ferm`); different items may share a beat (`@1 C Am`)
- a length given with `:` cannot be spelled: it is zero, needs a tuplet, is finer than a 128th, starts off the grid, runs past the bar, or is inside a tuplet or grace group (section 17)
- a staff is not declared, or a voice is outside `v1`–`v9`; an undeclared staff's error lists the declared ones
- a lyrics line comes before its voice's note line, or its voice has none in the bar
- a verse has more or fewer syllables than its bar has notes that take one
- an instrument's `clef=` gives a different number of clefs than it has staves
- an instrument's `sounds=` is not an interval: a perfect third, a major fifth, a number above 22
- a `group` or `subgroup` joins fewer than two instruments, instruments that are not neighbours, overlaps another at its level, or (a subgroup) lies outside every group
- a clef change `<clef=…>` is in a voice other than voice 1
- `<pizz>`, `<arco>` or `<mute=…>` has no event after it in its line, or `<breath>` or `<caesura>` none before it
- `<staff=…>` names a staff of another instrument
- on a percussion staff: a note takes an accidental, sits at a place with no sound, or carries `~gliss`, `~port`, `!tr`, `!turn`, `!mord` or `!arp`; `8va(` or `8vb(` covers it; its instrument has `sounds=`; or its clef changes. Elsewhere: a note has a notehead suffix, or a clef changes to `perc` or `perc1`
- `!open` is on a note other than the closed hi-hat, or `!open` or `!ghost` is on a chord's brackets or off a percussion staff
- a `perc` line names a staff that is not a percussion staff, adds a sound at a place of the `perc` table, adds a place twice, or names an unknown sound (the error lists them); a staff has two `perc` lines
- `<place=sound>` is anywhere but at the start of a fragment's staff's first voice-1 line, or in a full score
- a tremolo mark is on a rest, a grace note, or an event that already has one; a tremolo group does not hold exactly two notes or chords of one written length; or a measured tremolo's value does not fit its note's written length a whole number of times, at least twice (section 14, Tremolos)
- in a full score, a repeat, ending or jump breaks a rule of section 5: a repeat inside a repeat, a start never ended, endings that do not cover passes 1 to N, `repeats=` with endings or with `repeat=end`, `barline=` on a bar ending a repeat, `then=` or `retake=` without `goto=`, a second segno or coda, or a jump whose label or exit is missing

A tie or connector on the last event of a voice in the document ties out of it, and is accepted: a fragment may end inside a tie.

Every error in a document is reported, not only the first. A bar whose line does not parse is not checked further, so a skipped line is not also reported as a voice that is too short.

Errors read `line:column: bar N: message`, for example:

```
3:9: bar 1: unknown mark "staccato", did you mean "stacc"? Valid: stacc, stacciss, ten, acc, marc, ferm, tr, turn, mord, arp, trem, trem8, trem16, trem32
3:1: bar 1: the voice lasts 3/4 of a whole note, but the bar lasts a whole note (meter=4/4)
```

---

## 17. Duration shorthand for input

A command such as "a C lasting two and a half beats" should not need the caller to work out the spelling. On input only, a note, chord or rest may give a plain length as a fraction of a whole note with `:`, and it is spelled as written values when read:

```breve
bar 20  key=C  meter=4/4
Fl: r/4 C5:5/8 r/8
```

reads as

```breve
bar 20  key=C  meter=4/4
Fl: r/4 C5/4~ C5/4. r/8
```

- Notes and chords are spelled as tied values; rests as separate rests.
- A length is sticky like a written duration: `C5:1/4 D5 E5` is three notes a quarter long, each spelled at its own position. A written duration makes the sticky value written again.
- Marks other than `!ferm` go on the first value, `!ferm` and the connector on the last; dynamics, text and span opens start at the first, span closes end at the last.
- A length is not allowed inside a tuplet or grace group, nor may a sticky length reach into one. It must be a whole number of 128ths, with a power of two below the line, and must not run past the end of the bar.
- Written values sent directly are kept exactly as given. A read always returns written values.

### Spelling rule

A bar has levels, coarsest first:

| Meter | Groups between bar and beat | Beat | Below the beat |
|---|---|---|---|
| Count 4: `4/4`, `4/2`, `4/8` | two of two beats | one unit | halves, repeatedly |
| Count 2 or 3: `2/4`, `3/4`, `2/2`, `3/8` | none | one unit | halves |
| Compound, count 6 or 9 | none | three units, dotted | one unit, then halves |
| Compound, count 12 | two of two beats | three units, dotted | one unit, then halves |
| Any other count: `5/4`, `7/8` | none | one unit | halves |

From the onset, take the longest value, plain or single-dotted, that fits in what is left and crosses a boundary of a level only if it starts on a boundary of that level. In a compound meter, a value that crosses a beat must also last a whole number of beats. Tie it to the next value, and repeat.

- `C5:5/8` from beat 2 of 4/4: a half would cross the middle of the bar without starting on it, so a quarter; from beat 3, a dotted quarter crosses beat 4 but starts on a beat. `C5/4~ C5/4.`
- `C5:1/2` from beat 1 of 6/8: a half would cross beat 2 without lasting whole beats. `C5/4.~ C5/8`
- Rests are dotted only in compound meters: `r:3/8` from beat 3 of 4/4 is `r/4 r/8`, from beat 1 of 6/8 it is `r/4.`.
- Double dots are never produced.
- In the first bar, a `len=` shorter than the meter is a pickup: its music is spelled as the end of a full bar. Other `len=` bars count from their start, the levels repeating past the meter's length.
- Irregular meters such as `5/4` have no groups between bar and beat until the format can state a grouping (section 20).

---

## 18. Breve carried in other formats

A program may carry Breve inside its own messages, such as a string in a JSON field, with the line breaks escaped:

```json
{
  "bars": "20-21",
  "content": "bar 20\nFl: C5/16 D5 E5 F#5 C5 D5 E5 F#5 r/2\nbar 21\nFl: R"
}
```

The Breve carried is a document like any other: a full score, or a fragment that parses on its own (section 14). What the message around it says, and how a program applies it, is the program's, not this format's.

---

## 19. Complete example

```breve
breve 0.4
title "Example"

instrument Vn name="Violin"  clef=treble
instrument Pf name="Piano"   staves=R,L clef=treble,bass

bar 9  key=D  meter=4/4
tempo:   @1 tempo=72 "Andante"
chords:  @1 D  @3 G/B
Vn:      <mp> "dolce" A4/2!tr B4/4!turn C#5
Pf.R:    [D4 F#4 A4]/2 [D4 G4 B4]
Pf.L:    D3/2 B2

bar 10
tempo:   @3 rit( to=56
chords:  @1 A7
Vn:      cresc( D5/4~gliss A5/4 G5/2!tr
Pf.R:    [C#4 E4 G4]/1!arp
Pf.L:    ped( A2/1

bar 11
tempo:   @4 !ferm
chords:  @1 D/F#
Vn:      F#5/2. cresc) <f> E5/4
Pf.R:    [D4 F#4 A4]/2. [C#4 E4 A4]/4
Pf.L:    F#2/2. ped) A2/4

bar 12
tempo:   @1 rit) a-tempo
chords:  @1 D
Vn:      <p> D5/1
Pf.R:    [D4 F#4 A4]/1
Pf.L:    D2/1
```

---

## 20. Not yet specified

### Owned by the application, not the format

What a program keeps beside Breve, and the requests it takes (section 1), are specified by that program, not here, including:

- Write semantics: whether a line replaces that voice's whole bar, whether part of a bar can be edited, and what happens to spans that crossed it.
- Stable bar identity underneath bar numbers, which shift when a bar is inserted.

### Needed for real scores

- Lyrics, with verses and syllables that span several notes.
- Playing techniques that change the sound: harmonics, bowing.
- Trills and turns with an accidental.
- Overriding a span's printed text ("rall." for `rit(`).
- Tempo in a unit other than the quarter note.
- Beat grouping for irregular meters (`5/4` as 3+2, `7/8` as 2+2+3), used by the spelling rule of section 17.

### Can wait

- Beaming overrides, cue notes, fingering, microtones.
- Percussion staves of two or three lines, sticking (R and L), choked cymbals, slash and rhythm notation.
- Multi-bar rests, which are derived when parts are printed and not stored.

---

## 21. Canonical form

Every read prints Breve in one form only, so that output is deterministic and a diff of two reads shows only what changed. A parser accepts any form the grammar allows; a printer always writes this one. The examples elsewhere in this document are aligned for reading and are not canonical.

### Document

- UTF-8, LF line endings, a final newline, no trailing spaces, no tabs.
- One space between tokens on every line. Never column alignment.
- Comments are not printed.
- A full score starts with its header: `breve`, `title` and `composer` (each only if present), a blank line, then the `instrument` lines in score order (`name=`, `abbr=`, `staves=`, `clef=` and `sounds=`, in that order), then `perc` lines, one per percussion staff in score order with its places lowest first, then `group` lines and then `subgroup` lines, each in score order, then `ext` lines in the order written. A fragment has no header.
- One blank line before each bar line, except at the very start of a fragment, and before and after each `movement` line. A movement's first bar states its key and meter.
- A range of bars printed from a score is a fragment: no header, `key=` and `meter=` on its first bar, `...` before each span cut at its start and `~` before each note tied into it. A span cut at its end is printed open, with no close.

### Bar lines

- `bar N`, then `key=`, `meter=`, `len=`, `rehearsal=`, `label=`, `repeat=`, `passes=`, `repeats=`, `exit=`, `goto=`, `then=`, `retake=` and `barline=`, in that order.
- `repeat=start-end` for a bar that starts and ends a repeat played twice; `repeat=start repeats=3` for one played three times. `passes=` as ranges where they run on: `1-4`, `1,3`.
- `key=` and `meter=` are printed on the first bar and wherever they change. `len=` is printed on every bar that has one.

### Lines within a bar

1. `tempo:`
2. `chords:`
3. For each staff in score order, each voice in voice order: its note line, then its lyrics lines in verse order, then its `dyn:` line.

- A line with nothing on it is not printed. A staff silent for the bar has no line; a whole-bar rest prints `R`.
- `v1` is printed only when the staff has another voice in the same bar.
- A line is its label, a colon, one space and its content.
- Verse 1 is printed `lyrics:`, never `lyrics 1:`. A syllable is quoted only where it must be (section 6).

### Durations

- A duration is printed on the first event of a note line and wherever an event's value, dots included, differs from the sticky duration.
- The rule runs straight through tuplets, which share the line's sticky duration.
- A grace group's first note always carries a duration; after the group, the line's sticky duration resumes.
- A slashed grace group is written `{/C#5/8}`, the slash touching the brace and the first note.
- `R` never carries a duration.

### Tokens around an event

- Attached forms are printed attached: `C5/4!stacc~`, `(F#5`, `^(F#5`, `C#5)`, `cresc(`, `_cresc(`, `cresc)`, `^"solo"`.
- Clefs as `<clef=…>`, never the shorthand. A full score prints them in the header and in a line only where the clef changes; a fragment, and a range printed as one, starts each staff's first line with the clef in force.
- Before an event, in order: a reminder (`...<f>`); span opens, continued (`...`) ones first, each in span-table order; then the dynamic; then text; then the slur opens touching the event, `...(` before `(`; then a leading `~` touching the event: `cresc( <p> (~F#5`.
- After an event, in order: marks in mark-table order, then the connector, then a slur `)` touching the event, then span closes in span-table order.
- Pitches and chord symbols with capital letters.
- A chord's pitches in ascending pitch order.
- Text placement, `^` or `_`, as written.
- Tuplets in the `n{…}` shorthand where the ratio is the inferred one (section 12), otherwise `n:m{…}`.

### Beat-positioned lines

- `@` groups in beat order, one per distinct position.
- Within a group: reminders (`...tempo=72`), then continued opens (`...`), then span closes, then values (`tempo=`, dynamics, chord symbols), then text, then span opens, then `a-tempo` and `!ferm`. Continued opens come first so that a span cut at a fragment's start can close at its `@1`.
- Positions as the shortest exact decimal (`@2.5`, never `@2.50`), otherwise as a mixed fraction (`@1+1/3`).

### Pitches

- Accidentals as written; `n` only where a natural is forced.
- A percussion place with a capital letter and a lowercase notehead: `G5x`. A fragment's `<place=sound>` markers follow the staff's clef, places lowest first.

### Example

Section 19's example in canonical form:

```
breve 0.4
title "Example"

instrument Vn name="Violin" clef=treble
instrument Pf name="Piano" staves=R,L clef=treble,bass

bar 9 key=D meter=4/4
tempo: @1 tempo=72 "Andante"
chords: @1 D @3 G/B
Vn: <mp> "dolce" A4/2!tr B4/4!turn C#5
Pf.R: [D4 F#4 A4]/2 [D4 G4 B4]
Pf.L: D3/2 B2

bar 10
tempo: @3 rit( to=56
chords: @1 A7
Vn: cresc( D5/4~gliss A5 G5/2!tr
Pf.R: [C#4 E4 G4]/1!arp
Pf.L: ped( A2/1

bar 11
tempo: @4 !ferm
chords: @1 D/F#
Vn: F#5/2. cresc) <f> E5/4
Pf.R: [D4 F#4 A4]/2. [C#4 E4 A4]/4
Pf.L: F#2/2. ped) A2/4

bar 12
tempo: @1 rit) a-tempo
chords: @1 D
Vn: <p> D5/1
Pf.R: [D4 F#4 A4]/1
Pf.L: D2/1
```

---

## Appendix A. Grammar

The grammar uses the EBNF notation of the XML 1.0 specification: `?` optional, `*` zero or more, `+` one or more, `|` choice, `[...]` a character class, `'...'` a literal. It describes syntax only; section 16 lists the checks made on a document that parses.

Two rules apply on top of the productions:

- **[Longest match]** Where literals overlap, the longest is taken: `stacciss` before `stacc`, `<sfz>` before `<sf>`, `Bbb3` as B double flat, `m7b5` as one quality.
- **[Separation]** Two adjacent tokens in a line must be separated by `S` when both are words: a token is a word when it begins and ends with a letter, digit, `.`, `#`, `/` or `@`. So `C5/4 D5` is two notes, and `C5/4D5` does not parse. Tokens that begin or end with `(` `)` `[` `]` `{` `}` `!` `~` `^` `_` or `"` need no separation.

### Document

```ebnf
Document      ::= Blank* (HeaderLine End Blank*)* Movement*
Movement      ::= (MovementLine End Blank*)? (BarLine End Blank* (ContentLine End Blank*)*)*
MovementLine  ::= S? 'movement' S Digits (S String)?
Blank         ::= S? Comment? EOL
End           ::= S? Comment? EOL          /* the last line of a document may omit its EOL */
Comment       ::= '%' [^#xA#xD]*
EOL           ::= #xA | #xD #xA
S             ::= [#x20#x9]+
Digits        ::= [0-9]+
Name          ::= [A-Z] [A-Za-z0-9_]*      /* never a keyword, which are lowercase */
String        ::= '"' ([^"#x5C#xA#xD] | '\"' | '\\')* '"'    /* #x5C is the backslash */
```

### Header (section 4)

```ebnf
HeaderLine    ::= S? (VersionLine | TitleLine | ComposerLine | InstrumentLine | PercLine | GroupLine | ExtLine)
PercLine      ::= 'perc' S Name ('.' Name)? (S Place '=' Sound)+
ExtLine       ::= 'ext' S ExtName S ExtName (S ExtValue)*
ExtName       ::= [a-z] [a-z0-9-]*
ExtValue      ::= ExtWord ('=' (ExtWord | String))? | String
ExtWord       ::= [A-Za-z0-9_.+#-]+
GroupLine     ::= ('group' | 'subgroup') (S Name)+
VersionLine   ::= 'breve' S Digits '.' Digits
TitleLine     ::= 'title' S String
ComposerLine  ::= 'composer' S String
InstrumentLine ::= 'instrument' S Name (S InstrumentAttr)*   /* name= once, required in a full score */
InstrumentAttr ::= 'name=' String | 'abbr=' String | 'clef=' Clef (',' Clef)* | 'staves=' Name (',' Name)* | 'sounds=' Interval
Interval      ::= ('+' | '-') ('P' | 'M' | 'm' | 'A' | 'd') Digits   /* 1 to 22; P only for 1, 4, 5 and compounds */
Clef          ::= 'treble' | 'bass' | 'alto' | 'tenor' | 'perc1' | 'perc'
Place         ::= [A-Ga-g] [0-9] ('x' | 'd' | 't')?    /* section 7, Percussion */
Sound         ::= [a-z] [a-z0-9-]*                 /* one of section 7's sounds */
```

### Bars (section 5)

```ebnf
BarLine       ::= S? 'bar' S Digits (S BarAttr)*
BarAttr       ::= 'key=' Key | 'meter=' Digits '/' Digits | 'len=' Digits '/' Digits
                | 'repeat=' ('start' | 'end' | 'start-end') | 'repeats=' Digits
                | 'passes=' Passes (',' Passes)* | 'barline=' ('double' | 'dashed' | 'final')
                | 'label=' ('segno' | 'coda') | 'exit=' ('coda' | 'fine')
                | 'goto=' ('start' | 'segno') | 'then=' ('coda' | 'fine') | 'retake=yes'
                | 'rehearsal=' [A-Za-z0-9]+
Passes        ::= Digits ('-' Digits)?
Key           ::= [A-G] ('#' | 'b')? 'm'?

ContentLine   ::= S? (NoteLine | DynLine | LyricsLine | TempoLine | ChordLine)
StaffLabel    ::= Name ('.' Name)? (S Voice)?
Voice         ::= 'v' [1-9]
```

### Note lines (sections 6–14)

```ebnf
NoteLine      ::= StaffLabel S? ':' (S? NoteContent)?
NoteContent   ::= Item (S? Item)*           /* [Separation] */
Item          ::= Event | Text | SpanOpen | SpanClose | SlurOpen | SlurClose | Marker
                | ContinuedOpen | Reminder | TieIn   /* fragments only, before a voice's first event */

Event         ::= Sounding | Rest | Spacer | BarRest | Tuplet | TremoloGroup | GraceGroup
Sounding      ::= (Note | Chord) (S? Mark)* (S? Connector)?
Note          ::= Key (Duration | Shorthand)?
Chord         ::= '[' S? ChordNote (S ChordNote)* S? ']' (Duration | Shorthand)?
ChordNote     ::= Key (S? NoteMark)*
Key           ::= Pitch | Place             /* a Place on a percussion staff, a Pitch elsewhere */
NoteMark      ::= '!open' | '!ghost'
Rest          ::= 'r' (Duration | Shorthand)? (S? Mark)*
Spacer        ::= 's' Duration?
BarRest       ::= 'R' (S? Mark)*

Pitch         ::= [A-Ga-g] Accidental? [0-9]
Accidental    ::= 'bb' | 'b' | '#' | 'x' | 'n'
Duration      ::= '/' ('1' | '2' | '4' | '8' | '16' | '32' | '64' | '128') ('.' '.'?)?
Shorthand     ::= ':' Digits '/' Digits     /* input only, section 17 */

Tuplet        ::= Digits (':' Digits)? S? '{' S? NoteContent S? '}'
TremoloGroup  ::= 'trem' ('8' | '16' | '32')? '{' S? NoteContent S? '}'
GraceGroup    ::= '{' S? ('/' S?)? (Note | Chord) (S (Note | Chord))* S? '}'

Mark          ::= '!' MarkName
MarkName      ::= 'stacc' | 'stacciss' | 'ten' | 'acc' | 'marc' | 'ferm' | 'tr' | 'turn' | 'mord' | 'arp'
                | 'trem' | 'trem8' | 'trem16' | 'trem32' | 'open' | 'ghost'
Connector     ::= '~' ('gliss' | 'port')?

Dynamic       ::= '<' DynamicName '>'
DynamicName   ::= 'pppp' | 'ppp' | 'pp' | 'p' | 'mp' | 'mf' | 'f' | 'ff' | 'fff' | 'ffff'
                | 'fp' | 'sf' | 'sfz' | 'fz' | 'rfz'
Text          ::= ('^' | '_')? String
SpanName      ::= 'cresc' | 'dim' | 'tr' | '8va' | '8vb' | 'ped'
SpanOpen      ::= (Side S?)? SpanName S? '('    /* a Side only before 'cresc' or 'dim' */
Side          ::= '^' | '_'
SpanClose     ::= SpanName S? ')'
Marker        ::= Dynamic | '<' MarkerBody '>'     /* sections 13 and 14; no spaces inside */
MarkerBody    ::= 'clef=' Clef | Clef | 'pizz' | 'arco' | 'mute=on' | 'mute=off'
                | 'breath' | 'caesura' | 'staff=' Name ('.' Name)? | Place '=' Sound
SlurOpen      ::= (Side S?)? '('
SlurClose     ::= ')'
ContinuedOpen ::= '...' S? (SpanOpen | SlurOpen)
Reminder      ::= '...' S? Dynamic
TieIn         ::= '~'                       /* with no event before it on the line */
```

A `^` or `_` followed by a string is text, and otherwise the side of the slur or hairpin it opens. A `SpanOpen` or `SpanClose` is tried before a slur, so `cresc (` is a crescendo; `(` with no span name before it is a slur. A lowercase pitch has a letter, an optional accidental and a digit, which no lowercase word of a note line has, so `d4` is a note and `dim(` a span.

### Beat-positioned lines (section 15)

```ebnf
Position      ::= '@' Digits ('.' Digits | '+' Digits '/' Digits)?

TempoLine     ::= 'tempo' S? ':' (S? TempoGroup (S TempoGroup)*)?
TempoGroup    ::= Position (S TempoItem)*
TempoItem     ::= 'tempo=' Digits | Text | 'a-tempo' | '!ferm'
                | '...tempo=' Digits   /* fragments only, at @1 of the first bar */
                | '...'? S? ('rit' | 'accel') S? '(' (S 'to=' Digits)?
                | ('rit' | 'accel') S? ')'

ChordLine     ::= 'chords' S? ':' (S? ChordGroup (S ChordGroup)*)?
ChordGroup    ::= Position (S (ChordSymbol | String))*
ChordSymbol   ::= Root Quality? Alteration* ('/' Root)?
Root          ::= [A-Ga-g] ('#' | 'b')?
Quality       ::= 'm' | 'dim' | 'aug' | '6' | 'm6' | '7' | 'maj7' | 'm7' | 'mMaj7' | 'dim7'
                | 'aug7' | 'm7b5' | '9' | 'maj9' | 'm9' | '11' | 'm11' | '13' | 'maj13'
                | 'm13' | 'sus2' | 'sus4' | '5'
Alteration    ::= 'b5' | '#5' | 'b9' | '#9' | '#11' | 'b13' | 'add9' | 'add11' | 'add13'
                | 'sus2' | 'sus4'

DynLine       ::= StaffLabel S 'dyn' S? ':' (S? DynGroup (S DynGroup)*)?
LyricsLine    ::= StaffLabel S 'lyrics' (S [1-9])? S? ':' (S? Syllable (S Syllable)*)?   /* section 6 */
Syllable      ::= '_' | (String | [^ \t"]+) '-'?
DynGroup      ::= Position (S? DynItem)*
DynItem       ::= Dynamic | (Side S?)? ('cresc' | 'dim') S? '(' | ('cresc' | 'dim') S? ')'
                | '...' S? (Side S?)? ('cresc' | 'dim') S? '('
```
