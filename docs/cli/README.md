# The command line

<!-- Up to Examples, generated from the commands' help by the cli-docs script; the Examples are written by hand, and kept. -->

Two commands: `breve` needs only the library; `breve-render` links Verovio, so it is kept apart, and `breve render` runs it. Exit codes and what every command shares are in [`breve`](breve.md); the [examples](#examples) below pipe a score through edits to MIDI, audio, MEI and MusicXML.

| Command | What it does |
|---|---|
| [`breve`](breve.md) | Check, convert, edit and render Breve music notation |
| [`breve check`](check.md) | Check a Breve file and print every error |
| [`breve convert`](convert.md) | Convert between Breve, MusicXML, MIDI and MEI |
| [`breve bars`](bars.md) | Print a range of bars, or the header, as the edits take them back |
| [`breve edit`](edit.md) | Edit a Breve file's bars or header, or apply a batch of edits |
| [`breve edit replace`](edit-replace.md) | Write the content in place of a range of bars |
| [`breve edit insert`](edit-insert.md) | Insert the content's bars after a bar |
| [`breve edit delete`](edit-delete.md) | Delete a range of bars |
| [`breve edit header`](edit-header.md) | Replace the header, keeping every bar |
| [`breve render`](render.md) | Render to SVG or PDF, through `breve-render` |
| [`breve-render`](breve-render.md) | Render a score to SVG or PDF, chosen by OUT's extension |

## Examples

A score can be written as Breve markup, edited a few bars at a time, and
converted, all in one shell pipeline, with no files in between. The examples
build on each other: run them in order, in one `bash` or `zsh` session.

### Setting up

```sh
set -o pipefail
```

A pipe reports only its last command's exit code unless `pipefail` is set. Set
it, so that an edit refused in the middle fails the whole pipe.

### A score in markup

Keep the score in a shell variable:

```sh
score=$(cat <<'EOF'
breve 0.1
title "Sketch"

instrument Vn name="Violin" clef=treble
instrument Vc name="Cello" clef=bass

bar 1 key=C meter=4/4
tempo: @1 tempo=96 "Moderato"
Vn: mf E5/4 D5 C5 D5
Vc: C3/2 G2

bar 2
Vn: E5/4 E5 E5/2
Vc: C3/2 C3
EOF
)
```

`breve check` says whether it is valid before anything else reads it:

```sh
echo "$score" | breve check -
```

### To MIDI, MusicXML and MEI

`breve convert` reads Breve from standard input with `-`. The output's
extension names its format:

```sh
echo "$score" | breve convert - sketch.mid
echo "$score" | breve convert - sketch.musicxml
echo "$score" | breve convert - sketch.mxl
echo "$score" | breve convert - sketch.mei
```

`.mxl` is compressed MusicXML. To write to standard output instead, name the
format with `--to`:

```sh
echo "$score" | breve convert - - --to musicxml > sketch.xml
```

Only some bars, as a fragment with what is in force where it starts:

```sh
echo "$score" | breve convert - bar-2.musicxml --bars 2
```

### Editing on the way

`breve edit -` reads the score from standard input and writes the edited score
to standard output. Standard input carries the score, so each edit's markup
comes from `--content`, here as process substitution, `<(…)`:

```sh
bar2='bar 2 key=C meter=4/4
Vn: E5/8 F5 E5 D5 E5/2'

ending='bar 3 key=C meter=4/4
Vn: C6/1
Vc: C3/1'

echo "$score" \
  | breve edit - replace 2 --parts Vn --content <(echo "$bar2") \
  | breve edit - insert --after 2 --content <(echo "$ending") \
  | tee sketch-edited.breve \
  | breve convert - sketch-edited.mid
```

- `replace 2 --parts Vn` rewrites the violin's bar 2 and keeps the cello's.
- `insert --after 2` adds the closing bar. Its markup is numbered where it
  goes: `bar 3`.
- `tee` keeps a copy of the edited score.

The content is numbered as the bars it writes, and starts with the key and
meter in force, as any fragment does.

To edit bars, read them out first. `breve bars` prints them as `breve edit`
takes them back:

```sh
echo "$score" | breve bars - 2 --staves Vn
```

### Several edits as one

`--steps` applies a batch of edits from a JSON file, all or none. Every step
names bars as they were before the first, so a delete does not move the bars
a later step names:

```sh
cat > steps.json <<'EOF'
[
  {"edit": "replace", "bars": "1", "parts": ["Vc"],
   "content": "bar 1 key=C meter=4/4\nVc: C3/1\n"},
  {"edit": "delete", "bars": "2"}
]
EOF

echo "$score" | breve edit - --steps steps.json | breve convert - sketch-short.mid
```

### To audio

`breve` writes MIDI; a synthesiser plays it. With FluidSynth and a General
MIDI SoundFont (the dev image has the MuseScore General SoundFont):

```sh
echo "$score" | breve convert - sketch.mid
fluidsynth -ni -q -F sketch.wav /usr/share/sounds/sf3/MuseScore_General.sf3 sketch.mid
```

On macOS, play the WAV with `afplay sketch.wav`. `afplay` cannot play MIDI. A
player that reads MIDI from standard input can end the pipe itself, such as
TiMidity++: `breve convert - - --to midi | timidity -`.

### To notation

`breve render` draws SVG or PDF through `breve-render`, which must be on the
`PATH`:

```sh
echo "$score" | breve render - sketch.pdf
echo "$score" | breve render - sketch.svg --bars 2
```

### From another format and back

Convert an existing MusicXML file to Breve, edit it, and write it out again:

```sh
breve convert sketch.musicxml - --to breve \
  | breve edit - replace 2 --parts Vn --content <(echo "$bar2") \
  | breve convert - sketch-revised.musicxml
```

MusicXML that `breve` wrote keeps its staff labels (`Vn`). A file from
another program has its staves named from its parts (`Violin`), so look at
the header first:

```sh
breve convert sketch.musicxml - --to breve | breve bars - --header
```

What MusicXML holds that Breve cannot is reported when it is read, and is not
written back. If a stage fails, the next one gets no input and refuses it, so
nothing is written.
