//! Rendering through Verovio (story 040): every written element is drawn,
//! and each fixture's SVG matches its snapshot.

use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

use breve_render::{Breaks, Options, RenderError, Renderer};

fn renderer() -> &'static Renderer {
    static R: OnceLock<Renderer> = OnceLock::new();
    R.get_or_init(|| Renderer::new().expect("Verovio is in the dev image"))
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every render fixture and spec example, by name.
fn fixtures() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for dir in ["render", "spec"] {
        for entry in fs::read_dir(root().join("tests/fixtures").join(dir)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "breve") {
                let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
                out.push((stem, fs::read_to_string(&path).unwrap()));
            }
        }
    }
    out.sort();
    out
}

/// `(element, id)` for every element the MEI writer gave an ID.
fn written_ids(mei: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for part in mei.split('<').skip(1) {
        let name: String = part
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        if let Some(rest) = part.split(" xml:id=\"").nth(1) {
            let id: String = rest.chars().take_while(|c| *c != '"').collect();
            out.push((name, id));
        }
    }
    out
}

/// The class of the SVG element with this ID.
fn class_of<'a>(svg: &'a str, id: &str) -> Option<&'a str> {
    let at = svg.find(&format!(" id=\"{id}\""))?;
    let tag = &svg[at..svg[at..].find('>').map_or(svg.len(), |e| at + e)];
    let class = tag.split(" class=\"").nth(1)?;
    class.split('"').next()
}

/// Elements that define how the score is drawn, and are not drawn themselves.
/// Drawn as copies with Verovio's own IDs, or not at all: `labelAbbr` on
/// each later system.
const DEFINITIONS: [&str; 5] = ["scoreDef", "staffGrp", "staffDef", "label", "labelAbbr"];

#[test]
fn every_written_element_is_drawn() {
    let mut missing = Vec::new();
    for (name, text) in fixtures() {
        let mei = breve::mei::write(&breve::parse(&text).unwrap());
        let pages = renderer().mei(&mei, &Options::default()).unwrap();
        let svg = pages.concat();
        for (element, id) in written_ids(&mei) {
            if DEFINITIONS.contains(&element.as_str()) {
                continue;
            }
            match class_of(&svg, &id) {
                Some(class) if class.split(' ').any(|c| c == element) => {}
                other => missing.push(format!(
                    "{name}: <{element} xml:id=\"{id}\"> drawn as {other:?}"
                )),
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

/// `BREVE_BLESS=1` rewrites the snapshots for review.
#[test]
fn every_fixture_matches_its_snapshot() {
    let bless = std::env::var("BREVE_BLESS").is_ok_and(|v| v == "1");
    let dir = root().join("tests/fixtures/svg");
    let mut wrong = Vec::new();
    for (name, text) in fixtures() {
        let pages = renderer().breve(&text, &Options::default()).unwrap();
        for (i, svg) in pages.iter().enumerate() {
            let path = dir.join(format!("{name}-{}.svg", i + 1));
            if bless {
                fs::create_dir_all(&dir).unwrap();
                fs::write(&path, svg).unwrap();
            } else if fs::read_to_string(&path).ok().as_deref() != Some(svg.as_str()) {
                wrong.push(path.file_name().unwrap().to_string_lossy().into_owned());
            }
        }
    }
    assert!(wrong.is_empty(), "differ from their snapshots: {wrong:?}");
}

#[test]
fn mei_given_directly_renders() {
    let mei = fs::read_to_string(root().join("tests/fixtures/mei/section-19-1.mei")).unwrap();
    let pages = renderer().mei(&mei, &Options::default()).unwrap();
    assert_eq!(pages.len(), 1);
    assert!(pages[0].starts_with("<svg"), "{}", &pages[0][..80]);
}

#[test]
fn errors_say_what_failed() {
    assert!(matches!(
        renderer().breve("bar 1 key=C meter=4/4\nVn: C5/4D5\n", &Options::default()),
        Err(RenderError::Parse(_))
    ));
    assert!(matches!(
        renderer().mei("<mei><music>not closed", &Options::default()),
        Err(RenderError::Mei(_))
    ));
}

#[test]
fn options_do_not_leak_between_renders() {
    let text = fs::read_to_string(root().join("tests/fixtures/render/accidentals.breve")).unwrap();
    let before = renderer().breve(&text, &Options::default()).unwrap();
    let one = Options {
        breaks: Breaks::None,
        ..Options::default()
    };
    renderer().breve(&text, &one).unwrap();
    let after = renderer().breve(&text, &Options::default()).unwrap();
    assert_eq!(after, before);
    let fresh = Renderer::new().unwrap();
    assert_eq!(fresh.breve(&text, &Options::default()).unwrap(), before);
}

#[test]
fn breaks_lay_out_pages_or_one_system() {
    let line = "Vn: C5/8 D5 E5 F5 G5 A5 B5 C6\nVa: C4/8 D4 E4 F4 G4 A4 B4 C5\nVc: C3/8 D3 E3 F3 G3 A3 B3 C4\n";
    let mut text = format!("bar 1 key=C meter=4/4\n{line}");
    for n in 2..=60 {
        text.push_str(&format!("\nbar {n}\n{line}"));
    }
    let auto = renderer().breve(&text, &Options::default()).unwrap();
    assert!(auto.len() > 1, "{} pages", auto.len());
    let one = Options {
        breaks: Breaks::None,
        ..Options::default()
    };
    assert_eq!(renderer().breve(&text, &one).unwrap().len(), 1);
}

#[test]
fn a_range_renders_as_its_printed_fragment() {
    let text = fs::read_to_string(root().join("tests/fixtures/spec/section-19-1.breve")).unwrap();
    let options = Options::default();
    let pages = renderer().bars(&text, 10..=11, &options).unwrap();
    let fragment = breve_render::fragment(&text, 10..=11).unwrap();
    assert!(fragment.starts_with("bar 10 key=D meter=4/4"));
    assert_eq!(pages, renderer().breve(&fragment, &options).unwrap());
    assert!(
        pages[0].contains("class=\"mNum"),
        "the first bar is numbered"
    );
    assert!(matches!(
        renderer().bars(&text, 50..=60, &options),
        Err(RenderError::Bars(_))
    ));
}

#[test]
fn a_fragment_infers_its_staves() {
    let text =
        fs::read_to_string(root().join("tests/fixtures/render/fragment-in-context.breve")).unwrap();
    let svg = renderer()
        .breve(&text, &Options::default())
        .unwrap()
        .concat();
    assert_eq!(
        svg.matches("class=\"staff\"").count(),
        6,
        "three staves, two bars"
    );
    assert_eq!(svg.matches("class=\"clef\"").count(), 3);
    assert!(svg.contains("class=\"mNum"));
}

#[test]
fn a_part_draws_multi_bar_rests_and_its_name() {
    let text = fs::read_to_string(root().join("tests/fixtures/parts/suite.breve")).unwrap();
    let pages = renderer().part(&text, "Vn", &Options::default()).unwrap();
    let svg = pages.join("\n");
    assert_eq!(
        svg.matches("class=\"multiRest\"").count(),
        2,
        "bars 2–5 and 6–9"
    );
    assert!(svg.contains("Violin"));
    assert!(!svg.contains("Flute") && !svg.contains("Cello"));
    let pdf = renderer()
        .part_pdf(&text, "Vn", &Options::default())
        .unwrap();
    let source = breve_render::pdf_source(&pdf).unwrap();
    assert!(source.contains("instrument Vn") && !source.contains("instrument Fl"));
    assert!(matches!(
        renderer().part(&text, "Ob", &Options::default()),
        Err(RenderError::Part(_))
    ));
}

#[test]
fn an_imported_break_starts_a_system() {
    use breve::layout::{Break, Layout};
    let mut text = String::from("breve 0.2\n\ninstrument Vn name=\"Violin\" clef=treble\n\n");
    for b in 1..=4 {
        let head = if b == 1 { " key=C meter=4/4" } else { "" };
        text.push_str(&format!("bar {b}{head}\nVn: C5/1\n\n"));
    }
    let systems = |pages: Vec<String>| pages.join("").matches("class=\"system\"").count();
    let plain = renderer().breve(&text, &Options::default()).unwrap();
    assert_eq!(systems(plain), 1, "four short bars fit one system");
    let layout = Layout {
        breaks: [(2, Break::System)].into_iter().collect(),
    };
    let laid = renderer()
        .laid_out(&text, &layout, &Options::default())
        .unwrap();
    assert_eq!(systems(laid), 2);
    let paged = Layout {
        breaks: [(2, Break::Page)].into_iter().collect(),
    };
    assert_eq!(
        renderer()
            .laid_out(&text, &paged, &Options::default())
            .unwrap()
            .len(),
        2
    );
}
