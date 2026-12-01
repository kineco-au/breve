//! `breve-render IN OUT` (story 052), run as the built binary.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("breve-render-cli-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn raw(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_breve-render"))
        .args(args)
        .current_dir(root())
        .output()
        .unwrap()
}

/// Runs it with `--from` and `--to` for IN's and OUT's names, as the tests'
/// files are named for their formats. The command itself never looks at a
/// name; `formats_are_named_not_guessed` tests that.
fn run(args: &[&str]) -> Output {
    let ext = |p: &str| p.rsplit('.').next().unwrap_or("").to_owned();
    let from = match ext(args[0]).as_str() {
        "breve" => Some("breve"),
        "musicxml" | "xml" => Some("musicxml"),
        "mxl" => Some("mxl"),
        "mid" | "midi" => Some("midi"),
        _ => None,
    };
    let to = match ext(args[1]).as_str() {
        "svg" => Some("svg"),
        "pdf" => Some("pdf"),
        _ => None,
    };
    let mut all: Vec<&str> = args.to_vec();
    if let Some(f) = from {
        all.extend(["--from", f]);
    }
    if let Some(t) = to {
        all.extend(["--to", t]);
    }
    raw(&all)
}

fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

#[test]
fn one_page_or_numbered_pages_of_svg() {
    let dir = scratch("svg");
    let one = dir.join("example.svg");
    let out = run(&["tests/fixtures/spec/section-19-1.breve", path(&one)]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(fs::read_to_string(&one).unwrap().starts_with("<svg"));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), path(&one));
    let many = dir.join("long.svg");
    let out = run(&["tests/fixtures/render/title-block.breve", path(&many)]);
    assert_eq!(out.status.code(), Some(0));
    let listed: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_owned)
        .collect();
    assert!(listed.len() > 1);
    for (n, name) in listed.iter().enumerate() {
        assert_eq!(name, &format!("{}-{}.svg", path(&dir.join("long")), n + 1));
        assert!(PathBuf::from(name).is_file());
    }
    assert!(!many.exists());
}

#[test]
fn a_pdf_keeps_its_breve_and_a_range_renders_alone() {
    let dir = scratch("pdf");
    let pdf = dir.join("example.pdf");
    let out = run(&[
        "tests/fixtures/spec/section-19-1.breve",
        path(&pdf),
        "--page",
        "letter",
    ]);
    assert_eq!(out.status.code(), Some(0));
    let text = fs::read_to_string(root().join("tests/fixtures/spec/section-19-1.breve")).unwrap();
    let canonical = breve::print(&breve::parse(&text).unwrap()).unwrap();
    assert_eq!(
        breve_render::pdf_source(&fs::read(&pdf).unwrap()),
        Some(canonical)
    );
    let bare = dir.join("bare.pdf");
    run(&[
        "tests/fixtures/spec/section-19-1.breve",
        path(&bare),
        "--no-source",
    ]);
    assert_eq!(breve_render::pdf_source(&fs::read(&bare).unwrap()), None);
    let range = dir.join("range.svg");
    let out = run(&[
        "tests/fixtures/spec/section-19-1.breve",
        path(&range),
        "--bars",
        "10-11",
        "--one-system",
    ]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        fs::read_to_string(&range)
            .unwrap()
            .matches("class=\"measure\"")
            .count(),
        2
    );
}

#[test]
fn musicxml_and_midi_render_with_their_reports() {
    let dir = scratch("formats");
    let xml = dir.join("xml.svg");
    let out = run(&[
        "tests/fixtures/musicxml/written/section-19-1.musicxml",
        path(&xml),
    ]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mid = dir.join("mid.pdf");
    let out = run(&["tests/fixtures/midi/read/bach-bwv691.mid", path(&mid)]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(fs::read(&mid).unwrap().starts_with(b"%PDF"));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("bach-bwv691.mid: ")
            && String::from_utf8_lossy(&out.stderr).contains("× text")
    );
}

#[test]
fn mistakes_exit_with_their_codes() {
    let dir = scratch("errors");
    let bad = dir.join("bad.breve");
    fs::write(&bad, "bar 1 key=C meter=4/4\nVn: C5/1!staccato\n").unwrap();
    let cases: [(Vec<String>, i32); 5] = [
        (vec![path(&bad).into(), path(&dir.join("x.svg")).into()], 1),
        (
            vec![
                "tests/fixtures/spec/section-19-1.breve".into(),
                path(&dir.join("x.png")).into(),
            ],
            2,
        ),
        (
            vec![
                "tests/fixtures/spec/section-19-1.breve".into(),
                path(&dir.join("x.pdf")).into(),
                "--one-system".into(),
            ],
            2,
        ),
        (
            vec!["nowhere.breve".into(), path(&dir.join("x.svg")).into()],
            2,
        ),
        (
            vec![
                "tests/fixtures/spec/section-19-1.breve".into(),
                path(&dir.join("x.svg")).into(),
                "--bars".into(),
                "50-60".into(),
            ],
            1,
        ),
    ];
    for (args, code) in cases {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = run(&args);
        assert_eq!(
            out.status.code(),
            Some(code),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        // Its own errors, or clap's for a missing or unknown flag.
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(
            said.starts_with("breve-render: ") || said.starts_with("error: "),
            "{said}"
        );
    }
}

#[test]
fn bars_of_a_later_movement() {
    let dir = scratch("movement");
    let svg = dir.join("andante.svg");
    let out = run(&[
        "tests/fixtures/render/movements.breve",
        path(&svg),
        "--bars",
        "2:1-2",
        "--one-system",
    ]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let drawn = fs::read_to_string(&svg).unwrap();
    assert_eq!(drawn.matches("class=\"measure\"").count(), 2);
    assert!(drawn.contains("Andante"));
}

#[test]
fn a_part_renders_alone() {
    let dir = scratch("part");
    let svg = dir.join("violin.svg");
    let out = run(&[
        "tests/fixtures/parts/suite.breve",
        path(&svg),
        "--part",
        "Vn",
    ]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(fs::read_to_string(&svg).unwrap().contains("multiRest"));
    let out = run(&[
        "tests/fixtures/parts/suite.breve",
        path(&svg),
        "--part",
        "Ob",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("no instrument Ob; the score has Fl, Vn, Vc")
    );
    let out = run(&[
        "tests/fixtures/parts/suite.breve",
        path(&svg),
        "--part",
        "Vn",
        "--bars",
        "1-2",
    ]);
    assert_eq!(out.status.code(), Some(2), "--part and --bars do not mix");
}

/// Story 101: the flags choose the formats, whatever the files are called.
#[test]
fn formats_are_named_not_guessed() {
    let dir = scratch("named");
    let out_file = dir.join("score.out");
    let out = raw(&[
        "tests/fixtures/spec/section-19-1.breve",
        path(&out_file),
        "--from",
        "breve",
        "--to",
        "pdf",
    ]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(fs::read(&out_file).unwrap().starts_with(b"%PDF"));
    let copy = dir.join("score.txt");
    fs::copy(root().join("tests/fixtures/spec/section-19-1.breve"), &copy).unwrap();
    let svg = dir.join("named.svg");
    let out = raw(&[path(&copy), path(&svg), "--from", "breve", "--to", "svg"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let missing = raw(&[
        "tests/fixtures/spec/section-19-1.breve",
        path(&svg),
        "--from",
        "breve",
    ]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("--to <TO>"));
    let stdout_svg = raw(&[
        "tests/fixtures/spec/section-19-1.breve",
        "-",
        "--from",
        "breve",
        "--to",
        "svg",
    ]);
    assert_eq!(stdout_svg.status.code(), Some(2));
}
