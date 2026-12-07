//! `breve bars` and `breve edit` (story 097), run as the built binary.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("breve-edit-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs `breve`, with `input` on standard input.
fn breve(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_breve"))
        .args(args)
        .current_dir(root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A usage error exits before reading its input: the pipe may be closed.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
}

fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

const HEAD: &str = "breve 0.4\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Pf name=\"Piano\" staves=R,L clef=treble,bass\n";

const THREE: &str = "bar 1 key=C meter=4/4\nVn: C5/4 D5 E5 F5\nPf.R: C5/1\nPf.L: C3/1\n\nbar 2\nVn: G5/1\nPf.R v1: D5/1\nPf.R v2: B4/1\nPf.L: D3/1\n\nbar 3\nVn: A5/1\nPf.R: E5/1\nPf.L: E3/1\n";

/// A score file in a scratch folder.
fn score_file(dir: &Path) -> PathBuf {
    let file = dir.join("score.breve");
    fs::write(&file, format!("{HEAD}\n{THREE}")).unwrap();
    file
}

#[test]
fn reading_bars_staves_and_the_header() {
    let dir = scratch("read");
    let file = score_file(&dir);
    let out = breve(&["bars", path(&file), "2"], "");
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "bar 2 key=C meter=4/4\nVn: <clef=treble> G5/1\nPf.R v1: <clef=treble> D5/1\nPf.R v2: B4/1\nPf.L: <clef=bass> D3/1\n"
    );
    let out = breve(&["bars", path(&file), "2-3", "--staves", "Vn"], "");
    assert_eq!(
        stdout(&out),
        "bar 2 key=C meter=4/4\nVn: <clef=treble> G5/1\n\nbar 3\nVn: A5/1\n"
    );
    let out = breve(&["bars", path(&file), "--header"], "");
    assert_eq!(stdout(&out), HEAD);
    let out = breve(&["bars", path(&file), "9"], "");
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    let out = breve(&["bars", path(&file), "2", "--staves", "Vc"], "");
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("the staves are Vn, Pf.R, Pf.L"));
}

#[test]
fn each_edit_writes_the_file() {
    let dir = scratch("each");
    let file = score_file(&dir);
    let f = path(&file);
    let ok = |out: Output| assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    ok(breve(
        &["edit", f, "replace", "1", "--parts", "Vn"],
        "bar 1 key=C meter=4/4\nVn: B4/1\n",
    ));
    ok(breve(
        &["edit", f, "replace", "2", "--parts", "Pf.R v2"],
        "bar 2 key=C meter=4/4\nPf.R v2: A4/1\n",
    ));
    ok(breve(
        &["edit", f, "insert", "--after", "0"],
        "bar 1 key=C meter=4/4\nVn: R\nPf.R: R\nPf.L: R\n",
    ));
    ok(breve(&["edit", f, "delete", "4"], ""));
    let header = dir.join("header.breve");
    fs::write(
        &header,
        HEAD.replace("name=\"Violin\"", "name=\"Violin I\""),
    )
    .unwrap();
    ok(breve(
        &["edit", f, "header", "--content", path(&header)],
        "",
    ));
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        format!(
            "{}\nbar 1 key=C meter=4/4\nVn: R\nPf.R: R\nPf.L: R\n\nbar 2\nVn: B4/1\nPf.R: C5/1\nPf.L: C3/1\n\nbar 3\nVn: G5/1\nPf.R v1: D5/1\nPf.R v2: A4/1\nPf.L: D3/1\n",
            HEAD.replace("name=\"Violin\"", "name=\"Violin I\"")
        )
    );
}

#[test]
fn output_goes_elsewhere_when_asked() {
    let dir = scratch("output");
    let file = score_file(&dir);
    let before = fs::read_to_string(&file).unwrap();
    let out = breve(&["edit", path(&file), "-o", "-", "delete", "3"], "");
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(stdout(&out).ends_with("Pf.L: D3/1\n"));
    let copy = dir.join("copy.breve");
    let out = breve(&["edit", path(&file), "delete", "3", "-o", path(&copy)], "");
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    assert!(!fs::read_to_string(&copy).unwrap().contains("bar 3"));
}

#[test]
fn a_refused_edit_changes_nothing() {
    let dir = scratch("refused");
    let file = score_file(&dir);
    let before = fs::read(&file).unwrap();
    let out = breve(
        &["edit", path(&file), "replace", "2"],
        "bar 2 key=C meter=4/4\nVn: G5/2\nPf.R: D5/1\nPf.L: D3/1\n",
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).starts_with("<stdin>:"), "{}", stderr(&out));
    assert_eq!(fs::read(&file).unwrap(), before);
    let out = breve(
        &["edit", path(&file), "--json", "replace", "2"],
        "bar 2 key=C meter=4/4\nVn: G5/2\nPf.R: D5/1\nPf.L: D3/1\n",
    );
    assert_eq!(out.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(json["valid"], false);
    assert!(!json["errors"].as_array().unwrap().is_empty());
    assert_eq!(fs::read(&file).unwrap(), before);
}

#[test]
fn reading_then_writing_back_changes_nothing() {
    let mut checked = 0;
    for entry in fs::read_dir(root().join("tests/fixtures/canonical")).unwrap() {
        let source = entry.unwrap().path();
        if source.extension().is_none_or(|e| e != "breve") {
            continue;
        }
        let text = fs::read_to_string(&source).unwrap();
        let Ok(score) = breve::parse(&text) else {
            continue;
        };
        if score.header().is_none() || !score.movements().is_empty() {
            continue;
        }
        let dir = scratch(&format!("back-{checked}"));
        let file = dir.join("score.breve");
        fs::write(&file, breve::print(&score).unwrap()).unwrap();
        let before = fs::read(&file).unwrap();
        for bar in score.bars().iter().map(|b| b.number.to_string()) {
            let read = breve(&["bars", path(&file), &bar], "");
            assert_eq!(read.status.code(), Some(0), "{}", stderr(&read));
            let out = breve(&["edit", path(&file), "replace", &bar], &stdout(&read));
            assert_eq!(
                out.status.code(),
                Some(0),
                "{source:?} bar {bar}: {}",
                stderr(&out)
            );
            assert_eq!(fs::read(&file).unwrap(), before, "{source:?} bar {bar}");
        }
        checked += 1;
    }
    assert!(checked > 0);
}

#[test]
fn a_batch_applies_as_one() {
    let dir = scratch("batch");
    let file = score_file(&dir);
    let steps = dir.join("steps.json");
    fs::write(
        &steps,
        r#"[
            {"edit": "delete", "bars": "1"},
            {"edit": "replace", "bars": "3", "parts": ["Vn"], "content": "bar 3 key=C meter=4/4\nVn: B5/1\n"},
            {"edit": "insert", "after": "2", "content": "bar 3 key=C meter=4/4\nVn: F5/1\nPf.R: F5/1\nPf.L: F3/1\n"}
        ]"#,
    )
    .unwrap();
    let out = breve(&["edit", path(&file), "--steps", path(&steps)], "");
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        format!(
            "{HEAD}\nbar 1 key=C meter=4/4\nVn: G5/1\nPf.R v1: D5/1\nPf.R v2: B4/1\nPf.L: D3/1\n\nbar 2\nVn: F5/1\nPf.R: F5/1\nPf.L: F3/1\n\nbar 3\nVn: B5/1\nPf.R: E5/1\nPf.L: E3/1\n"
        )
    );
}

#[test]
fn a_batch_refused_at_its_last_step_changes_nothing() {
    let dir = scratch("batch-refused");
    let file = score_file(&dir);
    let before = fs::read(&file).unwrap();
    let steps = dir.join("steps.json");
    fs::write(
        &steps,
        r#"[
            {"edit": "delete", "bars": "2"},
            {"edit": "delete", "bars": "2-3"}
        ]"#,
    )
    .unwrap();
    let out = breve(
        &["edit", path(&file), "--steps", path(&steps), "--json"],
        "",
    );
    assert_eq!(out.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(json["step"], 2);
    assert!(
        json["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("removed by an earlier step")
    );
    assert_eq!(fs::read(&file).unwrap(), before);
}

#[test]
fn usage_errors() {
    let dir = scratch("usage");
    let file = score_file(&dir);
    let steps = dir.join("bad.json");
    fs::write(&steps, r#"[{"edit": "move", "bars": "1"}]"#).unwrap();
    let cases: [(&[&str], &str); 5] = [
        (&["edit", path(&file)], "give an edit"),
        (&["edit", path(&file), "delete", "ten"], "not a range"),
        (&["edit", path(&file), "--steps", path(&steps)], "step 1"),
        (
            &[
                "edit",
                "tests/fixtures/musicxml/suite/01a-Pitches-Pitches.xml",
                "delete",
                "1",
            ],
            "convert it to Breve first",
        ),
        (
            &["edit", path(&file), "insert", "--after", "x"],
            "not a bar",
        ),
    ];
    for (args, says) in cases {
        let out = breve(args, "");
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", stderr(&out));
        assert!(stderr(&out).contains(says), "{args:?}: {}", stderr(&out));
    }
}

#[test]
fn empty_input_is_refused() {
    for args in [
        &["convert", "-", "x.mid", "--from", "breve", "--to", "midi"][..],
        &["bars", "-", "1"][..],
        &["edit", "-", "delete", "1"][..],
    ] {
        let out = breve(args, "");
        assert_eq!(out.status.code(), Some(1), "{args:?}: {}", stderr(&out));
        assert!(stderr(&out).contains("empty"), "{args:?}: {}", stderr(&out));
    }
    assert!(!root().join("x.mid").exists());
}
