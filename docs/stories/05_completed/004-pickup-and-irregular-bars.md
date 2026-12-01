# 004 — Pickup and irregular bars

**Epic:** A — Foundations · **Priority:** must · **Size:** S
**Depends on:** —

## Story

As someone importing a real score, I want pickup bars and bars shorter or longer
than the meter to be legal, so that the many scores that start on an upbeat can
be read at all.

## Context

Section 16 of [`SPEC.md`](../../../spec/SPEC.md) rejects a voice whose durations do
not add up to the meter, which rejects every anacrusis. MusicXML marks these
with `implicit="yes"` on a measure.

## Acceptance criteria

- [x] `SPEC.md` gives a syntax for a bar whose length differs from its meter
      (e.g. `bar 0 pickup` or `len=1/4`).
- [x] The validation rules in section 16 are updated to match.
- [x] How pickup bars are numbered is specified.

## Plan

### Proposed syntax

A bar line may give its length with `len=`, a sum of written values:

```
bar 0  key=G  meter=3/4  len=1/4
Vn:    D5/4

bar 1
Vn:    G5/4 A5 B5
```

- `len=` takes a fraction of a whole note (`1/4`, `3/8`) or a written value with
  dots (`/4.`)? Proposed: a fraction only, so it reads the same in any meter.
- It applies to that bar only, unlike `key=` and `meter=`.
- Every voice in the bar must add up to `len=` instead of the meter.
- Beat positions (`@n`) in the bar count from its start; `@n` beyond its length
  is an error.
- `R` fills the bar's actual length.

### Numbering

- A pickup bar is conventionally `bar 0`. Bar numbers are labels and must
  increase, but `bar 0` is the only one that may sit before `bar 1`.
- Other short bars (a cadenza bar, an incomplete bar before a repeat) are
  numbered normally. Bars split around a repeat, which MusicXML counts as one,
  are left to story 060.

### Mapping

- MusicXML: `bar 0 len=…` is `<measure number="0" implicit="yes">`, and the
  short bar's length comes from its notes. Import uses `implicit` and the notes'
  total.
- MEI: `measure @n="0" @metcon="false"`.

### Spec changes

- Section 5: `len=` and the example above.
- Section 16: "a voice's durations do not add up to the bar's length — its `len=`
  if given, otherwise its meter".
- Section 20: remove the pickup item.

### Decisions

- **Explicit `len=`** on the bar, never inferred from its contents (decided
  2026-11-29). A short bar is never a silent mistake.
- **Fraction only** for `len=`, so it reads the same in any meter. Open to change.

## As built

- `SPEC.md` section 5, "Pickup and irregular bars": `len=` as a fraction of a
  whole note, for its bar only; voices add up to it; `R` fills it; beat positions
  stay inside it; `bar 0` is the pickup and the only number before `bar 1`; bar
  numbers increase but need not be consecutive. The example is fenced
  ` ```breve ` and extracted as `tests/fixtures/spec/section-05-2.breve`.
- Section 16: the length check uses `len=` when given, and bar numbers must
  increase with only a first bar numbered 0.
- Appendix A: `len=` in `BarAttr`; story 003's canonical order puts it after
  `key=` and `meter=`.
- Section 20: the pickup item removed.
- `tests/fixtures/invalid/pickup-length-mismatch.breve` for story 012.
- Mapping, for the converters: MusicXML `<measure number="0" implicit="yes">`
  with the length from its notes; MEI `measure @n="0" @metcon="false"`. Bars
  split around a repeat, which MusicXML counts as one, are left to story 060.
- Unblocks nothing; no story depends on 004.
