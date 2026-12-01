# MEI parity

**Status:** proposed · **Date:** 2026-11-29

Breve's features match MEI's: every feature Breve has is an MEI feature,
encoded the way MEI encodes it, and every musical feature of MEI's common music
notation (CMN) has a Breve form, so that a score can be read into Breve and
written back with no loss of musical content. When accepted, this becomes a
principle in `spec/SPEC.md` with a coverage matrix next to it.

## The requirement

Every feature Breve has is an MEI feature, encoded the way MEI encodes it, and
every musical feature of MEI's common music notation (CMN) has a Breve form, so
that a score can be read into Breve and written back with no loss of musical
content.

In scope for parity — the musical content of MEI CMN:

- Notes, chords, rests, spacers, voices (`layer`), staves, parts
- Durations, dots, tuplets, grace notes, ties, beams where explicit
- Articulations, ornaments, dynamics, hairpins, slurs, octave lines, pedal
- Tempo, key, meter, clefs and clef changes
- Repeats, endings, D.C./D.S., segno, coda, barline types, rehearsal marks
- Lyrics, verses, syllables
- Transposition, staff groups, chord symbols (`harm`)

Out of scope for parity, kept by a program beside Breve if at all (section 1 of the spec):

- Layout: page and system breaks, spacing, positions (`pb`, `sb`, `@ho`, `@vo`…)
- Editorial and critical apparatus: `app`, `rdg`, `choice`, `sic`/`corr`, `supplied`
- Facsimile and source description, the MEI header beyond title and composer
- Other repertoires: mensural notation and neumes

Once accepted, the requirement means:

- A **coverage matrix** lists every in-scope MEI element and attribute with its
  Breve form, or the story that adds it. It is the checklist for Breve's
  vocabulary.
- A new Breve feature is designed from its MEI encoding, not alongside it, and
  `SPEC.md` names the MEI element each construct corresponds to.
- Epic G's stories (`060`–`064`) and the items under "Needed for real scores" in
  section 20 of the spec become the gaps in that matrix.

## Open decisions

- **The boundary:** whether any of the out-of-scope list (lyrics' layout,
  editorial markup, mensural notation) should come into Breve.
- **A profile:** whether Breve's MEI output is narrowed to a written-down
  profile (MEI Basic as is, or narrower), and which MEI version.

## Outline of the work

Stories to cut once accepted:

- The coverage matrix, with each in-scope element mapped or assigned a story.
- `SPEC.md` names the MEI element for every construct.
- If a profile is chosen: the profile, written down, with a validator that
  Breve's MEI output passes.
- Stories `033` and `095` (MEI read, and round trips) become the core of
  the conversion rather than `could`.
