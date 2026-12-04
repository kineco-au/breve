# `breve quantize`

<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->

Snap a Breve file's rhythm to a coarser grid, and print it in canonical form. Quantising simplifies notated rhythm: every onset moves to the nearest point of GRID in its bar (halfway goes later), and values are written again to fit. The rules are the library's, in docs/quantise.md.

GRID is a plain value, 1/1, 1/2, 1/4, 1/8, 1/16, 1/32 or 1/64, or a triplet grid, a third of one: 1/6, 1/12, 1/24 or 1/48, which writes beats off the plain values as triplets. A triplet grid does not fit a compound meter.

A note lasts until its own end, snapped, or the next note, and tied notes are one note. Notes that snap to one onset in a voice keep the first: the others are dropped, and their marks, dynamic, text, lyrics and grace notes go to it where it has none. Rests are what is left between notes. With --triplets a tuplet whose notes fall on the grid's triplet points is kept whole; otherwise its notes are quantised as plain notes. Tremolo pairs stay as they are. The `tempo:`, `chords:` and `dyn:` lines snap with the notes.

--bars and --parts quantise only some bars or parts. The score goes to standard output unless -o names another file, or --in-place rewrites FILE. What was dropped is listed on standard error.

**Usage:** `breve quantize [OPTIONS] <FILE> <GRID>`

**Command Alias:** `quantise`

With --json, standard output holds `{"valid": true, "score": …, "dropped": [{"bar", "part", "what"}, …]}`, without `score` when -o or --in-place writes it, or `{"valid": false, "errors": [{"bar", "message"}, …]}`.

Exits 0 when written, 1 when the file does not read or the quantisation is refused, and 2 for usage and I/O errors.

###### **Arguments:**

* `<FILE>` — The Breve file, or `-` for standard input
* `<GRID>` — The grid: `1/8`, `1/16`, or a triplet grid such as `1/12`

###### **Options:**

* `--triplets` — Keep tuplets whose notes fall on the grid's triplet points
* `--bars <RANGE>` — Only these bars: `9-12`, `9`, or `2:9-12` in movement 2
* `--parts <PARTS>` — Only these staves or voices (`Vn,Pf.R v2`)
* `-o`, `--output <OUT>` — Write the result here instead of standard output; not FILE itself
* `--in-place` — Rewrite FILE with the result
* `--json` — Print the result, or the errors, as JSON on standard output
