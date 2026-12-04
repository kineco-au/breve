# `breve transpose`

<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->

Transpose a Breve file by an interval, or to a key, and print it in canonical form.

The interval is written as an instrument's `sounds=` is: a sign, a quality (`P`, `M`, `m`, `A`, `d`) and a number, so `+M2` is up a major second and `-P5` down a perfect fifth. The interval decides the spelling: C up an augmented unison is C#, and up a minor second Db. --to KEY transposes to a key instead, from the key of the first bar transposed, the nearer way unless --up or --down says which; it must be major or minor as that key is.

Every note, chord and grace note moves, with the key and the `chords:` line. Breve is at concert pitch, so each instrument's `sounds=` stays. --bars and --parts transpose only some bars or parts: a range of bars gets a key change at its start and the old key back after it, and some parts leave the key as it is. A key past seven sharps or flats is written as the key with fewer, and its notes follow.

The score goes to standard output unless -o names another file, or --in-place rewrites FILE. A note that would leave octaves 0-9 refuses the whole transposition, naming each: nothing is written.

**Usage:** `breve transpose [OPTIONS] <FILE> [INTERVAL]`

With --json, a refused transposition prints `{"valid": false, "errors": [{"bar", "part", "note", "message"}, …]}` on standard output.

Exits 0 when written, 1 when the file does not read or the transposition is refused, and 2 for usage and I/O errors.

###### **Arguments:**

* `<FILE>` — The Breve file, or `-` for standard input
* `<INTERVAL>` — The interval: `+M2`, `-P5`, `+m3`

###### **Options:**

* `--to <KEY>` — Transpose to this key instead: `D`, `Bb`, `F#m`
* `--up` — With --to, move up
* `--down` — With --to, move down
* `--bars <RANGE>` — Only these bars: `9-12`, `9`, or `2:9-12` in movement 2
* `--parts <PARTS>` — Only these staves or voices (`Vn,Pf.R v2`); the key stays
* `-o`, `--output <OUT>` — Write the result here instead of standard output; not FILE itself
* `--in-place` — Rewrite FILE with the result
* `--json` — Print a refused transposition's errors as JSON on standard output
