# 103 — A score is edited in the browser

**Epic:** F — Command line · **Priority:** could · **Size:** M
**Depends on:** 050, 052

## Story

As a user with a Breve file, I want to run one command that opens it in my
browser, with its markup beside its engraving, so that I can edit the markup,
save, and see the score drawn again, without another tool.

## Context

- `breve serve FILE` starts a small HTTP server on `127.0.0.1`, prints its
  URL and opens it in the browser. The page shows the markup in a text area
  and the score as SVG beside it. **Save** writes the file and draws it again.
- **Deliberately minimal.** It is a local tool for one file and one user: a
  text area, the engraving and Save. No live preview, no playback, no
  accounts, no file browser.
- **Decisions** (2026-12-02):
  - The command is `breve serve` (`breve edit` is the batch editor).
  - The server is the `tiny_http` crate: small and synchronous, with no async
    runtime.
  - Save refuses markup that does not check: nothing is written, the errors
    are listed with their lines, and the last drawing stays.
  - Save only: the drawing changes when the file is saved, not while typing.
- **One page:** the HTML, CSS and JavaScript are one file, compiled into
  `breve`, with nothing loaded from elsewhere.
- **Drawing** runs `breve-render` from the `PATH`, as `breve render` does, so
  `breve` itself never links Verovio. Without it, the markup can still be
  edited and saved, and the page says that drawing needs `breve-render`.
- **Safety:** the server listens on `127.0.0.1` only. It answers only
  requests whose `Host` is the address it printed, and refuses a save whose
  `Origin` is another site's, so that a web page cannot reach it through DNS
  rebinding or post to it from another tab.

## Acceptance criteria

- [x] `breve serve FILE` serves the page on `127.0.0.1`, on `--port` (any free
      port by default), prints the URL, and opens the browser unless
      `--no-open` is given. Ctrl-C stops it.
- [x] The page shows the file's markup and its drawing, every page of it.
- [x] Save writes markup that checks and returns the new drawing.
- [x] Save refuses markup that does not check, writes nothing, and the page
      lists each error with its line and column.
- [x] Without `breve-render`, the page says drawing needs it; editing and
      saving still work.
- [x] Requests with another `Host`, and saves from another `Origin`, are
      refused with 403.
- [x] Tests cover the requests, the refusals and the command end to end, with
      a stand-in `breve-render`.
- [x] `docs/cli/serve.md` is generated, and the root README mentions it.

## As built

- `crates/breve-cli/src/serve.rs`: `breve serve FILE [--port N] [--no-open]`
  on `tiny_http` 0.12, single-threaded. Routes: `GET /` (the page),
  `GET /score` (`{file, text}`), `GET /drawing` (`{pages, error?}`) and
  `POST /save` (the markup as the body: `{pages, error?}`, or 422 with
  `{errors}` as `breve check --json` lists them). Other paths give 404, other
  methods 405.
- `crates/breve-cli/src/serve.html`: the one page, compiled in with
  `include_str!`. Markup on the left, pages on the right (stacked on narrow
  screens), light and dark. Save or Ctrl-S/⌘S; an error jumps to its line
  when clicked; the tab title marks unsaved changes, and leaving asks first.
- Each SVG page is shown as an `<img>` from a blob URL, not inserted into the
  page, so nothing in a drawing can run as script.
- Drawing runs `breve-render FILE DIR/score.svg --from breve --to svg` into a
  scratch folder, reads the files it lists, and removes the folder.
- The browser opens with `open` on macOS and `xdg-open` elsewhere; a failure
  is ignored, since the URL is printed on standard output.
- `Host` must be `127.0.0.1:PORT` or `localhost:PORT`; an `Origin`, when
  sent, must be the same. A request without `Origin` (curl) is answered.
- Tests: seven on the request handling, with a stand-in drawing; two
  end to end, running the built `breve serve` with a shell-script
  `breve-render` first on the `PATH`.
- The page's script is not exercised in a browser by the tests.

