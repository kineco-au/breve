# Transposing

`breve::transpose` moves a score, or some of its bars and parts, by an
interval (story 109). The command line's `breve transpose` is built on it, and
the MEI and MusicXML writers use its walk to draw transposing instruments at
written pitch.

```rust
pub fn transpose(score: &Score, by: Interval, within: &Selection)
    -> Result<Score, Vec<TransposeError>>;

pub struct Selection { pub bars: Option<BarRange>, pub parts: Vec<edit::Part> }
```

`Selection::all()` is the whole score: no `bars` is every bar, and no `parts`
every staff. Parts are read with `edit::parts` (`Vn`, `Pf.R v2`).

## What moves

For each bar selected, the bar's key gives the letter steps and semitones its
notes move by (`Key::transposed`). Those are the interval's, unless the key
moves past seven sharps or flats and is written as the key with fewer, when the
letters follow the key: C♯ major up a major second is E♭, and its E♯ is G.

| | Every staff selected | Some parts |
|---|---|---|
| Notes, chords and grace notes of the parts | move | move |
| The bar's key | moves | stays |
| The `chords:` line, root and bass | moves | stays |
| `sounds=`, clefs, lengths, markings, text | stay | stay |

Breve is at concert pitch, so `sounds=` is not touched: a clarinet part moves
with the rest. The printer writes `key=` wherever a bar's key differs from the
one before, so a range of bars gets a key change at its start and the old key
back after it.

## Spelling

- A note moves on the interval's letter: C up an augmented unison is C♯, up a
  minor second D♭.
- Where that needs more than a double sharp or flat, it takes the letter next
  to it: B𝄪 up an augmented second is D𝄪.
- A forced natural (`Gn4`) stays forced when the note it moves to is natural.
- A chord symbol's root and bass take only one sharp or flat, so where the
  interval would give two they take the letter next to it: B♯ up a major
  second is D.
- A note tied from a note that moved is spelled as that note is, where the
  two bars' keys moved their letters differently.

## Refused

Every note that would leave octaves 0–9 is a `TransposeError` with its bar,
part and pitch, and nothing is returned. The result is validated as a read
is: a tie from a bar transposed into one that is not joins notes of different
pitch and is refused, naming the bar.

## To a key

`Key::interval_to(to, up)` gives the interval from one key's tonic to
another's: up for `Some(true)`, down for `Some(false)`, otherwise the nearer
way, and up for a tritone. The keys must both be major or both minor.
`breve transpose --to` measures from the key of the first bar transposed.

## For the writers

`transpose::written(score, shift)`, crate-private, moves each staff in
`shift` by its instrument's written interval with the same walk, keeping any
pitch it cannot move rather than refusing, and without re-spelling tied
notes: the MusicXML writer and reader carry ties across enharmonic keys
themselves. Keys and chord symbols are left to the writer, which writes each
staff's key itself.
