# 099 — CI caches its builds

**Epic:** A — Foundations · **Priority:** should · **Size:** S
**Depends on:** none

## Story

As a contributor, I want CI to reuse the dev image's large layers and the
cargo build between runs, so that a push is checked in minutes and not
rebuilt from source each time.

## Context

`ci.yaml` builds the dev image with its layers in GitHub's Actions cache
(`type=gha`, `mode=max`). Those layers include Verovio's C++ build, the Rust
toolchain and the cargo tools. The cargo registry and build output are cached
too, under a key with the commit in it.
- **The cargo cache grows on every push.** A key with the commit saves a new
  entry of several GB each time.
- **It crowds out the image.** The Actions cache holds 10 GB per repository
  and evicts the least recently used entries, so those entries push the
  image's layers out, and the next run rebuilds Verovio.

## Acceptance criteria

- [x] **The image's layers live outside the Actions cache.** They go to a
      registry cache in GitHub's container registry
      (`ghcr.io/kineco-au/breve-dev:cache`), which has no 10 GB limit and no
      eviction. Every run reads it, and pushes to `main` write it.
- [x] **The cargo registry** is cached by `Cargo.lock` and the toolchain,
      saved only when that key is new.
- [x] **The cargo build output** is restored on every run, and saved only
      from `main`. CI builds without incremental data or debug info, which
      shrinks it.
- [x] **Proven twice:** a second run after an unchanged Dockerfile shows the
      image's every layer as cached, and Verovio is not compiled.

## Plan

- **`ci.yaml`:**
  - Log in to GHCR with the workflow's token (`packages: write`).
  - Read `cache-from` from the registry, then the Actions cache, so that
    the first run after this change still finds the old layers.
  - Write `cache-to` to the registry only, with `mode=max`, on pushes to
    `main`.
  - Use `actions/cache/restore` and `actions/cache/save`, so that what is
    saved, and when, is explicit.
- **`docker/compose.ci.yaml`:** sets `CARGO_INCREMENTAL=0` and
  `CARGO_PROFILE_DEV_DEBUG=0` for CI's container.

## As built

2026-12-01, as planned.

| Run | Image | Check | Tests | Whole run |
|---|---|---|---|---|
| First, nothing cached | 19 min 38 s | 1 min 32 s | 3 min 54 s | 25 min 45 s |
| Second, from the Actions cache | 61 s | 49 s | 1 min 43 s | about 4 min |
| Third, from the registry cache | 46 s | | 60 s | about 3 min |

- **The second run** found no registry cache yet. Its layers came from the
  Actions cache as a fallback, and it then wrote them to
  `ghcr.io/kineco-au/breve-dev:cache`.
- **The third run**, started by hand on `main`, imported the registry cache.
  Every layer was cached and Verovio was not compiled.
- **Follow-up:** the actions run on Node 20, which GitHub is retiring
  (they are forced onto Node 24 for now). Move to their next majors once
  those have been released for two weeks.

