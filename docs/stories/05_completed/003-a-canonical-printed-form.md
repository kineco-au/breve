# 003 — A canonical printed form

**Epic:** A — Foundations · **Priority:** must · **Size:** S
**Depends on:** 002

## Story

As a user diffing two exports of the same score, I want Breve to be printed one
way only, so that output is deterministic and a diff shows only what changed.

## Context

Section 20 of [`SPEC.md`](../../../spec/SPEC.md) lists this as blocking. Every
converter that writes Breve (MusicXML, MIDI and MEI import) goes through the
printer, so the canonical form has to be settled before them.

## Acceptance criteria

- [x] `SPEC.md` defines token order on a line, when sticky durations are
      repeated, spacing, line order within a bar and when a blank line separates
      bars.
- [x] It says that column alignment is never part of the canonical form.
- [x] The spec's examples stay aligned for reading; each has its canonical form
      in `tests/fixtures/canonical/`, and one canonical example is shown in the
      new section.

## Plan

A new `SPEC.md` section, "21. Canonical form", inserted after section 20, stating
the rules below. The section 19 example is shown once in canonical form inside
it. The printer (story 013) implements the section.

### Rules

**Document**

- UTF-8, LF line endings, a final newline, no trailing spaces, no tabs.
- One space between tokens on every line, including bar and instrument lines;
  never column alignment.
- Comments are not printed: they are not in the model.
- A full score starts with its header: `breve`, `title`, `composer` (each only if
  present), a blank line, then the `instrument` lines in score order. A fragment
  has no header.
- One blank line before each bar line, except the first line of a fragment.

**Bar lines**

- `bar N`, then `key=`, `meter=`, `len=`, in that order.
- `key=` and `meter=` are printed on the first bar of a document and wherever
  they change, never otherwise. `len=` is printed on every bar that has one.

**Lines within a bar**

1. `tempo:`
2. `chords:`
3. For each staff in score order, each voice in voice order: its note line, then
   its `dyn:` line.

- A line with nothing on it is not printed. A staff silent for the bar has no
  line; a staff with a whole-bar rest prints `R`.
- `v1` is printed only when the staff has another voice in the same bar.
- `Label: content`: the label, a colon, one space, the content.

**Durations**

- A duration is printed on the first event of a note line and wherever the
  event's value, dots included, differs from the sticky duration (section 8).
- Tuplets share the line's sticky duration, so the rule runs straight through
  them.
- A grace group's first note always carries a duration; inside the group the
  rule applies from there; after the group, the line's sticky duration resumes.
- `R` never carries a duration.

**Tokens around an event**

- Attached forms are printed attached: `C5/4!stacc~`, `(F#5`, `C#5)`, `cresc(`,
  `cresc)`, `^"solo"`.
- Before an event, in order: span opens, in span-table order; then dynamic;
  then text; then a slur `(` touching the event.
- After an event, in order: marks, in mark-table order; then a connector; then a
  slur `)` touching the event; then span closes, in span-table order.
- Chord pitches in ascending pitch order.
- Text placement (`^`, `_`) only where it differs from the line's default.
- Tuplets in the `n{…}` shorthand when the ratio is the inferred one, `n:m{…}`
  otherwise.

**Beat-positioned lines**

- `@` groups in beat order, one `@` per distinct position.
- Within a group: span closes, then values (`tempo=`, dynamics, chord symbols),
  then text, then span opens, then `a-tempo` and `!ferm`.
- Positions as the shortest exact decimal (`@2.5`, never `@2.50`), otherwise a
  mixed fraction (`@1+1/3`).

**Pitches**

- Accidentals as written in the model; `n` only where the model has a forced
  natural.

### Fixtures

- `tests/fixtures/canonical/`: for each file in `tests/fixtures/spec/`, its
  canonical form under the same name, written by hand from the rules.
- Story 013's tests: printing the parse of each `spec/` file gives its
  `canonical/` counterpart, and printing the parse of each `canonical/` file gives
  the file back unchanged.

### Decisions

- **Comments:** do not survive a round trip (decided 2026-11-29).
- **Alignment:** never canonical; at most a printer display option, outside the
  spec (decided 2026-11-29).
- **Spec examples:** stay aligned for reading; canonical forms live in fixtures
  (decided 2026-11-29).
- **Spacing:** one space everywhere, bar and instrument lines included (decided
  2026-11-29).

## As built

- `SPEC.md` section 21, "Canonical form": the rules above, with section 19's
  example in canonical form. Section 1 now says the canonical form is never
  aligned; section 20's item removed.
- `tests/fixtures/canonical/`: the canonical form of all 9 `spec/` fixtures,
  written by hand. The section 21 example is checked identical to
  `canonical/section-19-1.breve`.
- Three spec examples were not self-contained (section 15's two, section 17's)
  and lacked the key or meter section 5 requires on a fragment's first bar;
  they now state both.
- Two canonical forms differ from their examples beyond spacing:
  `[C5 E5 G5]/2` after `s/2` drops its sticky `/2` (section 6), and `5:4{…}`
  becomes `5{…}` (section 12).
- Unblocks nothing yet: `013` also waits on `010`.
