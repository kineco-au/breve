# Scaling note values

`breve::scale` multiplies a score's note values by a factor, in all of it or
some of its bars and parts (story 111): augmentation and diminution. The
command line's `breve scale` and the WebAssembly `scale` are built on it.

```rust
pub fn scale(score: &Score, by: Factor, within: &Selection, opts: &ScaleOptions)
    -> Result<Scaled, Vec<ScaleError>>;

pub struct ScaleOptions { pub meter: Option<Meter>, pub tempo: bool }
pub struct Scaled { pub score: Score, pub added: u32, pub notes: Vec<String> }
pub fn scaled_meter(m: Meter, by: Factor) -> Option<Meter>;
```

`Selection` is transpose's ([`transpose.md`](transpose.md)). `notes` holds
what to tell the user: bars added, tempos rounded, ties dropped.

## Factors

`Factor` reads a power of two from 1/8 to 8, or one of those times 3/2
(3/16, 3/8, 3/4, 3/2, 3, 6, 12), written as a fraction or a decimal: `1/2`
or `0.5`, `3/2` or `1.5`. Other factors give values that are mostly ties and
tuplets, so they are refused, and the error lists the ones accepted.

## Every part: in place

Without parts, each written value is multiplied where it stands, so the
writer's notation is kept and scaling back gives the same text:

- `C/4.` halved is `C/8.`; a tuplet's values scale inside its bracket.
- A length one value with up to two dots does not write (a dotted note × 3/2
  is 9/16; anything longer than a dotted whole note) is spelled by story
  014's rule at its new onset, as tied values. Inside a tuplet it is tied
  values, longest first.
- A tuplet whose notes all scale to plain values loses its bracket: triplet
  eighths × 3/2 are plain eighths. Tremolo pairs keep theirs.
- Grace notes scale, and are refused where one value does not write them.
- Measured tremolo strokes (`!trem16`, `trem16{…}`) scale with the notes
  where Breve writes the result (eighths to thirty-seconds).
- Markers stay where they are; `R` stays `R`.
- `tempo:`, `chords:` and `dyn:` positions scale, so each item stays with
  its note.

A length shorter than 1/128 is refused, naming the bar, part and note.

### The meter

The meter's length scales with the values, by `scaled_meter`:

| Factor | Rule | Examples |
|---|---|---|
| A power of two | The unit changes; past a whole note, the count | 2/2 × ½ = 2/4, 4/4 × 2 = 4/2, 4/1 × 2 = 8/1 |
| × 3/2, simple meter | Beats become dotted, keeping their number | 2/4 → 6/8, 3/4 → 9/8, 4/4 → 12/8, 2/2 → 6/4 |
| × 3/2, compound meter | The count grows where it can, else the unit halves too | 6/8 → 9/8, 9/8 → 27/16 |
| 3/2 times a power of two | 3/2 first, then the power | 2/2 × ¾ = 6/8 |

`ScaleOptions::meter` sets another meter of the same length (3/4 for 2/4 ×
3/2); one of another length is refused. `len=` scales, so a pickup stays a
pickup. With bars chosen, the printer writes the new meter at the range's
first bar and the old one back after it.

### Tempo

Tempo marks are kept by default, so the music plays at a new speed. With
`ScaleOptions::tempo`, every `tempo=`, reminder and `rit( to=`/`accel( to=` in
the bars scaled is multiplied by the factor, since the language's tempo is
quarter notes per minute: `tempo=60` halved is `tempo=30`. A tempo that is
not a whole number is rounded to the nearest, halves up, and noted.

## Some parts: written again

With parts, the meter and tempo stay (`meter` and `tempo` are refused), and
the parts no longer fit their bars, so they are written again across them:

1. Each range of consecutive bars chosen, within a movement, is scaled on
   its own. If its parts need more room, bars are added after it, as many
   whole bars of its last bar's meter as they need: each in its last bar's
   key and meter, with every voice of that bar resting (`R`). The bars after
   move along and are renumbered; spans and lines run on through them.
2. A note or tie out of the range's last bar into the bar after it, where
   bars are added between, loses its tie or glissando, noted.
3. Each voice chosen is laid out again from the range's start: every onset
   and length × the factor, each note cut at barlines and spelled by story
   014's rule in its bar, tied across. Gaps are rests, and a bar left empty
   is `R`. A tuplet whose notes scale to plain values is written plainly;
   any other is kept whole, and refused if it would now cross a barline.
4. The voice's `dyn:` items go with their notes, into the bar they now fall
   in. A span from a `dyn:` line that ended on a note ends on
   that note's beat, since its note may no longer be the last.
5. Lyrics are fitted to the notes again in each bar written, as quantising
   fits them ([`quantise.md`](quantise.md)).

A voice chosen must be in every bar of the range. A factor of 1 changes
nothing.

## How it is built

Both ways are `Rebuilder`s of `rebuild.rs` (story 110). Some parts use two
hooks it gained for them: `dynamics`, for a voice's `dyn:` line written
whole, and `beat`, which may move a span's beat anchor into another bar.
The pieces of a note are written by quantise's `piece`.
