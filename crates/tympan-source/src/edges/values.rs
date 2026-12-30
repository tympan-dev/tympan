//! The values of an edge's keys: ports, lanes, via points and heads.

use std::num::NonZeroUsize;

use tympan_model::diag::Code;
use tympan_model::figure::{Fraction, Lane, Port, PortAt, Side};
use tympan_model::geom::Point;
use tympan_model::head::HeadKind;
use tympan_model::span::Located;

use crate::MAX_ITEMS;
use crate::boxes::point;
use crate::number;
use crate::read::Table;
use crate::sink::{Sink, quote};

/// `"e"`, `"e:1/3"`, `"n:+12"`.
pub(crate) fn parse_port(text: &str) -> Option<Port> {
    port(text)
}

/// `above`, `below`, `left`, `right`, `row:n`, `column:n`.
pub(crate) fn parse_lane(text: &str) -> Option<Lane> {
    lane(text)
}

/// `"e"`, `"e:1/3"`, `"n:+12"`.
pub(super) fn port(text: &str) -> Option<Port> {
    let (side, at) = match text.split_once(':') {
        Some((side, at)) => (side, Some(at)),
        None => (text, None),
    };
    let side = match side {
        "n" => Side::N,
        "e" => Side::E,
        "s" => Side::S,
        "w" => Side::W,
        _ => return None,
    };
    let at = match at {
        None => PortAt::Auto,
        Some(offset) if offset.starts_with(['+', '-']) => {
            let digits = offset.get(1..)?;
            // Only digits and one point: no second sign, exponent or underscore.
            if !digits.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
                return None;
            }
            PortAt::Offset(number::decimal(offset).ok()?)
        }
        Some(share) => {
            let (n, d) = share.split_once('/')?;
            let part = |s: &str| {
                let digits = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
                digits.then(|| s.parse::<u16>().ok()).flatten()
            };
            PortAt::Fraction(Fraction::new(part(n)?, part(d)?)?)
        }
    };
    Some(Port { side, at })
}

/// `above`, `below`, `left`, `right`, `row:n`, `column:n`.
pub(super) fn lane(text: &str) -> Option<Lane> {
    let count = |s: &str| {
        let digits = s.bytes().all(|b| b.is_ascii_digit());
        digits.then(|| s.parse::<NonZeroUsize>().ok()).flatten()
    };
    match text.split_once(':') {
        Some(("row", n)) => count(n).map(Lane::Row),
        Some(("column", n)) => count(n).map(Lane::Column),
        Some(_) => None,
        None => match text {
            "above" => Some(Lane::Above),
            "below" => Some(Lane::Below),
            "left" => Some(Lane::Left),
            "right" => Some(Lane::Right),
            _ => None,
        },
    }
}

pub(super) fn parsed<T>(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    key: &str,
    read: impl Fn(&str) -> Option<T>,
    valid: &str,
) -> Option<Located<T>> {
    let field = table.get(key)?;
    let text = field.text(sink)?;
    let value = read(text);
    if value.is_none() {
        field.error(sink, Code::S014, || {
            format!(
                "{} = {} is not valid; write {valid}.",
                field.path,
                quote(text)
            )
        });
    }
    Some(Located::new(value?, field.node.span, field.path))
}

/// Waypoints; consecutive ones must differ in exactly one coordinate.
pub(super) fn via(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    budget: &mut usize,
) -> Option<Located<Vec<Point>>> {
    let field = table.get("via")?;
    let elements = field.array(sink, "an array of points [[x, y], ...]")?;
    if elements.is_empty() {
        field.error(sink, Code::S013, || {
            format!(
                "{} is empty; give at least one [x, y] or remove it.",
                field.path
            )
        });
        return None;
    }
    if elements.len() > *budget {
        field.error(sink, Code::S016, || {
            format!("The figure has more than {MAX_ITEMS} waypoints in all.")
        });
        *budget = 0;
        return None;
    }
    *budget = budget.saturating_sub(elements.len());
    let points: Vec<Option<Point>> = elements
        .iter()
        .map(|element| point(sink, element))
        .collect();
    let points: Vec<Point> = points.into_iter().collect::<Option<_>>()?;
    for (element, pair) in elements.iter().skip(1).zip(points.windows(2)) {
        let [a, b] = pair else { continue };
        if (a.x == b.x) == (a.y == b.y) {
            let how = if a == b {
                "repeats the point before it"
            } else {
                "differs from the point before it in both x and y"
            };
            element.error(sink, Code::S017, || {
                format!(
                    "{} {how}; a route runs only across or down, so consecutive points share \
                     exactly one coordinate.",
                    element.path
                )
            });
        }
    }
    Some(Located::new(points, field.node.span, field.path))
}

pub(crate) fn heads() -> String {
    let names: Vec<&str> = HeadKind::names().collect();
    format!("none, {}", names.join(", "))
}

pub(crate) fn head(text: &str) -> Option<Option<HeadKind>> {
    match text {
        "none" => Some(None),
        _ => HeadKind::from_name(text).map(Some),
    }
}
