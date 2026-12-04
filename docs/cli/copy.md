# `breve copy`

<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->

Copy a range of bars, or some staves' or voices' bars, to another place in a Breve file, and print it in canonical form. The rules are the library's, in docs/edit.md.

--after BAR inserts the copy after BAR (`0` before the first, `2:0` before movement 2's first), numbered from there; the bars after move along. --at BAR writes it over the bars from BAR instead. --parts copies only those staves or voices (`Vn`, `Pf.R v2`), over bars of the same meter and length, so it needs --at; --to names the parts they go to, as many, in order. Pitches are copied at concert pitch, and the destination keeps its clef and `sounds=`. --transpose INTERVAL (`+M2`, `-P5`) transposes the copy on the way, as `breve transpose` would.

The copy is cut at the range's edges: a slur or hairpin crossing into it starts at its first note, one crossing out ends at its last, and ties and glides across them are dropped. The key, meter, tempo, clef and dynamic in force at the source are stated at the copy's start where they differ from the destination's, and the destination's are stated again after it. --from OTHER copies from another Breve file, whose staves must all be in FILE.

The score goes to standard output unless -o names another file, or --in-place rewrites FILE. A refused copy writes nothing.

**Usage:** `breve copy [OPTIONS] <FILE> <RANGE>`

With --json, a refused copy prints `{"valid": false, "errors": [{"bar", "message"}, …]}` on standard output.

Exits 0 when written, 1 when a file does not read or the copy is refused, and 2 for usage and I/O errors.

###### **Arguments:**

* `<FILE>` — The Breve file, or `-` for standard input
* `<RANGE>` — The bars: `9-12`, `9`, or `2:9-12` in movement 2

###### **Options:**

* `--after <BAR>` — Insert after this bar: `12`, `0` before the first, `2:0` in movement 2
* `--at <BAR>` — Write over the bars from this one: `12`, or `2:12` in movement 2
* `--parts <PARTS>` — Only these staves or voices (`Vn,Pf.R v2`); needs --at
* `--to <TO>` — The parts they go to, as many as --parts; without it, the same
* `--transpose <INTERVAL>` — Transpose the copy by this interval: `+M2`, `-P5`
* `-o`, `--output <OUT>` — Write the result here instead of standard output; not FILE itself
* `--in-place` — Rewrite FILE with the result
* `--json` — Print a refused copy's errors as JSON on standard output
* `--from <OTHER>` — Copy from this Breve file instead of FILE
