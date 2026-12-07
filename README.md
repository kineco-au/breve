# Breve

[![CI](https://github.com/kineco-au/breve/actions/workflows/ci.yaml/badge.svg?branch=main)](https://github.com/kineco-au/breve/actions/workflows/ci.yaml?query=branch%3Amain)
[![Release](https://github.com/kineco-au/breve/actions/workflows/release.yaml/badge.svg)](https://github.com/kineco-au/breve/actions/workflows/release.yaml)

A plain-text music notation for people and AI agents, with a library and command line interface to create, edit, convert it to and from other common formats, render it, or output it as MIDI.

```
bar 9 key=D meter=4/4
tempo: @1 tempo=72 "Andante"
Vn: <mp> "dolce" A4/2!tr B4/4!turn C#5
Pf.R: [D4 F#4 A4]/2 [D4 G4 B4]
Pf.L: D3/2 B2
```

## For users

### Getting started

1. Install `breve` and `breve-render` (macOS or Linux, no Docker needed):

    ```sh
    curl -fsSL https://github.com/kineco-au/breve/releases/latest/download/install.sh | sh
    ```

2. Write a score, `hello.breve`:

    ```
    breve 0.4
    title "Hello"

    instrument Pf name="Piano" clef=treble

    bar 1 key=C meter=4/4
    Pf: C4/4 E4 G4 C5

    bar 2
    Pf: C5/2 G4
    ```

    The notation is described in the [specification](spec/SPEC.md).

3. Check it, then turn it into other formats:

    ```sh
    breve check hello.breve                  # prints nothing when it is valid
    breve convert hello.breve hello.mid --from breve --to midi           # MIDI, to play
    breve convert hello.breve hello.musicxml --from breve --to musicxml # for other notation programs
    breve render hello.breve hello.pdf --from breve --to pdf             # engraved notation
    ```

4. Or edit it in your browser, with the score drawn beside the markup:

    ```sh
    breve serve hello.breve                  # opens the page; it redraws as you type, Save writes, Export PDF saves a PDF; Ctrl-C stops
    ```

From here:

- [Install](#install) has the platforms and options.
- The [examples](#examples) edit a score a few bars at a time and pipe it to
  MIDI, audio, MEI and MusicXML.
- The [samples](docs/samples/README.md) take four real scores (Bach, Beethoven,
  Schubert and Mozart) to MIDI, audio, MEI and MusicXML.
- [`docs/cli/`](docs/cli/README.md) describes every command and option.

### Install

On macOS, Linux, or Windows through WSL 2 with a distribution that has glibc 2.36 or later (Ubuntu 24.04, WSL's default, or Debian 12; not Ubuntu 22.04):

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

To install an archive you already have, give it with `BREVE_ARCHIVE`:
`BREVE_ARCHIVE=breve-macos-universal.tar.gz sh install.sh`. Its checksum is
checked when `SHA256SUMS` is beside it.

The commands are described in [`docs/cli/`](docs/cli/README.md).

### Examples

A score can be written as Breve markup, edited a few bars at a time, and
converted, all in one shell pipeline, with no files in between. The examples
build on each other: run them in order, in one `bash` or `zsh` session.

#### Setting up

```sh
set -o pipefail
```

A pipe reports only its last command's exit code unless `pipefail` is set. Set
it, so that an edit refused in the middle fails the whole pipe.

#### A score in markup

Keep the score in a shell variable:

```sh
score=$(cat <<'EOF'
breve 0.4
title "Sketch"

instrument Vn name="Violin" clef=treble
instrument Vc name="Cello" clef=bass

bar 1 key=C meter=4/4
tempo: @1 tempo=96 "Moderato"
Vn: <mf> E5/4 D5 C5 D5
Vc: C3/2 G2

bar 2
Vn: E5/4 E5 E5/2
Vc: C3/2 C3
EOF
)
```

`breve check` says whether it is valid before anything else reads it:

```sh
echo "$score" | breve check -
```

#### To MIDI, MusicXML and MEI

`breve convert` reads from standard input with `-`. `--from` and `--to` name
the formats: file names never choose one.

```sh
echo "$score" | breve convert - sketch.mid --from breve --to midi
echo "$score" | breve convert - sketch.musicxml --from breve --to musicxml
echo "$score" | breve convert - sketch.mxl --from breve --to mxl
echo "$score" | breve convert - sketch.mei --from breve --to mei
```

`mxl` is compressed MusicXML. To write to standard output instead, give `-`
as the output:

```sh
echo "$score" | breve convert - - --from breve --to musicxml > sketch.xml
```

Only some bars, as a fragment with what is in force where it starts:

```sh
echo "$score" | breve convert - bar-2.musicxml --from breve --to musicxml --bars 2
```

#### Editing on the way

`breve edit -` reads the score from standard input and writes the edited score
to standard output. Standard input carries the score, so each edit's markup
comes from `--content`, here as process substitution, `<(…)`:

```sh
bar2='bar 2 key=C meter=4/4
Vn: E5/8 F5 E5 D5 E5/2'

ending='bar 3 key=C meter=4/4
Vn: C6/1
Vc: C3/1'

echo "$score" \
  | breve edit - replace 2 --parts Vn --content <(echo "$bar2") \
  | breve edit - insert --after 2 --content <(echo "$ending") \
  | tee sketch-edited.breve \
  | breve convert - sketch-edited.mid --from breve --to midi
```

- `replace 2 --parts Vn` rewrites the violin's bar 2 and keeps the cello's.
- `insert --after 2` adds the closing bar. Its markup is numbered where it
  goes: `bar 3`.
- `tee` keeps a copy of the edited score.

The content is numbered as the bars it writes, and starts with the key and
meter in force, as any fragment does.

To edit bars, read them out first. `breve bars` prints them as `breve edit`
takes them back; content numbered for other bars is renumbered to the bars it
writes, so bars printed from one place can be inserted at another:

```sh
echo "$score" | breve bars - 2 --staves Vn
```

#### Several edits as one

`--steps` applies a batch of edits from a JSON file, all or none. Every step
names bars as they were before the first, so a delete does not move the bars
a later step names:

```sh
cat > steps.json <<'EOF'
[
  {"edit": "replace", "bars": "1", "parts": ["Vc"],
   "content": "bar 1 key=C meter=4/4\nVc: C3/1\n"},
  {"edit": "delete", "bars": "2"}
]
EOF

echo "$score" | breve edit - --steps steps.json | breve convert - sketch-short.mid --from breve --to midi
```

#### Upgrading older files

`breve upgrade` rewrites a file written in Breve 0.1, 0.2 or 0.3 in the current
version: it brackets 0.1's dynamics where they stand (`mf` becomes `<mf>`),
makes the version line current, and keeps the rest as written:

```sh
breve upgrade old.breve --in-place
```

#### Copying and moving

`breve copy` copies a range of bars after a bar, or over the bars from one,
and prints the score; `breve move` also removes them from where they were.
`--parts` and `--to` copy one instrument's bars to another, `--transpose`
moves the copy by an interval on the way, and `--from` copies from another
file:

```sh
echo "$score" | breve copy - 1-2 --after 4
echo "$score" | breve copy - 1 --at 3 --parts Vn --to Vc --transpose -P8
echo "$score" | breve move - 3-4 --after 0
```

The rules are in [`docs/edit.md`](docs/edit.md).

#### Transposing

`breve transpose` moves a score by an interval, written as `sounds=` writes
one (`+M2`, `-P5`), or to a key with `--to`, and prints it. `--bars` and
`--parts` move only some of it:

```sh
echo "$score" | breve transpose - +M2
echo "$score" | breve transpose - --to Bb --down
echo "$score" | breve transpose - -P8 --bars 2 --parts Vn
```

The result goes to standard output; `-o` writes another file, and
`--in-place` rewrites the one read.

#### Quantising

`breve quantize` (or `quantise`) snaps a score's rhythm to a grid and prints
it, listing on standard error any note that met another and was dropped. A
triplet grid writes off-beat notes as triplets; `--triplets` keeps tuplets
that fit:

```sh
echo "$score" | breve quantize - 1/8
echo "$score" | breve quantize - 1/12 --bars 3-4
echo "$score" | breve quantize - 1/16 --triplets --parts Vn
```

The rules are in [`docs/quantise.md`](docs/quantise.md).

#### Scaling note values

`breve scale` multiplies every note value by a factor, a power of two from
1/8 to 8 or one of those times 3/2, as a fraction or a decimal. The meter
scales with them; `--parts` scales some parts only, adding bars where they
need them:

```sh
echo "$score" | breve scale - 1/2
echo "$score" | breve scale - 1.5 --scale-tempo
echo "$score" | breve scale - 2 --parts Vn --bars 1-2
```

The rules are in [`docs/scale.md`](docs/scale.md).

#### To audio

`breve` writes MIDI; a synthesiser plays it. With FluidSynth and a General
MIDI SoundFont (the dev image has the MuseScore General SoundFont):

```sh
echo "$score" | breve convert - sketch.mid --from breve --to midi
fluidsynth -ni -q -F sketch.wav /usr/share/sounds/sf3/MuseScore_General.sf3 sketch.mid
```

On macOS, play the WAV with `afplay sketch.wav`. `afplay` cannot play MIDI. A
player that reads MIDI from standard input can end the pipe itself, such as
TiMidity++: `breve convert - - --from breve --to midi | timidity -`.

#### To notation

`breve render` draws SVG or PDF through `breve-render`, which must be on the
`PATH`:

```sh
echo "$score" | breve render - sketch.pdf --from breve --to pdf
echo "$score" | breve render - sketch.svg --from breve --to svg --bars 2
```

#### From another format and back

Convert an existing MusicXML file to Breve, edit it, and write it out again:

```sh
breve convert sketch.musicxml - --from musicxml --to breve \
  | breve edit - replace 2 --parts Vn --content <(echo "$bar2") \
  | breve convert - sketch-revised.musicxml --from breve --to musicxml
```

MusicXML that `breve` wrote keeps its staff labels (`Vn`). A file from
another program has its staves named from its parts (`Violin`), so look at
the header first:

```sh
breve convert sketch.musicxml - --from musicxml --to breve | breve bars - --header
```

A LilyPond file (2.6 and later) is read the same way, with the files it
includes found beside it; LilyPond is read, never written:

```sh
breve convert prelude.ly prelude.breve --from lilypond --to breve
```

What MusicXML or LilyPond holds that Breve cannot is reported when it is
read, and is not written back. If a stage fails, the next one gets no input and refuses it, so
nothing is written.

## For developers

Everything is built, checked and tested inside a Docker container, so Docker
is the only thing to install. The rules for contributors and agents are in
[`AGENTS.md`](AGENTS.md).

### What is here

| Part                                 | What it is                                                                                                     | State                                                                                                                                                                                              |
| ------------------------------------ | -------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [The language](spec/README.md)       | The Breve specification, versioned and licensed on its own, independent of any program                         | Draft 0.1                                                                                                                                                                                          |
| The library, `crates/breve`          | Parses and validates Breve, prints it in canonical form, spells lengths as written values, and converts scores | Parser, validation, printer, spelling, MEI output, MusicXML both ways ([`docs/musicxml.md`](docs/musicxml.md)), MIDI both ways ([`docs/midi.md`](docs/midi.md)) and LilyPond in ([`docs/lilypond.md`](docs/lilypond.md)) built, percussion in each ([`docs/percussion.md`](docs/percussion.md)); other converters planned |
| The command line, `crates/breve-cli` | `breve check`, `convert`, `bars`, `edit`, `render` and `serve` ([`docs/cli/`](docs/cli/README.md))                      | Built (`render` runs `breve-render`)                                                                                                                                                               |
| Rendering, `crates/breve-render`     | Breve and MEI as SVG and PDF through Verovio ([`docs/rendering.md`](docs/rendering.md))                        | Built                                                                                                                                                                                              |
| WebAssembly, `crates/breve-wasm`     | The library for browsers and Node                                                                              | `languageVersion`, `transpose`, `quantise`, `scale`, `copy` and `moveBars`, Breve text in and out (stories 110 to 112) |

The specification depends on nothing here: other programs can implement Breve
from `spec/` alone. The library never depends on what is built on it.

- Planned and finished work: [`docs/stories/`](docs/stories/README.md)
- Open design questions: [`docs/proposals/`](docs/proposals/README.md)
- How the library works: [`docs/`](docs) — the model, parser, validation, printer
  and spelling
- Rules for agents and contributors: [`AGENTS.md`](AGENTS.md)

### Layout

| Path                                    | Holds                                                                                                                                                                                           |
| --------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `spec/`                                 | The language: `SPEC.md`, its changelog and its licence                                                                                                                                          |
| `crates/breve`                          | The library: `parse`, `validate`, `print` and `print_bars`, `spell`, `transpose`, `quantise`, `scale`, `edit` (with `copy` and `move_bars`), `mei::write`, the score model (`model`), the converters, and `import::read` for any format it reads           |
| `crates/breve-render`                   | Rendering through Verovio, linked dynamically, and the `breve-render` command                                                                                                                   |
| `crates/breve-cli`                      | The `breve` command line                                                                                                                                                                        |
| `crates/breve-wasm`                     | WebAssembly bindings, built with `wasm-pack`: `languageVersion`, `transpose`, `quantise`, `scale`, `copy`, `moveBars`                                                                                                                                            |
| `library`                               | Real scores, the test set for real music: string quartets, songs, piano and orchestral pieces, all out of copyright, with their sources and licences ([`library/README.md`](library/README.md)) |
| `tests/fixtures`                        | Fixtures shared by every crate's tests, including the spec's conformance fixtures                                                                                                               |
| `tests/schemas`                         | Schemas output is validated against, such as MEI 5.1's                                                                                                                                          |
| `docs/`                                 | How the code works, the language demos, and the stories and proposals                                                                                                                           |
| `docker/dev.Dockerfile`, `compose.yaml` | The development container every command runs in                                                                                                                                                 |

### Setup

Docker is the only requirement. Nothing is built or run on the host.

```sh
docker compose build dev
```

Rebuild the image whenever `rust-toolchain.toml` or `docker/dev.Dockerfile`
changes.

### Running the commands in the container

`breve` (`crates/breve-cli`) checks and converts scores and needs only the library.
`breve-render` (`crates/breve-render`) renders to SVG and PDF and needs
Verovio's `libverovio.so` and its resources, as the dev image has; `breve
render` runs it from the `PATH`.

The `cli` service runs this checkout's `breve`, with `breve-render` beside it.
It builds both in release mode first (`cli-build`, quick once built), and
paths are the checkout's:

```sh
docker compose run --rm cli check library/bach-invention-5.breve
docker compose run --rm cli render library/bach-invention-5.breve out/bach.pdf --from breve --to pdf
docker compose run --rm --service-ports cli serve library/bach-invention-5.breve
```

- **`serve`** needs `--service-ports`. Then open http://127.0.0.1:8090/ on
  this machine. The port is published on the host's `127.0.0.1` only.
- **Piping** into a command needs `-T`, so that no terminal is attached:
  `echo "$score" | docker compose run --rm -T cli check -`.

Commands, options and exit codes are in [`docs/cli/`](docs/cli/README.md).

### Scripts

Every command is a script in `[workspace.metadata.scripts]` in `Cargo.toml`, run
in the container:

```sh
docker compose run --rm dev cargo run-script <name>
```

| Script                   | Does                                                                                                                                                                                                                                     |
| ------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `fmt`                    | Formats every crate in place                                                                                                                                                                                                             |
| `fmt-check`              | Fails if anything is not formatted                                                                                                                                                                                                       |
| `lint`                   | Clippy on every crate, warnings as errors, natively and for WebAssembly                                                                                                                                                                  |
| `check`                  | `fmt-check`, then `lint`                                                                                                                                                                                                                 |
| `sweep`                  | Removes the oldest build output until the target volume is under 20 GB (`SWEEP_MAX`, `cargo-sweep`); `check`, `test`, `test-lib` and `build` run it first. Incremental builds are off in the container, as their output is never trimmed |
| `test`                   | The tests of every crate, then `test-wasm`                                                                                                                                                                                               |
| `test-lib`               | The library's tests alone (`crates/breve`): the language, its formats and MIDI, without Verovio                                                                                                                                          |
| `coverage`               | The workspace's tests with line coverage (`cargo-llvm-cov`): an HTML report in `out/coverage/`, and a summary per file                                                                                                                   |
| `test-wasm`              | The WebAssembly tests, run in Node                                                                                                                                                                                                       |
| `wasm`                   | Builds the WebAssembly package into `crates/breve-wasm/pkg`                                                                                                                                                                              |
| `build`                  | Builds every crate, then `wasm`                                                                                                                                                                                                          |
| `mei-fixtures`           | Rewrites the golden MEI files in `tests/fixtures/mei/` from the writer; review the diff                                                                                                                                                  |
| `musicxml-fixtures`      | Rewrites the golden MusicXML files in `tests/fixtures/musicxml/written/` from the writer; review the diff                                                                                                                                |
| `library`                | Converts each source in `library/sources/` to `library/{name}.breve` (`.mxl`, MIDI, and LilyPond as `{name}.ly` or a `{name}/` folder, read by `breve convert`), with a header file's title and composer where there is one, and what was skipped to `library/skipped/`; review the diff  |
| `midi-audio`             | Renders each file in `tests/fixtures/midi/written/` (or `IN`) to `out/midi-audio/` (or `OUT`) as a WAV (FluidSynth, the MuseScore General SoundFont, or `SOUNDFONT`) and a spectrogram PNG (SoX), to listen to with `afplay` and inspect |
| `midi-fixtures`          | Rewrites the golden MIDI dumps in `tests/fixtures/midi/written/` from the writer, with a `.mid` of each to listen to; review the diff                                                                                                    |
| `midi-read-fixtures`     | Rewrites `tests/fixtures/midi/read/`, what each real MIDI file there reads as; review the diff                                                                                                                                           |
| `musicxml-read-fixtures` | Rewrites `tests/fixtures/musicxml/read/`, what each file of the MusicXML test suite and `exports/` reads as; review the diff                                                                                                             |
| `lilypond-fixtures`      | Rewrites `tests/fixtures/lilypond/`, what each LilyPond piece of `library/sources/` reads as; review the diff |
| `lilypond-sample`        | Reads the 200 Mutopia pieces of `tests/fixtures/lilypond-sample.txt` from a Mutopia checkout (fetched into `out/mutopia`, or `MUTOPIA`), writes what each read as to `out/lilypond-sample.txt`, and fails below 80% read |
| `cli-docs`               | Rewrites `docs/cli/` (a README and one file per command) from the help of `breve` and `breve-render`; a test fails when it is out of date                                                                                                |
| `bump-version` | Sets the workspace's version to `VERSION` (`VERSION=0.1.1`), in `Cargo.toml` and `Cargo.lock`, and dates the newest language version in `spec/CHANGELOG.md` if it is unreleased; the `release` skill uses it |
| `release-notes` | Prints the opening of a release's notes: the language version it implements and that version's changes, linked to the spec at `TAG` |
| `package`                | Builds the Linux release archive in `out/package/`, as the release workflow does, to try `install.sh` locally (`BREVE_ARCHIVE=…`)                                                                                                        |
| `roundtrip-sweep`        | Round-trips `CASES` generated scores (5000) through MusicXML without stopping at a failure, and prints each kind of failure with its count and smallest example                                                                          |
| `pdf-fixtures`           | Writes a PDF of every render fixture and spec example to `out/pdf/`, with a PNG of each first page (pdftoppm), for review                                                                                                                |
| `render-review`          | Converts the SVG snapshots in `tests/fixtures/svg/` to PNG in `out/render/` (rsvg-convert), to review renders as images                                                                                                                  |
| `svg-fixtures`           | Rewrites the SVG snapshots in `tests/fixtures/svg/` from Verovio; review them by opening the files                                                                                                                                       |
| `spec-fixtures`          | Regenerates `tests/fixtures/spec/` from the examples in `spec/SPEC.md`                                                                                                                                                                   |

### Releases

`.github/workflows/release.yaml` builds the archives `install.sh` installs,
on a pushed tag `v` plus the workspace's version:

- **Linux** in Debian 12 containers, x86_64 and arm64;
- **macOS** as one universal archive.

Each archive holds `bin/breve`, `bin/breve-render`, `lib/` with `libverovio`
(LGPL-3.0, replaceable, with its licence and source), and Verovio's
resources. Each is installed with `install.sh` and run before the release
is published. The release runs CI's check and tests on the tagged commit,
unless CI has already passed on it. A manual run of the workflow builds and
tests without publishing; its `tests` option (`run`) forces the check and
tests.

To cut a release, use the `release` skill (`/release` in Claude Code). It:

- checks that `main` is clean, pushed and green;
- asks for the new version, a patch bump by default;
- commits the bump to `main` (the `bump-version` script) and waits for CI;
- tags it, pushes the tag, and watches the workflow through to the
  published release.

A language version is released with the library (story 118): `bump-version`
dates the newest heading of `spec/CHANGELOG.md` when it reads `unreleased`,
and the release's notes open with the language version it implements and
that version's changes (`release-notes`), before GitHub's own notes.

The `package` script builds the Linux archive in the dev container, to try
`install.sh` locally.

### Continuous integration

`.github/workflows/ci.yaml` runs on every push. It builds the dev image,
then runs the `check` and `test` scripts in it, as they run locally.

- **The image's layers** are cached in GitHub's container registry
  (`ghcr.io/kineco-au/breve-dev:cache`), written from `main`. Verovio is
  rebuilt only when the Dockerfile changes. It is built without fused
  multiply-adds (`-ffp-contract=off`), so an arm64 machine draws the same
  SVG snapshots as CI's x86_64.
- **The cargo registry and build output** are kept in `.ci/` by
  `docker/compose.ci.yaml` and cached between runs. The registry is cached
  by `Cargo.lock`; the build output is saved from `main`. The details are in
  story 099.

## Licence

The code is licensed under the Apache License 2.0; see [`LICENSE`](LICENSE)
and [`NOTICE`](NOTICE). Releases 0.1.0 and 0.1.1 were MIT licensed.
The language specification in `spec/` is licensed under CC BY 4.0; see
[`spec/LICENSE`](spec/LICENSE).

Rendering uses [Verovio](https://www.verovio.org), which is LGPL-3.0. It is not
part of this repository: it is built from its own source in the dev image and
linked dynamically, so it can be replaced; see
[`crates/breve-render/README.md`](crates/breve-render/README.md).
