# Breve

A plain-text music notation for people and AI agents, written and read a bar at
a time, with a library and command line that check it, convert it to and from
other formats, render it and write it as MIDI.

```
bar 9 key=D meter=4/4
tempo: @1 tempo=72 "Andante"
Vn: mp "dolce" A4/2!tr B4/4!turn C#5
Pf.R: [D4 F#4 A4]/2 [D4 G4 B4]
Pf.L: D3/2 B2
```

## Install

On macOS or Linux, without Docker or Rust:

```sh
curl -fsSL https://github.com/kineco-au/breve/releases/latest/download/install.sh | sh
```

This installs `breve` (check, convert, read and edit bars) and
`breve-render` (SVG and PDF, through Verovio):
- **Platforms:** macOS 11 and later (Apple silicon and Intel), and Linux
  (x86_64 and arm64) with glibc 2.36 or later: Debian 12, Ubuntu 24.04,
  Fedora 37, RHEL 10 and later.
- **Where:** the files are unpacked into `~/.local/share/breve`, and the two
  commands are linked into `~/.local/bin`. `BREVE_PREFIX` and `BREVE_BIN`
  choose other folders, and `BREVE_VERSION` a release other than the
  latest.
- **Upgrade and remove:** run it again to upgrade; `sh install.sh
  --uninstall` removes it.

While the repository is private, download the archive for your platform and
its `SHA256SUMS` with the GitHub CLI, then install that archive:

```sh
gh release download --repo kineco-au/breve --pattern 'breve-*' --pattern SHA256SUMS --pattern install.sh
BREVE_ARCHIVE=breve-macos-universal.tar.gz sh install.sh
```

The commands are described in [`docs/cli/`](docs/cli/README.md), with
examples.

## What is here

| Part | What it is | State |
|---|---|---|
| [The language](spec/README.md) | The Breve specification, versioned and licensed on its own, independent of any program | Draft 0.1 |
| The library, `crates/breve` | Parses and validates Breve, prints it in canonical form, spells lengths as written values, and converts scores | Parser, validation, printer, spelling, MEI output, MusicXML both ways ([`docs/musicxml.md`](docs/musicxml.md)) and MIDI both ways ([`docs/midi.md`](docs/midi.md)) built; other converters planned |
| The command line, `crates/breve-cli` | `breve check`, `convert`, `bars`, `edit` and `render` ([`docs/cli/`](docs/cli/README.md)) | Built (`render` runs `breve-render`) |
| Rendering, `crates/breve-render` | Breve and MEI as SVG and PDF through Verovio ([`docs/rendering.md`](docs/rendering.md)) | Built |
| WebAssembly, `crates/breve-wasm` | The library for browsers and Node | Skeleton |

The specification depends on nothing here: other programs can implement Breve
from `spec/` alone. The library never depends on what is built on it.

- Planned and finished work: [`docs/stories/`](docs/stories/README.md)
- Open design questions: [`docs/proposals/`](docs/proposals/README.md)
- How the library works: [`docs/`](docs) — the model, parser, validation, printer
  and spelling
- Rules for agents and contributors: [`AGENTS.md`](AGENTS.md)

## Layout

| Path | Holds |
|---|---|
| `spec/` | The language: `SPEC.md`, its changelog and its licence |
| `crates/breve` | The library: `parse`, `validate`, `print` and `print_bars`, `spell`, `mei::write`, the score model (`model`), the converters, and `import::read` for any format it reads |
| `crates/breve-render` | Rendering through Verovio, linked dynamically, and the `breve-render` command |
| `crates/breve-cli` | The `breve` command line |
| `crates/breve-wasm` | WebAssembly bindings, built with `wasm-pack` |
| `library` | Real scores, the test set for real music: string quartets, songs, piano and orchestral pieces, all out of copyright, with their sources and licences ([`library/README.md`](library/README.md)) |
| `tests/fixtures` | Fixtures shared by every crate's tests, including the spec's conformance fixtures |
| `tests/schemas` | Schemas output is validated against, such as MEI 5.1's |
| `docs/` | How the code works, the language demos, and the stories and proposals |
| `docker/dev.Dockerfile`, `compose.yaml` | The development container every command runs in |

## Setup

Docker is the only requirement. Nothing is built or run on the host.

```sh
docker compose build dev
```

Rebuild the image whenever `rust-toolchain.toml` or `docker/dev.Dockerfile`
changes.

## The command line

`breve` (`crates/breve-cli`) checks and converts scores and needs only the library.
`breve-render` (`crates/breve-render`) renders to SVG and PDF and needs
Verovio's `libverovio.so` and its resources, as the dev image has; `breve
render` runs it from the `PATH`. Both build with `cargo run-script build`, and
run inside the dev container:

```sh
docker compose run --rm dev cargo run -p breve-cli -- check score.breve
docker compose run --rm dev cargo run -p breve-render --bin breve-render -- score.breve score.pdf
```

Commands, options and exit codes are in [`docs/cli/`](docs/cli/README.md).

## Scripts

Every command is a script in `[workspace.metadata.scripts]` in `Cargo.toml`, run
in the container:

```sh
docker compose run --rm dev cargo run-script <name>
```

| Script | Does |
|---|---|
| `fmt` | Formats every crate in place |
| `fmt-check` | Fails if anything is not formatted |
| `lint` | Clippy on every crate, warnings as errors, natively and for WebAssembly |
| `check` | `fmt-check`, then `lint` |
| `test` | The tests of every crate, then `test-wasm` |
| `test-lib` | The library's tests alone (`crates/breve`): the language, its formats and MIDI, without Verovio |
| `coverage` | The workspace's tests with line coverage (`cargo-llvm-cov`): an HTML report in `out/coverage/`, and a summary per file |
| `test-wasm` | The WebAssembly tests, run in Node |
| `wasm` | Builds the WebAssembly package into `crates/breve-wasm/pkg` |
| `build` | Builds every crate, then `wasm` |
| `mei-fixtures` | Rewrites the golden MEI files in `tests/fixtures/mei/` from the writer; review the diff |
| `musicxml-fixtures` | Rewrites the golden MusicXML files in `tests/fixtures/musicxml/written/` from the writer; review the diff |
| `library` | Converts each source in `library/sources/` to `library/{name}.breve` (`.mxl` and MIDI read by `breve convert`), with a header file's title and composer where there is one, and what was skipped to `library/skipped/`; review the diff |
| `midi-audio` | Renders each file in `tests/fixtures/midi/written/` (or `IN`) to `out/midi-audio/` (or `OUT`) as a WAV (FluidSynth, the MuseScore General SoundFont, or `SOUNDFONT`) and a spectrogram PNG (SoX), to listen to with `afplay` and inspect |
| `midi-fixtures` | Rewrites the golden MIDI dumps in `tests/fixtures/midi/written/` from the writer, with a `.mid` of each to listen to; review the diff |
| `midi-read-fixtures` | Rewrites `tests/fixtures/midi/read/`, what each real MIDI file there reads as; review the diff |
| `musicxml-read-fixtures` | Rewrites `tests/fixtures/musicxml/read/`, what each file of the MusicXML test suite and `exports/` reads as; review the diff |
| `cli-docs` | Rewrites `docs/cli/` (a README and one file per command) from the help of `breve` and `breve-render`; a test fails when it is out of date |
| `package` | Builds the Linux release archive in `out/package/`, as the release workflow does, to try `install.sh` locally (`BREVE_ARCHIVE=…`) |
| `roundtrip-sweep` | Round-trips `CASES` generated scores (5000) through MusicXML without stopping at a failure, and prints each kind of failure with its count and smallest example |
| `pdf-fixtures` | Writes a PDF of every render fixture and spec example to `out/pdf/`, with a PNG of each first page (pdftoppm), for review |
| `render-review` | Converts the SVG snapshots in `tests/fixtures/svg/` to PNG in `out/render/` (rsvg-convert), to review renders as images |
| `svg-fixtures` | Rewrites the SVG snapshots in `tests/fixtures/svg/` from Verovio; review them by opening the files |
| `spec-fixtures` | Regenerates `tests/fixtures/spec/` from the examples in `spec/SPEC.md` |

## Releases

`.github/workflows/release.yaml` builds the archives `install.sh` installs,
on a pushed tag `v` plus the workspace's version:
- **Linux** in Debian 12 containers, x86_64 and arm64;
- **macOS** as one universal archive.

Each archive holds `bin/breve`, `bin/breve-render`, `lib/` with `libverovio`
(LGPL-3.0, replaceable, with its licence and source), and Verovio's
resources. Each is installed with `install.sh` and run before the release
is published, and the release first runs CI's check and tests on the
tagged commit. A manual run of the workflow builds and tests without
publishing.

To cut a release, use the `release` skill (`/release` in Claude Code). It:
- checks that `main` is clean, pushed and green;
- tags `v` plus the workspace's version, after you confirm;
- pushes the tag and watches the workflow through to the published release.

The `package` script builds the Linux archive in the dev container, to try
`install.sh` locally.

## Continuous integration

`.github/workflows/ci.yaml` runs on every push. It builds the dev image,
then runs the `check` and `test` scripts in it, as they run locally.
- **The image's layers** are cached in GitHub's container registry
  (`ghcr.io/kineco-au/breve-dev:cache`), written from `main`. Verovio is
  rebuilt only when the Dockerfile changes.
- **The cargo registry and build output** are kept in `.ci/` by
  `docker/compose.ci.yaml` and cached between runs. The registry is cached
  by `Cargo.lock`; the build output is saved from `main`. The details are in
  story 099.

## Licence

The code is MIT licensed; see [`LICENSE`](LICENSE). The language specification
in `spec/` is licensed under CC BY 4.0; see [`spec/LICENSE`](spec/LICENSE).

Rendering uses [Verovio](https://www.verovio.org), which is LGPL-3.0. It is not
part of this repository: it is built from its own source in the dev image and
linked dynamically, so it can be replaced; see
[`crates/breve-render/README.md`](crates/breve-render/README.md).
