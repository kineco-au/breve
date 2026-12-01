# 095 — MEI round trips

**Epic:** D — Open formats · **Priority:** should · **Size:** M
**Depends on:** 032, 033

## Story

As a user, I want a score written to MEI and read back to be the score I
wrote, so that MEI can carry Breve without losing anything, and an edition
read from MEI and written back keeps what Breve holds.

## Context

The MEI counterpart of story 023. Story 032 writes MEI and story 033 reads
it. This story makes the two agree: Breve → MEI → Breve is the identity.
Story 023 found that most of the losses were the reader's assumptions, which
held for other programs' files but not for Breve's own. Those are cheapest
to avoid while the reader is still being written, so 033 should run these
tests from its first commit.

MEI should need fewer conventions than MusicXML did. Almost every element
takes `@xml:id`, `@type` and `@label`, and staves, layers and spans are all
explicit. Where Breve needs a marker (a span continued from before a
fragment, a tempo-line item, `ext` lines), it goes in `@type` or `<extMeta>`,
not in a field other programs read as content.

## Acceptance criteria

- [ ] Every spec, render and canonical fixture comes back through MEI as the
      Breve it was. A fragment is compared bar for bar with `print_range`, as
      in story 023.
- [ ] Generated scores come back unchanged: a proptest of 300 cases, from
      the generator story 023 uses.
- [ ] `roundtrip-sweep` takes the format (`FORMAT=mei`), and 5000 generated
      scores come back with no failures.
- [ ] The library's scores, written to MEI and read back, read as the same
      Breve.
- [ ] Each convention Breve adds to MEI is documented in `docs/mei.md`
      ("Round trips"), with what other programs see.
- [ ] What MEI cannot hold, if anything, is reported on write and listed in
      `docs/mei.md`.

## Notes

- The sweep and the round-trip test take a format. The MusicXML round trip
  (`tests/musicxml_roundtrip.rs`) is the model to follow, and its helpers
  (`trip`, `first_difference`, the signature and shrinking in the sweep)
  move to `tests/common` so both formats share them.
- Lessons from 023 for the reader:
  - match spans by their ids, not by number or position;
  - mark continued and onward spans where they are read;
  - take the concert key from a part that does not transpose;
  - trust Breve's own conventions only in a file Breve wrote, which MEI
    records in `appInfo`.
