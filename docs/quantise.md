# Quantising

`breve::quantise` snaps a score's rhythm, or that of some of its bars and
parts, to a grid (story 110). The command line's `breve quantize` and the
WebAssembly `quantise` are built on it.

```rust
pub fn quantise(score: &Score, grid: Grid, triplets: bool, within: &Selection)
    -> Result<Quantised, Vec<QuantiseError>>;

pub struct Quantised { pub score: Score, pub dropped: Vec<Dropped> }
pub struct Dropped { pub bar: u32, pub part: Option<String>, pub what: String }
```

`Selection` is transpose's ([`transpose.md`](transpose.md)): bars and parts,
or all of them.

## Grids

`Grid` reads `1/1`, `1/2`, `1/4` … `1/64`, or a triplet grid, a third of a
plain value: `1/6`, `1/12`, `1/24`, `1/48`. A triplet grid is refused in a
compound meter (`6/8`, `9/8`, `12/8`), whose beat is in threes already, and
`triplets` is refused with one.

The grid is measured from the start of the bar in metric time, so a pickup
snaps on the beats of the full bar it is the end of.

## What snaps

Each voice is quantised over each run of consecutive bars selected, within a
movement, as one line of notes:

1. Notes tied with the same pitches are one note; a marker (a clef, `<pizz>`)
   or grace notes between them keep them apart.
2. Every onset moves to the nearest grid point of its bar; halfway goes
   later. A note never moves past the end of its run.
3. Notes that land on one onset keep the first. The others are dropped and
   listed, and their marks, dynamic, text, lyrics and grace notes go to it
   where it has none. The kept note lasts as long as the longest of them.
4. A note lasts until its own end, snapped (at least one grid step), the next
   note, or the end of the run, whichever is first.
5. Rests are what is left between notes, so rests shorter than the grid
   disappear. A bar left empty that was a whole-bar rest stays one. A rest
   with marks, a dynamic or text, or one a span is on, is kept as a note is,
   and a spacer stays a spacer.
6. Values are written again with the library's spelling (story 014), tied
   across beats and barlines as it ties them. With a triplet grid, a beat with
   notes off its plain points is written as a triplet.

Markers stay before the note they led. A breath or caesura stays at the end
of the note it followed, in the bar before where that note ended at a
barline.

## Tuplets and tremolos

Without `triplets`, a tuplet's notes are quantised as plain notes. With it, a
tuplet whose notes all fall on the grid's triplet points is kept whole, as it
was written. Tremolo pairs (`trem16{C5/4 D5}`) are left where they are, and a
note snapping onto one is dropped.

## Beat lines

The `tempo:` and `chords:` lines snap with the notes when every part is
selected; a voice's `dyn:` line snaps when the voice is. An item that lands
on another is dropped and listed.

## Kept with the notes

Slurs, hairpins and other spans move with the notes they are on. A span is
dropped and listed when the note it was on is dropped with nothing to take it,
or when its two ends land on one note. Lyrics go with their notes: a note
that takes a syllable gets a held syllable (`_`) in a verse where it has
none, and a syllable on a note now tied into is dropped and listed.

## Refused

A triplet grid in a compound meter, or `triplets` with a triplet grid, is a
`QuantiseError`, and so is any problem found validating the result, with its
bar. Nothing is returned.

## How it is built

`rebuild` (crate-private) copies a score with some voices' content replaced:
a `Rebuilder` gives new items for each voice of a bar, saying which old events
each new one stands for, and moves beat-line offsets; `rebuild` places them,
moves spans to the new events and reports what it could not keep. Quantising
is one `Rebuilder`; scaling ([`scale.md`](scale.md)) is another.
