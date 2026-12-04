//! `breve convert` (story 051), run as the built binary.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("breve-convert-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn breve(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_breve"))
        .args(args)
        .current_dir(root())
        .output()
        .unwrap()
}

fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

const SPEC: &str = "tests/fixtures/spec/section-19-1.breve";

/// Whether a written file is what its format should be.
fn sound(file: &Path, format: &str) -> Result<(), String> {
    let bytes = fs::read(file).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    match format {
        "breve" => breve::parse(&text)
            .map(|_| ())
            .map_err(|e| format!("{e:?}")),
        "midi" => bytes
            .starts_with(b"MThd")
            .then_some(())
            .ok_or_else(|| "not MIDI".to_owned()),
        "mxl" => breve::import::read(&bytes, breve::import::Format::Mxl)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        "mei" => text
            .contains("<mei ")
            .then_some(())
            .ok_or_else(|| "not MEI".to_owned()),
        _ => {
            let check = Command::new("xmllint")
                .args(["--noout", "--nonet", "--schema"])
                .arg(root().join("tests/schemas/musicxml-4.0/musicxml.xsd"))
                .arg(file)
                .output()
                .unwrap();
            check
                .status
                .success()
                .then_some(())
                .ok_or_else(|| stderr(&check))
        }
    }
}

fn ext(format: &str) -> &str {
    match format {
        "midi" => "mid",
        other => other,
    }
}

#[test]
fn every_pair_converts() {
    let dir = scratch("pairs");
    for from in ["breve", "musicxml", "mxl", "midi"] {
        let source = dir.join(format!("source.{}", ext(from)));
        let out = breve(&[
            "convert",
            SPEC,
            path(&source),
            "--from",
            "breve",
            "--to",
            from,
        ]);
        assert_eq!(out.status.code(), Some(0), "{from}: {}", stderr(&out));
        for to in ["breve", "musicxml", "mxl", "midi", "mei"] {
            let target = dir.join(format!("{from}-to.{}", ext(to)));
            let out = breve(&[
                "convert",
                path(&source),
                path(&target),
                "--from",
                from,
                "--to",
                to,
            ]);
            assert_eq!(
                out.status.code(),
                Some(0),
                "{from} to {to}: {}",
                stderr(&out)
            );
            sound(&target, to).unwrap_or_else(|e| panic!("{from} to {to}: {e}"));
        }
    }
}

#[test]
fn breaks_carry_from_musicxml_to_musicxml_and_mei() {
    let dir = scratch("breaks");
    let xml = dir.join("out.musicxml");
    let input = "tests/fixtures/musicxml/suite/52b-Breaks.xml";
    assert_eq!(
        breve(&[
            "convert",
            input,
            path(&xml),
            "--from",
            "musicxml",
            "--to",
            "musicxml"
        ])
        .status
        .code(),
        Some(0)
    );
    let written = fs::read_to_string(&xml).unwrap();
    assert!(
        written.contains(r#"<print new-system="yes"/>"#)
            && written.contains(r#"<print new-page="yes"/>"#)
    );
    let mei = dir.join("out.mei");
    assert_eq!(
        breve(&[
            "convert",
            input,
            path(&mei),
            "--from",
            "musicxml",
            "--to",
            "mei"
        ])
        .status
        .code(),
        Some(0)
    );
    assert!(fs::read_to_string(&mei).unwrap().contains("<sb "));
}

#[test]
fn flags_and_standard_streams() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_breve"))
        .args(["convert", "-", "-", "--from", "breve", "--to", "mei"])
        .current_dir(root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // A usage error exits before reading its input: the pipe may be closed.
    let _ = child
        .stdin
        .take()
        .unwrap()
        .write_all(&fs::read(root().join(SPEC)).unwrap());
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).contains("<mei "));

    let dir = scratch("flags");
    // File names never choose a format: the flags do.
    let odd = dir.join("score.txt");
    let out = breve(&[
        "convert",
        SPEC,
        path(&odd),
        "--from",
        "breve",
        "--to",
        "musicxml",
    ]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    sound(&odd, "musicxml").unwrap();
    let misnamed = dir.join("score.mid");
    let out = breve(&[
        "convert",
        SPEC,
        path(&misnamed),
        "--from",
        "breve",
        "--to",
        "musicxml",
    ]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    sound(&misnamed, "musicxml").unwrap();
    let back = dir.join("back.breve");
    let out = breve(&[
        "convert",
        path(&odd),
        path(&back),
        "--from",
        "musicxml",
        "--to",
        "breve",
    ]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    sound(&back, "breve").unwrap();
}

#[test]
fn a_range_converts_as_a_fragment() {
    let dir = scratch("bars");
    let out_file = dir.join("bars.breve");
    let out = breve(&[
        "convert",
        SPEC,
        path(&out_file),
        "--from",
        "breve",
        "--to",
        "breve",
        "--bars",
        "10-11",
    ]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let text = fs::read_to_string(&out_file).unwrap();
    assert!(text.starts_with("bar 10 key=D meter=4/4\n"), "{text}");
    assert!(!text.contains("bar 12"), "{text}");
    let xml = dir.join("bars.musicxml");
    assert_eq!(
        breve(&[
            "convert",
            SPEC,
            path(&xml),
            "--from",
            "breve",
            "--to",
            "musicxml",
            "--bars",
            "10"
        ])
        .status
        .code(),
        Some(0)
    );
    sound(&xml, "musicxml").unwrap();
}

#[test]
fn skipped_elements_are_reported_and_strict_refuses() {
    let dir = scratch("strict");
    let input = "tests/fixtures/musicxml/suite/31a-Directions.xml";
    let out_file = dir.join("out.breve");
    let out = breve(&[
        "convert",
        input,
        path(&out_file),
        "--from",
        "musicxml",
        "--to",
        "breve",
    ]);
    assert_eq!(out.status.code(), Some(0));
    let said = stderr(&out);
    assert!(
        said.contains(&format!("{input}: ")) && said.contains(" × "),
        "{said}"
    );
    assert!(!said.contains("skipped "), "only the summary: {said}");
    let out = breve(&[
        "convert",
        input,
        path(&out_file),
        "--from",
        "musicxml",
        "--to",
        "breve",
        "--verbose",
    ]);
    let said = stderr(&out);
    assert!(said.contains(&format!("{input}: skipped ")), "{said}");
    let strict = dir.join("strict.breve");
    let out = breve(&[
        "convert",
        input,
        path(&strict),
        "--from",
        "musicxml",
        "--to",
        "breve",
        "--strict",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).contains("--strict writes nothing"),
        "{}",
        stderr(&out)
    );
    assert!(!strict.exists());
    let layout_only = "tests/fixtures/musicxml/suite/02c-Rests-MultiMeasureRests.xml";
    let out = breve(&[
        "convert",
        layout_only,
        path(&strict),
        "--from",
        "musicxml",
        "--to",
        "breve",
        "--strict",
    ]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "layout alone passes: {}",
        stderr(&out)
    );
    assert!(stderr(&out).contains("layout element"), "{}", stderr(&out));
    let out = breve(&[
        "convert",
        layout_only,
        path(&strict),
        "--from",
        "musicxml",
        "--to",
        "breve",
        "--verbose",
    ]);
    assert!(
        stderr(&out).contains(&format!("{layout_only}: layout multiple-rest × ")),
        "{}",
        stderr(&out)
    );
}

#[test]
fn errors_and_exit_codes() {
    let dir = scratch("errors");
    let cases: [(&[&str], i32, &str); 6] = [
        (
            &["convert", SPEC, "out.mid", "--from", "breve"],
            2,
            "--to <TO>",
        ),
        (
            &["convert", SPEC, "out.mid", "--to", "midi"],
            2,
            "--from <FROM>",
        ),
        (
            &["convert", SPEC, "x.mei", "--from", "breve", "--to", "png"],
            2,
            "possible values: breve, musicxml, mxl, midi, mei",
        ),
        (
            &[
                "convert", "x.mei", "y.breve", "--from", "mei", "--to", "breve",
            ],
            2,
            "possible values: breve, musicxml, mxl, midi",
        ),
        (
            &[
                "convert",
                "missing.breve",
                "y.mei",
                "--from",
                "breve",
                "--to",
                "mei",
            ],
            2,
            "missing.breve",
        ),
        (
            &[
                "convert", SPEC, "y.breve", "--from", "breve", "--to", "breve", "--bars", "ten",
            ],
            2,
            "--bars is a range",
        ),
    ];
    for (args, code, says) in cases {
        let out = breve(args);
        assert_eq!(out.status.code(), Some(code), "{args:?}: {}", stderr(&out));
        assert!(stderr(&out).contains(says), "{args:?}: {}", stderr(&out));
    }
    let bad = dir.join("bad.musicxml");
    fs::write(&bad, "<nothing/>").unwrap();
    let out = breve(&[
        "convert",
        path(&bad),
        path(&dir.join("x.breve")),
        "--from",
        "musicxml",
        "--to",
        "breve",
    ]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
}
