//! What the MIDI writer plays, before it is a file: each staff's notes with
//! how they are played, for a renderer that needs more than General MIDI
//! can say.

/// How a note is played, as far as a sample library can choose by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Played {
    /// Held, bowed or blown as written: the default.
    Sustain,
    /// Short and detached: `!stacc`, `!stacciss` or `!marc`.
    Short,
    /// Plucked: under `<pizz>`.
    Pizzicato,
    /// Muted: under `<mute=on>`.
    Muted,
}

/// One note as the writer plays it, in ticks of [`Performance::ppq`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PerformedNote {
    pub key: u8,
    pub start: i64,
    pub end: i64,
    pub velocity: u8,
    pub played: Played,
    /// For an ornament's note played lighter than the note it decorates
    /// (a trill's upper note), that note's velocity: a sampler keeps it in
    /// the main note's recording and plays it quieter.
    pub lighter_than: Option<u8>,
}

/// One staff's performance.
#[derive(Clone, Debug, PartialEq)]
pub struct PerformedStaff {
    /// The instrument's index in the score, its short name and its name.
    pub instrument: usize,
    pub short: String,
    pub name: Option<String>,
    /// A percussion staff: its keys are General MIDI percussion sounds,
    /// played on channel 10, and it has no programs.
    pub percussion: bool,
    /// General MIDI programs, 1–128, as they change: `(tick, program)`.
    pub programs: Vec<(i64, u8)>,
    /// The sustain pedal: `(tick, down)`.
    pub pedal: Vec<(i64, bool)>,
    pub notes: Vec<PerformedNote>,
}

/// A score as the MIDI writer plays it.
#[derive(Clone, Debug, PartialEq)]
pub struct Performance {
    pub ppq: i64,
    /// Quarter notes per minute from each tick: `(tick, bpm)`, from tick 0.
    pub tempo: Vec<(i64, f64)>,
    /// The tick the last bar ends at.
    pub end: i64,
    pub staves: Vec<PerformedStaff>,
}

impl Performance {
    /// Seconds from the start to `tick`, through the tempo map.
    pub fn seconds(&self, tick: i64) -> f64 {
        let mut seconds = 0.0;
        let mut at = 0;
        let mut bpm = self.tempo.first().map_or(120.0, |t| t.1);
        for &(t, b) in &self.tempo {
            if t >= tick {
                break;
            }
            seconds += (t - at) as f64 / self.ppq as f64 * 60.0 / bpm;
            at = t;
            bpm = b;
        }
        seconds + (tick - at) as f64 / self.ppq as f64 * 60.0 / bpm
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_follow_the_tempo_map() {
        let p = Performance {
            ppq: 480,
            tempo: vec![(0, 60.0), (960, 120.0)],
            end: 1920,
            staves: Vec::new(),
        };
        assert_eq!(p.seconds(0), 0.0);
        assert_eq!(p.seconds(480), 1.0);
        assert_eq!(p.seconds(960), 2.0);
        assert_eq!(p.seconds(1920), 3.0);
    }
}
