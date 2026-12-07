# Demos

A demo shows a language decision as notation: each option drawn by Verovio
beside its Breve, on a local page that reloads as the file is edited.
Decisions with a visible effect are taken from a demo (`AGENTS.md`).

## Viewing

The notation server's `demo` service, run against this checkout, draws them at
<http://127.0.0.1:8070/demos>. Editing a file here reloads its open page.

## A demo file

One Markdown file per decision, named for it (`compound-meter.md`):

````markdown
# The question, as the title

Any prose: the context, what is being decided.

## A — The first option

A note on what it does and costs.

```breve
bar 1 key=C meter=6/8
Vn: C5/4.~ C5/8 r/4
```

## B — The second option

```breve
…
```

```mei
<mei …>…</mei>
```
````

- Each `##` heading is an option; its prose is its note.
- An option needs a ` ```breve ` block, a ` ```mei ` block, or both. With MEI,
  the MEI is drawn and the Breve shown as its source: that is how an option
  shows syntax the parser does not read yet.
- An option whose Breve does not parse shows its errors where its notation
  would be.

## Demos and the decisions they led to

| Demo | Decision |
|---|---|
| [`compound-meter`](compound-meter.md) | No (option A, 2026-11-30): in 6/8, 9/8 and 12/8 a value that crosses a beat lasts whole beats, so four eighths from the downbeat are `/4.~ /8`. Story 014 |
| [`barlines`](barlines.md) | Words on the bar line (option A, 2026-11-30), the feature as the key: `repeat=start`, `repeat=end`, `repeat=start-end`, and `barline=double`, `barline=dashed`, `barline=final`. Story 060 |
| [`repeats`](repeats.md) | Option A, 2026-11-30: endings are `passes=1-4`, `passes=5`, and their highest pass is the count; without endings, `repeats=3` ends a repeat played three times in all. Repeats do not nest: a repeat inside a repeat is written with jumps. Story 060 |
| [`jumps`](jumps.md) | Option B, 2026-11-30: labels and go-to, `label=segno`, `exit=coda`, `goto=segno then=coda`, `label=coda`; repeats are not played again after a jump unless `retake=yes`. Whether other labels are rehearsal marks: the next demo. Story 060 |
| [`rehearsal-marks`](rehearsal-marks.md) | Option B, 2026-11-30: their own key, `rehearsal=A`, printed boxed; labels stay jump targets only, printing only as `segno` and `coda`. Story 060 |
| [`clef-changes`](clef-changes.md) | 2026-11-30: `<…>` is the form for anything not a note in a note line, `<name>` or `<name=value>`. Clefs `<clef=bass>` (shorthand `<bass>`) override the header's default, given as `clef=bass` (`staves=R,L clef=treble,bass`); a fragment starts each staff's first line with its clef. Also `<pizz>`, `<arco>`, `<mute=on/off>`, `<breath>`, `<caesura>`, `<staff=…>`. Stories 061 and 065 |
| [`lyrics`](lyrics.md) | Option A, 2026-11-30: a lyrics line per verse under the note line (`Sop lyrics:`, `Sop lyrics 2:`, `Sop v2 lyrics:`), syllables in note order with rests skipped; `-` ends a syllable joined to the next, `_` holds a syllable over another note; a syllable with a space is quoted; a count that does not match is an error. Story 062 |
| [`transposition`](transposition.md) | Option B, 2026-11-30: `sounds=-M2`, the interval an instrument sounds at from written, kept over semitones; Breve stays at concert pitch; scores drawn transposed by default, concert pitch an option. Story 063 |
| [`grouping`](grouping.md) | Option A, 2026-11-30: header lines `group Fl Ob` (bracket) and `subgroup Vn1 Vn2` (sub-bracket, inside a group); no overlap, neighbours only; braces only from multi-staff instruments. Story 064 |
| [`dynamics-and-case`](dynamics-and-case.md) | Option B, 2026-12-02: dynamics in angle brackets, `<mp>`, `<ff>`, `<sfz>`, with `...<f>` as a reminder; a bare dynamic is an error. Pitches and chord symbols in either case (`g4`, `d/f#`), printed with capitals. Breve 0.2. Story 106 |
| [`fragment-context`](fragment-context.md) | Option A, 2026-11-30: `...` marks what is in force from before, where it belongs: `...<f>` before a voice's first note, `...tempo=72` at `@1` of the tempo line. Reminders, drawn in brackets, never written back as markings. Story 043 |
| [`grace-notes`](grace-notes.md) | Option A, 2026-11-30: `{/C#5/8}` slashed, `{C#5/8}` unslashed. Story 066 |
| [`tremolo`](tremolo.md) | Option A, 2026-12-01: a repeated note or chord takes a mark with the value, `!trem8`, `!trem16`, `!trem32`, or `!trem` unmeasured; two notes or chords alternate in a group, `trem16{G4/2 B4/2}`, each at its shown value, the group lasting one of them. Story 091 |
| [`span-placement`](span-placement.md) | Option A, 2026-12-04, optional: `^` or `_` before a slur's or hairpin's opening, `^(`, `_cresc(`, as text has it. Unmarked, a hairpin is below the staff and a slur the engraver's choice. Story 117 |
| [`percussion`](percussion.md) | Option A, 2026-12-08: notes on staff places with a notehead suffix (`F4`, `G5x`, `F5d`, `E5t`); on a `perc` staff the usual drum-set places have fixed sounds no score changes; `perc Dr B5x=splash` adds sounds elsewhere, and a fragment states its additions after its clef (`<B5x=splash>`); `perc1` is a one-line staff with nothing fixed; `!open` and `!ghost`. Story 119 |
