//! Breve and MEI rendered as SVG, one string per page, through Verovio
//! (story 040, `docs/rendering.md`).
//!
//! Verovio is LGPL-3.0 and linked dynamically, from `libverovio.so`, so that it
//! can be replaced without rebuilding this crate.

pub mod cli;
mod ffi;
mod pdf;

pub use pdf::pdf_source;

use std::collections::{HashMap, HashSet};
use std::ffi::{CStr, CString, c_void};
use std::fmt;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::json;

pub const DEFAULT_RESOURCES: &str = "/usr/local/share/verovio";

/// Where Verovio's resources are: `VEROVIO_DATA` if set, else
/// `share/verovio` beside the binary's folder when it has one (an installed
/// archive, story 098), else [`DEFAULT_RESOURCES`] (the dev image).
pub fn resources(env: Option<PathBuf>, binary_dir: Option<&Path>) -> PathBuf {
    if let Some(dir) = env {
        return dir;
    }
    if let Some(installed) = binary_dir
        .and_then(Path::parent)
        .map(|prefix| prefix.join("share/verovio"))
        .filter(|dir| dir.is_dir())
    {
        return installed;
    }
    PathBuf::from(DEFAULT_RESOURCES)
}

/// Where systems break.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Breaks {
    /// Systems and pages as they fit.
    Auto,
    /// One system on one page as wide as it needs: for previews and demos.
    None,
    /// Where the score's layout breaks, and nowhere else.
    Encoded,
}

/// A page size; lengths in tenths of a millimetre.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    A4,
    Letter,
    Size { width: u32, height: u32 },
}

impl Page {
    /// Width and height in tenths of a millimetre.
    pub fn size(self) -> (u32, u32) {
        match self {
            Page::A4 => (2100, 2970),
            Page::Letter => (2159, 2794),
            Page::Size { width, height } => (width, height),
        }
    }
}

/// Page margins in tenths of a millimetre.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Margins {
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
    pub left: u32,
}

/// How to draw: page, margins, scale in percent, breaks and pitch.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Options {
    pub page: Page,
    /// `None` keeps Verovio's own.
    pub margins: Option<Margins>,
    pub scale: u32,
    pub breaks: Breaks,
    /// Draw transposing instruments at concert pitch rather than written.
    pub concert: bool,
    /// Keep the Breve in a PDF's XMP metadata.
    pub embed_source: bool,
}

impl Default for Options {
    /// A4 portrait at Verovio's own scale and margins.
    fn default() -> Options {
        Options {
            page: Page::A4,
            margins: None,
            scale: 100,
            breaks: Breaks::Auto,
            concert: false,
            embed_source: true,
        }
    }
}

#[derive(Debug)]
pub enum RenderError {
    /// Verovio's resource directory is missing.
    Resources(PathBuf),
    /// The Breve does not parse.
    Parse(Vec<breve::ParseError>),
    /// Verovio refused the MEI; its log says why.
    Mei(String),
    /// The range of bars could not be printed as a fragment.
    Bars(breve::PrintError),
    /// The PDF could not be made.
    Pdf(String),
    /// No such instrument for a part.
    Part(breve::PartError),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenderError::Resources(p) => {
                write!(f, "Verovio's resources are not at {}", p.display())
            }
            RenderError::Parse(errors) => {
                let shown: Vec<String> = errors.iter().map(ToString::to_string).collect();
                f.write_str(&shown.join("\n"))
            }
            RenderError::Mei(log) => write!(f, "Verovio could not read the MEI: {log}"),
            RenderError::Bars(e) => write!(f, "{e}"),
            RenderError::Pdf(why) => write!(f, "the PDF could not be made: {why}"),
            RenderError::Part(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for RenderError {}

/// One Verovio toolkit. It is not safe to share between threads, so it sits
/// behind a lock; renders run one at a time.
pub struct Renderer {
    toolkit: Mutex<Toolkit>,
}

struct Toolkit(*mut c_void);

// SAFETY: the toolkit is only touched through `Renderer`'s mutex.
unsafe impl Send for Toolkit {}

impl Drop for Toolkit {
    fn drop(&mut self) {
        // SAFETY: the pointer came from the constructor and is dropped once.
        unsafe { ffi::vrvToolkit_destructor(self.0) }
    }
}

impl Renderer {
    /// With Verovio's resources from [`resources`].
    pub fn new() -> Result<Renderer, RenderError> {
        let beside = std::env::current_exe()
            .and_then(|exe| exe.canonicalize())
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf));
        let dir = resources(
            std::env::var_os("VEROVIO_DATA").map(PathBuf::from),
            beside.as_deref(),
        );
        Renderer::with_resources(&dir)
    }

    pub fn with_resources(dir: &Path) -> Result<Renderer, RenderError> {
        if !dir.join("Bravura.xml").is_file() {
            return Err(RenderError::Resources(dir.to_owned()));
        }
        let path = CString::new(dir.to_string_lossy().as_bytes())
            .map_err(|_| RenderError::Resources(dir.to_owned()))?;
        // SAFETY: a valid C string; the toolkit copies the path.
        let tk = unsafe { ffi::vrvToolkit_constructorResourcePath(path.as_ptr()) };
        if tk.is_null() {
            return Err(RenderError::Resources(dir.to_owned()));
        }
        Ok(Renderer {
            toolkit: Mutex::new(Toolkit(tk)),
        })
    }

    /// Breve, through `breve::mei::write`.
    pub fn breve(&self, text: &str, options: &Options) -> Result<Vec<String>, RenderError> {
        let score = breve::parse(text).map_err(RenderError::Parse)?;
        self.svg(&score, false, options)
    }

    /// One instrument's part (story 044), with multi-bar rests and the
    /// instrument's name in the page heads.
    pub fn part(
        &self,
        text: &str,
        instrument: &str,
        options: &Options,
    ) -> Result<Vec<String>, RenderError> {
        self.svg(&part_of(text, instrument)?, true, options)
    }

    /// As [`part`](Self::part), as one PDF that keeps the part's Breve.
    pub fn part_pdf(
        &self,
        text: &str,
        instrument: &str,
        options: &Options,
    ) -> Result<Vec<u8>, RenderError> {
        self.pdf_of(
            &part_of(text, instrument)?,
            true,
            &Default::default(),
            options,
        )
    }

    fn svg(
        &self,
        score: &breve::model::Score,
        part: bool,
        options: &Options,
    ) -> Result<Vec<String>, RenderError> {
        self.svg_laid_out(score, part, &breve::layout::Layout::default(), options)
    }

    /// Breve drawn with an imported layout's breaks: systems and
    /// pages break where it says, unless `options` asks for no breaks.
    pub fn laid_out(
        &self,
        text: &str,
        layout: &breve::layout::Layout,
        options: &Options,
    ) -> Result<Vec<String>, RenderError> {
        let score = breve::parse(text).map_err(RenderError::Parse)?;
        let mut options = *options;
        if options.breaks == Breaks::Auto && !layout.is_empty() {
            options.breaks = Breaks::Encoded;
        }
        self.svg_laid_out(&score, false, layout, &options)
    }

    fn svg_laid_out(
        &self,
        score: &breve::model::Score,
        part: bool,
        layout: &breve::layout::Layout,
        options: &Options,
    ) -> Result<Vec<String>, RenderError> {
        let pitch = if options.concert {
            breve::mei::PitchMode::Concert
        } else {
            breve::mei::PitchMode::Written
        };
        let mei =
            breve::mei::write_laid_out(score, &breve::mei::MeiOptions { pitch, part }, layout);
        self.mei(&mei, options)
    }

    /// The bars numbered in `bars` of a score, drawn on their own with the
    /// clefs, key and meter in force and what crosses their edges left open
    /// (story 043): the range as `breve::print_bars` prints it.
    pub fn bars(
        &self,
        text: &str,
        bars: RangeInclusive<u32>,
        options: &Options,
    ) -> Result<Vec<String>, RenderError> {
        self.breve(&fragment(text, bars)?, options)
    }

    /// As [`bars`](Self::bars), for bars of any movement (`2:9-12`).
    pub fn range(
        &self,
        text: &str,
        range: &breve::model::BarRange,
        options: &Options,
    ) -> Result<Vec<String>, RenderError> {
        self.breve(&fragment_of(text, range)?, options)
    }

    /// Breve as one PDF, the pages in order, with the text font embedded
    /// and, unless `embed_source` is off, the Breve in its XMP metadata.
    pub fn pdf(&self, text: &str, options: &Options) -> Result<Vec<u8>, RenderError> {
        let score = breve::parse(text).map_err(RenderError::Parse)?;
        self.pdf_of(&score, false, &Default::default(), options)
    }

    /// As [`pdf`](Self::pdf), breaking where an imported layout says.
    pub fn pdf_laid_out(
        &self,
        text: &str,
        layout: &breve::layout::Layout,
        options: &Options,
    ) -> Result<Vec<u8>, RenderError> {
        let score = breve::parse(text).map_err(RenderError::Parse)?;
        let mut options = *options;
        if options.breaks == Breaks::Auto && !layout.is_empty() {
            options.breaks = Breaks::Encoded;
        }
        self.pdf_of(&score, false, layout, &options)
    }

    fn pdf_of(
        &self,
        score: &breve::model::Score,
        part: bool,
        layout: &breve::layout::Layout,
        options: &Options,
    ) -> Result<Vec<u8>, RenderError> {
        let canonical = breve::print(score)
            .or_else(|_| breve::print_bars(score, 0..=u32::MAX))
            .map_err(RenderError::Bars)?;
        let header = score.header();
        let source = options.embed_source.then(|| pdf::minified(&canonical));
        let pages = self.svg_laid_out(score, part, layout, &pdf_options(options)?)?;
        let (width, height) = options.page.size();
        pdf::document(
            &pages,
            width,
            height,
            &pdf::Info {
                title: header.and_then(|h| h.title.as_deref()),
                composer: header.and_then(|h| h.composer.as_deref()),
                source: source.as_deref(),
            },
        )
    }

    /// MEI given directly as one PDF; there is no Breve to keep.
    pub fn pdf_from_mei(&self, mei: &str, options: &Options) -> Result<Vec<u8>, RenderError> {
        let pages = self.mei(mei, &pdf_options(options)?)?;
        let (width, height) = options.page.size();
        pdf::document(
            &pages,
            width,
            height,
            &pdf::Info {
                title: None,
                composer: None,
                source: None,
            },
        )
    }

    /// MEI given directly: one SVG per page.
    pub fn mei(&self, mei: &str, options: &Options) -> Result<Vec<String>, RenderError> {
        let tk = self.toolkit.lock().unwrap_or_else(|e| e.into_inner());
        let settings = CString::new(settings(options).to_string()).expect("JSON has no NUL");
        let data = CString::new(mei).map_err(|_| RenderError::Mei("the MEI holds a NUL".into()))?;
        // SAFETY: valid C strings; the toolkit is held exclusively by the lock.
        // Options persist between renders, so they are reset first.
        unsafe {
            ffi::vrvToolkit_resetOptions(tk.0);
            ffi::vrvToolkit_setOptions(tk.0, settings.as_ptr());
            ffi::vrvToolkit_resetXmlIdSeed(tk.0, 1);
            if !ffi::vrvToolkit_loadData(tk.0, data.as_ptr()) {
                return Err(RenderError::Mei(owned(ffi::vrvToolkit_getLog(tk.0))));
            }
            let pages = ffi::vrvToolkit_getPageCount(tk.0);
            if pages < 1 {
                return Err(RenderError::Mei(owned(ffi::vrvToolkit_getLog(tk.0))));
            }
            let ours = xml_ids(mei);
            Ok((1..=pages)
                .map(|page| {
                    stable_ids(
                        &owned(ffi::vrvToolkit_renderToSVG(tk.0, page, false)),
                        &ours,
                    )
                })
                .collect())
        }
    }
}

/// A PDF is for printing, so it is laid out on pages.
fn pdf_options(options: &Options) -> Result<Options, RenderError> {
    if options.breaks == Breaks::None {
        return Err(RenderError::Pdf(
            "a PDF is laid out on pages; breaks none is for previews".into(),
        ));
    }
    Ok(*options)
}

/// A range of a score's first movement as a fragment, in Breve.
fn part_of(text: &str, instrument: &str) -> Result<breve::model::Score, RenderError> {
    let score = breve::parse(text).map_err(RenderError::Parse)?;
    breve::part(&score, instrument).map_err(RenderError::Part)
}

pub fn fragment(text: &str, bars: RangeInclusive<u32>) -> Result<String, RenderError> {
    let score = breve::parse(text).map_err(RenderError::Parse)?;
    breve::print_bars(&score, bars).map_err(RenderError::Bars)
}

/// A range of bars of any movement as a fragment, in Breve.
pub fn fragment_of(text: &str, range: &breve::model::BarRange) -> Result<String, RenderError> {
    let score = breve::parse(text).map_err(RenderError::Parse)?;
    breve::print_range(&score, range.movement, range.bars.clone()).map_err(RenderError::Bars)
}

/// Copies a string Verovio owns; empty for null.
///
/// SAFETY: `ptr` is null or a NUL-terminated string valid until the next call
/// on the toolkit.
unsafe fn owned(ptr: *const std::ffi::c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    // SAFETY: as the function's contract says.
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

/// Every `xml:id` in a document.
fn xml_ids(mei: &str) -> HashSet<String> {
    mei.split(" xml:id=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_owned)
        .collect()
}

/// Renames the IDs Verovio makes up to `v1`, `v2`, … in order of first
/// appearance, wherever they occur, keeping the IDs the MEI gave.
///
/// Verovio draws IDs for layout objects (systems, stems, glyph definitions)
/// from a counter that carries over from one render to the next, and no seed
/// option resets it reliably; without this, the same input would render
/// differently depending on what was rendered before.
fn stable_ids(svg: &str, ours: &HashSet<String>) -> String {
    let mut names: HashMap<&str, String> = HashMap::new();
    for rest in svg.split(" id=\"").skip(1) {
        let id = rest.split('"').next().unwrap_or_default();
        if ours.contains(id) {
            continue;
        }
        // A glyph's ID is its SMuFL code and the made-up part: `E050-q8x`.
        let id = id.rsplit('-').next().unwrap_or(id);
        if !names.contains_key(id) {
            let n = names.len() + 1;
            names.insert(id, format!("v{n}"));
        }
    }
    let mut out = String::with_capacity(svg.len());
    let mut token = String::new();
    let flush = |token: &mut String, out: &mut String| {
        match names.get(token.as_str()) {
            Some(name) => out.push_str(name),
            None => out.push_str(token),
        }
        token.clear();
    };
    for c in svg.chars() {
        if c.is_ascii_alphanumeric() {
            token.push(c);
        } else {
            flush(&mut token, &mut out);
            out.push(c);
        }
    }
    flush(&mut token, &mut out);
    out
}

/// Space below the title block, in half staff spaces; Verovio's 8 crowds the
/// first system.
const HEADER_GAP: f64 = 16.0;

/// Verovio's options for `options`. The ID seed is reset separately, before
/// every load.
fn settings(options: &Options) -> serde_json::Value {
    let (width, height) = options.page.size();
    let mut s = json!({
        "pageWidth": width,
        "pageHeight": height,
        "scale": options.scale,
        "header": "encoded",
        "mdivAll": true,
        "footer": "none",
        "bottomMarginHeader": HEADER_GAP,
        "svgViewBox": true,
    });
    if let Some(m) = options.margins {
        s["pageMarginTop"] = json!(m.top);
        s["pageMarginRight"] = json!(m.right);
        s["pageMarginBottom"] = json!(m.bottom);
        s["pageMarginLeft"] = json!(m.left);
    }
    if options.breaks == Breaks::None {
        s["breaks"] = json!("none");
        s["adjustPageWidth"] = json!(true);
        s["adjustPageHeight"] = json!(true);
    } else if options.breaks == Breaks::Encoded {
        s["breaks"] = json!("encoded");
        s["adjustPageHeight"] = json!(false);
    } else {
        s["breaks"] = json!("auto");
        s["adjustPageHeight"] = json!(false);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_fix_the_seed_and_breaks() {
        let auto = settings(&Options::default());
        assert_eq!(auto["breaks"], "auto");
        assert_eq!(auto["bottomMarginHeader"], HEADER_GAP);
        let none = settings(&Options {
            breaks: Breaks::None,
            ..Options::default()
        });
        assert_eq!(none["breaks"], "none");
        assert_eq!(none["adjustPageWidth"], true);
    }

    #[test]
    fn made_up_ids_are_renamed_everywhere() {
        let svg = r##"<svg id="q8x"><g id="E050-q8x"/><g id="e0" class="note"><g id="z1a" class="stem"/></g><use href="#E050-q8x"/><g class="end z1a"/></svg>"##;
        let ours: HashSet<String> = ["e0".to_owned()].into();
        assert_eq!(
            stable_ids(svg, &ours),
            r##"<svg id="v1"><g id="E050-v1"/><g id="e0" class="note"><g id="v2" class="stem"/></g><use href="#E050-v1"/><g class="end v2"/></svg>"##
        );
    }

    #[test]
    fn resources_come_from_the_environment_then_the_install_then_the_image() {
        let prefix = std::env::temp_dir().join(format!("breve-prefix-{}", std::process::id()));
        std::fs::create_dir_all(prefix.join("bin")).unwrap();
        let bin = prefix.join("bin");
        assert_eq!(
            resources(None, Some(&bin)),
            PathBuf::from(DEFAULT_RESOURCES)
        );
        std::fs::create_dir_all(prefix.join("share/verovio")).unwrap();
        assert_eq!(resources(None, Some(&bin)), prefix.join("share/verovio"));
        assert_eq!(
            resources(Some(PathBuf::from("/elsewhere")), Some(&bin)),
            PathBuf::from("/elsewhere")
        );
        assert_eq!(resources(None, None), PathBuf::from(DEFAULT_RESOURCES));
        std::fs::remove_dir_all(&prefix).unwrap();
    }

    #[test]
    fn missing_resources_are_an_error() {
        assert!(matches!(
            Renderer::with_resources(Path::new("/nowhere")),
            Err(RenderError::Resources(_))
        ));
    }
}
