# 107 — The editor exports PDF

**Epic:** F — Command line · **Priority:** could · **Size:** S
**Depends on:** 103, 105

## Story

As a user editing a score with `breve serve`, I want an Export button that
saves the score as a PDF where I choose, so that I can print or share what I
see without leaving the page.

## Context

- **What is exported:** the markup as it is in the editor, unsaved edits
  included, so the PDF matches the drawing beside it. Markup with errors is
  not exported; the button is disabled while there are any.
- **How:** `POST /pdf` takes the markup, checks it (422 with its errors), and
  returns the PDF that `breve-render --to pdf` makes, with the Breve in its
  metadata as every PDF from `breve-render` has. It is refused from other
  hosts and sites, like `/save`.
- **The save dialog:**
  - Chrome and Edge: `showSaveFilePicker`, opened on the click, with the
    score's name and `.pdf` suggested.
  - Safari and Firefox: no such dialog, so the PDF downloads under that
    name, and the browser asks where only if it is set to.

## Acceptance criteria

- [x] An Export button saves the editor's markup as a PDF, through a save
      dialog where the browser has one, and a download otherwise.
- [x] It is disabled while the markup has errors, and says when drawing
      needs `breve-render`.
- [x] `POST /pdf` returns `application/pdf`, writes nothing, refuses markup
      with errors with 422, and is refused from other hosts and sites.
- [x] Tests cover `/pdf`: a PDF, the errors, the refusals, and that the file
      is untouched.

## As built

- `serve.rs`: `POST /pdf` checks the markup (422 with its errors) and returns
  `application/pdf` from `State::pdf`. Replies now carry bytes
  (`Reply::body: Vec<u8>`, sent with `Response::from_data`).
- `breve_render(text, to)` runs `breve-render --to svg|pdf` on a scratch copy
  and reads the files it lists. `render_with_breve_render` and
  `pdf_with_breve_render` share it.
- `serve.html`: an Export PDF button beside Save, disabled while errors are
  listed. With `showSaveFilePicker` (Chrome, Edge) the dialog opens on the
  click, before the PDF is made, since the browser allows it only during the
  click; the PDF is then written to the chosen file. Elsewhere it downloads
  through a link with `download`. The suggested name is the score's, with
  `.pdf`.
- Tests: `the_markup_is_exported_as_pdf_without_writing` (a PDF, errors,
  405, 403 from another site, a failed engraving, the file untouched). The
  end-to-end test's stand-in `breve-render` writes a fake PDF for `--to pdf`,
  and the test exports one.
- Tried on 2026-12-02 through the `cli` service: exporting the Bach invention
  gave a 2-page PDF of 88 KB with the Breve in its XMP, and left the file
  unchanged. The save dialog itself is not exercised by the tests.
