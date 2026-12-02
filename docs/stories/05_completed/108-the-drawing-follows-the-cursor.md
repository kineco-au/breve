# 108 — The drawing shows the bar being edited

**Epic:** F — Command line · **Priority:** could · **Size:** S
**Depends on:** 105

## Story

As a user editing a long score with `breve serve`, I want the drawing to
scroll to the bar I am editing when it redraws, so that I see my change
without hunting for it.

## Context

- When an edit redraws the score (story 105), the drawing scrolls to the bar
  the cursor is in, centred, and the bar is briefly highlighted.
- **The bar:** the `bar` lines in the markup up to the cursor. Breve's MEI
  names each measure `m{index}`, its place in the score's bars, and Verovio
  keeps that as the SVG group's id, so the n-th `bar` line is `#m{n-1}`. In
  the header, before the first `bar`, nothing moves.
- Only an edit moves the drawing: opening the page, saving and exporting
  leave it where it is.
- **Drawn inline:** a bar inside an `<img>` cannot be found, so each page is
  now SVG in the page, not an image (story 103 used images so that nothing in
  a drawing could run). Each page is read with `DOMParser` and cleaned before
  it is shown: `script` and `foreignObject` elements, `on…` attributes and
  links that are not to the page's own `#…` are removed.

## Acceptance criteria

- [x] An edit that redraws scrolls the drawing to the bar holding the cursor,
      and highlights it briefly.
- [x] An edit in the header, opening, saving and exporting do not scroll.
- [x] Pages are shown as cleaned inline SVG: no scripts, `foreignObject`,
      event attributes or outside links.
- [x] The page still loads nothing from elsewhere.

## As built

- `serve.html`:
  - `cleaned()` parses each page with `DOMParser` and removes `script` and
    `foreignObject` elements, `on…` attributes, and `href`/`xlink:href`
    values that do not start with `#`. It then imports the page as
    `svg.page`, labelled "Page N".
  - `barAtCursor()` counts the `bar` lines up to the cursor; `-1` in the
    header.
  - A preview records the bar when it starts, and `draw(result, bar)` scrolls
    `g.measure#m{bar}` to the centre (`scrollIntoView`, smooth) and gives it
    the accent colour for 1.5 s. Opening, saving and exporting draw without
    a bar, so they do not scroll.
- Checked on 2026-12-02 against a real render of the Bach invention: the SVG
  has `<g id="m0" class="measure">` to `m31`, 18 bars on page 1 and 14 on
  page 2.
- The scrolling and the highlight are not exercised by the tests, which do
  not run the page in a browser.
