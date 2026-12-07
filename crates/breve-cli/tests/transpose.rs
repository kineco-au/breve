//! `breve transpose` (story 109), run as the built binary.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("breve-transpose-{name}-{}", std::process::id()));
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

const SCORE: &str = "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Vc name=\"Cello\" clef=bass\n\nbar 1 key=C meter=4/4\nVn: C5/2 E5\nVc: C3/1\n\nbar 2\nVn: G5/1\nVc: G2/1\n";

fn bars_of(text: &str) -> String {
    text.split_once("\nbar ")
        .map(|(_, b)| format!("bar {b}"))
        .unwrap_or_default()
}

#[test]
fn an_interval_prints_the_score_moved() {
    let out = breve(&["transpose", "-", "+M2"], SCORE);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        bars_of(&stdout(&out)),
        "bar 1 key=D meter=4/4\nVn: D5/2 F#5\nVc: D3/1\n\nbar 2\nVn: A5/1\nVc: A2/1\n"
    );
}

#[test]
fn a_falling_interval_is_not_taken_for_an_option() {
    let out = breve(&["transpose", "-", "-M2"], SCORE);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(stdout(&out).contains("bar 1 key=Bb"), "{}", stdout(&out));
}

#[test]
fn to_a_key_goes_the_nearer_way_unless_told() {
    let near = breve(&["transpose", "-", "--to", "Bb"], SCORE);
    assert!(stdout(&near).contains("Vn: Bb4/2 D5"), "{}", stdout(&near));
    let up = breve(&["transpose", "-", "--to", "Bb", "--up"], SCORE);
    assert!(stdout(&up).contains("Vn: Bb5/2 D6"), "{}", stdout(&up));
    let mode = breve(&["transpose", "-", "--to", "Am"], SCORE);
    assert_eq!(mode.status.code(), Some(2));
    assert!(stderr(&mode).contains("major"), "{}", stderr(&mode));
}

#[test]
fn bars_and_parts_choose_what_moves() {
    let out = breve(
        &["transpose", "-", "+P8", "--bars", "2", "--parts", "Vc"],
        SCORE,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        bars_of(&stdout(&out)),
        "bar 1 key=C meter=4/4\nVn: C5/2 E5\nVc: C3/1\n\nbar 2\nVn: G5/1\nVc: G3/1\n"
    );
    let unknown = breve(&["transpose", "-", "+P8", "--parts", "Va"], SCORE);
    assert_eq!(unknown.status.code(), Some(1));
    assert!(stderr(&unknown).contains("Va"), "{}", stderr(&unknown));
}

#[test]
fn output_goes_to_a_file_and_the_input_is_kept() {
    let dir = scratch("output");
    let input = dir.join("song.breve");
    let result = dir.join("up.breve");
    fs::write(&input, SCORE).unwrap();
    let out = breve(
        &[
            "transpose",
            input.to_str().unwrap(),
            "+M2",
            "-o",
            result.to_str().unwrap(),
        ],
        "",
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(stdout(&out), "");
    assert_eq!(fs::read_to_string(&input).unwrap(), SCORE);
    assert!(fs::read_to_string(&result).unwrap().contains("key=D"));
    let input = input.to_str().unwrap();
    let itself = breve(&["transpose", input, "-M2", "-o", input], "");
    assert_eq!(itself.status.code(), Some(2));
    assert!(
        stderr(&itself).contains("--in-place"),
        "{}",
        stderr(&itself)
    );
    assert_eq!(fs::read_to_string(input).unwrap(), SCORE);
    let again = breve(&["transpose", input, "-M2", "--in-place"], "");
    assert_eq!(again.status.code(), Some(0), "{}", stderr(&again));
    assert_eq!(stdout(&again), "");
    assert!(fs::read_to_string(input).unwrap().contains("key=Bb"));
    let stdin = breve(&["transpose", "-", "-M2", "--in-place"], SCORE);
    assert_eq!(stdin.status.code(), Some(2));
}

#[test]
fn a_refused_transposition_names_each_note() {
    let high = SCORE.replace("Vn: G5/1", "Vn: G9/1");
    let out = breve(&["transpose", "-", "+P8"], &high);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stdout(&out), "");
    assert_eq!(
        stderr(&out),
        "<stdin>: bar 2, Vn: G9 moved +P8 leaves the octaves Breve writes (0–9)\n"
    );
    let json = breve(&["transpose", "-", "+P8", "--json"], &high);
    let value: serde_json::Value = serde_json::from_str(&stdout(&json)).unwrap();
    assert_eq!(value["valid"], false);
    assert_eq!(value["errors"][0]["bar"], 2);
    assert_eq!(value["errors"][0]["part"], "Vn");
    assert_eq!(value["errors"][0]["note"], "G9");
}

#[test]
fn usage_errors_exit_2() {
    assert_eq!(
        breve(&["transpose", "-", "M2"], SCORE).status.code(),
        Some(2)
    );
    assert_eq!(breve(&["transpose", "-"], SCORE).status.code(), Some(2));
    assert_eq!(
        breve(&["transpose", "-", "+M2", "--to", "D"], SCORE)
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        breve(&["transpose", "-", "+M2", "--bars", "x"], SCORE)
            .status
            .code(),
        Some(2)
    );
}
