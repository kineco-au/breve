# 089 — MIDI plays as a performance

**Epic:** D — Open formats · **Priority:** could · **Size:** M
**Depends on:** 030

## Story

As a composer, I want written MIDI to sound played, not only marked, so that
playback sounds like musicians rather than a sequencer.

## Context

Split out of story 030 on 2026-12-01, when 030 closed. The user chose
phrasing and expression controllers over beat weight, voicing, room and
humanising. Both are on by default, and `literal` writes the markings alone.

Since then, story 088 chose recorded instruments (VSCO 2 CE with sfizz) for
playback. The expression controllers below were planned with MuseScore
General's expressive presets in mind, whose dynamics follow CC2 within a
note. 088's planning found that sfizz connects CC11 (expression) and CC7 to
amplitude by default for every instrument, VSCO's included, so the swells
use CC11, as planned below. VSCO's dynamics are otherwise velocity layers
alone. In the trial, a ±15%
drift in trill note lengths sounded worse, which is a caution for anything
humanising.

## Acceptance criteria

- [ ] The phrasing rules below, each a named constant and a row in
      `docs/midi.md`.
- [ ] The expression controllers below, on the controller the playback
      renderer of story 088 responds to.
- [ ] `MidiOptions::literal` and `--literal` write the markings alone, byte
      for byte as before.
- [ ] Tests as planned below.

## Plan

Every amount below is a named constant in the writer and a row in
`docs/midi.md`'s tables, to tune by ear like the rest. Nothing here applies
with `literal`.

### Phrasing

| Rule | Plays as |
|---|---|
| Slur arch | Across a slur's notes, velocity rises to +6 at the note nearest its middle in time, and falls to −6 at its last |
| Slur end | A slur's last note plays 85% of its length, unless tied on or under a fermata |
| Contour | +0.5 velocity per semitone above the voice's median pitch in the bar, −0.5 per semitone below, at most ±6 |
| Cadences | The last bar in the order of play slows in a straight line to 90% of its tempo over its last two beats; a bar ending at a double or final bar line, to 95% over its last beat. Not where `rit(`, `accel(` or a fermata already shapes the time |

The phrasing offsets add to the marked velocity together, at most ±8 in all.
That stays within one step of the dynamics table, so `p` never sounds like
`mf`.

### Expression controllers

These apply to instruments whose notes join (bowed strings, voices, brass and
winds, as for note lengths) and not under `<pizz>`.

| Rule | Plays as |
|---|---|
| Swell in a note | CC11 (expression) starts at 100. A note held inside a hairpin swells or fades within itself: CC11 moves every 50 ms in a straight line toward the level the hairpin reaches at the note's end, ±27 at most, then returns to 100 before the next note. Velocity still sets the attack |
| Vibrato | A note of 600 ms or more: CC1 (modulation) 0 at the start, rising from 250 ms over 300 ms to 40, and back to 0 at its end. Only on a channel with one voice sounding, since controllers act on the whole channel |
| Legato | A slurred note, but the slur's last, lasts 20 ms past the start of the next, unless the next is the same pitch |

### Where it reaches

- **The writer:** `MidiOptions { literal: bool, .. }`, false by default.
- **Command line:** `breve convert … --literal`.
- **Server:** exports are performed.
- **Story 031's reader:** it reads CC1 and CC11 without reporting them,
  since they are performance, not notation. Its round-trip tests write with
  `literal`.
- **Golden files:** `midi-fixtures` rewrites the golden dumps performed, and
  `midi-audio` renders them to listen to.

### Tests

- Each rule on a small score, with the events it writes checked in the dump.
- With `literal`, the output matches today's byte for byte.
- No velocity falls outside 1 to 127.
- No controller is written on a plucked channel.
- No vibrato is written on a channel where two notes sound at once.
