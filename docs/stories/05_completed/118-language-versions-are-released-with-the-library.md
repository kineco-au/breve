# 118 — Language versions are released with the library

**Epic:** A — Foundations · **Priority:** should · **Size:** S
**Depends on:** 100

## Story

As someone writing Breve, I want to know which language versions are
released and what each release of the library implements, so that I know
which version I can rely on and which may still change.

## Context

`spec/CHANGELOG.md` lists each language version's changes, but nothing
records when a version is released. Version 0.2 still said "unreleased"
after Breve 0.2.0 shipped it, and `spec/README.md` still called 0.2 current
once 0.3 was on `main`. The changelog also named library releases
("implemented by Breve 0.1.0"), which the spec may not do: it describes the
language only.

## Acceptance criteria

- [x] A language version is released by the first library release that
      implements it. Its changelog heading then gives the date
      (`## 0.2 — 2026-12-02`); until then it reads `unreleased`, and may
      still change.
- [x] `bump-version` dates the newest heading when it is unreleased, so the
      release commit releases the language version with the library.
- [x] The GitHub release's notes start with the language version it
      implements and that version's changes, from a `release-notes` script,
      before the notes GitHub generates.
- [x] `spec/README.md` states the rule and the current version, and the spec
      names no library release.
- [x] 0.1 and 0.2 are dated from their releases: 0.1 with Breve 0.1.0 on
      2026-12-01, 0.2 with Breve 0.2.0 on 2026-12-02. 0.3 is unreleased.

## Decisions

- **2026-12-06, released with the library:** one tag and one process.
  There are no separate spec tags. Which library releases implement which
  language version is recorded on the library's side (the release notes),
  not in the spec.

## As built

- `spec/CHANGELOG.md` headings carry a release date or `unreleased`; 0.1 and
  0.2 are dated from Breve 0.1.0 and 0.2.0, and the spec no longer names a
  library release. `spec/README.md` states the rule: current 0.3,
  unreleased; latest released 0.2.
- `bump-version` dates the newest heading when it is unreleased, tried at
  the current version (0.2.1) and undone.
- `release-notes` (awk over the changelog) prints the language version a
  release implements and its changes, linked to the spec at `TAG`. The
  release workflow's `publish` job runs it, installing `cargo-run-script`
  as the Linux jobs do, and passes it to `gh release create --notes` with
  `--generate-notes`, which appends GitHub's notes after it.
- The `release` skill shows the language version before asking, allows the
  changelog in the bump commit, and reports it after.
- `cargo-run-script` alters `$0` and a `$` regex anchor inside a script, so
  both scripts match `unreleased` without an anchor.
