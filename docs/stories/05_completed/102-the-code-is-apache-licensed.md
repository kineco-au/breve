# 102 — The code is Apache-2.0 licensed

**Epic:** A — Foundations · **Priority:** should · **Size:** S
**Depends on:** 001, 098

## Story

As Kineco, I want Breve's code under the Apache License 2.0, so that it stays
as open to adopt as MIT, with a patent grant from every contributor, explicit
terms for contributions and no grant of the Breve name.

## Context

- The code has been MIT since story 001. The user chose Apache-2.0 alone
  (2026-12-02), over keeping MIT, MIT or Apache-2.0 dual, MPL-2.0, GPL and
  AGPL with a commercial licence.
- **Why not copyleft:** GPL does not reach a hosted service, so it would not
  stop a competing server, and it would keep proprietary editors and web apps
  from embedding the library, which a format needs to be adopted.
- **Why Apache-2.0 over MIT:** its patent grant and retaliation clause, its
  terms for contributions (section 5), and section 6, which grants no use of
  the name.
- **Why alone, not dual with MIT:** one licence is simpler to explain.
  Apache-2.0 cannot be combined with GPLv2-only code; GPLv3 and LGPLv3 are
  compatible, so bundling Verovio (LGPL-3.0) is unaffected.
- It applies from the next release (0.1.2). 0.1.0 and 0.1.1 were released
  under MIT and stay so.
- Kineco is still the only author, so it relicenses without asking anyone.
- The specification keeps its own licence, CC BY 4.0.

## Acceptance criteria

- [x] `LICENSE` is the Apache License 2.0, unchanged from apache.org.
- [x] A `NOTICE` file names Breve and Kineco Pty Ltd.
- [x] `license = "Apache-2.0"` in the workspace manifest, which every crate
      takes.
- [x] Every release archive ships `LICENSE` and `NOTICE` in
      `share/doc/breve/`.
- [x] The README, `spec/README.md` and the `breve-render` README name the
      new licence, and say that 0.1.0 and 0.1.1 were MIT.

## As built

- `LICENSE` is apache.org's `LICENSE-2.0.txt`, unchanged (SHA-256
  `cfc7749b…3d30`). `NOTICE` names Breve and Kineco Pty Ltd, and records that
  0.1.0 and 0.1.1 were MIT.
- `license = "Apache-2.0"` in `[workspace.package]`; the four crates take it,
  and so does `breve-wasm`'s generated `package.json`.
- The `package` script and the release's macOS job copy `LICENSE` and
  `NOTICE` into `share/doc/breve/`; the Linux archive was built and checked.
- The README's Licence section, `spec/README.md` and the `breve-render`
  README name the new licence. Completed stories and the rendering proposal
  still say MIT, as a record of when they were written.
- The closed server's third-party notes name the new licence.

