# `breve move`

<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->

Move a range of bars, or some staves' or voices' bars, to another place in a Breve file, and print it in canonical form: `breve copy`, then the range removed. Moved bars are deleted and the bars after renumbered; moved parts leave a whole-bar rest (`R`) in each bar they left. A move whose destination overlaps the bars it moves, in the same parts, is refused. The rules are the library's, in docs/edit.md; the arguments are `breve copy`'s, without --from.

**Usage:** `breve move [OPTIONS] <FILE> <RANGE>`

With --json, a refused move prints `{"valid": false, "errors": [{"bar", "message"}, …]}` on standard output.

Exits 0 when written, 1 when the file does not read or the move is refused, and 2 for usage and I/O errors.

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
