//! How far one rectangle has to move to be clear of another, and how a message says so.

use super::*;

/// The smallest rectangle containing an item's ink and the room reserved for it.
pub(super) fn room(item: Item) -> Rect {
    Rect {
        x0: item.rect.x0.min(item.slot.x0),
        y0: item.rect.y0.min(item.slot.y0),
        x1: item.rect.x1.max(item.slot.x1),
        y1: item.rect.y1.max(item.slot.y1),
    }
}

/// How far `inner` reaches beyond each side of `outer`: left, right, top, bottom.
pub(super) fn excess(outer: Rect, inner: Rect) -> [i32; 4] {
    [
        outer.x0.saturating_sub(inner.x0).max(0),
        inner.x1.saturating_sub(outer.x1).max(0),
        outer.y0.saturating_sub(inner.y0).max(0),
        inner.y1.saturating_sub(outer.y1).max(0),
    ]
}

pub(super) const SIDE_NAMES: [(&str, &str); 4] = [
    ("overflow_left", "on the left"),
    ("overflow_right", "on the right"),
    ("overflow_top", "at the top"),
    ("overflow_bottom", "at the bottom"),
];

/// "3 units on the left and 7 units at the bottom", or `None` when nothing sticks out.
pub(super) fn sides(excess: [i32; 4]) -> Option<String> {
    let parts: Vec<String> = excess
        .into_iter()
        .zip(SIDE_NAMES)
        .filter(|&(amount, _)| amount > 0)
        .map(|(amount, (_, side))| format!("{} {side}", units(amount)))
        .collect();
    (!parts.is_empty()).then(|| listed(&parts))
}

pub(super) fn record_sides(diagnostic: &mut Diagnostic, finding: Finding, excess: [i32; 4]) {
    diagnostic.measurements.set("overflow_x", Units(finding.dx));
    diagnostic.measurements.set("overflow_y", Units(finding.dy));
    for (amount, (name, _)) in excess.into_iter().zip(SIDE_NAMES) {
        if amount > 0 {
            diagnostic.measurements.set(name, Units(amount));
        }
    }
}

/// The least move of `mover` along each axis that would leave `gap` between it and `other`:
/// the distance and the direction.
pub(super) fn way_out(mover: Rect, other: Rect, gap: i32) -> [(i32, &'static str); 2] {
    let axis = |low: i32, high: i32, from: i32, to: i32, names: [&'static str; 2]| {
        let back = high.saturating_sub(from).saturating_add(gap);
        let on = to.saturating_sub(low).saturating_add(gap);
        let [back_name, on_name] = names;
        if on <= back {
            (on, on_name)
        } else {
            (back, back_name)
        }
    };
    [
        axis(
            mover.x0,
            mover.x1,
            other.x0,
            other.x1,
            ["to the left", "to the right"],
        ),
        axis(
            mover.y0,
            mover.y1,
            other.y0,
            other.y1,
            ["upwards", "downwards"],
        ),
    ]
}

/// How far `ink` would have to move to each side to miss `hit`: left, right, up, down.
pub(super) fn ways_past(ink: Rect, hit: Rect) -> [i32; 4] {
    [
        ink.x1.saturating_sub(hit.x0),
        hit.x1.saturating_sub(ink.x0),
        ink.y1.saturating_sub(hit.y0),
        hit.y1.saturating_sub(ink.y0),
    ]
}

/// How two rectangles with no common area stand: they touch, or are only so far apart.
pub(super) fn nearness(a: Rect, b: Rect) -> Option<String> {
    let apart = geom::gap_x(a, b).max(geom::gap_y(a, b));
    (apart > 0).then(|| plural(apart, down(apart)))
}

/// What a route finding leaves between its two items on each axis, taken from the kernel's own
/// amount: how far apart they must be, which is nothing for a mark or an end leg at its own box.
pub(super) fn least_between(finding: Finding, a: Rect, b: Rect) -> i32 {
    finding.dx.saturating_add(geom::gap_x(a, b))
}

/// "4 units horizontally", "3 units vertically" or both, naming only the axes with a gap.
pub(super) fn gaps(x: i32, y: i32) -> String {
    let parts: Vec<String> = [(x, "horizontally"), (y, "vertically")]
        .into_iter()
        .filter(|&(gap, _)| gap > 0)
        .map(|(gap, way)| format!("{} {way}", units(gap)))
        .collect();
    listed(&parts)
}

pub(super) fn moves(out: [(i32, &'static str); 2]) -> String {
    let [(x, across), (y, down)] = out;
    format!("{} {across} or {} {down}", units(x), units(y))
}

/// Where `b` lies as seen from `a`, by their centres.
pub(super) fn direction(a: Rect, b: Rect) -> &'static str {
    let across = b.x0.saturating_add(b.x1).cmp(&a.x0.saturating_add(a.x1));
    let down = b.y0.saturating_add(b.y1).cmp(&a.y0.saturating_add(a.y1));
    match (across, down) {
        (std::cmp::Ordering::Less, std::cmp::Ordering::Less) => "above and to the left of",
        (std::cmp::Ordering::Less, std::cmp::Ordering::Equal) => "to the left of",
        (std::cmp::Ordering::Less, std::cmp::Ordering::Greater) => "below and to the left of",
        (std::cmp::Ordering::Equal, std::cmp::Ordering::Less) => "above",
        (std::cmp::Ordering::Equal, std::cmp::Ordering::Equal) => "centred on",
        (std::cmp::Ordering::Equal, std::cmp::Ordering::Greater) => "below",
        (std::cmp::Ordering::Greater, std::cmp::Ordering::Less) => "above and to the right of",
        (std::cmp::Ordering::Greater, std::cmp::Ordering::Equal) => "to the right of",
        (std::cmp::Ordering::Greater, std::cmp::Ordering::Greater) => "below and to the right of",
    }
}

pub(super) fn horizontal(r: Rect) -> bool {
    geom::width(r) > geom::height(r)
}
