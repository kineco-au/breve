# `breve bars`

<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->

Print a range of bars of a Breve file as a fragment, with what is in force where it starts, or the header alone. What it prints is what `breve edit` takes back: edit it and write it with `breve edit FILE replace RANGE`, or `breve edit FILE header` for the header.

**Usage:** `breve bars [OPTIONS] <FILE> [RANGE]`

Exits 0 when printed, 1 when the file does not read or the range has no bars, and 2 for usage and I/O errors.

###### **Arguments:**

* `<FILE>` — The Breve file
* `<RANGE>` — The bars: `9-12`, `9`, or `2:9-12` in movement 2

###### **Options:**

* `--staves <STAVES>` — Only these staves, as labels (`Vn,Pf.R`); the `tempo:` and `chords:` lines are always printed
* `--header` — Print the header alone
