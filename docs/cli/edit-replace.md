# `breve edit replace`

<!-- Generated from the commands' help by the cli-docs script: edit the help, not this file. -->

Write the content in place of a range of bars

**Usage:** `breve edit replace [OPTIONS] <RANGE>`

###### **Arguments:**

* `<RANGE>` — The bars: `9-12`, `9`, or `2:9-12` in movement 2

###### **Options:**

* `--parts <PARTS>` — Only these staves or voices (`Vn,Pf.R v2`); others are kept. Without it, every staff, and the bars' key, meter and form may change
* `--content <FILE>` — Read the content from this file instead of standard input
