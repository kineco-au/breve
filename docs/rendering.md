# Rendering

Breve becomes engraved notation through Verovio (the
[rendering proposal](proposals/rendering.md), option B; story 040):

```
Breve text → breve::parse → Score → breve::mei::write → MEI → Verovio → SVG pages
```

`crates/breve-render` holds the Verovio side, so that the `breve` library has no
C++ dependency and still builds to WebAssembly.

## API

```rust
let renderer = Renderer::new()?;                       // Verovio's resources from VEROVIO_DATA or /usr/local/share/verovio
let pages: Vec<String> = renderer.breve(text, &Options::default())?;
let pages = renderer.mei(mei, &options)?;              // MEI given directly, for what Breve cannot write yet
let pages = renderer.bars(text, 12..=16, &options)?;    // a range of a score, in context (story 043)
let pages = renderer.part(text, "Vn", &options)?;       // one instrument's part, with multi-bar rests (story 044)
let pdf = renderer.part_pdf(text, "Vn", &options)?;     // the same as a PDF, keeping the part's Breve
let pages = renderer.laid_out(text, &layout, &options)?; // breaking only where an imported layout says (story 076)
```

### A range in context

`bars` prints the range with `breve::print_bars` and renders that fragment, so
a range carries what the printer gives it: key and meter on its first bar,
each staff's clef, `...` before spans cut at its start and `~` before notes
tied into it. `breve_render::fragment` gives that Breve on its own. Verovio
numbers the first bar with the range's own number. In the MEI, what an edge
cuts is drawn open:

| Cut | MEI | Drawn |
|---|---|---|
| A tie into the range | `tie` with `tstamp="0"` and `endid` (and `@tie="t"` on the note) | A half tie from the bar line |
| A tie out of the range | `tie` with `startid` and `tstamp2` at the last bar line (and `@tie="i"`) | A half tie to the bar line |
| A span opened before the range | `tstamp="0"` instead of `startid`; a hairpin, pedal, trill, ottava or rit. line ends after the note it closes on (`tstamp2`), which an `endid` would collapse | Open at the start |
| A span not closed in the range | `tstamp2` at the last bar line instead of `endid` | Open at the end |

Verovio draws nothing for `@tie` alone, which is why the `tie` elements are
added; this was checked by rendering each form first.


| Option | Default | Meaning |
|---|---|---|
| `page`, `margins` | A4, Verovio's | See PDF below |
| `scale` | 100 | Percent of Verovio's staff size |
| `breaks` | `Auto` | `Auto` lays out systems and pages; `None` draws one system on one page as wide as it needs, for previews |
| `concert` | `false` | Draws transposing instruments at concert pitch instead of written pitch (`breve::mei::write_with` with `PitchMode::Concert`) |

Verovio draws every movement (`"mdivAll": true`, each on a new system) and the page headers the MEI writer encodes (`"header": "encoded"`): the title block on the first page, and the title and page number on the rest (story 042).

The same input always renders the same SVG, whatever was rendered before it.
Two things make it so:

- The MEI writer gives every element it writes an ID, so Verovio does not
  make up IDs while reading.
- Verovio still makes up IDs for what it lays out (systems, stems, glyph
  definitions), from a counter that carries over between renders and that
  neither `xmlIdSeed` nor `xmlIdChecksum` resets reliably. The renderer renames
  those to `v1`, `v2`, … in order of first appearance, references included,
  keeping the MEI's own IDs. Only IDs ever differed between renders; the
  drawing did not.

`RenderError` says what failed: `Resources` (Verovio's data directory is not
there), `Parse` (the Breve has errors, every one of them), or `Mei` (Verovio
refused the MEI, with its log).

One toolkit sits behind a lock, since a Verovio toolkit is not safe to share
between threads; renders run one at a time. Verovio keeps options between
calls, so each render resets them before setting its own: otherwise a
one-system render would leave its page-width setting on for the next.

## PDF

```rust
let pdf: Vec<u8> = renderer.pdf(text, &options)?;      // story 041
let pdf = renderer.pdf_from_mei(mei, &options)?;
let breve: Option<String> = breve_render::pdf_source(&pdf);
```

| Option | Default | Meaning |
|---|---|---|
| `page` | `Page::A4` | `A4` (2100 × 2970), `Letter` (2159 × 2794) or `Size { width, height }`, in tenths of a millimetre; SVG renders use it too |
| `margins` | `None` | `Margins { top, right, bottom, left }` in tenths of a millimetre; `None` keeps Verovio's |
| `embed_source` | `true` | Keep the Breve in the PDF's XMP metadata |

`breaks: None` is refused: a PDF is for printing.

- **Pages:** each SVG page is parsed by usvg and drawn by krilla-svg onto a
  page of exactly the chosen size. Verovio's tooltip `<title>` elements are
  removed first: inside a positioned `tspan` they made usvg put the title at
  the page's edge.
- **Fonts:** music symbols are paths, except where Verovio sets one in text
  (the note of "(♩ = 72)"); for those, Leipzig (SIL OFL, from Verovio's
  source) is loaded, since Verovio embeds it only as CSS that usvg ignores.
  Text is set in Liberation Serif (SIL OFL). Both are compiled into the crate
  from `crates/breve-render/fonts/` with their licences; Verovio names "Times, serif", and every family resolves to it.
  Liberation Serif has the widths of Times, so text stays where Verovio placed
  it. Only the glyphs used are embedded.
- **Metadata:** the title and composer go in the document information. The
  XMP stream, written after krilla by lopdf, uncompressed and unpadded, holds
  Dublin Core title and creator and, in the namespace `urn:breve:xmp:1.0`,
  `breve:version` and `breve:source`: the score's canonical Breve without its
  blank lines. `pdf_source` reads it back, parses it and prints it again; a
  range of bars keeps its fragment.
- **The same input gives the same bytes:** no creation date, and krilla's
  document ID comes from the content.

`pdf-fixtures` writes a PDF of every fixture to `out/pdf/`, with a PNG of each
first page (pdftoppm), for review.

## Verovio

Version 6.4.1, built in a stage of `docker/dev.Dockerfile` from its source
archive, checked by SHA-256, as a shared library with its C API. Humdrum,
Plaine & Easie, ABC and GABC input are left out; MusicXML input stays in, since
6.4.1 does not build without it.

Verovio is LGPL-3.0 and linked dynamically, so it can be replaced:
[`crates/breve-render/README.md`](../crates/breve-render/README.md) says how.

## Tests

`crates/breve-render/tests/render.rs` renders one fixture per construct group
(`tests/fixtures/render/`) and every spec example:

- every element the MEI writer gives an `xml:id` appears in the SVG with that
  ID and its element's name as class;
- each page matches its snapshot in `tests/fixtures/svg/`, rewritten by the
  `svg-fixtures` script; review a change by opening the SVGs;
- MEI given directly renders, errors are reported, and long scores break into
  pages or stay one system;
- `tests/pdf.rs`: pages in order at A4 and Letter, margins, the embedded
  font, identical bytes, and the Breve read back, awkward text included;
- a range renders as its printed fragment, numbered from its first bar, and a
  headerless fragment infers its staves (`fragment-in-context`).

`render-review` turns the snapshots into PNG in `out/render/` for review.


