# 098 — The command line installs without Docker

**Epic:** F — Command line · **Priority:** should · **Size:** L
**Depends on:** 096

## Story

As a user who wants to use Breve, not develop it, I want to install `breve`
and `breve-render` with one documented command and no Docker, so that I can
check, convert, edit and render scores on my own machine.

## Context

Today every build runs in the dev container, so the commands are only
reachable through Docker.
- `breve` is pure Rust and builds for any platform.
- `breve-render` links Verovio, a C++ library built from source inside the
  dev image. It reads Verovio's resources from `VEROVIO_DATA` or
  `/usr/local/share/verovio`, and finds `libverovio` where the build linked
  it (`VEROVIO_LIB_DIR`, else `/usr/local/lib`).

Verovio is LGPL-3.0. Shipping it as a shared library beside `breve-render`,
with its licence and a pointer to its source, keeps it replaceable, as the
dev image already does.

## Acceptance criteria

- [x] **Releases:** a release workflow runs on a version tag (`v0.1.0`).
      - It builds `breve` and `breve-render` with `libverovio` and Verovio's
        resources for macOS (one universal archive, arm64 and x86_64) and
        Linux (x86_64, arm64).
      - It attaches one archive per platform to a GitHub Release, with a
        checksum file.
- [x] **An installed layout that finds itself:**
      - Each archive unpacks to `bin/`, `lib/` and `share/verovio/`, with
        Verovio's licence in `share/doc/verovio/`.
      - `breve-render` finds `libverovio` through its run path (`$ORIGIN/../lib`
        on Linux, `@executable_path/../lib` on macOS).
      - It finds the resources at `../share/verovio` beside its binary when
        `VEROVIO_DATA` is not set; the dev image's paths still work.
- [x] **One command:** `install.sh`, run as `curl -fsSL … | sh`, installs
      without Docker or a Rust toolchain.
      - It detects the platform and downloads the latest release, or the one
        `BREVE_VERSION` names.
      - It checks the checksum and unpacks the archive into a prefix
        (`~/.local/share/breve`, or `BREVE_PREFIX`).
      - It links `breve` and `breve-render` into a bin folder on the `PATH`
        (`~/.local/bin`, or `BREVE_BIN`), and says so if that folder is not
        on the `PATH`.
      - Run again, it upgrades; `install.sh --uninstall` removes it.
      - It needs only `sh`, `curl` or `wget`, `tar` and `shasum` or
        `sha256sum`. An unsupported platform gets a clear message.
- [x] **Documented:** the root `README.md` gives the install command first,
      before the developer setup. `docs/cli/` stays the reference.
- [x] **Tested:**
      - The release workflow installs each archive with `install.sh` (from a
        local archive, `BREVE_ARCHIVE`) on its runner.
      - It runs `breve --version`, `breve convert` and `breve render` to a
        PDF, so that a broken run path or missing resources fail the release,
        not a user.
- [x] **Allowed by the rules:** `AGENTS.md` names `install.sh` as the one
      shell script, as a user's installer, not a development command, which
      still go through the scripts table.

## Decisions

Taken 2026-12-01:

- **Prebuilt releases**, downloaded by `install.sh`, not built from source
  on the user's machine. No Rust toolchain is needed to install.
- **`breve-render` is bundled**, with `libverovio` as a shared library
  beside it (LGPL: replaceable), so that rendering works without Docker too.
- **Linux builds on Debian 12 (bookworm)**, in the workflow's containers,
  not on the runners' Ubuntu.
  - Its glibc 2.36 sets the oldest Linux the binaries run on: Debian 12,
    Ubuntu 24.04, Fedora 37, RHEL 10 and later.
  - Ubuntu 22.04 and RHEL 9 are left out.

## Notes

- **Windows** is not in this story: `install.sh` is a POSIX shell script,
  and Verovio's Windows build is its own work. A PowerShell installer and a
  Windows build are a follow-up.
- **Public download:** while the repository is private, a release's assets
  need the GitHub API and a token to download, which a POSIX script does
  badly. Until it is public, download the archive with
  `gh release download` and install it with `BREVE_ARCHIVE=…`.
- **Verovio per platform:** the release workflow builds Verovio from the
  same pinned version and checksum as `docker/dev.Dockerfile`, with the same
  options, caching each platform's build.

## Plan

### Finding Verovio from an installed layout

- `breve-render`'s `build.rs` adds a run path for its binaries only, by
  target OS:
  - `-Wl,-rpath,$ORIGIN/../lib` on Linux;
  - `-Wl,-rpath,@executable_path/../lib` on macOS.

  The dev image still finds `/usr/local/lib`: a run path is searched first,
  and finds nothing there.
- `Renderer::new` looks for resources in this order:
  1. `VEROVIO_DATA`;
  2. `share/verovio` beside the binary (from `current_exe`, symlinks
     resolved, then `../share/verovio`), if it exists;
  3. `/usr/local/share/verovio`.

  A unit test covers the order.

### Building Verovio per platform

The workflow builds Verovio with the pinned version, checksum and `cmake`
options of `docker/dev.Dockerfile`, and caches each build by version.
- **Linux:** built in `rust:1.100.0-slim-bookworm` containers on the x86_64
  and arm64 runners (`ubuntu-24.04`, `ubuntu-24.04-arm`).
  - `libstdc++` is linked into `libverovio.so` (`-static-libstdc++`), so the
    archive needs no particular C++ runtime.
  - The archive is made by the same `package` script as here, with
    `VEROVIO_PREFIX` pointing at the workflow's Verovio.
- **macOS:** built on one Apple-silicon runner as a universal library
  (`CMAKE_OSX_ARCHITECTURES="arm64;x86_64"`, deployment target 11.0). Its
  install name is `@rpath/libverovio.dylib` (`install_name_tool -id`).
  `breve` and `breve-render` are built for both Rust targets and joined with
  `lipo`.

### The archives

- **Name and contents:** `breve-{os}-{arch}.tar.gz` (`linux-x86_64`,
  `linux-arm64`, `macos-universal`), holding:

  ```
  bin/breve  bin/breve-render
  lib/libverovio.so | lib/libverovio.dylib
  share/verovio/            (Verovio's resources)
  share/doc/verovio/        (COPYING, COPYING.LESSER, the source URL)
  share/doc/breve/LICENSE
  VERSION
  ```
- **Fixed names** let `releases/latest/download/…` find the latest. A
  release also has `SHA256SUMS`, and `install.sh` itself.
- **Version check:** the tag must be `v` plus the workspace version, or the
  workflow fails before building.

### `install.sh`

It lives at the root, POSIX `sh`.
- **Platform:** `uname -s`/`-m` gives `linux-x86_64`, `linux-arm64` or
  `macos-universal`; any other platform exits with a message.
- **Download:** the archive and `SHA256SUMS` come from the latest release,
  or from `BREVE_VERSION`'s, with `curl` or `wget`. Or a local
  `BREVE_ARCHIVE`, whose checksum is checked when `SHA256SUMS` is beside it.
- **The checksum** is checked with `sha256sum` or `shasum -a 256`.
- **Install:**
  - It unpacks into a temporary folder, then replaces
    `$BREVE_PREFIX` (default `~/.local/share/breve`) whole, so that a failed
    upgrade leaves the old install.
  - It links `breve` and `breve-render` into `$BREVE_BIN` (default
    `~/.local/bin`), says what it installed, runs `breve --version`, and
    warns if `$BREVE_BIN` is not on the `PATH`.
- **`--uninstall`** removes the prefix and the two links it made.

### The release workflow

`.github/workflows/release.yaml` runs on a pushed `v*` tag, and on
`workflow_dispatch` to build and test without publishing.
- **One job per platform:** build Verovio (cached), build both commands in
  release mode, and package the archive.
- **Smoke test of the archive as a user gets it:**
  - `BREVE_ARCHIVE=… BREVE_PREFIX=$RUNNER_TEMP/p BREVE_BIN=$RUNNER_TEMP/b sh install.sh`;
  - then, through the links, `breve --version`, `breve convert` of a spec
    example to MIDI, and `breve render` to PDF;
  - on Linux, `ldd` of the binary in the prefix (not the link, whose path
    `ldd` takes as its origin) must resolve `libverovio` inside the prefix.
- **A last job** writes `SHA256SUMS` and publishes the release with the
  archives and `install.sh`, on a tag only.

### Testing it here first

A `package` script builds the Linux archive in the dev container, from the
image's own Verovio, into `out/package/`. `install.sh` is then run against
it in a fresh container with `/usr/local/lib`'s `libverovio` moved aside.
That checks the run path, the resource lookup and the script before any
release. macOS is tested only by the workflow.

### Rules and docs

- `AGENTS.md`: `install.sh` is the one shell script, a user's installer,
  not a development command.
- `README.md`: an "Install" section first, with the command, the platforms,
  the prefix and bin folder, uninstalling, and the private-repository route
  while it lasts.

## Building it

- **The first release run (`v0.1.0`)** could not start its macOS job: GitHub
  no longer offers the `macos-14` runner image. The job now runs on
  `macos-15`, Apple silicon.
- **Bug: a binary that cannot run looked installed.** On a Linux with too
  old a glibc (Ubuntu 22.04), the final `breve --version` sat inside a
  message, so its failure went unnoticed.
  - `install.sh` now runs `breve --version` and `breve-render --version`
    from the unpacked archive before touching an install.
  - If either fails, it stops with exit 1 and leaves the old install as it
    was. On Linux, the message names the glibc requirement and the
    distributions that meet it, WSL 2 included.
  - Tried in the dev container with an archive whose binaries fail: refused,
    and the previous install still ran.
- **Windows through WSL 2** is documented in the README's Install section:
  WSL's Linux reads as Linux, so the Linux archive installs, given glibc
  2.36 (Ubuntu 24.04, WSL's default, or Debian 12; not Ubuntu 22.04).
  Untried on WSL itself.
- **The first manual release run** (after moving macOS to `macos-15`):
  - CI and the macOS universal archive passed: built, installed with
    `install.sh`, converted and rendered.
  - Linux arm64 installed and ran too, but the smoke test's `ldd` check
    failed. `ldd` prints the run path unresolved
    (`prefix/bin/../lib/libverovio.so`), and the check matched the text.
    It now compares the library's real path.
  - Linux x86_64 was cancelled by the arm64 failure. The Linux jobs no
    longer fail fast, so each platform runs to the end.

- **Released:** `v0.1.0` (run 46658708336) built, installed with
  `install.sh`, and ran on Linux x86_64, Linux arm64 and macOS universal,
  then published the archives, `SHA256SUMS` and `install.sh`. The Linux
  arm64 runner was available to the private repository after all.
- **The repository is public** (2026-12-01): `curl … | sh` installs for
  everyone, and the README's private-repository route is gone.
  `BREVE_ARCHIVE` stays, for installing an archive already downloaded.

