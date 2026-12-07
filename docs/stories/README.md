# Breve — stories

Every piece of work in this repository, built and planned, as one story per
deliverable: the Breve language, the library that parses, converts and renders
it, and the command line. The language itself is specified in
[`../../SPEC.md`](../../spec/SPEC.md); stories that change it say so, and the spec is
updated as part of them. Ideas not yet decided on are in
[`../proposals/`](../proposals/README.md).

## How this directory works

| Directory | State |
|---|---|
| `01_on_hold/` | Paused, started or not: set aside for now, with no successor. May be picked up again |
| `02_backlog/` | Not started, and blocked by a dependency that has not shipped |
| `03_ready/` | Not started, and every dependency has shipped |
| `04_in_progress/` | Being worked — one story, or one related group |
| `05_completed/` | Shipped, tested, green |
| `06_abandoned/` | Will not be built — superseded or dropped; kept for the analysis |

The numeric prefixes keep the directories in lifecycle order; a directory exists
only while it holds a story. **The backlog/ready split is mechanical:** a story
is ready when every entry in its `**Depends on:**` line is in `05_completed/`.
Completing a story promotes whatever it unblocked. Stories refer to each other
**by number, not by link** — they move between directories, and the tables below
are the one place tracking where each lives.

Each story has the same shape: a header line with its epic, priority
(`must`, `should`, `could`) and size (`S`, `M`, `L`); its dependencies; the
story itself; context; acceptance criteria as a checklist; and, once built,
an `## As built` section saying what was built. A converter story is done when
its fixtures pass and its output opens correctly in the program it targets, not
when it merely produces a file.

Numbers are allocated in tens per epic, so an epic can grow without
renumbering.

## Open decisions

Two proposals still gate work below. The toolchain (a Rust core), rendering
(Verovio fed MEI) and score settings proposals are accepted.

| Proposal | Gates |
|---|---|
| [MEI parity](../proposals/mei-parity.md) | Whether Breve's features match MEI's, with a coverage matrix: `033`, `095` and epic G. Not `032`: writing MEI to render needs no profile |
| [Proprietary formats](../proposals/proprietary-formats.md) | Whether an epic for Sibelius, Dorico, Finale, Guitar Pro or MuseScore files is cut at all |

## How the repository divides

Two parts, kept apart so that each could stand on its own:

| Part | Where | Depends on |
|---|---|---|
| The language | [`spec/`](../../spec/README.md): the spec, its changelog and licence | Nothing |
| The library, command line, renderer and WebAssembly | `crates/breve`, `crates/breve-cli`, `crates/breve-render`, `crates/breve-wasm` | The language |

The library never depends on anything built on it, and the spec never on the
library. The notation server is a separate product built on the library's
public API; its stories are kept with it.

## Delivery order

Foundations and core (`001`–`004`, `010`–`014`) came first, then MEI and
rendering through Verovio (`032`, `040`) so that each open language decision
was taken from rendered options (`060`–`064`), then MusicXML both ways and the
command line (`020`, `021`, `050`–`052`). The rest are ranked within their
epics below.

## Stories

### Epic A — Foundations

| # | Story | Priority | Size | State | Depends on |
|---|---|---|---|---|---|
| `001` | Toolchain and skeleton | must | M | done | — |
| `002` | A formal grammar | must | M | done | — |
| `003` | A canonical printed form | must | S | done | 002 |
| `004` | Pickup and irregular bars | must | S | done | — |
| `099` | CI caches its builds | should | S | done | — |
| `100` | Releases are cut with one command | should | S | done | 098, 099 |
| `118` | Language versions are released with the library | should | S | done | 100 |
| `102` | The code is Apache-2.0 licensed | should | S | done | 001, 098 |

### Epic B — Core

| # | Story | Priority | Size | State | Depends on |
|---|---|---|---|---|---|
| `010` | The score model | must | L | done | 001, 002 |
| `011` | Breve reads into the model | must | L | done | 002, 010 |
| `012` | Errors name the bar, line and token | must | M | done | 011 |
| `013` | The model prints as Breve | must | L | done | 003, 010 |
| `014` | Durations are spelled from lengths | must | M | done | 010 |
| `106` | Dynamics in brackets, pitches in any case | should | M | done | 012 |

### Epic C — MusicXML

| # | Story | Priority | Size | State | Depends on |
|---|---|---|---|---|---|
| `020` | Breve writes MusicXML | must | L | done | 011 |
| `021` | MusicXML reads as Breve | must | L | done | 013, 014 |
| `022` | Compressed MusicXML | should | S | done | 020, 021 |
| `023` | MusicXML round-trips | should | M | done | 020, 021 |
| `024` | An import says what it dropped | must | M | done | 021 |

### Epic D — Open formats

| # | Story | Priority | Size | State | Depends on |
|---|---|---|---|---|---|
| `030` | Breve writes MIDI | should | M | done | 011 |
| `031` | MIDI reads as Breve | could | L | done | 013, 014 |
| `032` | Breve writes MEI | must | M | done | 011 |
| `033` | MEI reads as Breve | could | L | ready | 013, 067 |
| `034` | Breve writes LilyPond | could | M | ready | 011 |
| `035` | ABC reads and writes | could | M | ready | 013, 011 |
| `095` | MEI round trips | should | M | backlog | 032, 033 |
| `089` | MIDI plays as a performance | could | M | ready | 030 |
| `115` | LilyPond reads as Breve | could | L | done | 013, 014, 067 |

### Epic E — Notation output

| # | Story | Priority | Size | State | Depends on |
|---|---|---|---|---|---|
| `040` | Breve renders as SVG | must | L | done | 032 |
| `041` | A score renders as PDF | must | M | done | 040 |
| `042` | The title block | should | M | done | 040 |
| `043` | A fragment renders in context | should | M | done | 040 |
| `045` | Notes are beamed by the beat | should | M | done | 032 |
| `044` | Parts from a score | could | M | done | 041 |

### Epic F — Command line

| # | Story | Priority | Size | State | Depends on |
|---|---|---|---|---|---|
| `050` | `breve check` | must | S | done | 012 |
| `051` | `breve convert` | must | M | done | 020, 021 |
| `052` | `breve render` | must | S | done | 040 |
| `096` | The command line documents itself | should | S | done | 050, 051, 052 |
| `097` | Bars are edited from the command line | should | M | done | 051, 096 |
| `098` | The command line installs without Docker | should | L | done | 096 |
| `101` | Formats are named, not guessed | should | S | done | 051, 052, 096 |
| `103` | A score is edited in the browser | could | M | done | 050, 052 |
| `104` | The command line runs through Docker Compose | could | S | done | 098, 103 |
| `105` | The drawing follows the markup | could | S | done | 103 |
| `107` | The editor exports PDF | could | S | done | 103, 105 |
| `108` | The drawing shows the bar being edited | could | S | done | 105 |
| `109` | A score is transposed from the command line | should | M | done | 063, 097 |
| `110` | Rhythms are quantised from the command line | could | L | done | 109 |
| `111` | Note values are scaled from the command line | could | M | done | 109 |
| `112` | Bars and parts are copied and moved from the command line | should | L | done | 097, 109 |
| `113` | A Breve 0.1 file is upgraded to 0.2 | should | S | done | 106 |
| `114` | Every Breve file is checked by the tests | should | S | done | 113 |

### Epic G — Breve for real scores

| # | Story | Priority | Size | State | Depends on |
|---|---|---|---|---|---|
| `060` | Repeats, endings and barlines | should | M | done | 011 |
| `061` | Clef changes within a staff | should | S | done | 011 |
| `062` | Lyrics | should | M | done | 011 |
| `063` | Transposing instruments | should | M | done | 011 |
| `064` | Instrument grouping | could | S | done | 011 |
| `065` | Markers in the note line | should | M | done | 061 |
| `066` | Slashed grace notes | should | S | done | 011 |
| `067` | Scores have movements | should | L | done | 011, 013 |
| `091` | Tremolos | should | M | done | 011, 030 |
| `116` | Mutopia's pieces are a local library by composer | could | M | ready | 115 |
| `117` | Slurs and hairpins take a side | should | M | done | 011, 021 |
| `119` | Percussion is written on staff places | should | L | done | 011, 030 |
| `120` | Percussion reads as Breve | should | M | done | 119 |

