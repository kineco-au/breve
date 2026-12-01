# 041 — A score renders as PDF

**Epic:** E — Notation output · **Priority:** must · **Size:** M
**Depends on:** 040

## Story

As a composer, I want a Breve score rendered as a multi-page PDF, so that I can
print it and send it to players.

## Acceptance criteria

- [x] A score renders to one PDF with the pages in order.
- [x] Page size (A4, Letter) and margins are options.
- [x] Fonts are embedded.
- [x] The Breve the PDF was rendered from is held in its XMP metadata,
      minified and uncompressed, unless turned off, and reads back from the
      PDF as the same score in canonical form.

## Decisions

Taken 2026-11-30:

- **krilla and krilla-svg** turn the SVG pages into one PDF: pure Rust
  (MIT/Apache), font subsetting and embedding built in, no tool added to the
  image. Chosen over `rsvg-convert` and headless Chromium.
- **Liberation Serif** (SIL OFL) is the text font. Verovio sets text in Times
  and lays it out with Times' widths, and Liberation Serif has the same
  widths, so text stays where Verovio put it. Music symbols are paths in the
  SVG already.
- **The source travels inside the PDF** (asked for by the user): the Breve text
  is held in the document's XMP metadata, so a PDF can be turned back into
  the same score. Chosen over attaching it as a file (the user wanted it in the
  PDF's own content), over hidden per-bar text, and over a printed appendix.
  It is tied to no bar and invisible to copy and paste. Recognising notes from
  a PDF without it, such as a scan, is out of scope.

## Plan

### API

```rust
pub enum Page { A4, Letter, Size { width: u32, height: u32 } }   // tenths of a mm
pub struct Margins { top: u32, right: u32, bottom: u32, left: u32 } // tenths of a mm
Options { page: Page, margins: Margins, embed_source: bool, .. }    // page_width and page_height go
renderer.pdf(text, &options) -> Result<Vec<u8>, RenderError>
renderer.pdf_from_mei(mei, &options) -> Result<Vec<u8>, RenderError>
breve_render::pdf_source(pdf: &[u8]) -> Option<String>             // the Breve in its metadata, if any
```

`Page::Letter` is 2159 × 2794. Margins default to Verovio's own; they are
passed as `pageMarginTop` and the rest. `breaks: None` is refused for PDF,
which is for printing.

### Making the PDF

- Each page is rendered to SVG as now, then parsed by krilla-svg (usvg) and
  drawn on a page of exactly the chosen size, in points.
- The four Liberation Serif files (regular, bold, italic, bold italic) and
  their licence live in `crates/breve-render/fonts/`, compiled in with
  `include_bytes!`. Times, serif and any other family Verovio names resolve to
  them, so nothing depends on the fonts of the machine.
- Only the glyphs used are embedded (krilla subsets them).
- The Breve text given to `pdf` goes in the document's XMP metadata stream,
  in a Breve namespace (`urn:breve:xmp:1.0`, prefix `breve`): `breve:source`,
  the text XML-escaped, and `breve:version`, the language version. The usual
  title and creator properties are filled from the header alongside.
  `embed_source` defaults to true; `pdf_from_mei` has no Breve to hold. For a
  range of bars (story 043) it is the printed fragment.
- If krilla's metadata cannot take a property of another namespace, the
  renderer writes the XMP stream into krilla's output itself, keeping the
  bytes deterministic.
- **Minified, not compressed** (2026-11-30): the stored text is the score's
  canonical form (`breve::print`, or `print_bars` for a range) with its blank
  lines dropped, which carry no meaning (`SPEC.md` section 3). The XMP packet
  has no indentation and none of the usual padding. The stream is not
  compressed, so it stays readable by any XMP tool and allowed by PDF/A-1;
  compressing it would save about 7× on a long score but is small beside the
  PDF.
- `pdf_source` reads it back with `lopdf` (MIT): the catalog's `/Metadata`
  stream, its `breve:source` unescaped, parsed and printed again, so blank
  lines come back; `None` when there is none.
- No creation date or random document ID, so the same input gives the same
  bytes, as the SVG renders do.

### Tests

- A long fixture renders as many PDF pages as SVG pages, in order, each the
  chosen size (A4 and Letter), with the margins applied.
- The PDF embeds a font program (`FontFile2`) for Liberation Serif, and no
  font is left unembedded.
- The same input gives the same bytes twice.
- `pdf_source` gives back `print` of the score rendered (`print_bars` for a
  range), and the stored text has no blank lines or padding;
  with `embed_source: false` it gives `None`. A Breve text with `&`, `<`,
  quotes and non-ASCII characters comes back unchanged.
- A new `pdf-fixtures` script writes PDFs of the render fixtures to
  `out/pdf/` for review by eye; they are not committed.

## As built

2026-11-30. `Renderer::pdf`, `Renderer::pdf_from_mei` and `pdf_source` in
`crates/breve-render/src/pdf.rs`; `Options` has `page`, `margins` and
`embed_source` in place of `page_width` and `page_height`. Details in
[`docs/rendering.md`](../../rendering.md).

- krilla does not take XMP properties of another namespace, so its own XMP is
  off and lopdf adds ours after; reading uses lopdf too. usvg 0.47 is a direct
  dependency for its options and font database.
- Verovio's `<title>` tooltips inside a positioned `tspan` made usvg place the
  page title at the edge; they are stripped before drawing.
- The dev image gained `librsvg2-bin` and `poppler-utils` for the
  `render-review` and `pdf-fixtures` scripts, which make PNGs to review by eye.
- Tests: `crates/breve-render/tests/pdf.rs`, unit tests of the XMP, the
  minifying and the tooltip removal.
