# Samples

Four real scores from [`library/`](../../library/README.md), each turned into
a MIDI file, an audio file (WAV), an MEI file and a MusicXML file with the
`breve` command. They are the scores the tests use for real music, all out
of copyright.

| Score | What the sample shows |
|---|---|
| [Bach, Invention No. 5](#bach-invention-no-5) | A whole score to every format |
| [Beethoven, Für Elise](#beethoven-für-elise) | Some bars only: the opening |
| [Schubert, Die Forelle](#schubert-die-forelle) | One part only: the vocal line |
| [Mozart, Eine kleine Nachtmusik](#mozart-eine-kleine-nachtmusik) | An edit on the way to every format |

## Before you start

Run the commands from a checkout of this repository, where the scores are,
with `breve` installed ([Install](../../README.md#install)) and `bash` or `zsh`.

```sh
set -o pipefail
mkdir -p samples
```

The audio files come from MIDI through FluidSynth, a software synthesiser,
with a General MIDI SoundFont:
- **On macOS:** `brew install fluid-synth`, then point `SOUNDFONT` at any
  `.sf2` or `.sf3` file, such as the MuseScore General SoundFont.
- **On Debian or Ubuntu:** `apt install fluidsynth musescore-general-soundfont`.

```sh
SOUNDFONT=${SOUNDFONT:-/usr/share/sounds/sf3/MuseScore_General.sf3}
```

Play a WAV with `afplay` on macOS, or `aplay` on Linux.

## Bach, Invention No. 5

`library/bach-invention-5.breve`: 32 bars for harpsichord, two staves. The
whole score, converted to each format, named with `--to`:

```sh
score=library/bach-invention-5.breve
breve check "$score"
breve convert "$score" samples/bach-invention-5.mid --from breve --to midi
breve convert "$score" samples/bach-invention-5.mei --from breve --to mei
breve convert "$score" samples/bach-invention-5.musicxml --from breve --to musicxml
fluidsynth -ni -q -F samples/bach-invention-5.wav "$SOUNDFONT" samples/bach-invention-5.mid
```

## Beethoven, Für Elise

`library/beethoven-fur-elise.breve`: 105 bars for piano. Only the opening,
bars 1 to 8, with `--bars`:

```sh
score=library/beethoven-fur-elise.breve
breve convert "$score" samples/fur-elise-opening.mid --from breve --to midi --bars 1-8
breve convert "$score" samples/fur-elise-opening.mei --from breve --to mei --bars 1-8
breve convert "$score" samples/fur-elise-opening.musicxml --from breve --to musicxml --bars 1-8
fluidsynth -ni -q -F samples/fur-elise-opening.wav "$SOUNDFONT" samples/fur-elise-opening.mid
```

## Schubert, Die Forelle

`library/schubert-forelle.breve`: 53 bars for voice and piano, with the
lyrics. Only the vocal line, read with `breve bars` and its `--staves`
option, then converted from standard input:

```sh
breve bars library/schubert-forelle.breve 0-20 --staves SingstimmeVo > samples/forelle-voice.breve
breve convert - samples/forelle-voice.mid --from breve --to midi < samples/forelle-voice.breve
breve convert - samples/forelle-voice.mei --from breve --to mei < samples/forelle-voice.breve
breve convert - samples/forelle-voice.musicxml --from breve --to musicxml < samples/forelle-voice.breve
fluidsynth -ni -q -F samples/forelle-voice.wav "$SOUNDFONT" samples/forelle-voice.mid
```

`breve bars` prints the bars as a fragment: it starts with the key, meter
and tempo in force, and keeps the lyrics, which MusicXML and MEI carry.

## Mozart, Eine kleine Nachtmusik

`library/mozart-nachtmusik-1.breve`: 192 bars for string quartet. The
cello's first bar is held as one long G, edited on the way, then the edited
score goes to every format:

```sh
cello='bar 1 key=G meter=4/4
Cello: G2/1'

breve edit library/mozart-nachtmusik-1.breve -o samples/nachtmusik-edited.breve \
  replace 1 --parts Cello --content <(echo "$cello")

edited=samples/nachtmusik-edited.breve
breve convert "$edited" samples/nachtmusik-edited.mid --from breve --to midi
breve convert "$edited" samples/nachtmusik-edited.mei --from breve --to mei
breve convert "$edited" samples/nachtmusik-edited.musicxml --from breve --to musicxml
fluidsynth -ni -q -F samples/nachtmusik-edited.wav "$SOUNDFONT" samples/nachtmusik-edited.mid
```

`-o` writes the edited score to a new file, and leaves the library's as it
was. Without it, `breve edit` rewrites the file in place.
