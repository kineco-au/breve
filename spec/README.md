# The Breve language

Breve is a plain-text notation for music, written and read a bar at a time. This
directory is its specification, kept apart from any program that implements it:
nothing here depends on the library or the command line in the rest of the
repository.

| File | Holds |
|---|---|
| [`SPEC.md`](SPEC.md) | The language: syntax, meaning, validation and the canonical form, with its grammar in appendix A |
| [`CHANGELOG.md`](CHANGELOG.md) | What changed in each version of the language |
| [`LICENSE`](LICENSE) | The specification's licence, CC BY 4.0 |

## Versions

A document states the version it is written in on its first line, `breve 0.3`.
The version changes when the language does, not when an implementation does:

- **0.x** — the language is still being designed; any version may change what
  the last one meant.
- **From 1.0** — a minor version only adds to the language, and every valid
  document stays valid with the same meaning. Only a major version may change
  or remove something.

A version is released on a date, recorded in [`CHANGELOG.md`](CHANGELOG.md).
Until then its heading reads `unreleased`, and what it adds may still change;
a released version does not change.

The current version is **0.3**, unreleased. The latest released version is
**0.2**, released on 2026-12-02.

## Conformance

The examples in `SPEC.md` and the conformance fixtures in
[`../tests/fixtures/`](../tests/fixtures/README.md) are what an implementation
is checked against: `spec/` holds every example, `canonical/` the canonical form
of each, and `invalid/` one document per rule of section 16 with the error it
must raise.

## Licence

The specification is licensed under the Creative Commons Attribution 4.0
International licence ([`LICENSE`](LICENSE)), so that anyone may implement,
quote and adapt it. The code in the rest of the repository is licensed under the Apache License
2.0.
