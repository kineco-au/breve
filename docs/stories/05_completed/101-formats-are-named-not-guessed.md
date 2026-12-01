# 101 — Formats are named, not guessed

**Epic:** F — Command line · **Priority:** should · **Size:** S
**Depends on:** 051, 052, 096

## Story

As a user or script calling the command line, I want every format read or
written named in the command, so that a file's name never decides what is
written, and a command says what it does.

## Context

Today, file extensions choose the formats:
- `breve convert` takes the input's format from its extension (Breve on
  standard input) and the output's from the output's extension, unless
  `--from` or `--to` names it.
- `breve-render`, and `breve render` through it, chooses SVG or PDF by
  OUT's extension, and the input's format by its extension.

## Acceptance criteria

- [x] **`breve convert`** requires `--from` (`breve`, `musicxml`, `mxl`,
      `midi`) and `--to` (`breve`, `musicxml`, `mxl`, `midi`, `mei`).
      Extensions no longer choose a format, so any file name, and `-`,
      works with any format.
- [x] **`breve-render`** requires `--from` (`breve`, `musicxml`, `mxl`,
      `midi`) and `--to` (`svg`, `pdf`). `breve render` passes them on.
- [x] **Errors:** a missing or unknown format is a usage error (exit 2),
      and clap lists the formats.
- [x] **Every caller is updated:**
      - the tests;
      - the `library` script;
      - the release workflow's smoke test;
      - the root README's getting started and examples;
      - `docs/samples/`;
      - the help, so `docs/cli/` is regenerated.
- [x] `bars` and `edit` are unchanged: they read only Breve.

## Decisions

Taken 2026-12-01:

- **Output and input both named:** `--to` and `--from` are required on
  `convert` and `breve-render`.
- **Rendering too:** `breve-render` names its output, as `convert` does, so
  that the whole command line follows one rule.

## As built

2026-12-01.

- **`breve convert`:** `--from` and `--to` are required strings with clap's
  possible values. The extension lookup (`format_of`) is gone, so a missing
  or unknown format is clap's usage error, which lists the formats.
- **`breve-render`:**
  - `--from` and `--to` are on `breve_render::cli::Args`.
  - The input is read through the named format, standard input included,
    so a MIDI or MusicXML file can now be piped in.
  - `--to svg` with OUT `-` is refused: SVG is written a page to a file.
- **Callers:**
  - the convert and render tests: the render tests' helper adds the flags
    from the fixtures' names, as a convenience;
    `formats_are_named_not_guessed` tests the command itself, with
    misnamed files and a missing flag;
  - the `library` script, which names `mxl` or `midi` by source;
  - the release workflow's smoke test;
  - the README's getting started, examples and developer command;
  - `docs/samples/` and the commands' help, from which `docs/cli/` is
    generated.
- **Checked:** every README example and sample was run again in the dev
  container with the flags.
- **Bug found while regenerating the library:** the MusicXML reader listed
  unclosed spans and unmatched ties in hash-map order, so `library/skipped/`
  changed order from run to run. Both lists are now sorted.

