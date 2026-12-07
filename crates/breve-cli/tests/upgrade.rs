//! `breve upgrade` (story 113), run as the built binary.

use std::fs;
use std::io::Write;
use std::process::{Command, Output, Stdio};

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

const OLD: &str = "breve 0.1\n\ninstrument Vn name=\"Violin\" clef=treble\n\nbar 1 key=C meter=4/4\nVn: mf C5/2 E5\nVn lyrics: la la\n";

#[test]
fn a_0_1_file_prints_in_the_current_version() {
    let out = breve(&["upgrade", "-"], OLD);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        OLD.replace("0.1", breve::language_version())
            .replace(" mf ", " <mf> ")
    );
}

#[test]
fn a_file_is_upgraded_in_place() {
    let dir = std::env::temp_dir().join(format!("breve-upgrade-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("a.breve");
    fs::write(&file, OLD).unwrap();
    let out = breve(&["upgrade", file.to_str().unwrap(), "--in-place"], "");
    assert_eq!(out.status.code(), Some(0));
    assert!(fs::read_to_string(&file).unwrap().contains("Vn: <mf> C5/2"));
    assert_eq!(
        breve(&["check", file.to_str().unwrap()], "").status.code(),
        Some(0)
    );
}

#[test]
fn a_file_that_still_does_not_read_writes_nothing() {
    let out = breve(&["upgrade", "-", "--json"], &OLD.replace("E5", "Q5"));
    assert_eq!(out.status.code(), Some(1));
    let value: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(value["valid"], false);
    assert_eq!(value["errors"][0]["line"], 6);
}
