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

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_breve-render"))
        .args(args)
        .current_dir(root())
        .output()
        .unwrap()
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
        assert!(String::from_utf8_lossy(&out.stderr).starts_with("breve-render: "));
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
