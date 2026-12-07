//! `breve scale` (story 111), run as the built binary.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("breve-scale-{name}-{}", std::process::id()));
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

const SCORE: &str = "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Vc name=\"Cello\" clef=bass\n\nbar 1 key=C meter=4/4\ntempo: @1 tempo=60\nVn: C5/4. D5/8 E5/2\nVc: C3/1\n\nbar 2\nVn: G5/1\nVc: G2/1\n";

fn bars_of(text: &str) -> String {
    text.split_once("\nbar ")
        .map(|(_, b)| format!("bar {b}"))
        .unwrap_or_default()
}

#[test]
fn a_factor_prints_the_score_scaled() {
    let out = breve(&["scale", "-", "1/2"], SCORE);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        bars_of(&stdout(&out)),
        "bar 1 key=C meter=4/8\ntempo: @1 tempo=60\nVn: C5/8. D5/16 E5/4\nVc: C3/2\n\nbar 2\nVn: G5/2\nVc: G2/2\n"
    );
    let decimal = breve(&["scale", "-", "0.5"], SCORE);
    assert_eq!(stdout(&decimal), stdout(&out));
}

#[test]
fn tempo_and_meter_change_when_asked() {
    let out = breve(
        &["scale", "-", "1.5", "--scale-tempo", "--meter", "6/4"],
        SCORE,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(
        text.contains("bar 1 key=C meter=6/4\ntempo: @1 tempo=90"),
        "{text}"
    );
    let wrong = breve(&["scale", "-", "1.5", "--meter", "4/4"], SCORE);
    assert_eq!(wrong.status.code(), Some(1));
    assert!(
        stderr(&wrong).contains("4/4 is not the length"),
        "{}",
        stderr(&wrong)
    );
}

#[test]
fn some_parts_gain_bars_and_say_so() {
    let out = breve(&["scale", "-", "2", "--parts", "Vn", "--bars", "1"], SCORE);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(stderr(&out), "<stdin>: 1 bar added after bar 1\n");
    assert_eq!(
        bars_of(&stdout(&out)),
        "bar 1 key=C meter=4/4\ntempo: @1 tempo=60\nVn: C5/2. D5/4\nVc: C3/1\n\nbar 2\nVn: E5/1\nVc: R\n\nbar 3\nVn: G5/1\nVc: G2/1\n"
    );
    let json = breve(
        &["scale", "-", "2", "--parts", "Vn", "--bars", "1", "--json"],
        SCORE,
    );
    let value: serde_json::Value = serde_json::from_str(&stdout(&json)).unwrap();
    assert_eq!(value["valid"], true);
    assert_eq!(value["added"], 1);
    assert_eq!(value["notes"][0], "1 bar added after bar 1");
    assert!(value["score"].as_str().unwrap().starts_with("breve 0.4"));
}

#[test]
fn output_goes_to_a_file_and_the_input_is_kept() {
    let dir = scratch("output");
    let input = dir.join("song.breve");
    let result = dir.join("half.breve");
    fs::write(&input, SCORE).unwrap();
    let input = input.to_str().unwrap();
    let out = breve(&["scale", input, "1/2", "-o", result.to_str().unwrap()], "");
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(stdout(&out), "");
    assert_eq!(fs::read_to_string(input).unwrap(), SCORE);
    assert!(fs::read_to_string(&result).unwrap().contains("meter=4/8"));
    let itself = breve(&["scale", input, "1/2", "-o", input], "");
    assert_eq!(itself.status.code(), Some(2));
    assert!(
        stderr(&itself).contains("--in-place"),
        "{}",
        stderr(&itself)
    );
    let again = breve(&["scale", input, "2", "--in-place"], "");
    assert_eq!(again.status.code(), Some(0), "{}", stderr(&again));
    assert!(fs::read_to_string(input).unwrap().contains("meter=4/2"));
}

#[test]
fn a_refused_scaling_names_the_note() {
    let short = SCORE.replace("Vn: G5/1", "Vn: G5/2 A5/4 B5/8 C6/128 r/128 r/64 r/32 r/16");
    let out = breve(&["scale", "-", "1/2"], &short);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("<stdin>: bar 2, Vn: C6/128 scaled by 1/2"),
        "{}",
        stderr(&out)
    );
    let json = breve(&["scale", "-", "1/2", "--json"], &short);
    let value: serde_json::Value = serde_json::from_str(&stdout(&json)).unwrap();
    assert_eq!(value["valid"], false);
    assert_eq!(value["errors"][0]["bar"], 2);
    assert_eq!(value["errors"][0]["part"], "Vn");
}

#[test]
fn usage_errors_exit_2() {
    let code = |args: &[&str]| breve(args, SCORE).status.code();
    assert_eq!(code(&["scale", "-", "5/4"]), Some(2));
    assert_eq!(code(&["scale", "-"]), Some(2));
    assert_eq!(code(&["scale", "-", "2", "--meter", "x"]), Some(2));
    assert_eq!(
        code(&["scale", "-", "2", "--parts", "Vn", "--scale-tempo"]),
        Some(2)
    );
    assert_eq!(code(&["scale", "-", "2", "--in-place"]), Some(2));
    let listed = breve(&["scale", "-", "5/4"], SCORE);
    assert!(stderr(&listed).contains("3/16"), "{}", stderr(&listed));
}
