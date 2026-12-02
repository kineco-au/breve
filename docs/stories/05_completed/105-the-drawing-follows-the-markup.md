# 105 — The drawing follows the markup

**Epic:** F — Command line · **Priority:** could · **Size:** S
**Depends on:** 103

## Story

As a user editing a score with `breve serve`, I want the drawing to follow
the markup as I type, so that I see each change at once, and the file is
written only when I save.

## Context

- Story 103 drew the score only on Save (decided 2026-12-02). The user
  asked for live updates the same day: the drawing now follows the markup,
  and Save is still the only thing that writes the file.
- **How:** `POST /preview` takes the markup and returns its drawing, or 422
  with its errors, without writing anything. The page sends it 400 ms after
  typing stops, and keeps only the reply to its latest request.
- Markup with errors lists them as they appear, and the last good drawing
  stays. Save still refuses markup that does not check.
- Drawing takes the markup, not the file: `breve-render` draws a copy in a
  scratch folder, so neither a preview nor `GET /drawing` touches the file.

## Acceptance criteria

- [x] Typing redraws the score after a short pause, without writing the file.
- [x] Errors are listed while typing, and the last good drawing stays.
- [x] Save writes the file, and only Save does.
- [x] `POST /preview` is refused from other hosts and sites, like `/save`.
- [x] Tests cover a preview that draws, one with errors, and that neither
      writes the file.

## As built

- `serve.rs`: `Render` takes the markup (`&str`), and `breve-render` draws a
  copy written to its scratch folder. `POST /preview` checks the markup (422
  with its errors) and draws it; `/save` checks, writes, then draws. Both
  share one check, `errors`.
- `serve.html`: the `input` event (and Tab) starts a 400 ms timer; each
  preview aborts the one in flight and is numbered, and only the latest
  reply is shown. Save cancels a pending preview. The status reads
  "Not saved", "Not saved · 2 errors", or empty once saved.
- Tests: `a_preview_draws_without_writing` (drawn, errors, 405 on GET,
  403 from another site, file unchanged), and the end-to-end test previews
  before saving and checks the file is untouched.
- Tried on 2026-12-02 through the `cli` service: a preview of the Bach
  invention (2 pages) took about 0.1 s and left the file unchanged.

