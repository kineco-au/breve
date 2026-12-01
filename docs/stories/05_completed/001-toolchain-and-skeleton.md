# 001 — Toolchain and skeleton

**Epic:** A — Foundations · **Priority:** must · **Size:** M
**Depends on:** —

## Story

As a maintainer, I want the repository, language, build, formatter and test
runner in place before any feature, so that every later story is written and
tested the same way.

## Context

The language and runtime are chosen in the [toolchain
proposal](../../proposals/toolchain.md). This story starts once that proposal is
accepted; it cuts no features, only the place they go.

## Acceptance criteria

- [x] The toolchain proposal is accepted and names the language, runtime and
      libraries.
- [x] Repository layout, package manifest and lockfile in place.
- [x] `cargo run-script check` runs format and lint checks and
      `cargo run-script test` runs the unit tests; both are green.
- [x] The README says how to build, check and test.
- [x] An MIT `LICENSE` file, and the licence named in every crate's manifest.
- [x] A test fixture directory exists for `.breve` files and files in other
      formats.

## Plan

Assumes the toolchain proposal is accepted as revised: a Rust core, built for
WebAssembly, native and a C interface.

### Layout

A Cargo workspace at the repo root:

| Crate | Kind | Holds |
|---|---|---|
| `crates/breve` | library | Parser, model, validation, printer; later the converters, each behind a Cargo feature (`musicxml`, `midi`, `mei`, …) so the WebAssembly build carries only what it needs |
| `crates/breve-cli` | binary `breve` | The command line (stories 050–052); a thin wrapper over `breve` |
| `crates/breve-wasm` | `cdylib` | `wasm-bindgen` exports for the app: text and bytes in, text, bytes and structured errors out |

`tests/fixtures/` at the root holds `.breve` files and files in other formats,
shared by every crate's tests. The C interface crate is not created until a
second language needs it.

### Tooling

- Stable Rust, pinned in `rust-toolchain.toml` with the `wasm32-unknown-unknown`
  target, `rustfmt` and `clippy`.
- Commands are scripts in the root `Cargo.toml`, run with `cargo-run-script`
  (`AGENTS.md`, "Scripts"):

  ```toml
  [workspace.metadata.scripts]
  fmt       = "cargo fmt --all"
  fmt-check = "cargo fmt --all --check"
  lint      = "cargo clippy --workspace --all-targets -- -D warnings"
  test      = "cargo test --workspace"
  check     = "cargo run-script fmt-check && cargo run-script lint"
  ```

  Still to add: `wasm` (`wasm-pack build crates/breve-wasm --target web`), the
  WebAssembly smoke test in `test`, and `build`.
- Every command runs in the `dev` container (`compose.yaml`,
  `docker/dev.Dockerfile`), with the toolchain from `rust-toolchain.toml` baked
  into the image. `wasm-pack` is added to the image with the `wasm` script.
- `wasm-pack` output goes to `pkg/`, already in `.gitignore`. Build output goes to
  a named volume (`CARGO_TARGET_DIR=/cargo-target`), so host and container builds
  never share `target/`.
- A placeholder function in `breve` (e.g. `version()`) exported through the CLI
  and WebAssembly, with a test at each layer, so the skeleton proves all three
  builds.
- CI is out of scope here: the repo has no remote yet.

### README

What Breve is, the repo layout, `docker compose build dev` as the only setup,
and the scripts table.

### Decisions

- **Licence:** MIT (decided 2026-11-29). A `LICENSE` file and `license = "MIT"`
  in every crate's manifest.
- **Scripts:** in `[workspace.metadata.scripts]`, run with `cargo-run-script`
  0.2.0 (decided 2026-11-29). An `xtask` runner was considered and set aside.
- **Rust version:** latest stable, pinned exactly in `rust-toolchain.toml`
  (1.98.1) and matched by the image; no separate minimum supported version.
- **Docker for everything** (decided 2026-11-29): nothing is run on the host.

## As built

- A Cargo workspace of three crates: `breve` (library, a placeholder
  `language_version()`), `breve-cli` (the `breve` binary on clap 4.6, with its
  `string` feature for a computed version: `breve 0.1.0 (Breve 0.1)`) and
  `breve-wasm` (`cdylib` exporting `languageVersion` through wasm-bindgen 0.2.130).
- Scripts in `[workspace.metadata.scripts]`: `fmt`, `fmt-check`, `lint` (Clippy
  natively and for `wasm32-unknown-unknown`), `check`, `test` (native, then
  `test-wasm` in Node), `wasm`, `build`.
- Everything runs in the `dev` container (`docker/dev.Dockerfile`,
  `compose.yaml`): Rust 1.98.1 from `rust-toolchain.toml` with rustfmt, Clippy and
  the WebAssembly target; Node and binaryen from Debian; `wasm-pack` 0.15.1,
  `wasm-bindgen-cli` 0.2.130, and `cargo-run-script` from commit `96df282`
  because the crates.io 0.2.0 release exits 0 when a script fails. Cargo's cache
  and build output live in named volumes.
- 4 tests green: one per crate natively, and the WebAssembly export in Node.
- `LICENSE` (MIT), `README.md`, `tests/fixtures/README.md`.
- Nothing is unblocked yet: `010` also waits on `002`.
