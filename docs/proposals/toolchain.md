# Toolchain

**Status:** accepted, option C as revised under Recommendation · **Date:** 2026-11-29 · **Stories:** 001

Choose the language, runtime and libraries the parser, converters and renderer
are written in. Story 001 waits on this.

## The problem

Breve's tools are a parser, a score model, a set of format readers and writers,
a renderer and a command line. The choice decides what can be reused, where the
tools can run (a server, a browser, an agent's sandbox) and how rendering is done.

## Options

### A — TypeScript on Bun, own model

- The parser and model are written from scratch against the spec.
- Verovio ships as WebAssembly on npm, so rendering runs in-process, in Node,
  Bun and the browser.
- XML via a small parser library; MIDI and zip via small libraries.
- The same toolchain as crombolo-cms.
- Cost: every format reader and writer is written by hand.

### B — Python, on music21

- music21 (BSD) already reads MusicXML, MIDI, ABC and MEI, and writes MusicXML,
  MIDI and LilyPond. Breve becomes one more music21 format: a parser into
  `music21.stream` and a printer out of it.
- Verovio has Python bindings for rendering.
- Cost: music21's model is not Breve's. Spans, sticky written values and
  beat-positioned lines would be mapped onto it, and import fidelity is
  music21's, not ours. It does not run in a browser.

### C — Rust, own model

- One binary for the command line, WebAssembly for the browser, bindings for
  other languages.
- Cost: the most work of the three, and the thinnest ecosystem of music
  libraries.

## Recommendation

C, revised 2026-11-29. The tools run inside a WebAssembly app, and the library is
open source for use from other languages too:

- A Rust core (parser, model, validation, printer, every converter) builds to
  WebAssembly with `wasm-bindgen`, to a native command line, and to other
  languages through a C interface.
- Rendering stays with stock Verovio as a separate WebAssembly module, fed MEI
  from the core (rendering proposal). Nothing links the two; the app passes the
  MEI string between them.
- A Verovio fork as the core was considered and set aside: it puts the parser in
  C++, and Verovio's importers are built for rendering, not lossless conversion.

A remains the fallback if Rust is not wanted. B is the quickest path to a
prototype but its model is not Breve's and it does not run in a browser.

## Open decisions

- Whether the tools are a library first, with the command line a thin wrapper,
  or a command line only.
- Whether the browser is a target from the start.
