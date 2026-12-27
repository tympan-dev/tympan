//! The part of Markdown that Tympan reads and writes: the markers that name figures, and the
//! image markup between them ([export RFC, "Markdown"]).
//!
//! This is not a Markdown parser. It knows enough to skip code and comments, and it refuses
//! whatever looks like a marker and cannot be used, so that a figure is never silently left out.
//!
//! [export RFC, "Markdown"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#markdown-020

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
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Png {
    /// The width requested, before the scale.
    pub width: u32,
    /// Device pixels to one pixel shown.
    pub scale: u32,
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
        image_name(&self.source, theme, self.png.is_some())
    }
}

fn image_name(source: &str, theme: &str, png: bool) -> String {
    let extension = if png { "png" } else { "svg" };
    format!(
        "{}.{theme}.{extension}",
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
        .and(width_px)
        .map_or_else(String::new, |width| format!(" width=\"{width}\""));
    let alt = escape(alt);
    [
        "<picture>".to_owned(),
        format!("  <source media=\"(prefers-color-scheme: dark)\" srcset=\"{dark}\">"),
        format!("  <img alt=\"{alt}\"{width} src=\"{light}\">"),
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

/// One line of the file.
struct Line<'a> {
    number: usize,
    start: usize,
    /// Without its ending, and without a byte order mark.
    text: &'a str,
    ending: &'static str,
    next: usize,
}

fn lines(file: &str) -> Vec<Line<'_>> {
    let mut start: usize = 0;
    let mut out = Vec::new();
    for (index, whole) in file.split_inclusive('\n').enumerate() {
        let (text, ending) = match whole.strip_suffix('\n') {
            Some(text) => match text.strip_suffix('\r') {
                Some(text) => (text, "\r\n"),
                None => (text, "\n"),
            },
            None => (whole, ""),
        };
        let next = start.saturating_add(whole.len());
        let bare = text.strip_prefix('\u{feff}').filter(|_| index == 0);
        out.push(Line {
            number: index.saturating_add(1),
            start: start.saturating_add(text.len().saturating_sub(bare.unwrap_or(text).len())),
            text: bare.unwrap_or(text),
            ending,
            next,
        });
        start = next;
    }
    out
}

/// A line without its block quote and list marks, and how deep it was in each.
struct Stripped<'a> {
    quotes: usize,
    listed: bool,
    /// The column the text starts in, a tab counting four.
    indent: usize,
    rest: &'a str,
}

fn strip(line: &str) -> Stripped<'_> {
    let mut rest = line;
    let mut quotes: usize = 0;
    loop {
        let trimmed = rest.trim_start_matches(' ');
        match trimmed.strip_prefix('>') {
            Some(after) if rest.len().saturating_sub(trimmed.len()) <= 3 => {
                quotes = quotes.saturating_add(1);
                rest = after.strip_prefix(' ').unwrap_or(after);
            }
            _ => break,
        }
    }
    let trimmed = rest.trim_start_matches([' ', '\t']);
    let mut indent = columns(before(rest, trimmed));
    let after_digits = trimmed.trim_start_matches(|c: char| c.is_ascii_digit());
    let item = if after_digits.len() < trimmed.len() {
        after_digits.strip_prefix(['.', ')'])
    } else {
        trimmed.strip_prefix(['-', '*', '+'])
    };
    match item.filter(|after| after.is_empty() || after.starts_with([' ', '\t'])) {
        Some(after) => {
            let content = after.trim_start_matches([' ', '\t']);
            indent = indent.saturating_add(columns(before(trimmed, content)));
            Stripped {
                quotes,
                listed: true,
                indent,
                rest: content,
            }
        }
        None => Stripped {
            quotes,
            listed: false,
            indent,
            rest: trimmed,
        },
    }
}

/// What of `whole` comes before its end `tail`.
fn before<'a>(whole: &'a str, tail: &str) -> &'a str {
    whole
        .get(..whole.len().saturating_sub(tail.len()))
        .unwrap_or_default()
}

/// The columns a text takes, a tab counting four.
fn columns(text: &str) -> usize {
    text.chars().fold(0, |sum, c| {
        sum.saturating_add(if c == '\t' { 4 } else { 1 })
    })
}

/// An open code fence.
struct Fence {
    mark: char,
    length: usize,
    quotes: usize,
    /// A line with text indented less than this has left the fence's container.
    floor: usize,
}

fn fence_of(rest: &str) -> Option<(char, usize, &str)> {
    let mark = rest.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let after = rest.trim_start_matches(mark);
    let length = rest.len().saturating_sub(after.len());
    (length >= 3 && !(mark == '`' && after.contains('`'))).then_some((mark, length, after))
}

/// The line with inline code blanked, byte for byte, carrying a span left open to the next
/// line.
fn without_code(line: &str, open: &mut Option<usize>, later: &[Line<'_>]) -> String {
    // The byte ranges to blank.
    let mut code: Vec<(usize, usize)> = Vec::new();
    let mut from = open.map(|_| 0);
    let mut rest = line;
    while let Some(found) = rest.find('`') {
        let run = rest.get(found..).unwrap_or_default();
        let after = run.trim_start_matches('`');
        let length = run.len().saturating_sub(after.len());
        let at = line.len().saturating_sub(run.len());
        let end = line.len().saturating_sub(after.len());
        match *open {
            Some(opened) if opened == length => {
                code.push((from.unwrap_or(0), end));
                *open = None;
                from = None;
            }
            Some(_) => {}
            None => {
                let closes = runs(after).any(|run| run == length)
                    || later
                        .iter()
                        .take_while(|l| !l.text.trim().is_empty())
                        .any(|l| runs(l.text).any(|run| run == length));
                if closes {
                    *open = Some(length);
                    from = Some(at);
                }
            }
        }
        rest = after;
    }
    if let Some(from) = from {
        code.push((from, line.len()));
    }
    let mut out = String::with_capacity(line.len());
    for (at, c) in line.char_indices() {
        if code.iter().any(|&(from, to)| from <= at && at < to) {
            out.extend(std::iter::repeat_n(' ', c.len_utf8()));
        } else {
            out.push(c);
        }
    }
    out
}

/// The lengths of the runs of backticks in a text.
fn runs(text: &str) -> impl Iterator<Item = usize> + '_ {
    text.split(|c| c != '`')
        .map(str::len)
        .filter(|&length| length > 0)
}

/// What a comment says, when it is meant as a marker.
enum Meant {
    Open(String, Option<String>, Option<Png>),
    Close,
    Wrong(String),
}

const FORM: &str = "Write <!-- tympan: path/figure.toml --> on a line of its own";

/// `None` for a comment that is not meant for Tympan.
fn meant(comment: &str) -> Option<Meant> {
    let body = comment.strip_prefix("<!--")?;
    let lower = body.trim_start().to_ascii_lowercase();
    let near = ["tympan:", "/tympan", "tympan :"]
        .iter()
        .any(|start| lower.starts_with(start))
        || (lower.starts_with("tympan") && lower.contains(".toml"));
    if !near {
        return None;
    }
    let Some(inner) = body.strip_suffix("-->") else {
        return Some(Meant::Wrong(format!(
            "The tympan marker is not closed with -->. {FORM}."
        )));
    };
    let inner = inner.trim();
    if inner == "/tympan" {
        return Some(Meant::Close);
    }
    let wrong = || {
        Some(Meant::Wrong(format!(
            "This is not a tympan marker. {FORM}."
        )))
    };
    let Some(arguments) = inner.strip_prefix("tympan:") else {
        return wrong();
    };
    let mut words = arguments.split_whitespace();
    let Some(source) = words.next() else {
        return wrong();
    };
    let mut kit = None;
    let (mut format, mut width, mut scale, mut upscale) = (None, None, None, None);
    for word in words {
        let (key, value) = word.split_once('=').unwrap_or((word, ""));
        let count = || value.parse::<u32>().ok().filter(|&n| n > 0);
        let taken = match key {
            "kit" if !value.is_empty() => kit.replace(value.to_owned()).is_none(),
            "format" if matches!(value, "svg" | "png") => format.replace(value).is_none(),
            "width" => count().is_some_and(|n| width.replace(n).is_none()),
            "scale" => count().is_some_and(|n| scale.replace(n).is_none()),
            "upscale" => value
                .parse::<bool>()
                .is_ok_and(|b| upscale.replace(b).is_none()),
            _ => false,
        };
        if !taken {
            return Some(Meant::Wrong(format!(
                "'{word}' is not something a marker takes: after the path, kit=DIR, and for a \
                 PNG format=png width=PX scale=N upscale=true|false."
            )));
        }
    }
    let png = match (format, width) {
        (Some("png"), Some(width)) => Some(Png {
            width,
            scale: scale.unwrap_or(1),
            upscale,
        }),
        (Some("png"), None) => {
            return Some(Meant::Wrong(
                "format=png needs the width to request: width=PX.".to_owned(),
            ));
        }
        (_, None) if scale.is_none() && upscale.is_none() => None,
        _ => {
            return Some(Meant::Wrong(
                "width, scale and upscale go with format=png; an SVG has no pixel size.".to_owned(),
            ));
        }
    };
    Some(Meant::Open(source.to_owned(), kit, png))
}

/// The scan's state between lines.
#[derive(Default)]
struct Scan {
    fence: Option<Fence>,
    comment: bool,
    /// The closing tag of an open `<pre>` and its like.
    raw: Option<&'static str>,
    code_span: Option<usize>,
    in_list: bool,
    blank: bool,
    indented_code: bool,
    /// The marker still waiting for its closing marker.
    open: Option<Marker>,
    found: Document,
}

impl Scan {
    fn fault(&mut self, span: Span, message: impl Into<String>) {
        self.found.faults.push(Fault {
            span,
            message: message.into(),
        });
    }

    /// An opening marker that no closing marker followed: new, unless an image follows it.
    fn finish(&mut self, file: &str) {
        let Some(marker) = self.open.take() else {
            return;
        };
        let next = file
            .get(marker.after..)
            .unwrap_or_default()
            .trim_start()
            .to_ascii_lowercase();
        if ["<picture", "<img", "![", "<p><picture", "<p><img"]
            .iter()
            .any(|start| next.starts_with(start))
        {
            self.fault(
                marker.span,
                "An image follows this marker and no <!-- /tympan --> closes it. Delete the \
                 image, or put <!-- /tympan --> after it.",
            );
        } else {
            self.found.markers.push(marker);
        }
    }

    fn marker(&mut self, file: &str, line: &Line<'_>, meant: Meant, span: Span) {
        match meant {
            Meant::Wrong(message) => self.fault(span, message),
            Meant::Open(source, kit, png) => {
                self.finish(file);
                let ending = match line.ending {
                    "" if file.contains("\r\n") => "\r\n",
                    "" => "\n",
                    ending => ending,
                };
                let indent = before(line.text, line.text.trim_start_matches(' ')).len();
                self.open = Some(Marker {
                    line: line.number,
                    span,
                    source,
                    kit,
                    png,
                    indent: " ".repeat(indent),
                    eol: ending,
                    after: line.next,
                    ended: !line.ending.is_empty(),
                    body: None,
                });
            }
            Meant::Close => match self.open.take() {
                Some(mut marker) => {
                    marker.body = Some(Span::new(marker.after, line.start));
                    self.found.markers.push(marker);
                }
                None => self.fault(span, "This <!-- /tympan --> closes no marker."),
            },
        }
    }

    fn line(&mut self, file: &str, line: &Line<'_>, later: &[Line<'_>]) {
        let stripped = strip(line.text);
        let blank = stripped.rest.is_empty() && !stripped.listed;
        let after_blank = std::mem::replace(&mut self.blank, blank);
        if let Some(fence) = &self.fence {
            let left = stripped.quotes < fence.quotes
                || (!blank && fence.floor > 0 && stripped.indent < fence.floor);
            if !left {
                let closes = !stripped.listed
                    && stripped.quotes == fence.quotes
                    && stripped.indent < fence.floor.saturating_add(4)
                    && fence_of(stripped.rest).is_some_and(|(mark, length, after)| {
                        mark == fence.mark && length >= fence.length && after.trim().is_empty()
                    });
                if closes {
                    self.fence = None;
                }
                return;
            }
            self.fence = None;
        }
        if let Some(close) = self.raw {
            if line.text.to_ascii_lowercase().contains(close) {
                self.raw = None;
            }
            return;
        }
        let mut from = 0;
        if self.comment {
            let Some(end) = line.text.find("-->") else {
                return;
            };
            self.comment = false;
            from = end.saturating_add(3);
        }
        if blank {
            self.code_span = None;
            return;
        }
        if stripped.listed {
            self.in_list = true;
        } else if after_blank && stripped.indent == 0 {
            self.in_list = false;
        }
        self.indented_code = !self.in_list
            && !stripped.listed
            && stripped.indent >= 4
            && (after_blank || self.indented_code);
        if self.indented_code {
            return;
        }
        if from == 0
            && let Some((mark, length, _)) = fence_of(stripped.rest)
        {
            let floor = if stripped.listed || stripped.indent >= 4 {
                stripped.indent
            } else {
                0
            };
            self.fence = Some(Fence {
                mark,
                length,
                quotes: stripped.quotes,
                floor,
            });
            return;
        }
        let lower = stripped.rest.to_ascii_lowercase();
        for (open, close) in [
            ("<pre", "</pre>"),
            ("<script", "</script>"),
            ("<style", "</style>"),
            ("<textarea", "</textarea>"),
        ] {
            if from == 0 && lower.starts_with(open) {
                self.raw = (!lower.contains(close)).then_some(close);
                return;
            }
        }
        let visible = without_code(line.text, &mut self.code_span, later);
        let mut rest = visible.get(from..).unwrap_or_default();
        while let Some(found) = rest.find("<!--") {
            let comment = rest.get(found..).unwrap_or_default();
            let at = visible.len().saturating_sub(comment.len());
            // From the dashes on, so that `<!-->` closes itself.
            let length = comment
                .get(2..)
                .and_then(|tail| tail.find("-->"))
                .map(|end| end.saturating_add(5));
            let tail = length.and_then(|n| comment.get(n..)).unwrap_or_default();
            let comment = comment.get(..comment.len().saturating_sub(tail.len()));
            let comment = comment.unwrap_or_default();
            let ahead = visible.get(..at).unwrap_or_default();
            let escaped = ahead.ends_with('\\');
            if let Some(meant) = meant(comment).filter(|_| !escaped) {
                let start = line.start.saturating_add(at);
                let span = Span::new(start, start.saturating_add(comment.len()));
                let alone = ahead.trim().is_empty() && tail.trim().is_empty();
                if !alone || stripped.quotes > 0 || stripped.listed || stripped.indent > 3 {
                    self.fault(
                        span,
                        format!(
                            "This tympan marker is not read: it is inside a line, a list or a \
                             block quote, or indented. {FORM}, indented at most three spaces, or \
                             put an example in a code fence."
                        ),
                    );
                } else {
                    self.marker(file, line, meant, span);
                }
            }
            match length {
                Some(_) => rest = tail,
                None => {
                    // At the start of a line a comment runs to its end wherever that is; in a
                    // sentence it is one only if it closes within the paragraph.
                    let closes_later = || {
                        later
                            .iter()
                            .map(|l| l.text.trim_start())
                            .take_while(|text| !text.is_empty() && !text.starts_with("<!--"))
                            .any(|text| text.contains("-->"))
                    };
                    self.comment = !escaped && (ahead.trim().is_empty() || closes_later());
                    break;
                }
            }
        }
    }
}

/// Reads the markers of a file.
#[must_use]
pub fn scan(file: &str) -> Document {
    let lines = lines(file);
    // The start of a file is as good as a blank line: indented text there is code.
    let mut scan = Scan {
        blank: true,
        ..Scan::default()
    };
    for (index, line) in lines.iter().enumerate() {
        scan.line(
            file,
            line,
            lines.get(index.saturating_add(1)..).unwrap_or_default(),
        );
    }
    scan.finish(file);
    scan.found
}
