# 106 — Dynamics in brackets, pitches in any case

**Epic:** B — Core · **Priority:** should · **Size:** M
**Depends on:** 012

## Story

As someone writing Breve by hand, I want dynamics to stand out from notes
(`<ff>` rather than a bare `ff` among them), and to write pitches in either
case (`a4` as well as `A4`), so that a note line is easier to read and to
type.

## Context

- Today a dynamic is a bare lowercase word in the note line (`mp A4/2 ff B4`),
  and case tells a pitch from a dynamic: `F4` is a pitch, `f` a dynamic
  (SPEC.md section 2). The user found that confusing (2026-12-02).
- Breve already writes what holds from a point in angle brackets: `<pizz>`,
  `<mute=on>`, `<clef=bass>`. A dynamic holds from a point too, so it joins
  them: `<mp> A4/2 <ff> B4`.
- **Decisions** (2026-12-02):
  - **A clean break: language 0.2.** Only `<f>` is a dynamic. A bare `f` is
    an error that says to write `<f>`. Every Breve file and example in the
    repository moves to the new form, and the printer writes `breve 0.2`.
    The version line is still not checked, so a 0.1 file without dynamics
    reads as before.
  - **Every dynamic in brackets**, `<sfz>` and `<fp>` too: one rule for the
    vocabulary, which already says which ones hold.
  - **Pitches and chord symbols in any case:** `a4`, `c#5`, `bb3` (B flat),
    `[d4 f#4 a4]`, and on the `chords:` line `g/b`, `bb7`, `am`. The
    accidental and the chord quality keep their case: `b` is a flat, `m` is
    minor. The printer writes capitals.
- **Reminders** become `...<f>`, as continued spans are `...cresc(`.
- **Unchanged:** key names (`key=Bb`), instrument names, rests (`r`, `R`),
  spans (`cresc(`, `dim(`) and text (`"dolce"`).
- A lowercase pitch is told from the line's lowercase words by its shape: a
  letter `a`–`g`, an optional accidental, then the octave digit. None of
  `r`, `s`, `cresc`, `dim`, `tr`, `ped` or `trem` has that shape.
- The closed server reads scores through this library, so its own Breve files
  move to 0.2 when it takes this version.

## Acceptance criteria

- [x] `<dyn>` for every dynamic, on note lines and `dyn:` lines, and
      `...<dyn>` for a reminder. A bare dynamic, or `...dyn`, is an error that
      names the bracketed form.
- [x] Pitches in notes, chords and grace notes, and chord-symbol roots and
      basses, read in either case; the printer writes capitals.
- [x] The printer writes `<dyn>`, `...<dyn>` and `breve 0.2`, and every
      reader's output round-trips.
- [x] SPEC.md (prose, examples and grammar) and `spec/CHANGELOG.md` describe
      0.2.
- [x] Every `.breve` file, and every Breve example in the docs, README, demos
      and tests, uses the new form.
- [x] A demo in `docs/demos/` shows the two changes.
- [x] Tests cover bracketed dynamics, the bare-dynamic error, reminders,
      `dyn:` lines and lowercase pitches and chord symbols.

## As built

- **Parser** (`parse/note.rs`, `parse/beat.rs`):
  - `<…>` reads a dynamic before the changes, so `<f>` is
    `ItemKind::Dynamic`. A `dyn:` line reads `<f>` itself.
  - `...` followed by `<…>` is a reminder. Anything other than a dynamic
    there is an error.
  - A bare dynamic, or `...f`, is `ErrorKind::BareDynamic { found, write }`:
    "a dynamic is written in angle brackets: <mp>, not mp".
  - A lowercase `a`–`g` starts a note when a whole pitch follows
    (`starts_pitch` tries one and restores the cursor), so `d4` is a note
    and `dim(` a span. `pitch()` upper-cases the letter; the accidental keeps
    its case.
  - Chord-symbol roots and basses upper-case their letter (`Root::take`).
    Keys (`key=`) are unchanged.
  - The word lists move the dynamics out of `NOTE_WORDS` into `MARKERS`;
    `DYN_WORDS` lists them bracketed. An unknown word on a note line is now
    an "unknown rest or span".
- **Printer:** `<f>` and `...<f>` on note lines, `<f>` on `dyn:` lines, and
  `breve 0.2` whatever version was read (`language_version()` is `"0.2"`).
- **Migration:** a one-off script moved 6,781 dynamics and 306 version lines
  in the `.breve`, Rust and Markdown files, staff lines only. Stories,
  proposals and the changelog were left as written. The tests found what it
  missed: note-line fragments in unit tests, one expected MIDI string, the
  coverage test's reminder check, and tests that named version 0.1. Those now
  use `language_version()`, or 0.2.
- **Spec:**
  - Section 3's case rule, section 7's pitches, section 14's dynamics and
    changes, the fragment reminder, section 15's chord roots and `dyn:` line,
    section 21's token order and capitals, and the grammar (`Dynamic` is
    `'<' DynamicName '>'`, `Pitch` and `Root` take either case).
  - The status is draft 0.2, the changelog has a 0.2 entry, and
    `spec/README.md` names 0.2.
- **Fixtures:** `unknown-dynamic` now tests `<mmp>`, and `unknown-span` has
  the new message. New `bare-dynamic` and `bare-reminder` fixtures.
- **Tests:** `dynamics_are_in_angle_brackets` and
  `pitches_read_in_either_case` (note lines), `dyn_lines` (brackets and the
  bare error), and `roots_and_basses_read_in_either_case` (chord symbols).
- **Demo:** `docs/demos/dynamics-and-case.md`: the 0.1 form (shown as its
  error), the bracketed form, and the same music typed in lowercase.
- **Tried through the `cli` service:** lowercase input with `chords: @1 g
  @3 d/f#` and `bb4` printed as `G`, `D/F#` and `Bb4`; a bare `mp` was
  refused with the message above; `breve serve` drew the migrated Bach
  invention.
- **Not here:** the closed server's own Breve files move to 0.2 when it takes
  this version of the library.

