---
name: release
description: Release a new version of Breve - check main is clean, pushed and green, bump the workspace version as its own commit on main, wait for CI, tag v<version>, push the tag, and watch the release workflow build every platform's archive and install script and publish the GitHub Release. Use when the user asks to release, cut a release, bump and release, or publish a version.
---

# Release

Releases a new version from `main`. The flow uses one commit and one tag:
1. The version bump is a commit on `main`, which CI checks like any push.
2. Its tag starts `.github/workflows/release.yaml`.
3. The release skips its own check and tests (CI has passed on that commit),
   then builds and smoke-tests the Linux (Debian 12, x86_64 and arm64) and
   macOS (universal) archives.
4. It publishes the GitHub Release with the archives, `SHA256SUMS` and
   `install.sh` (stories 098, 099, 100).

`git` and `gh` run on the host. The bump runs in the dev container, as every
cargo command does. Stop at the first check that fails, say why, and do not
work around it.

## 1. Check the commit

```sh
git rev-parse --abbrev-ref HEAD          # must be main
git status --porcelain                   # must print nothing
git fetch origin main --tags
git rev-parse HEAD origin/main           # must be the same commit
gh run list --workflow ci.yaml --commit "$(git rev-parse HEAD)" --json status,conclusion,databaseId
```

- **Not on `main`, or uncommitted changes:** stop.
- **`HEAD` differs from `origin/main`:** stop. Say whether it is ahead or
  behind, and let the user decide.
- **CI on `HEAD`:**
  - none yet, or still running: say so, and wait with `gh run watch <id>`;
  - failed: stop, and give its URL. A release is cut from a green `main`.

## 2. Choose the version

```sh
current=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
git ls-remote --tags origin "refs/tags/v$current"
gh release view "v$current" 2>/dev/null
```

- **`v$current` is released** (the usual case): offer the next version.
  Patch is the default (`0.1.0` to `0.1.1`); minor, major, or a number the
  user gives are the alternatives.
- **`v$current` has no tag and no release**, because a bump was pushed but
  never released: offer to release `$current` as it is, skipping step 4, or
  to bump again.
- **A tag exists without a release:** an earlier run failed after tagging.
  Stop and report it. Never move or delete a tag unless the user says so.

## 3. Confirm with the user

Show:
- the version, `v$version`;
- the language version it implements, and whether this release releases it
  (the newest heading of `spec/CHANGELOG.md` reads `unreleased`);
- the commits since the last release
  (`git log --oneline $(git describe --tags --abbrev=0)..HEAD`).

Ask before going on. The bump is pushed to `main`, and the tag publishes a
release that people can download.

## 4. Bump the version as its own commit

```sh
docker compose run --rm -e VERSION="$version" dev cargo run-script bump-version
git status --porcelain                   # Cargo.toml, Cargo.lock, and spec/CHANGELOG.md if a language version is released
git commit -am "Release v$version"
git push origin main
```

`bump-version` sets `version` in `[workspace.package]` and refreshes the
workspace's entries in `Cargo.lock`, which the release's `--locked` builds
need. When the newest heading of `spec/CHANGELOG.md` is `unreleased`, it
dates it: this release releases that language version (story 118). If
anything other than those three files changed, stop and show the diff.

## 5. Wait for CI on the bump commit

```sh
sleep 15
ci=$(gh run list --workflow ci.yaml --commit "$(git rev-parse HEAD)" --limit 1 --json databaseId --jq '.[0].databaseId')
gh run watch "$ci" --exit-status
```

If CI fails, stop. `main` then has an unreleased bump; say so. The next run
of this skill offers to release that version once `main` is green again.

## 6. Tag and push

```sh
git tag -a "v$version" -m "Breve v$version"
git push origin "v$version"
```

## 7. Watch the release

```sh
sleep 10
run=$(gh run list --workflow release.yaml --branch "v$version" --limit 1 --json databaseId --jq '.[0].databaseId')
gh run watch "$run" --exit-status
```

Run the watch in the background, and report when it finishes. The release's
`test` job is skipped, since CI passed on this commit.

To build and test without publishing, run the workflow by hand:
- `gh workflow run release.yaml --ref main` skips the tests when CI passed;
- `-f tests=run` always runs them.

## 8. Report

**On success:** the last job, `verify` (`.github/workflows/verify.yaml`), has
installed the published release with `curl … | sh` on clean Ubuntu 24.04
(x86_64 and arm64), Debian 12 and macOS 15 runners, and run `breve
--version`, `check`, conversions to MIDI and MusicXML and a PDF render
through the installed commands. Report its jobs, then:

```sh
gh release view "v$version" --json url,assets --jq '.url, (.assets[].name)'
```

To verify a release again, or one made before `verify` existed:
`gh workflow run verify.yaml -f tag=v$version`.

Give the user:
- the release's URL;
- its assets: one archive per platform, `SHA256SUMS` and `install.sh`;
- the language version its notes open with;
- the install command, from the root `README.md`'s Install section.

**On failure:**
- Name the failed job and step, with `gh run view "$run"`.
- Show the end of its log, with `gh run view "$run" --log-failed | tail -50`.
- No release was published, since `publish` runs last.

Explain what retrying needs: fix on `main`, then either release the next
version, or, only if the user says so, delete the unpublished tag
(`git push origin :refs/tags/v$version`, `git tag -d "v$version"`) and tag
again. Do not do either without the user choosing it.
