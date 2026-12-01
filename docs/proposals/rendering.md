# Rendering

**Status:** accepted 2026-11-30, option B — stories `032`, `040` · **Date:** 2026-11-29

Choose how a Breve score becomes engraved notation (SVG and PDF). Story 040
waits on this, and its dependency follows from it.

## Options

### A — Verovio, fed MusicXML

- Verovio (LGPL) engraves MusicXML, MEI, ABC and Humdrum to SVG, and is
  available as C++, Python and WebAssembly.
- Reuses story 020; rendering adds little code of its own.
- Cost: MusicXML import is not Verovio's native path, so some markings may
  render less well than through MEI.

### B — Verovio, fed MEI

- MEI is Verovio's own model, so the most faithful output.
- Cost: needs story 032 written early, which is otherwise a `could`.

### C — LilyPond

- The best engraving of the options. Output is PDF and SVG.
- Reuses story 034.
- Cost: an external binary (GPL) to install and shell out to; seconds per score,
  not milliseconds; no browser rendering.

### D — Own engraver

- Full control of layout.
- Cost: years of work to reach the quality of A–C. Not considered further.

## Decision

**B, Verovio fed MEI** (2026-11-30): the server renders MEI, so that a proposed
change to Breve can be shown as notation before the parser reads it (story
083). Story 032 moves up to `must`, and 040 depends on it.

## Recommendation, as first written

A first, moving to B if MusicXML import into Verovio drops markings we need.
Both run in-process and fast enough for interactive previews. C can be offered
as a high-quality PDF option once story 034 exists.

## Open decisions

- Linking: Verovio is LGPL-3.0, so linking it into MIT-licensed binaries needs
  a dynamic link or an equivalent way for users to replace it. Settled in 040.

- PDF from Verovio's SVG (via an SVG-to-PDF library) or from LilyPond only.
- Whether reference-image tests compare pixels or SVG structure.
