//! `breve check` (story 050) and `breve render` passing through (story 052),
//! run as the built binary.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn breve(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_breve"))
        .args(args)
        .current_dir(root())
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn a_valid_file_passes_silently() {
    let out = breve(&["check", "tests/fixtures/spec/section-19-1.breve"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty() && out.stderr.is_empty());
}

#[test]
fn every_invalid_fixture_reports_its_message() {
    for entry in fs::read_dir(root().join("tests/fixtures/invalid")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "breve") {
            continue;
        }
        let rel = path
            .strip_prefix(root())
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let expect: Vec<String> = fs::read_to_string(&path)
            .unwrap()
            .lines()
            .filter_map(|l| l.strip_prefix("% expect "))
            .map(str::to_owned)
            .collect();
        let out = breve(&["check", &rel]);
        assert_eq!(out.status.code(), Some(1), "{rel}");
        let err = text(&out.stderr);
        for e in &expect {
            assert!(err.contains(&format!("{rel}:{e}")), "{rel}: {err}");
        }
        let n = err.lines().count() - 1;
        assert!(err.ends_with(&format!("{n} error{}\n", if n == 1 { "" } else { "s" })));
    }
}

#[test]
fn json_lists_the_errors() {
    let out = breve(&[
        "check",
        "--json",
        "tests/fixtures/invalid/unknown-clef.breve",
    ]);
    assert_eq!(out.status.code(), Some(1));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["valid"], false);
    let e = &v["errors"][0];
    for key in ["line", "column", "bar", "token", "message"] {
        assert!(e.get(key).is_some(), "{key}");
    }
    assert!(
        e["message"]
            .as_str()
            .unwrap()
            .contains("did you mean \"alto\"")
    );
    let ok = breve(&["check", "--json", "tests/fixtures/spec/section-19-1.breve"]);
    let v: serde_json::Value = serde_json::from_slice(&ok.stdout).unwrap();
    assert_eq!(
        (v["valid"].as_bool(), v["errors"].as_array().unwrap().len()),
        (Some(true), 0)
    );
}

#[test]
fn standard_input_and_missing_files() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_breve"))
        .args(["check", "-"])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A usage error exits before reading its input: the pipe may be closed.
    let _ = child
        .stdin
        .take()
        .unwrap()
        .write_all(b"bar 1 key=C meter=4/4\nVn: C5/1!staccato\n");
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out.stderr).starts_with("<stdin>:2:9: bar 1: unknown mark"));
    let missing = breve(&["check", "nowhere.breve"]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(text(&missing.stderr).starts_with("breve: nowhere.breve:"));
}

#[test]
fn render_passes_through_to_breve_render() {
    let dir = std::env::temp_dir().join(format!("breve-cli-path-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let stand_in = dir.join("breve-render");
    fs::write(&stand_in, "#!/bin/sh\necho \"args: $*\"\nexit 3\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&stand_in, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let run = |path: &str| {
        Command::new(env!("CARGO_BIN_EXE_breve"))
            .args([
                "render", "in.breve", "out.pdf", "--from", "breve", "--to", "pdf", "--bars", "9-12",
            ])
            .env("PATH", path)
            .output()
            .unwrap()
    };
    let out = run(dir.to_str().unwrap());
    assert_eq!(out.status.code(), Some(3), "the exit code passes through");
    assert_eq!(
        text(&out.stdout),
        "args: in.breve out.pdf --from breve --to pdf --bars 9-12\n"
    );
    let none = run("/nonexistent");
    assert_eq!(none.status.code(), Some(2));
    assert!(text(&none.stderr).contains("needs the breve-render binary"));
    fs::remove_dir_all(&dir).unwrap();
}
