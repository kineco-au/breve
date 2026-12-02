//! SVG pages as one PDF, with the Breve in its XMP metadata (story 041,
//! `docs/rendering.md`).

use std::sync::Arc;

use krilla::geom::Size;
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use krilla::{Document, SerializeSettings};
use krilla_svg::{SurfaceExt, SvgSettings};

use crate::RenderError;

/// Liberation Serif for text, and Leipzig for the music symbols Verovio sets
/// as text (the note in "♩ = 72"), which it embeds only as CSS that usvg
/// does not read.
const FONTS: [&[u8]; 5] = [
    include_bytes!("../fonts/LiberationSerif-Regular.ttf"),
    include_bytes!("../fonts/LiberationSerif-Bold.ttf"),
    include_bytes!("../fonts/LiberationSerif-Italic.ttf"),
    include_bytes!("../fonts/LiberationSerif-BoldItalic.ttf"),
    include_bytes!("../fonts/Leipzig.ttf"),
];
const FAMILY: &str = "Liberation Serif";
const NAMESPACE: &str = "urn:breve:xmp:1.0";

/// What goes into the PDF besides the pages.
pub(crate) struct Info<'a> {
    pub title: Option<&'a str>,
    pub composer: Option<&'a str>,
    /// The minified Breve, if it is to be kept.
    pub source: Option<&'a str>,
}

fn fonts() -> Arc<usvg::fontdb::Database> {
    let mut db = usvg::fontdb::Database::new();
    for font in FONTS {
        db.load_font_data(font.to_vec());
    }
    db.set_serif_family(FAMILY);
    db.set_sans_serif_family(FAMILY);
    Arc::new(db)
}

/// Pages of `width` × `height` tenths of a millimetre, one SVG on each.
pub(crate) fn document(
    pages: &[String],
    width: u32,
    height: u32,
    info: &Info,
) -> Result<Vec<u8>, RenderError> {
    let points = |tenths: u32| tenths as f32 * 72.0 / 254.0;
    let size = Size::from_wh(points(width), points(height))
        .ok_or_else(|| RenderError::Pdf("the page has no size".into()))?;
    let options = usvg::Options {
        fontdb: fonts(),
        font_family: FAMILY.to_owned(),
        ..usvg::Options::default()
    };
    let mut doc = Document::new_with(SerializeSettings {
        xmp_metadata: false,
        ..SerializeSettings::default()
    });
    for svg in pages {
        let tree = usvg::Tree::from_str(&without_titles(svg), &options)
            .map_err(|e| RenderError::Pdf(format!("an SVG page did not read: {e}")))?;
        let mut page = doc.start_page_with(PageSettings::new(size));
        let mut surface = page.surface();
        surface.draw_svg(&tree, size, SvgSettings::default());
        surface.finish();
        page.finish();
    }
    let mut metadata = Metadata::new().producer(format!("Breve {}", breve::language_version()));
    if let Some(t) = info.title {
        metadata = metadata.title(t.to_owned());
    }
    if let Some(c) = info.composer {
        metadata = metadata.authors(vec![c.to_owned()]);
    }
    doc.set_metadata(metadata);
    let bytes = doc
        .finish()
        .map_err(|e| RenderError::Pdf(format!("{e:?}")))?;
    with_xmp(&bytes, &xmp(info))
}

/// The SVG without its `<title>` tooltips. Verovio puts one inside the
/// `tspan` that positions a text, which usvg then places at the page's edge.
fn without_titles(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(start) = rest.find("<title") {
        out.push_str(&rest[..start]);
        match rest[start..].find("</title>") {
            Some(end) => rest = &rest[start + end + "</title>".len()..],
            None => {
                rest = &rest[start..];
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// The XMP packet: Dublin Core title and creator, and the Breve. No
/// indentation and no padding.
fn xmp(info: &Info) -> String {
    let mut out = String::from(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
    );
    out.push_str(&format!(
        "<rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:breve=\"{NAMESPACE}\">"
    ));
    if let Some(t) = info.title {
        out.push_str(&format!(
            "<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:title>",
            escape(t)
        ));
    }
    if let Some(c) = info.composer {
        out.push_str(&format!(
            "<dc:creator><rdf:Seq><rdf:li>{}</rdf:li></rdf:Seq></dc:creator>",
            escape(c)
        ));
    }
    if let Some(source) = info.source {
        out.push_str(&format!(
            "<breve:version>{}</breve:version><breve:source>{}</breve:source>",
            breve::language_version(),
            escape(source)
        ));
    }
    out.push_str("</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"r\"?>");
    out
}

/// The PDF with `xmp` as its catalog's metadata stream, uncompressed.
fn with_xmp(pdf: &[u8], xmp: &str) -> Result<Vec<u8>, RenderError> {
    let fail = |e: lopdf::Error| RenderError::Pdf(e.to_string());
    let mut doc = lopdf::Document::load_mem(pdf).map_err(fail)?;
    let stream = lopdf::Stream::new(
        lopdf::dictionary! { "Type" => "Metadata", "Subtype" => "XML" },
        xmp.as_bytes().to_vec(),
    )
    .with_compression(false);
    let id = doc.add_object(stream);
    doc.catalog_mut().map_err(fail)?.set("Metadata", id);
    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|e| RenderError::Pdf(e.to_string()))?;
    Ok(out)
}

/// The Breve a PDF was rendered from, from its XMP metadata, printed in
/// canonical form; `None` if it holds none.
pub fn pdf_source(pdf: &[u8]) -> Option<String> {
    let doc = lopdf::Document::load_mem(pdf).ok()?;
    let id = doc
        .catalog()
        .ok()?
        .get(b"Metadata")
        .ok()?
        .as_reference()
        .ok()?;
    let stream = doc.get_object(id).ok()?.as_stream().ok()?;
    let content = stream
        .decompressed_content()
        .unwrap_or_else(|_| stream.content.clone());
    let xmp = String::from_utf8(content).ok()?;
    let start = xmp.find("<breve:source>")? + "<breve:source>".len();
    let end = start + xmp[start..].find("</breve:source>")?;
    let text = unescape(&xmp[start..end]);
    let score = breve::parse(&text).ok()?;
    breve::print(&score).ok()
}

/// Canonical Breve without its blank lines, which carry no meaning.
pub(crate) fn minified(text: &str) -> String {
    let mut out: String = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xmp_holds_the_source_escaped_without_padding() {
        let x = xmp(&Info {
            title: Some("A & B"),
            composer: None,
            source: Some("Vn: \"<x>\" & y\n"),
        });
        assert!(x.contains("<breve:source>Vn: \"&lt;x&gt;\" &amp; y\n</breve:source>"));
        assert!(x.contains("A &amp; B"));
        assert!(!x.contains("  "), "no padding or indentation");
        assert_eq!(unescape("&lt;&amp;lt;&gt;"), "<&lt;>");
    }

    #[test]
    fn tooltips_are_dropped_before_drawing() {
        let svg = r#"<text><tspan x="10" text-anchor="middle"><title class="labelAttr">title</title><tspan>Example</tspan></tspan></text>"#;
        assert_eq!(
            without_titles(svg),
            r#"<text><tspan x="10" text-anchor="middle"><tspan>Example</tspan></tspan></text>"#
        );
    }

    #[test]
    fn minified_drops_blank_lines() {
        assert_eq!(
            minified("breve 0.2\n\nbar 1\n\nbar 2\n"),
            "breve 0.2\nbar 1\nbar 2\n"
        );
    }
}
