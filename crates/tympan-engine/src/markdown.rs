//! The part of Markdown that Tympan reads and writes: the markers that name figures, and the
//! image markup between them ([export RFC, "Markdown"]).
//!
//! This is not a Markdown parser. It knows enough to skip code and comments, and it refuses
//! whatever looks like a marker and cannot be used, so that a figure is never silently left out.
//!
//! [export RFC, "Markdown"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#markdown-020

mod scan;

pub use scan::scan;

use tympan_model::scale::Scale;
use tympan_model::span::Span;

/// One figure a file names.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Marker {
    /// The 1-based line of the opening marker.
    pub line: usize,
    /// The bytes of the opening marker.
    pub span: Span,
    /// The source, as written.
    pub source: String,
    /// The kit directory, as written.
    pub kit: Option<String>,
    /// For `format=png`; `None` for SVG.
    pub png: Option<Png>,
    /// The spaces before the marker.
    indent: String,
    /// The line ending written after the lines of this block.
    eol: &'static str,
    /// The byte after the opening marker's line.
    after: usize,
    /// Whether the opening marker's line has an end.
    ended: bool,
    /// The bytes between the two markers' lines; `None` before a first rendering.
    body: Option<Span>,
}

/// The size of the PNGs a marker asks for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Png {
    /// The width requested, before the scale.
    pub width: u32,
    /// Device pixels to one pixel shown: one scale, or several that rise from 1, an image
    /// each, named in `srcset`.
    pub scales: Vec<Scale>,
    /// Whether to enlarge a narrower figure. Omit to follow the command line.
    pub upscale: Option<bool>,
}

/// Something that looks like a marker and cannot be used.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Fault {
    /// Where.
    pub span: Span,
    /// One sentence.
    pub message: String,
}

/// What a file holds.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Document {
    /// The figures, in order.
    pub markers: Vec<Marker>,
    /// The markers that cannot be used.
    pub faults: Vec<Fault>,
}

impl Marker {
    /// The names of the two images: `dir/name.toml` gives `dir/name.<theme>.svg`, or `.png`.
    #[must_use]
    pub fn image_name(&self, theme: &str) -> String {
        image_name(&self.source, "", theme, self.png.is_some())
    }

    /// The name of the image of `theme` at `scale`: with several scales, each past the first
    /// has its own, `dir/name@1.5x.<theme>.png`.
    #[must_use]
    pub fn image_name_at(&self, theme: &str, scale: Scale) -> String {
        let past_the_first = self
            .png
            .as_ref()
            .is_some_and(|png| png.scales.first() != Some(&scale));
        let suffix = if past_the_first {
            format!("@{scale}x")
        } else {
            String::new()
        };
        image_name(&self.source, &suffix, theme, self.png.is_some())
    }

    /// The `srcset` of the images of `theme` past the first scale, each with its descriptor.
    fn larger(&self, theme: &str) -> Vec<String> {
        let scales = self.png.iter().flat_map(|png| png.scales.iter().skip(1));
        scales
            .map(|&scale| format!("{} {scale}x", self.image_name_at(theme, scale)))
            .collect()
    }
}

fn image_name(source: &str, suffix: &str, theme: &str, png: bool) -> String {
    let extension = if png { "png" } else { "svg" };
    format!(
        "{}{suffix}.{theme}.{extension}",
        source.strip_suffix(".toml").unwrap_or(source)
    )
}

/// Whether a marker may name `path`: relative, `/`-separated, of characters that need no
/// escaping in `src` or `srcset`.
#[must_use]
pub fn plain_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains(|c: char| {
            c.is_control() || c.is_whitespace() || "\"'<>`\\,#?%:&|".contains(c)
        })
}

/// What the image markup of a marker must be: the lines between the two markers.
/// `width_px` is the judged width before device scaling, not the width requested.
#[must_use]
pub fn block(marker: &Marker, alt: &str, width_px: Option<u32>) -> String {
    let (indent, eol) = (&marker.indent, marker.eol);
    let light = marker.image_name("light");
    let dark = marker.image_name("dark");
    // A PNG has a size of its own, and more pixels than it is shown at when scaled.
    let width = marker
        .png
        .as_ref()
        .and(width_px)
        .map_or_else(String::new, |width| format!(" width=\"{width}\""));
    let alt = escape(alt);
    let dark = [vec![dark], marker.larger("dark")].concat().join(", ");
    let larger = marker.larger("light");
    let larger = if larger.is_empty() {
        String::new()
    } else {
        format!(" srcset=\"{}\"", larger.join(", "))
    };
    [
        "<picture>".to_owned(),
        format!("  <source media=\"(prefers-color-scheme: dark)\" srcset=\"{dark}\">"),
        format!("  <img alt=\"{alt}\"{width} src=\"{light}\"{larger}>"),
        "</picture>".to_owned(),
    ]
    .iter()
    .map(|line| format!("{indent}{line}{eol}"))
    .chain([eol.to_owned()])
    .collect()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

impl Marker {
    /// The bytes now between the markers; `None` when there is no closing marker yet.
    #[must_use]
    pub fn body<'a>(&self, text: &'a str) -> Option<&'a str> {
        self.body
            .and_then(|span| text.get(span.start()..span.end()))
    }

    /// Whether the text between the markers is only image markup of the form written here, so
    /// that replacing it loses nothing the author wrote.
    #[must_use]
    pub fn replaceable(&self, text: &str) -> bool {
        self.body(text)
            .is_none_or(|body| body.lines().all(|line| generated(line.trim())))
    }
}

fn generated(line: &str) -> bool {
    // One tag and nothing else: the first `>` ends the line.
    let tag = |open: &str, attribute: &str| {
        line.starts_with(open)
            && line.find('>') == Some(line.len().saturating_sub(1))
            && line.split_once(attribute).is_some_and(|(_, rest)| {
                rest.split_once('"').is_some_and(|(value, _)| {
                    // Of a `srcset` with several images, the first.
                    let value = value.split([',', ' ']).next().unwrap_or_default();
                    [".light.svg", ".dark.svg", ".light.png", ".dark.png"]
                        .iter()
                        .any(|end| value.ends_with(end))
                })
            })
    };
    matches!(line, "" | "<picture>" | "</picture>")
        || tag("<img ", " src=\"")
        || tag("<source ", " srcset=\"")
}

/// The file with the markup of each given marker replaced or inserted. The markers are of
/// `text`, in order; everything outside their blocks is kept byte for byte.
#[must_use]
pub fn splice(text: &str, blocks: &[(&Marker, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (marker, block) in blocks {
        let (from, to) = match marker.body {
            Some(body) => (body.start(), body.end()),
            None => (marker.after, marker.after),
        };
        out.push_str(text.get(done..from).unwrap_or_default());
        if marker.body.is_some() {
            out.push_str(block);
        } else {
            let (indent, eol) = (&marker.indent, marker.eol);
            if !marker.ended {
                out.push_str(eol);
            }
            out.push_str(block);
            out.push_str(&format!("{indent}<!-- /tympan -->"));
            if marker.ended {
                out.push_str(eol);
            }
        }
        done = to;
    }
    out.push_str(text.get(done..).unwrap_or_default());
    out
}
