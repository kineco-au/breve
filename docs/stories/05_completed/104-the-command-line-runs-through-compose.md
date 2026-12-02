# 104 — The command line runs through Docker Compose

**Epic:** F — Command line · **Priority:** could · **Size:** S
**Depends on:** 098, 103

## Story

As a developer of Breve, I want to run the command line built from this
checkout through Docker Compose, so that I can try `breve` and `breve serve`
on local scores without installing a release or a Rust toolchain.

## Context

- A `cli` service in `compose.yaml` uses the dev image and its caches. It
  builds `breve` and `breve-render` in release mode with the `cli-build`
  script, then runs `breve` with the arguments given:
  `docker compose run --rm cli check library/x.breve`.
- The checkout is mounted at `/work`, so paths are the checkout's and
  `breve serve` saves into it.
- **Serving from a container:** a server bound to `127.0.0.1` inside a
  container cannot be reached from the host. `breve serve --address`
  (default `127.0.0.1`, or `BREVE_SERVE_ADDRESS`) lets the `cli` service listen
  on `0.0.0.0`. Compose publishes port 8090 on the host's `127.0.0.1` only, so
  the page stays reachable from this machine alone, and the `Host` check still
  answers only `127.0.0.1:8090` and `localhost:8090`.
  `docker compose run --rm --service-ports cli serve library/x.breve`.

## Acceptance criteria

- [x] `docker compose run --rm cli …` runs this checkout's `breve`, with
      `breve-render` on its `PATH`.
- [x] `breve serve --address ADDR` listens there; the default stays
      `127.0.0.1`, and the printed URL is one a browser on the host can open.
- [x] The `cli` service serves on the host's `127.0.0.1:8090` only.
- [x] A test covers `--address`.
- [x] The README's developer section shows how to run commands this way.

## As built

- `compose.yaml`'s `cli` service: the dev image and its cargo volumes, with
  `/cargo-target/release` first on the `PATH`. Its entry point runs
  `cargo run-script cli-build` (output to standard error), then
  `exec breve "$@"`.
- `cli-build` builds `breve-cli` and `breve-render` in release mode,
  `--locked --quiet`.
- `breve serve --address` (`BREVE_SERVE_ADDRESS`) and `--port`
  (`BREVE_SERVE_PORT`): clap's `env` feature. With an unspecified address
  (`0.0.0.0`) the printed URL is `127.0.0.1`'s, and the hosts answered stay
  `127.0.0.1:PORT` and `localhost:PORT`; a specific other address is added
  to them.
- The service sets `0.0.0.0` and 8090, and publishes `127.0.0.1:8090:8090`.
- Tried on 2026-12-02 with the Bach invention: the page and its two drawn
  pages were served on the host, and a foreign `Host` was refused with 403.
- The README's "Running the commands in the container" shows `check`,
  `render` and `serve`, with `--service-ports` and `-T` for piping.

