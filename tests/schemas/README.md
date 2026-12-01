# Schemas

Schemas the tests validate output against. Copied, not fetched, so that tests
run offline and always against the same version.

| File | What | Source | Licence |
|---|---|---|---|
| `mei-CMN-5.1.rng` | MEI 5.1, the common music notation customisation, as RelaxNG | <https://github.com/music-encoding/schema>, `5.1/mei-CMN.rng`, taken 2026-11-30 | Educational Community License 2.0, `LICENSE-ECL-2.0.txt` |
| `musicxml-4.0/` | MusicXML 4.0 XSD, with the `xml.xsd` and `xlink.xsd` it imports; the imports point at these local copies instead of `musicxml.org` | <https://github.com/w3c/musicxml>, tag `v4.0`, `schema/`, taken 2026-11-30 | W3C Community Final Specification Agreement, stated in `musicxml.xsd` |

They are checked with `xmllint --relaxng` and `xmllint --schema` (libxml2), which is in the dev image.
