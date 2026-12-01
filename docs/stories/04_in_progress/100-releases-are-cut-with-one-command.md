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

- [ ] **Tested before published:** the release workflow runs CI's check and
      tests as a job of its own, from `ci.yaml` (a reusable workflow, so
      there is one definition). The release is published only when they, the
      Linux archives and the macOS archive all pass.
- [ ] **A `release` skill** (`.claude/skills/release/SKILL.md`) does a
      release from the current version:
      - It checks that `main` is checked out, clean, pushed, and green in CI.
      - It checks that `v` plus the workspace's version is not tagged yet.
      - It shows what it will release and asks before pushing the tag.
      - It tags, pushes the tag, and watches the release workflow.
      - It reports the GitHub Release (its URL and assets) or the failed job
        and its log.
- [ ] **Never forces:** it does not delete, move or force-push a tag. A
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
