# 096 — The command line documents itself

**Epic:** F — Command line · **Priority:** should · **Size:** S
**Depends on:** 050, 051, 052

## Story

As a user of `breve` and `breve-render`, I want `--help` and `docs/cli.md`
to describe every command and option completely, and to say the same, so
that the docs never fall behind the commands.

## Context

Both commands already parse their arguments with clap. `docs/cli.md` is
written by hand. It holds what clap does not: the exit codes, the `--json`
shape, the formats table, and how each conversion behaves. It can drift from
the commands without any test noticing.

## Acceptance criteria

- [x] `docs/cli.md` is generated from the clap definitions of `breve` (every
      subcommand) and `breve-render`. No hand-written part is left.
- [x] What `docs/cli.md` said that clap did not is now in the commands' long
      help (`long_about`, `after_long_help`), so `breve help convert` and
      `breve-render --help` show it:
      - the exit codes;
      - the `--json` shape;
      - the formats table;
      - standard input and output;
      - the import summary, `--strict` and `--verbose`;
      - SVG pages and the PDF.
- [x] An option with a fixed set of values lists them, and clap checks them:
      `--from`, `--to` and `--page`.
- [x] A test fails when `docs/cli.md` is not what the commands generate. The
      `cli-docs` script rewrites it, and is listed in the README.
- [x] The commands still behave as before; their existing tests pass.

## Decisions

Taken 2026-12-01:

- **Generator:** the `clap-markdown` crate (0.1.5, May 2025, which depends
  only on clap 4), rather than a generator of our own or man pages.
- **One source:** the prose moves into the commands' help, and `docs/cli.md`
  is generated whole. There is no hand-written guide beside it.

## Plan

- **`breve-render`'s arguments** move from its binary into the library as
  `breve_render::cli::Args`, so that the docs test in `breve-cli` can read
  them. `breve-cli` takes `breve-render` and `clap-markdown` as
  dev-dependencies only, so the `breve` binary still needs no Verovio.
- **The help text:** `docs/cli.md`'s prose is moved into `long_about` and
  `after_long_help`, without story numbers, which mean nothing in `--help`.
  The format names become clap's possible values.
- **The test:** in `crates/breve-cli`. It writes `breve`'s Markdown, then
  `breve-render`'s, under one title, with no table of contents or footer. It
  compares the result with `docs/cli.md`, and with `BREVE_BLESS=1` rewrites
  it.
- **The script:** `cli-docs` is `BREVE_BLESS=1` and that test, like
  `openapi`'s and the fixtures' scripts.

## As built

2026-12-01.

- **Help:** `breve`, `breve check`, `breve convert`, `breve render` and
  `breve-render` carry what `docs/cli.md` said in `long_about` and
  `after_long_help`, without story numbers. The positional arguments are
  named `IN` and `OUT`, as the text calls them.
- **Checked values:**
  - `--from` takes `breve`, `musicxml`, `mxl` or `midi`; `--to` takes those
    and `mei`; `--page` takes `a4` or `letter`.
  - clap refuses anything else with the list of values, still exit 2. The
    convert test now expects clap's message.
- **`breve_render::cli::Args`:** `breve-render`'s arguments, moved from its
  binary.
- **The docs:**
  - `cli_docs()` in `breve-cli`'s tests writes both commands with
    `clap-markdown`, under one title, with no table of contents or footer,
    and with each command's own title and opening line dropped.
  - `the_docs_match_the_commands` compares the result with `docs/cli.md`.
  - The `cli-docs` script rewrites it, and the README lists it.
  - `docs/cli.md` starts with a comment saying it is generated.
- **Its own directory** (2026-12-01, asked for after closing):
  - `docs/cli/` replaces `docs/cli.md`: one file per command (`breve.md`,
    `check.md`, `convert.md`, `render.md`, `breve-render.md`) and a
    `README.md` that links to each with its summary.
  - All are generated. The test also fails on a file left in `docs/cli/` by
    a command that is gone, and `cli-docs` removes it.
  - `breve.md`'s list of subcommands links to their files.
- **Nested commands** (story 097):
  - Each command's file is named from its path (`edit-replace.md` for
    `breve edit replace`) rather than from a fixed list.
  - Every command's list of subcommands links to their files.
- **Examples:**
  - The root `README.md` has an "Examples" section: a score piped from
    markup through edits to MIDI, audio, MEI, MusicXML and notation. Every
    example was run in the dev container before it was written down.
  - `docs/cli/README.md` links to it and is generated whole.
- **Samples:**
  - `docs/samples/README.md` takes four library scores (Bach's Invention
    No. 5, Für Elise, Die Forelle, the first movement of Eine kleine
    Nachtmusik) to MIDI, WAV (through FluidSynth), MEI and MusicXML.
  - Each sample shows a different way in: the whole score, some bars, one
    part, and an edit.
  - Every command was run in the dev container before it was written down.

