---
name: release
description: Release the current version of Breve - check main is clean, pushed and green, tag v<workspace version>, push the tag, and watch the release workflow test, build every platform's archive and install script, and publish the GitHub Release. Use when the user asks to release, cut a release, tag a release or publish a version.
---

# Release

Releases the version in `Cargo.toml`'s `[workspace.package]`. The pushed tag
starts `.github/workflows/release.yaml`. It runs CI's check and tests unless
CI has already passed on the tagged commit, which step 1 makes sure of. It
then builds and smoke-tests the Linux (Debian 12, x86_64 and arm64) and macOS
(universal) archives, and publishes the GitHub Release with the archives,
`SHA256SUMS` and `install.sh` (stories 098, 099, 100).

These are `git` and `gh` commands only, so they run on the host. Stop at the
first check that fails, say why, and do not work around it.

## 1. Check the commit

Run these and check each:

```sh
git rev-parse --abbrev-ref HEAD          # must be main
git status --porcelain                   # must print nothing
git fetch origin main --tags
git rev-parse HEAD origin/main           # must be the same commit
```

- **Not on `main`, or uncommitted changes:** stop. Releases are cut from a
  clean `main`.
- **`HEAD` differs from `origin/main`:** stop. Say whether it is ahead
  (needs pushing) or behind (needs pulling), and let the user decide.

CI must have passed on this exact commit:

```sh
gh run list --workflow ci.yaml --commit "$(git rev-parse HEAD)" --json status,conclusion,databaseId
```

- **None, or still running:** say so. Offer to wait with `gh run watch <id>`.
- **Failed:** stop, and give its URL.

## 2. Check the version

```sh
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
tag="v$version"
git tag --list "$tag"
git ls-remote --tags origin "refs/tags/$tag"
gh release view "$tag" 2>/dev/null
```

If the tag or a release already exists, stop. Releasing again needs a new
version. Offer to bump `version` in `Cargo.toml` as its own commit, pushed
and green in CI first, then start again. Never move or delete an existing
tag.

## 3. Confirm with the user

Show:
- the tag;
- the commit (`git log -1 --oneline`);
- the commits since the last release
  (`git log --oneline $(git describe --tags --abbrev=0 2>/dev/null)..HEAD`, or
  all of them for the first).

Ask the user to confirm before tagging. Pushing a tag publishes a release
that people can download.

## 4. Tag and push

```sh
git tag -a "$tag" -m "Breve $tag"
git push origin "$tag"
```

## 5. Watch the release

```sh
sleep 10
run=$(gh run list --workflow release.yaml --branch "$tag" --limit 1 --json databaseId --jq '.[0].databaseId')
gh run watch "$run" --exit-status
```

Run the watch in the background: Verovio and three platform builds take a
while on a cold cache. Report when it finishes.

- **CI is not run again.** The release's `test` job is skipped, since CI
  passed on this commit (step 1).
- **To build and test without publishing,** run the workflow by hand:
  - `gh workflow run release.yaml --ref main` skips the tests when CI has
    passed;
  - `-f tests=run` always runs them.

## 6. Report

**On success:**

```sh
gh release view "$tag" --json url,assets --jq '.url, (.assets[].name)'
```

Give the user:
- the release's URL;
- its assets: one archive per platform, `SHA256SUMS` and `install.sh`;
- the install command, from the root `README.md`'s Install section.

**On failure:**
- Name the failed job and step, with `gh run view "$run"`.
- Show the end of its log, with `gh run view "$run" --log-failed | tail -50`.
- The tag stays where it is, and no release was published, since `publish`
  runs last.

Explain what retrying needs: fix on `main`, then either bump the version
and release that, or, only if the user says so, delete the unpublished tag
(`git push origin :refs/tags/$tag`, `git tag -d "$tag"`) and release again.
Do not do either without the user choosing it.
