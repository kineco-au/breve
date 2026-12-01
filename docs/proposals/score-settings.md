# Score settings

**Status:** accepted — F, stories 030 and 031 · **Date:** 2026-11-30

Decide where a score keeps settings that are not notation: the MIDI sound each
part plays (raised by story 030), and later things like default concert-pitch
view, page size and staff size. The question came from letting the viewer's
toolbar assign a MIDI sound to each part.

## The problem

Breve says what is played and printed, never how a particular program should
play or lay it out (`SPEC.md` section 1: Breve is a view, the stored score holds
the rest). A sound chosen for a part still has to live somewhere that survives a
reload, travels with the score, and is not lost when the score is edited as
text.

## Options

### A — A package file

A zip, say `.brevez`, holding `score.breve` and `settings.toml`.

- One file to move around, and room for later assets (audio, images).
- Cost: the score is no longer plain text. It cannot be read, grepped, diffed
  or written by an agent without unpacking, which is what Breve is for. Every
  tool needs to read two formats.

### B — A directory bundle

A folder `sonatina.breve/` holding `score.breve` and `settings.toml`, as macOS
packages do.

- Both files stay plain text and diff well in git.
- Cost: a folder is awkward to attach, upload or download, so a zip of it ends
  up being option A anyway.

### C — A sidecar file

`sonatina.breve` next to `sonatina.breve.toml`, which is optional.

- The score stays one plain-text file. Anything that reads Breve today ignores
  the sidecar, and without it every setting has its default.
- The server stores the same TOML next to each score, so a score uploaded with
  its sidecar keeps its settings.
- Cost: the two files can be separated, and the score then plays with default
  sounds.

### D — In the score

A `program=` attribute on the instrument line.

- One file, plain text, and the sound travels everywhere.
- Cost: a playback setting in the language, against section 1. Every new
  setting asks the same question again.

### E — In the stored score

The server's stored score (Storage proposal) holds the settings. MEI already has
`instrDef` with `midi.instrnum` for the sound.

- No new format, if the stored score is MEI.
- Cost: waits on the Storage proposal, and a `.breve` file on disk has no
  settings at all.

### F — Extension lines in the header

```breve
instrument Vn name="Violin" clef=treble
instrument Pf name="Piano"  staves=R,L clef=treble,bass

ext midi program Vn=41 Pf=1
```

`ext`, a namespace, a key, then words, quoted text or `name=value` pairs. The
spec defines only the syntax and one rule: a reader that knows a namespace
checks it like any other line, and one that does not keeps its lines unchanged
through a read and a print. What a namespace means is documented by whoever
defines it (`midi` in `docs/midi.md`).

- One plain-text file, and every setting travels with it.
- One language change covers every future setting; a new one is a new
  namespace or key, not a new attribute.
- Principle 5 holds: unknown extensions are carried, never dropped.
- Not comments: `%` comments are not printed, so `%%`-style directives, as in
  ABC, would not survive an edit.
- Cost: a fragment has no header, so no extensions; anything that exports a
  range of bars reads them from the whole score.

## Decision

F, chosen 2026-11-30 over C (the sidecar, the first recommendation) and A (the
package, which stops the score being plain text). Extension lines go in the
spec in story 030, with the `midi` namespace; story 031 writes them from a
MIDI file's program changes.

## Open decisions

- What else becomes an extension: concert-pitch view, page and staff size, the
  MIDI channel.

## Outline of the work

- Spec, parser, printer: `ext` lines (story 030).
- Library: the `midi` namespace, `ext midi program`, read by MIDI export and
  written by MIDI import (stories 030, 031).
- Viewer: a "Sounds" menu in the top bar lists the parts and assigns each a
  General MIDI sound, saved as an edit of the `ext midi program` line with undo
  (stories 082, 084).
