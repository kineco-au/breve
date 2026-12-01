# Proprietary formats

**Status:** proposed · **Date:** 2026-11-29

Decide which application-specific notation formats Breve's tools read and
write directly, beyond the open formats already in stories (MusicXML, MIDI, MEI,
LilyPond, ABC).

## The problem

Users have scores in the native files of the programs they compose in. Every
one of those programs imports and exports MusicXML, so story 020 and 021 already
reach all of them through an export from the program. Direct support saves that
step, at a cost that varies from a few weeks to impossible.

## The formats

| Format | Program | What the file is | Feasibility |
|---|---|---|---|
| `.sib` | Sibelius | Closed binary, no public specification | Not feasible. No maintained third-party reader exists; the documented route is MusicXML export |
| `.dorico` | Dorico | Closed project format, no public specification | Not feasible; MusicXML export is the route |
| `.musx` / `.mus` | Finale | Closed; `.musx` is a compressed, partly obfuscated XML package | Read-only at best, from community reverse-engineering. Finale was discontinued in 2024, so files are a legacy to rescue, not a moving target |
| `.mscz` / `.mscx` | MuseScore | Zip of `.mscx` XML; the program is open source, the format undocumented and changing between major versions | Feasible to read and write, at the cost of tracking each major version |
| `.gp` / `.gp3`–`.gp5` / `.gpx` | Guitar Pro | `.gp` (7+) is a zip of XML; older versions are binary formats documented by community projects | Feasible to read; writing is less certain. Tablature has no Breve equivalent yet |
| `.capx` | capella | XML | Feasible to read and write |

## Recommendation

- Do not support Sibelius or Dorico files; document MusicXML export from each.
- Cut stories for MuseScore read and write, since it is the most common free
  program and its files are readable.
- Leave Finale, Guitar Pro and capella as proposals until there is a user with
  files to convert. Guitar Pro also needs tablature in the spec first.

## Open decisions

- Which formats, if any, to cut stories for.
- For MuseScore, which major versions to support.
- Whether tablature is in scope for Breve at all.

## Outline of the work

Each accepted format is an epic of its own, numbered from `100` upwards in tens:
a reader into the score model, a writer if feasible, a fixture corpus exported
from the program itself, and an entry in `breve convert`. Readers report what
they drop through story 024.
