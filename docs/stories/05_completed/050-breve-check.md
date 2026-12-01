# 050 — `breve check`

**Epic:** F — Command line · **Priority:** must · **Size:** S
**Depends on:** 012

## Story

As a user, I want a command that validates a Breve file, so that I can check a
file without converting it.

## Acceptance criteria

- [x] `breve check FILE` exits 0 when valid and non-zero with every error
      otherwise.
- [x] `--json` prints errors as structured data.
- [x] Reads from standard input when the file is `-`.

## Plan

`crates/breve-cli`, which today only has `--version`, gains clap subcommands.

- `breve check FILE`: reads the file (or standard input for `-`), parses it,
  and prints every error as `FILE:LINE:COLUMN: bar N: message` on standard
  error, one per line, in the order `breve::parse` gives them, then a count.
  Nothing is printed for a valid file.
- `--json` prints `{"valid": bool, "errors": [{"line", "column", "bar",
  "token", "message"}, …]}` on standard output instead, the same shape as the
  server's `POST /render` errors (the JSON is built by one function the CLI and
  server share, moved to `breve` as `ParseError::to_json` behind no feature,
  with `serde_json` added to the library, or kept in each with a test that
  they agree; decided while building, preferring no new library dependency).
- Exit codes: 0 valid, 1 invalid, 2 for usage or I/O errors (a missing file,
  bytes that are not UTF-8), whose message goes to standard error.
- Only Breve is checked; other formats are `breve convert`'s (story 051).

### Tests

`crates/breve-cli/tests/check.rs` runs the built binary
(`env!("CARGO_BIN_EXE_breve")`): a valid spec example, every file in
`tests/fixtures/invalid/` with its expected message and exit code 1, `--json`
parsed back, standard input with `-`, and a missing file with exit code 2.

## As built

2026-11-30. `crates/breve-cli/src/main.rs`; [`docs/cli.md`](../../cli.md).

- The JSON is built in the CLI, the same shape as the server's, rather than
  moving it into the library, which would have added `serde_json` to `breve`;
  the CLI test checks its keys.
- Tests: `crates/breve-cli/tests/check.rs` runs the binary over a valid spec
  example, every invalid fixture with its expected messages, `--json`,
  standard input and a missing file.
