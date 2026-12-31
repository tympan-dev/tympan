//! Reading a Markdown file line by line for the markers it holds.

mod source;

use source::{Fence, Line, Stripped, before, fence_of, lines, strip, without_code};
use tympan_model::scale::Scale;

use super::*;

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
            "scale" => scales_of(value).is_some_and(|all| scale.replace(all).is_none()),
            "upscale" => value
                .parse::<bool>()
                .is_ok_and(|b| upscale.replace(b).is_none()),
            _ => false,
        };
        if !taken {
            return Some(Meant::Wrong(format!(
                "'{word}' is not something a marker takes: after the path, kit=DIR, and for a \
                 PNG format=png width=PX scale=N or 1,1.5,2 upscale=true|false."
            )));
        }
    }
    let png = match (format, width) {
        (Some("png"), Some(width)) => Some(Png {
            width,
            scales: scale.unwrap_or_else(|| vec![Scale::ONE]),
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

/// The scales of `scale=`: one, or several that rise from 1.
fn scales_of(value: &str) -> Option<Vec<Scale>> {
    let all: Vec<Scale> = value.split(',').map(Scale::parse).collect::<Option<_>>()?;
    let rising = all.windows(2).all(|pair| pair.first() < pair.last());
    let from_one = all.len() == 1 || all.first() == Some(&Scale::ONE);
    (rising && from_one).then_some(all)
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
        if self.in_fence(&stripped, blank) {
            return;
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
        if self.in_indented_code(&stripped, after_blank) {
            return;
        }
        if from == 0 && (self.opens_fence(&stripped) || self.opens_raw(stripped.rest)) {
            return;
        }
        self.comments(file, line, &stripped, later, from);
    }

    /// Whether the line belongs to the open fence; one that left its quote or list ends it.
    fn in_fence(&mut self, stripped: &Stripped<'_>, blank: bool) -> bool {
        let Some(fence) = &self.fence else {
            return false;
        };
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
            return true;
        }
        self.fence = None;
        false
    }

    fn in_indented_code(&mut self, stripped: &Stripped<'_>, after_blank: bool) -> bool {
        if stripped.listed {
            self.in_list = true;
        } else if after_blank && stripped.indent == 0 {
            self.in_list = false;
        }
        self.indented_code = !self.in_list
            && !stripped.listed
            && stripped.indent >= 4
            && (after_blank || self.indented_code);
        self.indented_code
    }

    fn opens_fence(&mut self, stripped: &Stripped<'_>) -> bool {
        let Some((mark, length, _)) = fence_of(stripped.rest) else {
            return false;
        };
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
        true
    }

    /// Whether the line opens `<pre>` or its like, whose text is not Markdown.
    fn opens_raw(&mut self, rest: &str) -> bool {
        let lower = rest.to_ascii_lowercase();
        for (open, close) in [
            ("<pre", "</pre>"),
            ("<script", "</script>"),
            ("<style", "</style>"),
            ("<textarea", "</textarea>"),
        ] {
            if lower.starts_with(open) {
                self.raw = (!lower.contains(close)).then_some(close);
                return true;
            }
        }
        false
    }

    /// The comments of a line from `from`, any of which may be a marker.
    fn comments(
        &mut self,
        file: &str,
        line: &Line<'_>,
        stripped: &Stripped<'_>,
        later: &[Line<'_>],
        from: usize,
    ) {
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
