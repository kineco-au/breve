# 045 — Notes are beamed by the beat

**Epic:** E — Notation output · **Priority:** should · **Size:** M
**Depends on:** 032

## Story

As a reader of a rendered score, I want eighths and shorter notes beamed in
groups that show the beat, so that the notation reads as it would on paper.

## Context

Breve has no beaming syntax: `SPEC.md` section 20 leaves overrides to later, so
beams are derived. Verovio does not beam on its own, and story 040 found every
short note drawn with its own flag. The MEI writer is where beams are added,
as `beam` elements around the notes of a group.

## Acceptance criteria

- [x] Notes and chords shorter than a quarter are beamed within each beat, or
      each beat group of a compound meter, as story 014's levels define them.
- [x] Rests break a beam; tuplets beam within themselves.
- [x] The rule is documented in `docs/mei.md`, and the render snapshots show it.

## Decisions

- **Eighths beam by story 014's group, shorter values by the beat**
  (2026-11-30), over beaming strictly by the beat: in 4/4 and 12/8 four
  eighths beam across a half bar, never across the middle, as Gould
  recommends; in 2/4, 3/4 and 6/8, where there is no group, by the beat.

## Plan

### The rule (`docs/mei.md`)

Per voice per bar, using story 014's levels (`BarContext`, with a pickup's
shift):

1. A note or chord of an eighth or shorter can be beamed; anything longer, a
   rest, a spacer or a bar rest breaks a beam.
2. Each beamable note belongs to the beat its onset falls in. Consecutive
   beamable notes in one beat form a run.
3. Two neighbouring runs in the same group (the level between bar and beat)
   join when both hold only eighths and nothing breaks between them.
4. A run of one note is not beamed; it keeps its flag.
5. A tuplet beams within itself and never joins notes outside it. A grace
   group of two or more beamable notes is beamed on its own.
6. Ties, clef changes and `<staff=…>` do not break a beam; Verovio draws
   cross-staff beams.

### Code

- `breve::beam` (crate-private): `groups(score, bar, voice) -> Vec<Range>` over
  the voice's items, so a writer can wrap them. `BarContext` exposes its beat
  and group lengths to it (`pub(crate)`).
- The MEI writer wraps each group's notes and chords in `<beam>`, inside its
  `<tuplet>` where there is one. Nothing else in the MEI changes.
- The MusicXML writer is left as it is: its `<beam>` elements need a level per
  beam (begin, continue, hooks), and programs that read MusicXML beam on their
  own. A later story can share `breve::beam`.

### Tests

- Unit tests of the rule: 4/4 eighths in fours; 4/4 sixteenths in fours per
  beat; a mixed eighth and sixteenth half bar split per beat; 6/8 and 3/4; a
  rest breaking a run; a single eighth keeping its flag; a pickup; tuplets and
  grace groups.
- MEI tests that the `<beam>` elements sit where expected, and every MEI golden
  file and SVG snapshot re-blessed and reviewed by eye.

## As built

2026-11-30. `crates/breve/src/beam.rs` holds the rule; the MEI writer wraps
each group in `<beam>` (ID `b{first event}`), inside its `<tuplet>`, and a
grace group of two or more in its own. `BarContext` exposes its beat, group
and pickup shift to it. The rule is in [`docs/mei.md`](../../mei.md).

- A grace group between two eighths breaks their beam rather than sitting
  inside it, since MEI would beam the grace notes with them.
- Only the spec's tuplet example changed among the MEI goldens; seven SVG
  snapshots gained beams and were reviewed as images with the new
  `render-review` script (rsvg-convert, added to the image with pdftoppm).
- Tests: unit tests of the rule in `beam.rs`, and `beams_follow_the_meter` in
  `crates/breve/tests/mei.rs`.
