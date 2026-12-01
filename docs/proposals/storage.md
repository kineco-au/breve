# Storage

**Status:** proposed · **Date:** 2026-11-29

Choose the format of the stored score, the layer beneath Breve that
[`SPEC.md`](../../spec/SPEC.md) section 1 describes as "structured data with stable
IDs" holding everything, including what Breve cannot express. Record the
requirement that Breve's features match MEI's.

**Belongs to the notation server** (stories `071` and `076`), which owns the
stored score. The "Breve matches MEI for features" requirement belongs to the
language: when this is accepted it becomes a principle in `spec/SPEC.md` and a
coverage matrix next to it.

## The problem

Breve is a view of a score, not the score. Something has to hold the whole score:
layout, IDs that survive bar insertion (section 20), and anything a Breve edit
must preserve without touching. Nothing in the docs yet says what that is.

## Requirement: Breve matches MEI for features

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

Out of scope for parity, held in the stored score only (section 1 of the spec):

- Layout: page and system breaks, spacing, positions (`pb`, `sb`, `@ho`, `@vo`…)
- Editorial and critical apparatus: `app`, `rdg`, `choice`, `sic`/`corr`, `supplied`
- Facsimile and source description, the MEI header beyond title and composer
- Other repertoires: mensural notation and neumes

The boundary is itself an open decision (below). Once accepted, the
requirement means:

- A **coverage matrix** lists every in-scope MEI element and attribute with its
  Breve form, or the story that adds it. It is the checklist for Breve's
  vocabulary, as `docs/api-coverage.md` is in crombolo.
- A new Breve feature is designed from its MEI encoding, not alongside it, and
  `SPEC.md` names the MEI element each construct corresponds to.
- Epic G's stories (`060`–`064`) and the items under "Needed for real scores" in
  section 20 of the spec become the gaps in that matrix.

## Options

### A — MEI, restricted to a profile

- Stable IDs: every element may carry `xml:id`. Operations address elements by
  ID, so bar identity survives insertion.
- Holds everything: layout and editorial elements are native, so Breve edits can
  preserve what they do not touch.
- Verovio's native input, so the stored score renders without conversion
  (rendering proposal).
- An open, documented standard: a stored score is readable without our tools.
- MEI allows several encodings of the same thing (a slur as `slur` with
  `@startid`/`@endid` or as `@slur` on notes; a tie likewise). The store accepts
  one, defined as a profile. MEI Basic, the MEI community's restricted profile, is
  the starting point; ours may narrow it further.
- Cost: XML is clumsier to query and patch than JSON, which matters less when
  every operation addresses an element by ID.

### B — MNX

- The W3C Music Notation Community Group's successor to MusicXML, in JSON.
- Designed for semantic music, close to Breve's model.
- Cost: still in development at the time of writing, with no renderer that reads
  it natively; we would convert to MEI or MusicXML to render.

### C — MusicXML

- Every notation program reads it.
- Cost: describes a printed page more than the music, has no mandatory IDs, and
  is not Verovio's native model.

### D — Our own JSON model

- Shaped exactly to Breve, easiest to patch.
- Cost: a new format nobody else reads; layout and everything outside Breve has
  to be designed by us; rendering needs conversion.

## Recommendation

A. With the MEI parity requirement, MEI is the stored score: Breve is a readable
view of a profile of MEI, conversion between them is defined element by element,
and rendering reads the store directly. This also favours the "Verovio fork as
the core" toolchain option, in which Verovio's internal model, the stored score
and the render input are the same thing.

## Interim

Until this is decided, the server stores each score as its canonical Breve
in SQLite (story 071, 2026-11-30). Story 076, where what Breve cannot say
must survive a write, is where this proposal has to be settled and stored
scores migrated.

## Open decisions

- **The parity boundary:** whether any of the out-of-scope list (lyrics' layout,
  editorial markup, mensural notation) should come into Breve.
- **The profile:** MEI Basic as is, or narrowed, and which MEI version.
- **Element IDs in Breve:** whether a Breve read shows IDs (and how, without
  hurting readability) or IDs stay in the store and operations map bar and
  position to ID.
- **Fragment context** (section 20): with MEI as the store, what is in force at a
  bar is computed from the store; how a read shows it is still open.
- Whether the toolchain and rendering proposals are decided together with this.

## Outline of the work

Stories to cut once accepted:

- The MEI profile, written down, with a validator.
- The coverage matrix, with each in-scope element mapped or assigned a story.
- `SPEC.md` names the MEI element for every construct.
- The store reads and writes the profile with stable IDs.
- A Breve read of a bar range from the store, and a write that preserves
  elements Breve does not express.
- Story `032`/`033` (MEI write and read) become the core conversion rather than
  a `could`.
