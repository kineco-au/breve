# 116 — Mutopia's pieces are a local library by composer

**Epic:** G — Breve for real scores · **Priority:** could · **Size:** M
**Depends on:** 115

## Story

As a user and a maintainer, I want the Mutopia Project's freely licensed
pieces read from their LilyPond sources into a local library of Breve
scores, filed by composer, so that there is a large body of real music to
use, browse and test the library against.

## Context

`library/` holds 19 pieces, the test set every test run reads, draws and
plays; its Mutopia pieces come from MIDI. Mutopia has about 2,100 pieces,
over a third for piano, under public domain, CC BY or CC BY-SA. With
LilyPond read (story 115) they keep their dynamics, slurs, articulations,
lyrics and spelling. The OpenScore corpora (CC0 MusicXML, already read)
are a separate source, for another story.

Asked for on 2026-12-04, as the first larger library, once LilyPond is read.

## Acceptance criteria

- [ ] A script downloads Mutopia's sources (`.ly`, with any files they
      include) for the pieces chosen, converts each with `breve convert`,
      and files it as `{composer}/{piece}.breve`, with what each skipped
      beside it, as the `library` script does.
- [ ] A manifest, committed, lists each piece: Mutopia ID, composer,
      title, opus, instruments, licence, source URL and checksum, so a run
      is repeatable and its licences are on record.
- [ ] A piece that does not convert is listed with its errors, and the run
      goes on; a summary gives the counts by composer.
- [ ] An index per composer, and one for the library, list the pieces with
      their instruments and licences.
- [ ] A script reads, validates and prints every converted piece, as
      `tests/library.rs` does for the test set, and reports the failures.
- [ ] `library/README.md` and the README's scripts table.

## Open decisions

1. **Committed or downloaded.** Recommended: the manifest is committed and
   the converted library is written outside git (`out/mutopia/`), so the
   repository stays small and the 19-piece test set stays the test set.
   Alternative: commit the converted Breve as `library/` does.
2. **Licences.** Recommended: public domain and CC BY only, with the
   attributions CC BY needs in the index, as `library/` takes no
   share-alike licence. Alternative: CC BY-SA as well, the converted files
   carrying its terms.
3. **Which pieces.** Recommended: every piece under the licences chosen.
   Alternative: a selection by composer.
4. **Tests.** Recommended: the full library is checked by its own script,
   not `test`, which would read thousands of files on every run.

## As built

Not started.
