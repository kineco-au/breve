# 040 — Breve renders as SVG

**Epic:** E — Notation output · **Priority:** must · **Size:** L
**Depends on:** 032

## Story

As a composer, I want a Breve score rendered as engraved notation in SVG, so
that I can see what I have written.

## Context

Verovio fed MEI (the [rendering proposal](../../proposals/rendering.md),
option B). Verovio is C++ and LGPL-3.0: it is built from source in its own crate,
`crates/breve-render`, so that the `breve` library keeps no dependencies, and is
linked so that users can replace it. The dev image gains the C++ toolchain it
needs. The server and the command line use it; the browser can use Verovio's
own WebAssembly build.

## Acceptance criteria

- [x] A Breve score renders to one SVG per page, through MEI.
- [x] MEI given directly renders too, for what Breve cannot yet write.
- [x] How Verovio is linked meets its licence, and the README says so.
- [x] Every construct in sections 4–15 of the spec appears in the output; a
      fixture per construct is rendered and checked against a reference image.
- [x] Rendering needs no network access.

## Plan

### Decisions (2026-11-30)

- **Verovio 6.4.1 as a shared library, called in process** through its C API
  (`tools/c_wrapper.h`). Linking dynamically meets the LGPL: the library is a
  separate file users can replace.
- **Tests check structure and keep SVG snapshots.** Every ID the MEI writes is
  found in the SVG with the right class, and each fixture's SVG is a golden file,
  with Verovio pinned and its ID seed fixed. A change shows as a diff, reviewed
  by opening the SVG.

### Building Verovio

A build stage in `docker/dev.Dockerfile`, so the C++ toolchain stays out of the
image that results:

- fetch the `version-6.4.1` source archive, checked against its SHA-256;
- `cmake ../cmake -DBUILD_AS_LIBRARY=ON` with the input formats breve never
  feeds it turned off (`NO_HUMDRUM_SUPPORT`, `NO_PAE_SUPPORT`, `NO_ABC_SUPPORT`,
  `NO_MUSICXML_SUPPORT`, `NO_MXL_SUPPORT`, `NO_GABC_SUPPORT`), which shortens the
  build;
- copy `libverovio.so` to `/usr/local/lib`, its resources (fonts and glyph
  data) to `/usr/local/share/verovio`, and its `COPYING` (LGPL-3.0) to
  `/usr/local/share/doc/verovio`; then `ldconfig`.

### Crate

`crates/breve-render`, MIT licensed, depending on `breve` and `serde_json`. The
`breve` library is unchanged and keeps compiling to WebAssembly without
Verovio.

- `build.rs` links `dylib=verovio`, from `VEROVIO_LIB_DIR` or `/usr/local/lib`.
- `ffi`: hand-written declarations of the few C functions used (constructor
  with resource path, destructor, `setOptions`, `loadData`, `getPageCount`,
  `renderToSVG`, `getLog`), no `bindgen`.
- `Renderer`: owns one toolkit behind a `Mutex`, since a Verovio toolkit is not
  safe to share between threads; the server will call it from blocking tasks.

```rust
impl Renderer {
    pub fn new() -> Result<Renderer, RenderError>;  // resources from VEROVIO_DATA or /usr/local/share/verovio
    pub fn mei(&self, mei: &str, options: &Options) -> Result<Vec<String>, RenderError>;   // one SVG per page
    pub fn breve(&self, text: &str, options: &Options) -> Result<Vec<String>, RenderError>;
}

pub struct Options { pub page_width: u32, pub page_height: u32, pub scale: u32, pub breaks: Breaks }
pub enum Breaks { Auto, None }      // None: one long system, for previews and demos

pub enum RenderError {
    Resources(PathBuf),             // Verovio's data directory is missing
    Parse(Vec<breve::ParseError>),  // the Breve does not parse
    Mei(String),                    // Verovio refused the MEI, with its log
}
```

The defaults are A4 portrait at Verovio's usual scale. Options always fix
`xmlIdSeed` so the IDs Verovio makes for elements without one are stable.

### MEI writer change

Control events (`dynam`, `slur`, `tempo`, and the rest) get deterministic IDs
of their own (`c{n}`, in document order), so that every written element can be
found in the SVG. The golden MEI files are regenerated.

### Licence

`crates/breve-render/README.md` and the root README say that Verovio is
LGPL-3.0, linked dynamically from `/usr/local/lib/libverovio.so`, and how to
replace it: drop in another build, or point `LD_LIBRARY_PATH` at one.

### Tests

- **Construct fixtures**, `tests/fixtures/render/`, one per group in sections
  4–15: instruments and clefs, keys and meters with changes, a pickup, voices,
  accidentals, durations and dots, rests, spacers and `R`, chords, ties and
  connectors, tuplets nested, grace notes, marks, dynamics and placed text,
  note-line spans (slur, hairpins, trill line, ottavas, pedal), the `tempo:`,
  `chords:` and `dyn:` lines. The spec examples are rendered too.
- **Structure:** for each fixture, every `xml:id` in its MEI appears in the SVG
  as an element whose class is the MEI element's name (`<g id="e0"
  class="note">`).
- **Snapshots:** each fixture's pages are compared with
  `tests/fixtures/svg/{name}-{page}.svg`; an `svg-fixtures` script rewrites them
  for review.
- **MEI given directly** renders; invalid MEI is `RenderError::Mei` with
  Verovio's message; unparseable Breve is `RenderError::Parse`.
- **Pages:** a 40-bar score renders as more than one page with `Breaks::Auto`,
  and as one with `Breaks::None`.
- **No network:** the `test` script's render tests pass once in a container
  started with `--network none`, recorded in the story; Verovio reads only its
  local resources.

### Docs

`docs/rendering.md`: the route (Breve → model → MEI → Verovio → SVG), the
options, the licence and how to replace the library, and the tests. 043 adds
fragments in context; 041 adds PDF.

## As built

- Verovio 6.4.1 built in a stage of `docker/dev.Dockerfile` from its source
  archive, checked by SHA-256, as `libverovio.so` with its C API; resources in
  `/usr/local/share/verovio`, licence in `/usr/local/share/doc/verovio`.
- `crates/breve-render`: `Renderer::{new, with_resources, mei, breve}`,
  `Options`, `Breaks`, `RenderError`, as planned. Its README and the root
  README say how Verovio is licensed and replaced. How it works:
  [`docs/rendering.md`](../../rendering.md).
- Decisions taken while building it, beyond the plan:
  - MusicXML input stays in the Verovio build: 6.4.1 does not compile without
    it.
  - The default scale is 100, Verovio's own; the plan's 40 was a display scale.
  - Verovio keeps options between calls, so each render resets them first.
  - Output is made deterministic in two steps: the MEI writer now gives every
    element an ID (structure as well as events and control events), and the
    renderer renames the IDs Verovio makes up for layout objects to `v1`,
    `v2`, …. Fixing Verovio's seed (`xmlIdSeed`, `xmlIdChecksum`,
    `resetXmlIdSeed`) did not stop those IDs depending on the previous render;
    the drawing itself never differed.
- Tests: 6 in `crates/breve-render/tests/render.rs` (every written element
  drawn with its ID and class, 27 SVG snapshots for 17 construct fixtures and
  10 spec examples, MEI given directly, errors, options not leaking, page
  breaks) and 3 unit tests. The full `test` script passed in a container
  started with `--network none` (2026-11-30). The section 19, spans and
  tuplets snapshots were looked at as images: every marking where the Breve
  puts it.
- Found while looking: short notes are not beamed. Story 045, added.
- Unblocks `041`, `042`, `043`, `052` and `083`.
