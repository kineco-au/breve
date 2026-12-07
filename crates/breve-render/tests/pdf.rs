//! Scores as PDF (story 041): pages, sizes, embedded fonts, the Breve in the
//! XMP metadata, and the same bytes each time.

use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

use breve_render::{Breaks, Margins, Options, Page, RenderError, Renderer, pdf_source};
use lopdf::{Document, Object};

fn renderer() -> &'static Renderer {
    static R: OnceLock<Renderer> = OnceLock::new();
    R.get_or_init(|| Renderer::new().expect("Verovio is in the dev image"))
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn long_score() -> String {
    let line = "Vn: C5/8 D5 E5 F5 G5 A5 B5 C6\nVa: C4/8 D4 E4 F4 G4 A4 B4 C5\nVc: C3/8 D3 E3 F3 G3 A3 B3 C4\n";
    let mut text = String::from(
        "breve 0.4\ntitle \"Long\"\ncomposer \"A. Composer\"\n\ninstrument Vn name=\"Violin\" clef=treble\ninstrument Va name=\"Viola\" clef=alto\ninstrument Vc name=\"Cello\" clef=bass\n\n",
    );
    text.push_str(&format!("bar 1 key=C meter=4/4\n{line}"));
    for n in 2..=60 {
        text.push_str(&format!("\nbar {n}\n{line}"));
    }
    text
}

fn complete_example() -> String {
    fs::read_to_string(root().join("tests/fixtures/spec/section-19-1.breve")).unwrap()
}

/// Each page's MediaBox width and height, in points.
fn page_sizes(pdf: &[u8]) -> Vec<(f32, f32)> {
    let doc = Document::load_mem(pdf).unwrap();
    doc.get_pages()
        .values()
        .map(|&id| {
            let page = doc.get_dictionary(id).unwrap();
            let b = page.get(b"MediaBox").unwrap().as_array().unwrap();
            let n = |o: &Object| o.as_float().unwrap_or_else(|_| o.as_i64().unwrap() as f32);
            (n(&b[2]) - n(&b[0]), n(&b[3]) - n(&b[1]))
        })
        .collect()
}

#[test]
fn every_page_in_order_at_the_chosen_size() {
    let text = long_score();
    let svgs = renderer().breve(&text, &Options::default()).unwrap();
    let a4 = renderer().pdf(&text, &Options::default()).unwrap();
    let sizes = page_sizes(&a4);
    assert_eq!(sizes.len(), svgs.len());
    assert!(sizes.len() > 1);
    for (w, h) in sizes {
        assert!(
            (w - 595.3).abs() < 0.5 && (h - 841.9).abs() < 0.5,
            "{w} × {h}"
        );
    }
    let letter = Options {
        page: Page::Letter,
        ..Options::default()
    };
    let (w, h) = page_sizes(&renderer().pdf(&text, &letter).unwrap())[0];
    assert!(
        (w - 612.0).abs() < 0.5 && (h - 792.0).abs() < 0.5,
        "{w} × {h}"
    );
    let wide = Options {
        margins: Some(Margins {
            top: 200,
            right: 200,
            bottom: 200,
            left: 200,
        }),
        ..Options::default()
    };
    assert_ne!(
        renderer().breve(&text, &wide).unwrap(),
        svgs,
        "margins change the layout"
    );
}

#[test]
fn the_text_font_is_embedded() {
    let pdf = renderer()
        .pdf(&complete_example(), &Options::default())
        .unwrap();
    let doc = Document::load_mem(&pdf).unwrap();
    let mut descriptors = 0;
    for object in doc.objects.values() {
        let Ok(dict) = object.as_dict() else { continue };
        if dict.get(b"Type").and_then(Object::as_name).ok() == Some(b"FontDescriptor") {
            descriptors += 1;
            let name = dict.get(b"FontName").unwrap().as_name().unwrap();
            assert!(
                ["LiberationSerif", "Leipzig"]
                    .iter()
                    .any(|f| String::from_utf8_lossy(name).contains(f)),
                "{}",
                String::from_utf8_lossy(name)
            );
            assert!(
                dict.has(b"FontFile2") || dict.has(b"FontFile3") || dict.has(b"FontFile"),
                "every font is embedded"
            );
        }
    }
    assert!(descriptors > 0, "the title and tempo text use a font");
}

#[test]
fn the_same_score_gives_the_same_bytes() {
    let text = complete_example();
    assert_eq!(
        renderer().pdf(&text, &Options::default()).unwrap(),
        renderer().pdf(&text, &Options::default()).unwrap()
    );
}

#[test]
fn the_breve_reads_back_from_the_metadata() {
    let text = complete_example();
    let pdf = renderer().pdf(&text, &Options::default()).unwrap();
    let canonical = breve::print(&breve::parse(&text).unwrap()).unwrap();
    assert_eq!(pdf_source(&pdf).as_deref(), Some(canonical.as_str()));
    let raw = String::from_utf8_lossy(&pdf);
    let start = raw
        .find("<breve:source>")
        .expect("the XMP is not compressed");
    let stored = &raw[start..raw[start..].find("</breve:source>").unwrap() + start];
    assert!(!stored.contains("\n\n"), "minified: no blank lines");
    let version = format!(
        "<breve:version>{}</breve:version>",
        breve::language_version()
    );
    assert!(raw.contains(&version));
    let off = Options {
        embed_source: false,
        ..Options::default()
    };
    assert_eq!(pdf_source(&renderer().pdf(&text, &off).unwrap()), None);
}

#[test]
fn awkward_text_reads_back_unchanged() {
    let text = "breve 0.4\ntitle \"Fish & <Chips> \\\"à la\\\" carte\"\n\ninstrument Vn name=\"Violin é\" clef=treble\n\nbar 1 key=C meter=4/4\nVn: \"<dolce> & più\" C5/1\n";
    let pdf = renderer().pdf(text, &Options::default()).unwrap();
    let canonical = breve::print(&breve::parse(text).unwrap()).unwrap();
    assert_eq!(pdf_source(&pdf).as_deref(), Some(canonical.as_str()));
}

#[test]
fn a_range_keeps_its_fragment_and_previews_are_refused() {
    let text = complete_example();
    let fragment = breve_render::fragment(&text, 10..=11).unwrap();
    let pdf = renderer().pdf(&fragment, &Options::default()).unwrap();
    assert_eq!(pdf_source(&pdf).as_deref(), Some(fragment.as_str()));
    let one = Options {
        breaks: Breaks::None,
        ..Options::default()
    };
    assert!(matches!(
        renderer().pdf(&text, &one),
        Err(RenderError::Pdf(_))
    ));
}

/// `BREVE_PDF_OUT=dir` writes a PDF of every render fixture and spec example
/// there, for review (the `pdf-fixtures` script).
#[test]
fn review_pdfs() {
    let Ok(dir) = std::env::var("BREVE_PDF_OUT") else {
        return;
    };
    let dir = root().join(dir);
    fs::create_dir_all(&dir).unwrap();
    for sub in ["render", "spec"] {
        for entry in fs::read_dir(root().join("tests/fixtures").join(sub)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "breve") {
                let text = fs::read_to_string(&path).unwrap();
                if let Ok(pdf) = renderer().pdf(&text, &Options::default()) {
                    let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                    fs::write(dir.join(format!("{name}.pdf")), pdf).unwrap();
                }
            }
        }
    }
    fs::write(
        dir.join("long.pdf"),
        renderer().pdf(&long_score(), &Options::default()).unwrap(),
    )
    .unwrap();
}
