# Changelog

Changes to the Breve language, newest first. Implementation changes are not
listed here. Each heading gives the date a version was released, or
`unreleased` for a version that may still change (see "Versions" in the
[README](README.md)).

## 0.4 — 2026-12-07

- Unpitched percussion. A staff with the clef `perc` (five lines) or `perc1`
  (one line) writes its notes as places on the staff with a notehead,
  `F4`, `G5x`, `F5d`, `E5t`. On a `perc` staff the usual drum-set places are
  fixed sounds that no score changes; a `perc` header line adds sounds at
  other places, `perc Dr B5x=splash`, from General MIDI's percussion map, and
  a fragment states what it adds after its clef, `<B5x=splash>`. New marks
  `!open` (hi-hat) and `!ghost`, written on one note of a chord when needed:
  `[C5!ghost G5x]` (sections 4, 7, 14, 16, 20, 21 and appendix A).

## 0.3 — 2026-12-06

- A slur or hairpin takes a side with `^` or `_` before its opening, as text
  does: `^(`, `_cresc(`, `^dim(`, and `...^cresc(` in a fragment. Unplaced, a
  hairpin is below the staff and a slur away from its stems, or across two
  staves toward its voice's staff (sections 14, 15 and appendix A).

## 0.2 — 2026-12-02

- Dynamics are written in angle brackets, like the changes of section 14:
  `<mp> A4/2 <ff> B4`, on note lines and `dyn:` lines, with `...<f>` as a
  reminder. A bare dynamic, which 0.1 wrote, is an error that names the
  bracketed form (sections 14, 15, 21 and appendix A).
- Pitches and chord symbols may be written in either case: `c#5` is `C#5`,
  `bb3` is B flat, and `g/b` is `G/B`. Accidentals and chord qualities keep
  their case, and Breve is printed with capitals (sections 3, 7, 15, 21 and
  appendix A).

## 0.1 — 2026-12-01

The first version, built up while the reference implementation was written.

- Section 18 shows Breve carried in another format, such as a JSON string, and no longer an application's request; sections 1 and 20 speak of what a program keeps, not of a stored score (sections 1, 18 and 20).
- The same item twice at one beat of a `tempo:`, `chords:` or `dyn:` line, such as `@3 !ferm !ferm`, is an error; different items may still share a beat (sections 15 and 16).
- Tremolos: `!trem8`, `!trem16`, `!trem32` repeat a note or chord in that value and `!trem` as fast as possible; `trem16{G4/2 B4/2}` alternates two notes or chords, the group lasting as long as one of them (sections 12, 14, 16 and appendix A).
- Fragment context: `...f` and `@1 ...tempo=72` remind a fragment of the
  dynamic and tempo in force, and `<pizz>`, `<mute=on>` restate a technique;
  reminders are not markings (section 14). This settles the last item that
  blocked a first implementation in section 20.
- Movements: `movement N "Title"` lines; bar numbers restart in each, and a
  bar is addressed as `2:15` (sections 5, 16, 21 and appendix A).
- Instrument names are attributes: `instrument Vn name="Violin" abbr="Vln."`.
  `name=` replaces the quoted name after the short name and is required in a
  full score; `abbr=` is the name printed beside systems after the first
  (section 4).
- Extension lines: `ext` with a namespace, a key and values carry settings
  that are not notation; a reader keeps a namespace it does not know (sections
  2 and 4).
- A formal grammar (appendix A) and a canonical printed form (section 21).
- Pickup and irregular bars with `len=` (section 5).
- Names start with a capital letter; every keyword is lowercase, so a line's
  first word gives its type (sections 4 and 5).
- Validation rules for ties, connectors, bar order and beat positions, and how
  errors are reported (section 16).
- Fragments mark what they cut at their start: `...` before a span open, `~`
  before a tied note (sections 11 and 14).
- The `:` length shorthand on notes, chords and rests, and its spelling rule
  (section 17).
- Slashed grace notes, `{/C#5/8}` (section 13).
- Clefs: the header's `clef=` (one per staff, `staves=R,L clef=treble,bass`)
  replaces `staff=` and `staves=R:treble,…`; `<clef=tenor>` changes a clef in
  a line, and `<…>` is the form for anything that is not a note (sections 4
  and 14).
- Changes in the line: `<pizz>`, `<arco>`, `<mute=on>`, `<mute=off>`,
  `<breath>`, `<caesura>` and `<staff=Pf.L>` for cross-staff notes (section
  14).
- Instrument grouping: `group` (bracket) and `subgroup` (sub-bracket) header
  lines (section 4).
- Transposing instruments: `sounds=` with an interval such as `-M2` on an
  instrument line; Breve stays at concert pitch (sections 4 and 7).
- Lyrics: `Staff lyrics:` and `Staff lyrics N:` lines, syllables matched to
  notes in order, `-` joins and `_` holds (sections 5 and 6).
- Repeats, endings, jumps, barlines and rehearsal marks on bar lines:
  `repeat=`, `repeats=`, `passes=`, `barline=`, `label=`, `exit=`, `goto=`,
  `then=`, `retake=`, `rehearsal=` (section 5).
