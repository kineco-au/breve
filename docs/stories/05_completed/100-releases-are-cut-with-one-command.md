# 100 — Releases are cut with one command

**Epic:** A — Foundations · **Priority:** should · **Size:** S
**Depends on:** 098, 099

## Story

As the maintainer, I want one command to release the current version, so
that tagging, testing, building every platform's archive, and recording the
release on GitHub happen the same way every time.

## Context

The release workflow (story 098) builds and smoke-tests the archives on a
`v*` tag, and publishes them with `install.sh` and `SHA256SUMS`. Two things
are missing:
- It does not run the full check and tests (CI, story 099) on the tagged
  commit.
- Cutting a release by hand means getting several things right in order:
  - the tag matches the workspace version;
  - the commit is pushed and green;
  - the tag is pushed;
  - the run is watched and its result read.

## Acceptance criteria

- [x] **Tested before published:** the release workflow runs CI's check and
      tests as a job of its own, from `ci.yaml` (a reusable workflow, so
      there is one definition). The release is published only when they, the
      Linux archives and the macOS archive all pass.
- [x] **A `release` skill** (`.claude/skills/release/SKILL.md`) does a
      release from the current version:
      - It checks that `main` is checked out, clean, pushed, and green in CI.
      - It checks that `v` plus the workspace's version is not tagged yet.
      - It shows what it will release and asks before pushing the tag.
      - It tags, pushes the tag, and watches the release workflow.
      - It reports the GitHub Release (its URL and assets) or the failed job
        and its log.
- [x] **Never forces:** it does not delete, move or force-push a tag. A
      failed release is reported, and what to do next is the user's
      choice.

## Plan

- **`ci.yaml`:** gains `workflow_call`. Called from a tag, its `MAIN` is
  false, so it reads the caches and writes none.
- **`release.yaml`:**
  - A `test` job uses `./.github/workflows/ci.yaml`.
  - `publish` needs `test`, `linux` and `macos`.
  - The workflow's permissions add `packages: write` for CI's registry
    login.
- **The skill:** markdown instructions, `gh` and `git` commands only, which
  run on the host since they build nothing.

## Building it

- **No second CI run** (asked for while building):
  - CI's check and tests are skipped in a release when CI has already passed
    on its commit.
  - The `version` job asks the Actions API for a successful `ci.yaml` run
    on the commit (`actions: read`), and the `test` job runs only if there is
    none.
  - `publish` accepts the tests as passed or skipped, and still needs both
    platform builds.
  - A manual run takes `tests: auto | run`, `auto` by default.
  - The skill always releases a commit CI has passed, so a tagged release
    never runs CI twice.

- **First release:** the skill checked `main`, waited for CI, asked, then
  tagged `v0.1.0`. The first tag's run failed on the retired `macos-14`
  runner; nothing was published. With the user's choice, the unpublished
  tag was deleted and `v0.1.0` re-tagged at the fixed commit, which released
  with the test job skipped since CI had passed.
- **The skill bumps the version** (asked for after the first release):
  - The user picks patch (the default), minor, major or a number.
  - The `bump-version` script sets `[workspace.package]`'s version and
    refreshes the workspace's `Cargo.lock` entries, which `--locked` release
    builds need.
  - The bump is committed and pushed on `main` as "Release vX.Y.Z". CI runs
    on it, and the tag goes on that commit.
  - No branch and no merge. CI is not skipped, since the release only skips
    its tests when CI passed on the tagged commit.
- **Every release is installed and tried** (asked for at `v0.1.1`; first
  as a local step in the skill, then moved into the pipeline):
  - `verify.yaml` runs after `publish`. On clean Ubuntu 24.04 (x86_64,
    arm64), Debian 12 (the oldest glibc supported) and macOS 15 runners, it
    installs with `curl … | sh` from the release, pinned to the version.
  - It checks that `breve --version` names the version, then runs `check`,
    conversions to MIDI and MusicXML and a PDF render.
  - It can be run by hand for any version (`-f tag=v0.1.1`).
- **Fix, at `v0.2.0`:** `verify` was skipped. A job without an `if:` is
  skipped when any job before it was, and `test` is skipped whenever CI had
  passed. `verify` now runs when `publish` succeeded and the run was not
  cancelled, as `publish` itself does. `v0.2.0` was verified by hand.

