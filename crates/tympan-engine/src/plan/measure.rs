//! The small arithmetic of a plan: rectangles, directions, shares and the lines of a text.

use super::*;

/// An entry that is a rectangle.
pub(super) struct Paint<'a> {
    pub(super) rect: Rect,
    pub(super) radius: i32,
    pub(super) fill: Option<Rgb8>,
    pub(super) stroke: Option<Stroke<Rgb8>>,
    pub(super) dash: Option<&'a Broken>,
}

pub(super) fn paint_of(op: &Op) -> Option<Paint<'_>> {
    let OpKind::Rect {
        rect,
        radius,
        fill,
        stroke,
        dash,
        ..
    } = &op.kind
    else {
        return None;
    };
    let least = width(*rect).min(height(*rect));
    Some(Paint {
        rect: *rect,
        radius: (*radius).min(least >> 1).max(0),
        fill: *fill,
        stroke: *stroke,
        dash: dash.as_ref(),
    })
}

pub(super) fn border(stroke: Stroke<Rgb8>, dash: Option<&Broken>) -> Border {
    Border {
        color: hex_color(stroke.color),
        width: Units(stroke.width),
        dash: dash.map(|b| [Units(b.dash.on), Units(b.dash.off)]),
        solid_to: dash.and_then(|b| b.solid_to).map(Units),
    }
}

pub(super) fn width(r: Rect) -> i32 {
    r.x1.saturating_sub(r.x0)
}

pub(super) fn height(r: Rect) -> i32 {
    r.y1.saturating_sub(r.y0)
}

pub(super) fn at(p: Point) -> At {
    [Units(p.x), Units(p.y)]
}

pub(super) fn union(a: Rect, b: Rect) -> Rect {
    Rect {
        x0: a.x0.min(b.x0),
        y0: a.y0.min(b.y0),
        x1: a.x1.max(b.x1),
        y1: a.y1.max(b.y1),
    }
}

pub(super) fn distance(a: Point, b: Point) -> u64 {
    let across = i64::from(a.x).abs_diff(i64::from(b.x));
    across.saturating_add(i64::from(a.y).abs_diff(i64::from(b.y)))
}

/// The way from one point to another on a level or upright line.
pub(super) fn way(a: Point, b: Point) -> Option<&'static str> {
    match (b.x.cmp(&a.x), b.y.cmp(&a.y)) {
        (std::cmp::Ordering::Greater, std::cmp::Ordering::Equal) => Some("e"),
        (std::cmp::Ordering::Less, std::cmp::Ordering::Equal) => Some("w"),
        (std::cmp::Ordering::Equal, std::cmp::Ordering::Greater) => Some("s"),
        (std::cmp::Ordering::Equal, std::cmp::Ordering::Less) => Some("n"),
        _ => None,
    }
}

pub(super) fn corner(heading: Heading) -> &'static str {
    match heading {
        Heading::Nw => "nw",
        Heading::N => "n",
        Heading::Ne => "ne",
        Heading::Sw => "sw",
        Heading::S => "s",
        Heading::Se => "se",
    }
}

/// The middle of a rectangle, which is exact in halves of a sub-unit.
pub(super) fn middle(r: Rect) -> [Halves; 2] {
    [
        Halves(r.x0.saturating_add(r.x1)),
        Halves(r.y0.saturating_add(r.y1)),
    ]
}

pub(super) fn place(rect: Rect, parent: Option<Rect>) -> Place {
    Place {
        rect: Bounds::from(rect),
        center: middle(rect),
        in_parent: parent.map(|parent| {
            let from = Rect {
                x0: rect.x0.saturating_sub(parent.x0),
                y0: rect.y0.saturating_sub(parent.y0),
                x1: rect.x1.saturating_sub(parent.x0),
                y1: rect.y1.saturating_sub(parent.y0),
            };
            Within {
                x: Units(from.x0),
                y: Units(from.y0),
                center: middle(from),
            }
        }),
    }
}

/// The tip, kind, outline and colour of an entry that is an arrowhead.
pub(super) fn head_of(kind: &OpKind) -> Option<(Point, HeadKind, Vec<PathCommand>, Rgb8)> {
    if let OpKind::Head {
        kind,
        tip,
        direction,
        size,
        color,
    } = kind
    {
        return Some((*tip, *kind, kind.path(*tip, *direction, *size), *color));
    }
    let OpKind::Polygon { points, fill } = kind else {
        return None;
    };
    let (&tip, others) = points.split_first()?;
    let mut path = vec![PathCommand::MoveTo(tip)];
    path.extend(others.iter().map(|&p| PathCommand::LineTo(p)));
    path.push(PathCommand::Close);
    Some((tip, HeadKind::Triangle, path, *fill))
}

/// The line, the start of its baseline and the colour of an entry that is text.
pub(super) fn glyphs(op: &Op) -> Option<(&Shaped, Point, Rgb8)> {
    if let OpKind::Glyphs {
        line,
        origin,
        color,
    } = &op.kind
    {
        Some((line, *origin, *color))
    } else {
        None
    }
}

/// `part` of `whole` in ten-thousandths, to the nearest.
pub(super) fn share(part: i64, whole: i64) -> Share {
    let twice = part.saturating_mul(20_000).saturating_add(whole);
    let nearest = twice
        .checked_div_euclid(whole.saturating_mul(2))
        .unwrap_or(0);
    Share(i32::try_from(nearest).unwrap_or(0))
}

/// The fraction with the least denominator that is within a sub-unit of `offset` on a side
/// `length` long.
pub(super) fn simplest(offset: i32, length: i32) -> Option<[u32; 2]> {
    let (offset, length) = (i64::from(offset), i64::from(length));
    if offset < 0 || offset > length || length == 0 {
        return None;
    }
    // The length itself is such a denominator, so the search ends.
    (1..=length).find_map(|below| {
        let scaled = offset.saturating_mul(below);
        let above = scaled
            .saturating_mul(2)
            .saturating_add(length)
            .checked_div(length.saturating_mul(2))?;
        let off = above.saturating_mul(length).abs_diff(scaled);
        (off <= below.unsigned_abs())
            .then(|| Some([u32::try_from(above).ok()?, u32::try_from(below).ok()?]))?
    })
}

/// Ink rounded outward and the room that holds it inward, each to an eighth of a unit. A side
/// where the two would then pass each other keeps both as they are.
pub(super) fn rounded(ink: Rect, room: Rect) -> (Rect, Rect) {
    let down = |v: i32| v.div_euclid(GRAIN).saturating_mul(GRAIN);
    let up = |v: i32| down(v.saturating_add(GRAIN.saturating_sub(1)));
    let low = |ink: i32, room: i32| {
        let (i, r) = (down(ink), up(room));
        if r <= i { (i, r) } else { (ink, room) }
    };
    let high = |ink: i32, room: i32| {
        let (i, r) = (up(ink), down(room));
        if i <= r { (i, r) } else { (ink, room) }
    };
    let (x0, y0) = (low(ink.x0, room.x0), low(ink.y0, room.y0));
    let (x1, y1) = (high(ink.x1, room.x1), high(ink.y1, room.y1));
    (
        Rect {
            x0: x0.0,
            y0: y0.0,
            x1: x1.0,
            y1: y1.0,
        },
        Rect {
            x0: x0.1,
            y0: y0.1,
            x1: x1.1,
            y1: y1.1,
        },
    )
}

/// What a text says as painted, and its lines. A text with a formula is given as its source.
pub(super) fn lines(source: &str, ops: &[Op], formula: bool) -> (String, Vec<TextLine>) {
    // A line with nothing on it has no entry; the others are in order.
    let written: Vec<&str> = source.split('\n').collect();
    let painted: Vec<(String, Point)> = ops
        .iter()
        .filter_map(glyphs)
        .map(|(line, origin, _)| {
            let said: String = line.runs().map(|run| run.text.as_str()).collect();
            (said, origin)
        })
        .collect();
    let kept: Vec<&str> = written.iter().copied().filter(|l| !l.is_empty()).collect();
    let fits = kept.len() == painted.len();
    let lines: Vec<TextLine> = painted
        .iter()
        .enumerate()
        .map(|(n, (said, origin))| TextLine {
            text: kept
                .get(n)
                .filter(|_| formula && fits)
                .map_or_else(|| said.clone(), |&line| line.to_owned()),
            x: Units(origin.x),
            baseline: Units(origin.y),
        })
        .collect();
    let text = if formula {
        source.to_owned()
    } else if fits {
        let mut said = painted.iter().map(|(said, _)| said.as_str());
        let all: Vec<&str> = written
            .iter()
            .map(|line| {
                if line.is_empty() {
                    ""
                } else {
                    said.next().unwrap_or("")
                }
            })
            .collect();
        all.join("\n")
    } else {
        let said: Vec<&str> = painted.iter().map(|(said, _)| said.as_str()).collect();
        said.join("\n")
    };
    (text, lines)
}

/// Where a room is on a line: beside the leg it is nearest to, and of two as near, the one its
/// middle is nearest to. With it, which way text there grows: away from an upright leg.
pub(super) fn on_line(points: &[At], room: Rect) -> Option<(OnLine, &'static str)> {
    let [Halves(cx), Halves(cy)] = middle(room);
    // Everything here is in halves of a sub-unit.
    let twice = |v: i32| v.saturating_mul(2);
    let gap = |low: i32, high: i32, from: i32, to: i32| {
        let apart = low.saturating_sub(to).max(from.saturating_sub(high)).max(0);
        i64::from(apart)
    };
    let square = |a: i64, b: i64| a.saturating_mul(a).saturating_add(b.saturating_mul(b));
    let mut before = 0_i64;
    let mut best: Option<((i64, i64), OnLine, bool, i64)> = None;
    for (n, (a, b)) in points.iter().zip(points.iter().skip(1)).enumerate() {
        let ([Units(ax), Units(ay)], [Units(bx), Units(by)]) = (a, b);
        let (x0, x1) = (twice(*ax.min(bx)), twice(*ax.max(bx)));
        let (y0, y1) = (twice(*ay.min(by)), twice(*ay.max(by)));
        let near = (cx.clamp(x0, x1), cy.clamp(y0, y1));
        let beside = square(
            gap(twice(room.x0), twice(room.x1), x0, x1),
            gap(twice(room.y0), twice(room.y1), y0, y1),
        );
        let off = (cx.saturating_sub(near.0), cy.saturating_sub(near.1));
        let middle = square(i64::from(off.0), i64::from(off.1));
        let along = i64::from(near.0.abs_diff(twice(*ax)))
            .saturating_add(i64::from(near.1.abs_diff(twice(*ay))));
        let length = i64::from(x1.abs_diff(x0)).saturating_add(i64::from(y1.abs_diff(y0)));
        let found = OnLine {
            leg: n.saturating_add(1),
            share: Share(0),
            point: [Halves(near.0), Halves(near.1)],
            offset: [Halves(off.0), Halves(off.1)],
        };
        if best.is_none_or(|(least, ..)| (beside, middle) < least) {
            let level = y0 == y1;
            best = Some(((beside, middle), found, level, before.saturating_add(along)));
        }
        before = before.saturating_add(length);
    }
    let (_, mut on, level, along) = best?;
    on.share = share(along, before);
    let align = match (level, on.offset[0].0) {
        (true, _) => "center",
        (false, across) if across > 0 => "start",
        (false, _) => "end",
    };
    Some((on, align))
}
