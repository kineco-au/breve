# 022 — Compressed MusicXML

**Epic:** C — MusicXML · **Priority:** should · **Size:** S
**Depends on:** 020, 021

## Story

As a user, I want `.mxl` files read and written, so that the compressed form
most programs export by default works too.

## Context

`.mxl` is a zip with `META-INF/container.xml` naming the root score file.

## Acceptance criteria

- [x] `.mxl` is read via its container file.
- [x] `.mxl` is written with a valid container file and the right MIME type
      entry.

## Decisions

- Zip through the `zip` crate, deflate only (`default-features = false`):
  real exports use data descriptors and zip64, which a hand-written reader
  would have to chase.

## Plan

### Library

- `breve::musicxml::mxl` (new): `read(bytes) -> Result<Import, ReadError>`
  and `write_laid_out(score, layout) -> Vec<u8>`.
  - **Reading:** open the zip, read `META-INF/container.xml`, and take the
    first `rootfile` whose `media-type` is MusicXML or missing. If there is
    no container file, fall back to the one `.musicxml` or `.xml` at the
    root. The root file is read by the existing reader.
  - **Writing:** `mimetype` is the first entry, stored uncompressed, holding
    `application/vnd.recordare.musicxml`. Then `META-INF/container.xml`
    naming `score.musicxml`, then `score.musicxml` deflated.
  - **New `ReadError` cases:** not a zip; no root file; the root file is
    not UTF-8.
- `import::Format` and `export::Format` each gain an `Mxl` variant. It comes
  from the extension `.mxl` and has the media type
  `application/vnd.recordare.musicxml`.
- `import::read` sniffs content: zip bytes given as `MusicXml` are read as
  `Mxl`. A file named `.xml` that is really zipped then still reads.
- The library and `breve-wasm` still build for wasm32: `zip` without its
  default features has no C code.

### Command line

- `breve convert` reads and writes `.mxl`, through `Format`.

### Tests

- **Round trip:** a written `.mxl` reads back to the same score and layout.
- **Container:** the written container file and `mimetype` entry are checked
  byte for byte: first entry, stored, no extra field.
- **Odd files:**
  - a zip with no container file but one root `.xml`;
  - a container naming a nested path;
  - a zip that isn't MusicXML, which gives an error;
  - zipped bytes sent as `.xml`.
- **CLI:** `convert` to and from `.mxl`.
- **Fixture:** an `.mxl` from 023's corpus reads like its unzipped form.

## As built

- **Library:** `breve::musicxml::mxl` has `read`, `write_laid_out`,
  `is_zip` and `MEDIA_TYPE`. `ReadError` gains `NotZip`, `NoRootFile` and
  `RootNotText`. `import::Format::Mxl` and `export::Format::Mxl` come from
  `.mxl`, and `import::read` reads zipped bytes given as MusicXML as `.mxl`.
- **Zip:** `zip` 9.6.1, `deflate-flate2-zlib-rs` only (pure Rust, builds for
  wasm32). `constant_time_eq` and `zeroize` are held at releases at least two
  weeks old.
- **Command line:** `convert` reads and writes `.mxl`; `--from`/`--to mxl`.
- **The `library` script** converts `.mxl` sources directly; `unzip` is no
  longer used by it (it is still in the dev image).
- **Tests:** `crates/breve/tests/mxl.rs` (round trip with breaks, the
  `mimetype` entry byte for byte, no container, nested root, not MusicXML,
  not a zip, not UTF-8, zipped bytes as `.xml`, a library `.mxl` against its
  unzipped score); the CLI's every-pair conversion includes `mxl`.
- **Fixture from story 023's corpus:** that corpus does not exist yet, so a
  library source (`schubert-forelle.mxl`) stands in.
