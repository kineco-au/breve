//! `breve copy` and `breve move` (story 112), run as the built binary.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("breve-copy-{name}-{}", std::process::id()));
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

const SCORE: &str = "breve 0.3\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Vc name=\"Cello\" clef=bass\n\nbar 1 key=C meter=4/4\nVn: C5/2 E5\nVc: C3/1\n\nbar 2\nVn: G5/1\nVc: G2/1\n";

fn bars_of(text: &str) -> String {
    text.split_once("\nbar ")
        .map(|(_, b)| format!("bar {b}"))
        .unwrap_or_default()
}

#[test]
fn bars_are_copied_after_a_bar() {
    let out = breve(&["copy", "-", "1", "--after", "2"], SCORE);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        bars_of(&stdout(&out)),
        "bar 1 key=C meter=4/4\nVn: C5/2 E5\nVc: C3/1\n\nbar 2\nVn: G5/1\nVc: G2/1\n\nbar 3\nVn: C5/2 E5\nVc: C3/1\n"
    );
}

#[test]
fn a_part_is_copied_over_another_transposed() {
    let out = breve(
        &[
            "copy",
            "-",
            "1",
            "--at",
            "2",
            "--parts",
            "Vn",
            "--to",
            "Vc",
            "--transpose",
            "-P8",
        ],
        SCORE,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(
        stdout(&out).ends_with("bar 2\nVn: G5/1\nVc: C4/2 E4\n"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn bars_are_moved() {
    let out = breve(&["move", "-", "2", "--after", "0"], SCORE);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        bars_of(&stdout(&out)),
        "bar 1 key=C meter=4/4\nVn: G5/1\nVc: G2/1\n\nbar 2\nVn: C5/2 E5\nVc: C3/1\n"
    );
}

#[test]
fn a_copy_comes_from_another_file_and_is_written_in_place() {
    let dir = scratch("from");
    let (file, other) = (dir.join("a.breve"), dir.join("b.breve"));
    fs::write(&file, SCORE).unwrap();
    fs::write(&other, SCORE.replace("G5/1", "B5/1")).unwrap();
    let out = breve(
        &[
            "copy",
            file.to_str().unwrap(),
            "2",
            "--at",
            "2",
            "--from",
            other.to_str().unwrap(),
            "--in-place",
        ],
        "",
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(stdout(&out).is_empty());
    assert!(
        fs::read_to_string(&file)
            .unwrap()
            .contains("bar 2\nVn: B5/1\n")
    );
}

#[test]
fn a_refused_copy_writes_nothing() {
    let dir = scratch("refused");
    let file = dir.join("a.breve");
    fs::write(&file, SCORE).unwrap();
    let out = breve(
        &[
            "move",
            file.to_str().unwrap(),
            "1-2",
            "--after",
            "1",
            "--in-place",
        ],
        "",
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("a move cannot overlap the bars it moves"),
        "{}",
        stderr(&out)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), SCORE);
    let json = breve(&["copy", "-", "1", "--at", "9", "--json"], SCORE);
    assert_eq!(json.status.code(), Some(1));
    let value: serde_json::Value = serde_json::from_str(&stdout(&json)).unwrap();
    assert_eq!(value["valid"], false);
    assert!(
        value["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("no bar numbered 9")
    );
}

#[test]
fn usage_errors() {
    let out = breve(&["copy", "-", "1"], SCORE);
    assert_eq!(out.status.code(), Some(2));
    let out = breve(&["copy", "-", "1", "--after", "1", "--parts", "Vn"], SCORE);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("cannot be inserted"),
        "{}",
        stderr(&out)
    );
    let out = breve(&["copy", "-", "1", "--at", "2", "--transpose", "up"], SCORE);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("not an interval"));
    let out = breve(&["move", "-", "1", "--at", "2", "--from", "x.breve"], SCORE);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn edit_renumbers_bars_printed_for_other_bars() {
    let dir = scratch("edit");
    let file = dir.join("a.breve");
    fs::write(&file, SCORE).unwrap();
    let bars = breve(&["bars", file.to_str().unwrap(), "1"], "");
    let out = breve(
        &[
            "edit",
            file.to_str().unwrap(),
            "-o",
            "-",
            "insert",
            "--after",
            "2",
        ],
        &stdout(&bars),
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(
        stdout(&out).ends_with("bar 3\nVn: C5/2 E5\nVc: C3/1\n"),
        "{}",
        stdout(&out)
    );
}
