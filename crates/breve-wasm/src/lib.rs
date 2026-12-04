//! WebAssembly bindings for the Breve library.

use breve::edit::{Destination, Passage};
use breve::model::{BarRange, Interval, Score};
use breve::quantise::Grid;
use breve::transpose::Selection;
use wasm_bindgen::prelude::*;

/// The version of the Breve language the library implements.
#[wasm_bindgen(js_name = languageVersion)]
pub fn language_version() -> String {
    breve::language_version().to_owned()
}

/// Breve text moved by an interval (`+M2`, `-P5`), in some bars and parts or
/// all of them, as canonical Breve text.
#[wasm_bindgen]
pub fn transpose(
    text: &str,
    interval: &str,
    bars: Option<String>,
    parts: Vec<String>,
) -> Result<String, JsError> {
    let by: Interval = interval
        .parse()
        .map_err(|_| JsError::new(&format!("{interval:?} is not an interval such as +M2")))?;
    let (score, within) = selected(text, bars, &parts)?;
    let out = breve::transpose::transpose(&score, by, &within).map_err(lines)?;
    breve::print(&out).map_err(|e| JsError::new(&e.to_string()))
}

/// Breve text with its rhythm snapped to a grid (`1/8`, `1/12`), as JSON:
/// `{"score": text, "dropped": [{"bar", "part", "what"}]}`.
#[wasm_bindgen]
pub fn quantise(
    text: &str,
    grid: &str,
    triplets: bool,
    bars: Option<String>,
    parts: Vec<String>,
) -> Result<String, JsError> {
    let grid: Grid = grid.parse().map_err(|e: String| JsError::new(&e))?;
    let (score, within) = selected(text, bars, &parts)?;
    let out = breve::quantise::quantise(&score, grid, triplets, &within).map_err(lines)?;
    let text = breve::print(&out.score).map_err(|e| JsError::new(&e.to_string()))?;
    let dropped: Vec<serde_json::Value> = out
        .dropped
        .iter()
        .map(|d| serde_json::json!({"bar": d.bar, "part": d.part, "what": d.what}))
        .collect();
    Ok(serde_json::json!({"score": text, "dropped": dropped}).to_string())
}

/// Breve text with its note values multiplied by a factor (`1/2`, `1.5`),
/// as JSON: `{"score": text, "added": bars, "notes": [text]}`. `meter`
/// chooses the new meter; `scale_tempo` multiplies `tempo=` too.
#[wasm_bindgen]
pub fn scale(
    text: &str,
    factor: &str,
    bars: Option<String>,
    parts: Vec<String>,
    meter: Option<String>,
    scale_tempo: bool,
) -> Result<String, JsError> {
    let by: breve::scale::Factor = factor.parse().map_err(|e: String| JsError::new(&e))?;
    let meter = meter
        .map(|m| {
            m.parse::<breve::model::Meter>()
                .map_err(|_| JsError::new(&format!("{m:?} is not a meter such as 6/8")))
        })
        .transpose()?;
    let (score, within) = selected(text, bars, &parts)?;
    let opts = breve::scale::ScaleOptions {
        meter,
        tempo: scale_tempo,
    };
    let out = breve::scale::scale(&score, by, &within, &opts).map_err(lines)?;
    let text = breve::print(&out.score).map_err(|e| JsError::new(&e.to_string()))?;
    Ok(serde_json::json!({"score": text, "added": out.added, "notes": out.notes}).to_string())
}

/// Breve text with a range of bars, or some parts' bars, copied after a
/// bar (`after`: `12`, `0`, `2:0`) or over the bars from one (`at`), to
/// `to` (or the same parts), transposed by `transpose` (`+M2`), from
/// `from`'s text or the score's own, as canonical Breve text.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn copy(
    text: &str,
    bars: &str,
    after: Option<String>,
    at: Option<String>,
    parts: Vec<String>,
    to: Vec<String>,
    transpose: Option<String>,
    from: Option<String>,
) -> Result<String, JsError> {
    let score = breve::parse(text).map_err(lines)?;
    let other = from.map(|f| breve::parse(&f).map_err(lines)).transpose()?;
    let (what, dest) = passage(bars, after, at, parts, to, transpose)?;
    let out = breve::edit::copy(&score, other.as_ref(), &what, &dest).map_err(lines)?;
    breve::print(&out.score).map_err(|e| JsError::new(&e.to_string()))
}

/// As [`copy`] within the score, the range then removed: its bars deleted,
/// or its parts' bars left resting.
#[wasm_bindgen(js_name = moveBars)]
pub fn move_bars(
    text: &str,
    bars: &str,
    after: Option<String>,
    at: Option<String>,
    parts: Vec<String>,
    to: Vec<String>,
    transpose: Option<String>,
) -> Result<String, JsError> {
    let score = breve::parse(text).map_err(lines)?;
    let (what, dest) = passage(bars, after, at, parts, to, transpose)?;
    let out = breve::edit::move_bars(&score, &what, &dest).map_err(lines)?;
    breve::print(&out.score).map_err(|e| JsError::new(&e.to_string()))
}

fn passage(
    bars: &str,
    after: Option<String>,
    at: Option<String>,
    parts: Vec<String>,
    to: Vec<String>,
    transpose: Option<String>,
) -> Result<(Passage, Destination), JsError> {
    let bars: BarRange = bars.parse().map_err(|_| {
        JsError::new(&format!(
            "{bars:?} is not a range such as 9-12, or 2:9-12 in movement 2"
        ))
    })?;
    let bar = |text: &str| -> Result<(u32, u32), JsError> {
        let (m, b) = text.split_once(':').unwrap_or(("1", text));
        m.trim()
            .parse()
            .ok()
            .zip(b.trim().parse().ok())
            .ok_or_else(|| JsError::new(&format!("{text:?} is not a bar such as 12 or 2:12")))
    };
    let dest = match (after, at) {
        (Some(a), None) => {
            let (movement, after) = bar(&a)?;
            Destination::After { movement, after }
        }
        (None, Some(a)) => {
            let (movement, bar) = bar(&a)?;
            Destination::At { movement, bar }
        }
        _ => return Err(JsError::new("give after or at, not both")),
    };
    let transpose = transpose
        .map(|i| {
            i.parse::<Interval>()
                .map_err(|_| JsError::new(&format!("{i:?} is not an interval such as +M2")))
        })
        .transpose()?;
    Ok((
        Passage {
            bars,
            parts,
            to,
            transpose,
        },
        dest,
    ))
}

fn selected(
    text: &str,
    bars: Option<String>,
    parts: &[String],
) -> Result<(Score, Selection), JsError> {
    let score = breve::parse(text).map_err(lines)?;
    let bars = bars
        .map(|b| {
            b.parse::<BarRange>().map_err(|_| {
                JsError::new(&format!(
                    "{b:?} is not a range such as 9-12, or 2:9-12 in movement 2"
                ))
            })
        })
        .transpose()?;
    let labels: Vec<&str> = parts.iter().map(String::as_str).collect();
    let parts = breve::edit::parts(&score, &labels).map_err(lines)?;
    Ok((score, Selection { bars, parts }))
}

fn lines<E: std::fmt::Display>(errors: Vec<E>) -> JsError {
    let messages: Vec<String> = errors.iter().map(ToString::to_string).collect();
    JsError::new(&messages.join("\n"))
}
