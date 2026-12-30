//! Numbers, points, paths and colours as the file writes them.

use tympan_kernel::fit;
use tympan_kernel::geom::{height, width};
use tympan_model::drawing::Bend;
use tympan_model::geom::{PathCommand, Point, Rect};
use tympan_model::kit::Rgb8;
use tympan_model::text::Run;

use crate::decimal::decimal;

/// The path data of one unbroken line.
pub(super) fn line_data(points: &[Point], turns: &[Option<Bend>]) -> String {
    let Some(first) = points.first() else {
        return String::new();
    };
    let mut d = format!("M{}", pair(*first));
    for (corner, bend) in points.iter().skip(1).zip(turns) {
        match bend {
            Some(b) => d.push_str(&format!(
                "L{}A{r} {r} 0 0 {} {}",
                pair(b.enter),
                u8::from(b.clockwise),
                pair(b.leave),
                r = decimal(b.radius),
            )),
            None => d.push_str(&format!("L{}", pair(*corner))),
        }
    }
    if let Some(last) = points.last() {
        d.push_str(&format!("L{}", pair(*last)));
    }
    d
}

/// Half of a length, rounded down.
pub(super) fn half(length: i32) -> i32 {
    length.checked_div(2).unwrap_or(0)
}

/// Only snapped runs (`heights.level == true`) apply vertical pixel-fitting in SVG.
pub(super) fn optical_fit(run: &Run) -> Option<fit::Fit> {
    run.heights
        .is_some_and(|h| h.level)
        .then(|| run.fit())
        .flatten()
}

/// Rec. 709 luma of an sRGB colour, `0..=255`.
pub(super) fn luma(c: Rgb8) -> u32 {
    u32::from(c.r)
        .saturating_mul(54)
        .saturating_add(u32::from(c.g).saturating_mul(183))
        .saturating_add(u32::from(c.b).saturating_mul(19))
        >> 8
}

pub(super) fn pair(p: Point) -> String {
    format!("{} {}", decimal(p.x), decimal(p.y))
}

pub(super) fn path_data(commands: &[PathCommand], point: impl Fn(Point) -> String) -> String {
    let mut d = String::new();
    for command in commands {
        let step = match *command {
            PathCommand::MoveTo(p) => format!("M{}", point(p)),
            PathCommand::LineTo(p) => format!("L{}", point(p)),
            PathCommand::QuadTo(c, p) => format!("Q{} {}", point(c), point(p)),
            PathCommand::CubicTo(a, b, p) => {
                format!("C{} {} {}", point(a), point(b), point(p))
            }
            PathCommand::Close => "Z".to_owned(),
        };
        d.push_str(&step);
    }
    d
}

/// A `<rect>`; `radius` is already clamped.
pub(super) fn rect_element(rect: Rect, radius: i32, fill: Rgb8) -> String {
    let corners = if radius > 0 {
        format!(" rx=\"{}\"", decimal(radius))
    } else {
        String::new()
    };
    format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{corners} fill=\"{}\"/>\n",
        decimal(rect.x0),
        decimal(rect.y0),
        decimal(width(rect)),
        decimal(height(rect)),
        hex(fill)
    )
}

/// The outline of a rounded rectangle as path data, clockwise; `radius` is already clamped.
pub(super) fn rounded(rect: Rect, radius: i32) -> String {
    let (x0, y0, x1, y1) = (rect.x0, rect.y0, rect.x1, rect.y1);
    let at = |x: i32, y: i32| pair(Point { x, y });
    if radius <= 0 {
        return format!(
            "M{}L{}L{}L{}Z",
            at(x0, y0),
            at(x1, y0),
            at(x1, y1),
            at(x0, y1)
        );
    }
    let (left, right) = (x0.saturating_add(radius), x1.saturating_sub(radius));
    let (top, bottom) = (y0.saturating_add(radius), y1.saturating_sub(radius));
    let r = decimal(radius);
    let arc = format!("A{r} {r} 0 0 1 ");
    format!(
        "M{}L{}{arc}{}L{}{arc}{}L{}{arc}{}L{}{arc}{}Z",
        at(left, y0),
        at(right, y0),
        at(x1, top),
        at(x1, bottom),
        at(right, y1),
        at(left, y1),
        at(x0, bottom),
        at(x0, top),
        at(left, y0),
    )
}

pub(super) fn hex(c: Rgb8) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// Text for element content or a quoted attribute. A character XML cannot hold at all becomes
/// U+FFFD.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '\r' => out.push_str("&#13;"),
            '\t' | '\n' => out.push(c),
            '\0'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => out.push('\u{fffd}'),
            other => out.push(other),
        }
    }
    out
}

/// A prefix that is safe in an `id` and in `url(#...)`, different for different inputs:
/// other characters, `_` included, become `_hex_`, and `_-` marks a prefix that had to be
/// given a start.
pub(super) fn id_prefix(given: &str) -> String {
    let start = if given.starts_with(|c: char| c.is_ascii_alphabetic()) {
        ""
    } else {
        "_-"
    };
    let mut out = start.to_owned();
    for c in given.chars() {
        if c.is_ascii_alphanumeric() || c == '-' {
            out.push(c);
        } else {
            out.push_str(&format!("_{:x}_", u32::from(c)));
        }
    }
    out
}
