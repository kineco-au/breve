# `breve scale`

<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->

Multiply a Breve file's note values by a factor, and print it in canonical form: augmentation and diminution, as 2/2 in half notes becomes 2/4 in quarters. It scales note values; it has nothing to do with musical scales. The rules are the library's, in docs/scale.md.

FACTOR is 1/8, 1/4, 1/2, 1, 2, 4 or 8, or 3/16, 3/8, 3/4, 3/2, 3, 6 or 12, as a fraction or a decimal (0.5, 1.5).

Every value is multiplied where it stands, so the notation is kept: C/4. halved is C/8. A length one value does not write is tied, and a tuplet whose notes all come out as plain values loses its bracket. The meter scales with the values: a power of two changes its unit (2/2 halved is 2/4), and 3/2 makes a simple meter compound (2/4 becomes 6/8); --meter chooses another of the same length. The tempo:, chords: and dyn: lines keep their place in the music. --scale-tempo multiplies tempo= and rit( to= by the factor, so the music sounds as before.

--bars scales only some bars, with the new meter there and the old one back after. --parts scales only some staves or voices: the meter stays, the parts are written again across the bars, a part scaled down is padded with rests, and one scaled up runs on into bars added after the range, with every other part resting in them. The score goes to standard output unless -o names another file, or --in-place rewrites FILE. Bars added and tempos rounded are listed on standard error.

**Usage:** `breve scale [OPTIONS] <FILE> <FACTOR>`

With --json, standard output holds `{"valid": true, "score": …, "added": N, "notes": […]}`, without `score` when -o or --in-place writes it, or `{"valid": false, "errors": [{"bar", "part", "message"}, …]}`.

Exits 0 when written, 1 when the file does not read or the scaling is refused, and 2 for usage and I/O errors.

###### **Arguments:**

* `<FILE>` — The Breve file, or `-` for standard input
* `<FACTOR>` — The factor: `1/2` or `0.5`, `2`, `3/2` or `1.5` …

###### **Options:**

* `--meter <METER>` — The meter of the bars scaled, if not the one the rule gives
* `--scale-tempo` — Multiply `tempo=` and `rit( to=` too, so the music sounds as before
* `--bars <RANGE>` — Only these bars: `9-12`, `9`, or `2:9-12` in movement 2
* `--parts <PARTS>` — Only these staves or voices (`Vn,Pf.R v2`)
* `-o`, `--output <OUT>` — Write the result here instead of standard output; not FILE itself
* `--in-place` — Rewrite FILE with the result
* `--json` — Print the result, or the errors, as JSON on standard output
