//! `breve quantize` (story 110), run as the built binary.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("breve-quantize-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs `breve`, with `input` on standard input.
fn breve(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_breve"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A usage error exits before reading its input: the pipe may be closed.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

const SCORE: &str = "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Vc name=\"Cello\" clef=bass\n\nbar 1 key=C meter=4/4\nVn: C5/16 D5/8. E5/16 F5/8. G5/2\nVc: C3/1\n\nbar 2\nVn: (C5/8 D5/32 E5 F5/16 G5/2.)\nVc: G2/1\n";

fn bars_of(text: &str) -> String {
    text.split_once("\nbar ")
        .map(|(_, b)| format!("bar {b}"))
        .unwrap_or_default()
}

#[test]
fn a_grid_prints_the_score_snapped() {
    let out = breve(&["quantize", "-", "1/8"], SCORE);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let bars = bars_of(&stdout(&out));
    assert!(!bars.contains("Vn: C5/16"), "{bars}");
    assert!(
        bars.starts_with("bar 1 key=C meter=4/4\nVn: C5/8 D5"),
        "{bars}"
    );
    let alias = breve(&["quantise", "-", "1/8"], SCORE);
    assert_eq!(stdout(&alias), stdout(&out));
}

#[test]
fn what_is_dropped_is_listed() {
    let out = breve(&["quantize", "-", "1/4"], SCORE);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("<stdin>: bar 1, Vn: D5 dropped, on the onset of C5\n"),
        "{}",
        stderr(&out)
    );
    let json = breve(&["quantize", "-", "1/4", "--json"], SCORE);
    let value: serde_json::Value = serde_json::from_str(&stdout(&json)).unwrap();
    assert_eq!(value["valid"], true);
    assert!(value["score"].as_str().unwrap().starts_with("breve 0.4"));
    assert_eq!(value["dropped"][0]["bar"], 1);
    assert_eq!(
        value["dropped"][0]["what"],
        "D5 dropped, on the onset of C5"
    );
    assert_eq!(value["dropped"][0]["part"], "Vn");
}

#[test]
fn bars_and_parts_choose_what_snaps() {
    let out = breve(
        &["quantize", "-", "1/4", "--bars", "1", "--parts", "Vc"],
        SCORE,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(bars_of(&stdout(&out)), bars_of(SCORE));
    let unknown = breve(&["quantize", "-", "1/4", "--parts", "Va"], SCORE);
    assert_eq!(unknown.status.code(), Some(1));
    assert!(stderr(&unknown).contains("Va"), "{}", stderr(&unknown));
}

#[test]
fn output_goes_to_a_file_and_the_input_is_kept() {
    let dir = scratch("output");
    let input = dir.join("song.breve");
    let result = dir.join("even.breve");
    fs::write(&input, SCORE).unwrap();
    let input = input.to_str().unwrap();
    let out = breve(
        &["quantize", input, "1/8", "-o", result.to_str().unwrap()],
        "",
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(stdout(&out), "");
    assert_eq!(fs::read_to_string(input).unwrap(), SCORE);
    assert!(fs::read_to_string(&result).unwrap().contains("Vn: C5/8 D5"));
    let itself = breve(&["quantize", input, "1/8", "-o", input], "");
    assert_eq!(itself.status.code(), Some(2));
    assert!(
        stderr(&itself).contains("--in-place"),
        "{}",
        stderr(&itself)
    );
    let again = breve(&["quantize", input, "1/8", "--in-place"], "");
    assert_eq!(again.status.code(), Some(0), "{}", stderr(&again));
    assert!(fs::read_to_string(input).unwrap().contains("Vn: C5/8 D5"));
}

#[test]
fn a_triplet_grid_in_a_compound_meter_is_refused() {
    let six = "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\n\nbar 1 key=C meter=6/8\nVn: C5/4. D5\n";
    let out = breve(&["quantize", "-", "1/12"], six);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("6/8"), "{}", stderr(&out));
    let json = breve(&["quantize", "-", "1/12", "--json"], six);
    let value: serde_json::Value = serde_json::from_str(&stdout(&json)).unwrap();
    assert_eq!(value["valid"], false);
    assert_eq!(value["errors"][0]["bar"], 1);
}

#[test]
fn usage_errors_exit_2() {
    assert_eq!(
        breve(&["quantize", "-", "1/5"], SCORE).status.code(),
        Some(2)
    );
    assert_eq!(breve(&["quantize", "-"], SCORE).status.code(), Some(2));
    assert_eq!(
        breve(&["quantize", "-", "1/12", "--triplets"], SCORE)
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        breve(&["quantize", "-", "1/8", "--in-place"], SCORE)
            .status
            .code(),
        Some(2)
    );
}
