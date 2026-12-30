//! Reading a Markdown file line by line for the markers it holds.

use super::*;

/// One line of the file.
pub(super) struct Line<'a> {
    pub(super) number: usize,
    pub(super) start: usize,
    /// Without its ending, and without a byte order mark.
    pub(super) text: &'a str,
    pub(super) ending: &'static str,
    pub(super) next: usize,
}

pub(super) fn lines(file: &str) -> Vec<Line<'_>> {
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
pub(super) struct Stripped<'a> {
    pub(super) quotes: usize,
    pub(super) listed: bool,
    /// The column the text starts in, a tab counting four.
    pub(super) indent: usize,
    pub(super) rest: &'a str,
}

pub(super) fn strip(line: &str) -> Stripped<'_> {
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
pub(super) fn before<'a>(whole: &'a str, tail: &str) -> &'a str {
    whole
        .get(..whole.len().saturating_sub(tail.len()))
        .unwrap_or_default()
}

/// The columns a text takes, a tab counting four.
pub(super) fn columns(text: &str) -> usize {
    text.chars().fold(0, |sum, c| {
        sum.saturating_add(if c == '\t' { 4 } else { 1 })
    })
}

/// An open code fence.
pub(super) struct Fence {
    pub(super) mark: char,
    pub(super) length: usize,
    pub(super) quotes: usize,
    /// A line with text indented less than this has left the fence's container.
    pub(super) floor: usize,
}

pub(super) fn fence_of(rest: &str) -> Option<(char, usize, &str)> {
    let mark = rest.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let after = rest.trim_start_matches(mark);
    let length = rest.len().saturating_sub(after.len());
    (length >= 3 && !(mark == '`' && after.contains('`'))).then_some((mark, length, after))
}

/// The line with inline code blanked, byte for byte, carrying a span left open to the next
/// line.
pub(super) fn without_code(line: &str, open: &mut Option<usize>, later: &[Line<'_>]) -> String {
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
pub(super) fn runs(text: &str) -> impl Iterator<Item = usize> + '_ {
    text.split(|c| c != '`')
        .map(str::len)
        .filter(|&length| length > 0)
}

/// What a comment says, when it is meant as a marker.
pub(super) enum Meant {
    Open(String, Option<String>, Option<Png>),
    Close,
    Wrong(String),
}

pub(super) const FORM: &str = "Write <!-- tympan: path/figure.toml --> on a line of its own";

/// `None` for a comment that is not meant for Tympan.
pub(super) fn meant(comment: &str) -> Option<Meant> {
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
pub(super) struct Scan {
    pub(super) fence: Option<Fence>,
    pub(super) comment: bool,
    /// The closing tag of an open `<pre>` and its like.
    pub(super) raw: Option<&'static str>,
    pub(super) code_span: Option<usize>,
    pub(super) in_list: bool,
    pub(super) blank: bool,
    pub(super) indented_code: bool,
    /// The marker still waiting for its closing marker.
    pub(super) open: Option<Marker>,
    pub(super) found: Document,
}

impl Scan {
    pub(super) fn fault(&mut self, span: Span, message: impl Into<String>) {
        self.found.faults.push(Fault {
            span,
            message: message.into(),
        });
    }

    /// An opening marker that no closing marker followed: new, unless an image follows it.
    pub(super) fn finish(&mut self, file: &str) {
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

    pub(super) fn marker(&mut self, file: &str, line: &Line<'_>, meant: Meant, span: Span) {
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

    pub(super) fn line(&mut self, file: &str, line: &Line<'_>, later: &[Line<'_>]) {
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
    pub(super) fn in_fence(&mut self, stripped: &Stripped<'_>, blank: bool) -> bool {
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

    pub(super) fn in_indented_code(&mut self, stripped: &Stripped<'_>, after_blank: bool) -> bool {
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

    pub(super) fn opens_fence(&mut self, stripped: &Stripped<'_>) -> bool {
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
    pub(super) fn opens_raw(&mut self, rest: &str) -> bool {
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
