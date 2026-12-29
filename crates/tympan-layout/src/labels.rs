//! Edge labels: the text of each, and the clear place beside its own line.
//!
//! A label sits `label_gap` off its line: above a level leg, or below when above is not clear;
//! right of an upright one, or left. It is never on a line, and every other edge's line is
//! farther from it than its own. The leg is the one the router made room on; the others follow,
//! longest first. A label with no clear place is put where it belongs all the same, and the
//! checker says what it runs into: it is never left out.
//!
//! A label of an end (`from_label`, `to_label`) is placed the same way but next to that end: as
//! near it as is clear, on the leg that ends there or, failing that, the one after. Of those
//! places, one whose words stand farther from every other line than from their own is taken
//! before one that reads as another's.

use std::cmp::Reverse;

use tympan_kernel::{Item, Rect, Role};
use tympan_model::drawing::OpKind;
use tympan_model::id::ItemRef;
use tympan_model::kit::{Rgb8, TextStyle};
use tympan_model::text::{Line, Measure, TextError};

use crate::block::{
    Floors, add, air, drop_for, floor_whole, half, reach, rect, sub, to_i32, up_whole,
};
use crate::draw;
use crate::place::Sides;
use crate::scene::Out;

/// One edge label, shaped.
pub(crate) struct Text {
    /// Each line, its baseline below the first one's, and its visible width.
    lines: Vec<(Line, i64, i64)>,
    /// How far lines overhang their advance on the left and right.
    overhang: (i64, i64),
    pub width: i64,
    /// From the first baseline up, and down, by the font's metrics.
    above: i64,
    below: i64,
}

impl Text {
    pub(crate) fn shape(
        text: &str,
        style: &TextStyle,
        measure: &dyn Measure,
    ) -> Result<Text, TextError> {
        let line_height = i64::from(style.line_height).max(0);
        let tracking = i64::from(style.tracking);
        let mut made = Text {
            lines: Vec::new(),
            overhang: (0, 0),
            width: 0,
            above: 0,
            below: 0,
        };
        let mut widest = 0;
        let mut down = 0;
        // Each line's baseline, from the first, and its lowest ink so far.
        let mut inked_floors = Floors::default();
        let mut deep = false;
        for (i, line) in measure.shape_lines(text, style)?.into_iter().enumerate() {
            let visible = sub(i64::from(line.advance), tracking).max(0);
            widest = widest.max(visible);
            made.overhang.0 = made.overhang.0.max(sub(0, i64::from(line.ink.x0)));
            made.overhang.1 = made.overhang.1.max(sub(i64::from(line.ink.x1), visible));
            let inked = line.unfitted.x0 < line.unfitted.x1 && line.unfitted.y0 < line.unfitted.y1;
            if i == 0 {
                made.above = i64::from(line.ascent);
                if inked {
                    let top = sub(0, reach(&line).0);
                    if top > made.above {
                        made.above = up_whole(top);
                    }
                }
            }
            // A formula taller than its line keeps clear of the line above.
            if i > 0 {
                down = add(down, i64::from(line.over));
            }
            if inked {
                let (high, low) = reach(&line);
                let ink_top = add(down, high);
                let air = if line.over > 0 || deep { air(style) } else { 0 };
                let floor = inked_floors.under(down);
                down = add(down, drop_for(floor.map(|f| add(f, air)), ink_top));
                inked_floors.push(down, low);
            }
            made.below = made.below.max(add(down, i64::from(line.descent)));
            if inked {
                made.below = made.below.max(add(down, reach(&line).1));
            }
            let under = i64::from(line.under);
            deep = under > 0;
            made.lines.push((line, down, visible));
            down = add(down, add(line_height, under));
        }
        made.width = up_whole(add(widest, add(made.overhang.0, made.overhang.1)));
        Ok(made)
    }

    pub(crate) fn height(&self) -> i64 {
        up_whole(add(self.above, self.below))
    }
}

/// How lines of a label line up with one another: by the side of the line the label is on.
#[derive(Clone, Copy)]
enum Flush {
    Left,
    Center,
    Right,
}

/// One leg of a route, between its corners; the first and last end at a border, under a head
/// when there is one.
#[derive(Clone, Copy)]
struct Leg {
    from: (i64, i64),
    to: (i64, i64),
    first: bool,
    last: bool,
}

impl Leg {
    fn level(self) -> bool {
        self.from.1 == self.to.1
    }

    fn length(self) -> i64 {
        sub(self.to.0, self.from.0)
            .saturating_abs()
            .saturating_add(sub(self.to.1, self.from.1).saturating_abs())
    }
}

/// What one label needs to be placed.
#[derive(Clone, Copy)]
pub(crate) struct Wanted<'a> {
    pub text: &'a Text,
    pub color: Rgb8,
    /// The kernel edge (None for certified curved/direct edges), and the figure's edge number.
    pub edge: Option<usize>,
    pub number: usize,
    /// The corners of the route, ends on the borders.
    pub points: &'a [(i64, i64)],
    /// The leg the router made room on, counted from 0.
    pub leg: usize,
    /// The stretch of that leg, along it, that the label is to be centred on.
    pub home: Option<(i64, i64)>,
    /// The leg the figure names, counted from 0.
    pub forced: Option<usize>,
    /// The end the label belongs next to: true for `to`; `None` for the edge's own label.
    pub end: Option<bool>,
    pub stroke: i64,
    pub gap: i64,
    pub margin: i64,
    pub head: i64,
    /// The length of the head at the start of the first leg.
    pub tail: i64,
    /// The margin and padding round the figure, which a label keeps out of.
    pub border: Sides,
    /// The only side of the line to stand on, and then not in the padding: true for above a
    /// level leg and right of an upright one.
    pub side: Option<bool>,
    /// Per-leg outer side preference for a self-loop's outer arc (indexed by leg 0..4).
    pub outer_sides: Option<[bool; 4]>,
}

/// A place beside a leg: the start along the leg, and which side.
#[derive(Clone, Copy)]
struct Spot {
    leg: Leg,
    /// Above a level leg, right of an upright one.
    first_side: bool,
    start: i64,
    length: i64,
    /// Whether nothing is in the way there.
    clear: bool,
}

impl Wanted<'_> {
    /// The room across the leg: where the label's box begins and ends.
    fn band(&self, leg: Leg, first_side: bool) -> (i64, i64) {
        let (low, high) = (half(self.stroke), sub(self.stroke, half(self.stroke)));
        if leg.level() {
            let height = self.text.height();
            if first_side {
                let end = sub(sub(leg.from.1, low), self.gap);
                (sub(end, height), end)
            } else {
                let start = add(add(leg.from.1, high), self.gap);
                (start, add(start, height))
            }
        } else if first_side {
            let start = add(add(leg.from.0, high), self.gap);
            (start, add(start, self.text.width))
        } else {
            let end = sub(sub(leg.from.0, low), self.gap);
            (sub(end, self.text.width), end)
        }
    }

    /// The stretch along a leg that a label may take, `margin` clear of both its ends and of
    /// the head.
    fn free(&self, leg: Leg, margin: i64) -> (i64, i64) {
        let (a, b) = if leg.level() {
            (leg.from.0, leg.to.0)
        } else {
            (leg.from.1, leg.to.1)
        };
        let head = if leg.last { self.head } else { 0 };
        let tail = if leg.first { self.tail } else { 0 };
        let (start, end) = (add(margin, tail), add(margin, head));
        if a <= b {
            (add(a, start), sub(b, end))
        } else {
            (add(b, end), sub(a, start))
        }
    }

    fn sides_for(&self, leg_idx: usize) -> &'static [bool] {
        if let Some(outer) = self.outer_sides.and_then(|s| s.get(leg_idx).copied()) {
            return if outer { &[true] } else { &[false] };
        }
        match self.side {
            Some(true) => &[true],
            Some(false) => &[false],
            None => &[true, false],
        }
    }

    fn along(&self, leg: Leg) -> i64 {
        if leg.level() {
            self.text.width
        } else {
            self.text.height()
        }
    }

    fn room(&self, spot: Spot) -> Rect {
        let (from, to) = self.band(spot.leg, spot.first_side);
        let end = add(spot.start, spot.length);
        if spot.leg.level() {
            rect(spot.start, from, end, to)
        } else {
            rect(from, spot.start, to, end)
        }
    }
}

/// The starts along a leg that something forbids, each an open interval.
fn forbidden(
    out: &Out,
    containers: &dyn Fn(usize) -> bool,
    canvas: Rect,
    wanted: &Wanted<'_>,
    leg: Leg,
    first_side: bool,
) -> Vec<(i64, i64)> {
    let (from, to) = wanted.band(leg, first_side);
    let length = wanted.along(leg);
    let level = leg.level();
    let ends = |r: Rect| {
        let (x, y) = (
            (i64::from(r.x0), i64::from(r.x1)),
            (i64::from(r.y0), i64::from(r.y1)),
        );
        if level { (x, y) } else { (y, x) }
    };
    let mut found = Vec::new();
    let mut avoid = |along: (i64, i64), pad: i64| {
        found.push((sub(sub(along.0, pad), length), add(along.1, pad)));
    };
    let beside = wanted.margin.max(add(wanted.gap, 1024));
    // Nothing leaves the canvas.
    let (along, across) = ends(canvas);
    if from < across.0 || to > across.1 {
        avoid(along, 0);
    }
    avoid((along.0, along.0), 0);
    avoid((along.1, along.1), 0);
    for (i, item) in out.items.iter().enumerate() {
        let own = wanted.edge.is_some() && item.edge == wanted.edge;
        // How far to keep away across the leg, and along it.
        let (seen, pad, clear) = match item.role {
            Role::Box => (item.rect, wanted.gap, wanted.gap),
            Role::Label => {
                // The three labels of one line, on one side of it, may stand closer to one
                // another than to a stranger's.
                let pad = if own && wanted.side.is_some() {
                    wanted.gap
                } else {
                    add(wanted.gap, wanted.gap)
                };
                (item.slot, pad, pad)
            }
            // Another edge is farther away than the label's own, and one that crosses the leg
            // well away, so that it cannot be taken for the labelled one.
            Role::Segment | Role::Mark if !own => (item.rect, add(wanted.gap, 1024), beside),
            Role::Segment | Role::Mark => {
                let gap = i64::from(tympan_kernel::INK_GAP);
                (item.rect, gap, gap)
            }
        };
        let (along, across) = ends(seen);
        if to <= sub(across.0, pad) || from >= add(across.1, pad) {
            continue;
        }
        if item.role == Role::Box
            && containers(i)
            && from >= add(across.0, pad)
            && to <= sub(across.1, pad)
        {
            // Inside a container or outside it, never across its border.
            avoid((along.0, along.0), pad);
            avoid((along.1, along.1), pad);
        } else {
            avoid(along, clear);
        }
    }
    found
}

/// The start within `low..=high` to use: `wanted` if it is allowed, else the middle of the
/// widest clear stretch, so that a label that must move goes well away from what moved it.
fn clear_start(wanted: i64, low: i64, high: i64, forbidden: &[(i64, i64)]) -> Option<i64> {
    if low > high {
        return None;
    }
    let allowed =
        |at: i64| low <= at && at <= high && !forbidden.iter().any(|&(a, b)| a < at && at < b);
    let wanted = wanted.clamp(low, high);
    if let Some(at) = [floor_whole(wanted), wanted]
        .into_iter()
        .find(|&at| allowed(at))
    {
        return Some(at);
    }
    let mut blocked = forbidden.to_vec();
    blocked.sort_unstable();
    let mut stretches = Vec::new();
    let mut from = low;
    for (a, b) in blocked {
        if a >= from {
            stretches.push((from, a.min(high)));
        }
        from = from.max(b);
    }
    stretches.push((from, high));
    stretches
        .into_iter()
        .filter(|&(a, b)| a <= b)
        .max_by_key(|&(a, b)| {
            (
                sub(b, a),
                Reverse(sub(half(add(a, b)), wanted).saturating_abs()),
            )
        })
        .and_then(|(a, b)| {
            let middle = half(add(a, b));
            [floor_whole(middle), middle, a, b]
                .into_iter()
                .find(|&at| allowed(at))
        })
}

fn legs(points: &[(i64, i64)]) -> Vec<Leg> {
    let count = points.len().saturating_sub(1);
    points
        .windows(2)
        .enumerate()
        .filter_map(|(i, pair)| match pair {
            [from, to] => Some(Leg {
                from: *from,
                to: *to,
                first: i == 0,
                last: i.saturating_add(1) == count,
            }),
            _ => None,
        })
        .collect()
}

/// The allowed start in `low..=high` nearest to `wanted`, of those that will `do`.
fn nearest_start(
    wanted: i64,
    low: i64,
    high: i64,
    forbidden: &[(i64, i64)],
    will_do: impl Fn(i64) -> bool,
) -> Option<i64> {
    let allowed =
        |at: i64| low <= at && at <= high && !forbidden.iter().any(|&(a, b)| a < at && at < b);
    forbidden
        .iter()
        .flat_map(|&(a, b)| [a, b])
        .chain([wanted, low, high])
        .flat_map(|at| [floor_whole(at), at])
        .filter(|&at| allowed(at) && will_do(at))
        .min_by_key(|&at| (sub(at, wanted).saturating_abs(), at))
}

/// The place for the label of one end: on the leg at that end, else on the next, as near the
/// end as is clear and never more than its own length further off. With `apart`, only a place
/// where the words do not read as another line's, or none.
fn end_spot(
    out: &Out,
    containers: &dyn Fn(usize) -> bool,
    canvas: Rect,
    wanted: &Wanted<'_>,
    to: bool,
    apart: bool,
) -> Option<Spot> {
    let mut all: Vec<(usize, Leg)> = legs(wanted.points).into_iter().enumerate().collect();
    if to {
        all.reverse();
        // On a 4-leg corner self-loop's outer arc, prefer the vertical outer leg (leg 2) over
        // the short horizontal return stub (leg 3) so all three labels group along the outer arc.
        if wanted.outer_sides.is_some() && all.len() == 4 {
            all.swap(0, 1);
        }
    }
    // Where on a leg the label starts when it is as near the end as it may be.
    let near = |leg: Leg| {
        let free = wanted.free(leg, wanted.gap);
        let length = wanted.along(leg);
        let rising = if leg.level() {
            leg.from.0 <= leg.to.0
        } else {
            leg.from.1 <= leg.to.1
        };
        if rising == to {
            (sub(free.1, length), free)
        } else {
            (free.0, free)
        }
    };
    let inner = within(canvas, wanted.border);
    let open = opened(canvas, inner, wanted);
    for &(leg_idx, leg) in all.iter().take(2) {
        let (start, free) = near(leg);
        let length = wanted.along(leg);
        let low = free.0.max(sub(start, length));
        let high = sub(free.1, length).min(add(start, length));
        let padding = (wanted.side.is_none() && wanted.outer_sides.is_none()).then_some(canvas);
        for canvas in [Some(inner), Some(open), padding].into_iter().flatten() {
            for &first_side in wanted.sides_for(leg_idx) {
                let blocked = forbidden(out, containers, canvas, wanted, leg, first_side);
                let at = |start| Spot {
                    leg,
                    first_side,
                    start,
                    length,
                    clear: true,
                };
                let will_do = |start| {
                    !apart || {
                        let ink = drawn(wanted, at(start)).ink;
                        !crate::near::near(ink, wanted.edge, &out.items).taken()
                    }
                };
                if let Some(start) = nearest_start(start, low, high, &blocked, will_do) {
                    return Some(at(start));
                }
            }
        }
    }
    if apart {
        return None;
    }
    // Nowhere clear: where it belongs, for the checker to say what it meets.
    let &(_, leg) = all.first()?;
    Some(Spot {
        leg,
        first_side: true,
        start: floor_whole(near(leg).0),
        length: wanted.along(leg),
        clear: false,
    })
}

/// The canvas without its margin and padding.
fn within(canvas: Rect, border: Sides) -> Rect {
    rect(
        add(i64::from(canvas.x0), border.left),
        add(i64::from(canvas.y0), border.top),
        sub(i64::from(canvas.x1), border.right),
        sub(i64::from(canvas.y1), border.bottom),
    )
}

/// The room inside the padding, widened or deepened past the canvas by a label's size.
fn opened(canvas: Rect, inner: Rect, wanted: &Wanted<'_>) -> Rect {
    rect(
        i64::from(inner.x0),
        i64::from(inner.y0),
        add(i64::from(canvas.x1), wanted.text.width),
        add(i64::from(canvas.y1), wanted.text.height()),
    )
}

/// The clear place for a label, or else the place it belongs.
fn spot(
    out: &Out,
    containers: &dyn Fn(usize) -> bool,
    canvas: Rect,
    wanted: &Wanted<'_>,
    apart: bool,
) -> Option<Spot> {
    if let Some(to) = wanted.end {
        return end_spot(out, containers, canvas, wanted, to, apart);
    }
    let all = legs(wanted.points);
    let preferred = wanted.forced.unwrap_or(wanted.leg);
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by_key(|&i| {
        let leg = all.get(i);
        (
            i != preferred,
            leg.is_some_and(|l| !l.level()),
            leg.map_or(Reverse(0), |l| Reverse(l.length())),
        )
    });
    if wanted.forced.is_some() {
        order.truncate(1);
    }
    let centre = |leg: Leg, i: usize, free: (i64, i64)| {
        let home = wanted.home.filter(|_| i == wanted.leg);
        let (a, b) = home.map_or(free, |(a, b)| (a.max(free.0), b.min(free.1)));
        sub(half(add(a, b)), half(wanted.along(leg)))
    };
    // The full margins first; then only the gap off each end; then a canvas that may be
    // widened or deepened, which a label beside a line at its edge needs. The padding is
    // used only where nothing inside it has a place, and the figure is then given room there.
    let inner = within(canvas, wanted.border);
    let open = opened(canvas, inner, wanted);
    let padding = (wanted.side.is_none() && wanted.outer_sides.is_none()).then_some(canvas);
    // When placing along a self-loop's outer arc, try the preferred crown leg with both full
    // margin and tight gap before falling back to shorter stub legs.
    if wanted.outer_sides.is_some()
        && let Some(&leg) = all.get(preferred)
    {
        let length = wanted.along(leg);
        for (margin, canvas) in [
            (wanted.margin, inner),
            (wanted.gap, inner),
            (wanted.gap, open),
        ] {
            let margin = if leg.level() { margin } else { wanted.gap };
            let free = wanted.free(leg, margin);
            for &first_side in wanted.sides_for(preferred) {
                let blocked = forbidden(out, containers, canvas, wanted, leg, first_side);
                let at = clear_start(
                    centre(leg, preferred, free),
                    free.0,
                    sub(free.1, length),
                    &blocked,
                );
                if let Some(start) = at {
                    return Some(Spot {
                        leg,
                        first_side,
                        start,
                        length,
                        clear: true,
                    });
                }
            }
        }
    }
    let passes = [
        Some((wanted.margin, inner)),
        Some((wanted.gap, inner)),
        Some((wanted.gap, open)),
        padding.map(|canvas| (wanted.gap, canvas)),
    ];
    for (margin, canvas) in passes.into_iter().flatten() {
        for &i in &order {
            let Some(&leg) = all.get(i) else { continue };
            let margin = if leg.level() { margin } else { wanted.gap };
            let free = wanted.free(leg, margin);
            let length = wanted.along(leg);
            for &first_side in wanted.sides_for(i) {
                let blocked = forbidden(out, containers, canvas, wanted, leg, first_side);
                let at = clear_start(centre(leg, i, free), free.0, sub(free.1, length), &blocked);
                if let Some(start) = at {
                    return Some(Spot {
                        leg,
                        first_side,
                        start,
                        length,
                        clear: true,
                    });
                }
            }
        }
    }
    let &leg = all.get(preferred.min(all.len().checked_sub(1)?))?;
    let free = wanted.free(leg, wanted.gap);
    let length = wanted.along(leg).min(sub(free.1, free.0).max(0));
    let start = if length < wanted.along(leg) {
        free.0.min(free.1)
    } else {
        centre(leg, preferred, free)
    };
    Some(Spot {
        leg,
        first_side: true,
        start: floor_whole(start),
        length,
        clear: false,
    })
}

/// Whether a self-loop's middle label and end labels all fit cleanly along its outer arc
/// (`outer_sides`), placing the middle label on the crown first. Nothing is added to `out`.
pub(crate) fn fits_outer_arc(
    out: &mut Out,
    containers: &dyn Fn(usize) -> bool,
    canvas: Rect,
    label: &Wanted<'_>,
    ends: &[Wanted<'_>],
    outer_sides: [bool; 4],
) -> bool {
    let before = out.items.len();
    for apart in [true, false] {
        let mut order: Vec<Wanted<'_>> = Vec::with_capacity(ends.len().saturating_add(1));
        order.push(Wanted {
            outer_sides: Some(outer_sides),
            ..*label
        });
        for end in ends {
            order.push(Wanted {
                outer_sides: Some(outer_sides),
                ..*end
            });
        }
        let all = order.iter().all(|wanted| {
            let Some(spot) = spot(out, containers, canvas, wanted, apart).filter(|s| s.clear)
            else {
                return false;
            };
            let slot = wanted.room(spot);
            out.items.push(Item {
                role: Role::Label,
                rect: slot,
                slot,
                parent: None,
                edge: wanted.edge,
            });
            true
        });
        out.items.truncate(before);
        if all {
            return true;
        }
    }
    false
}

/// How a line's own label and those of its ends all find a place: the one side of the line
/// they all fit on, else any, and whether the ends must go in first. Nothing is added.
pub(crate) fn together(
    out: &mut Out,
    containers: &dyn Fn(usize) -> bool,
    canvas: Rect,
    label: &Wanted<'_>,
    ends: &[Wanted<'_>],
) -> (Option<bool>, bool) {
    let before = out.items.len();
    let ways = [
        (Some(true), false),
        (Some(false), false),
        (Some(true), true),
        (Some(false), true),
        (None, false),
        (None, true),
    ];
    // First a way that leaves no label of an end reading as another line's.
    for apart in [true, false] {
        for (side, ends_first) in ways {
            let mut order: Vec<&Wanted<'_>> = ends.iter().collect();
            order.insert(if ends_first { order.len() } else { 0 }, label);
            let all = order.into_iter().all(|wanted| {
                let wanted = Wanted { side, ..*wanted };
                let Some(spot) = spot(out, containers, canvas, &wanted, apart).filter(|s| s.clear)
                else {
                    return false;
                };
                let slot = wanted.room(spot);
                out.items.push(Item {
                    role: Role::Label,
                    rect: slot,
                    slot,
                    parent: None,
                    edge: wanted.edge,
                });
                true
            });
            out.items.truncate(before);
            if all {
                return (side, ends_first);
            }
        }
    }
    (None, false)
}

/// A label as it would be drawn at a spot: its room, its ink and each line with where it goes.
struct Drawn<'a> {
    slot: Rect,
    ink: Rect,
    lines: Vec<(&'a Line, i64, i64)>,
    /// The length of the whole text along the leg.
    whole: i64,
}

fn drawn<'a>(wanted: &Wanted<'a>, spot: Spot) -> Drawn<'a> {
    let text = wanted.text;
    let slot = wanted.room(spot);
    // Where the whole text goes: the slot, unless the leg is too short for it.
    let (across_from, across_to) = wanted.band(spot.leg, spot.first_side);
    let whole = wanted.along(spot.leg);
    let start = sub(add(spot.start, half(spot.length)), half(whole));
    let full = if spot.leg.level() {
        rect(start, across_from, add(start, whole), across_to)
    } else {
        rect(across_from, start, across_to, add(start, whole))
    };
    let flush = match (spot.leg.level(), spot.first_side) {
        (true, _) => Flush::Center,
        (false, true) => Flush::Left,
        (false, false) => Flush::Right,
    };
    let (left, width) = (
        i64::from(full.x0),
        sub(i64::from(full.x1), i64::from(full.x0)),
    );
    // The baseline keeps to whole units, and toward the line's own side of the box.
    let baseline = floor_whole(add(i64::from(full.y0), text.above));
    let visible_width = sub(width, add(text.overhang.0, text.overhang.1));
    let mut ink: Option<Rect> = None;
    let mut placed = Vec::new();
    for (line, down, visible) in &text.lines {
        let inner = add(left, text.overhang.0);
        let x = match flush {
            Flush::Left => inner,
            Flush::Center => add(inner, half(sub(visible_width, *visible))),
            Flush::Right => add(inner, sub(visible_width, *visible)),
        };
        let y = add(baseline, *down);
        if line.unfitted.x0 < line.unfitted.x1 && line.unfitted.y0 < line.unfitted.y1 {
            let r = rect(
                add(x, i64::from(line.unfitted.x0)),
                add(y, i64::from(line.unfitted.y0)),
                add(x, i64::from(line.unfitted.x1)),
                add(y, i64::from(line.unfitted.y1)),
            );
            ink = Some(ink.map_or(r, |i| {
                rect(
                    i64::from(i.x0.min(r.x0)),
                    i64::from(i.y0.min(r.y0)),
                    i64::from(i.x1.max(r.x1)),
                    i64::from(i.y1.max(r.y1)),
                )
            }));
        }
        placed.push((line, x, y));
    }
    let ink = ink.unwrap_or_else(|| {
        rect(
            i64::from(slot.x0),
            i64::from(slot.y0),
            i64::from(slot.x0),
            i64::from(slot.y0),
        )
    });
    Drawn {
        slot,
        ink,
        lines: placed,
        whole,
    }
}

/// Appends the label and its glyphs. `containers` says which box items hold other boxes.
pub(crate) fn place(
    out: &mut Out,
    containers: &dyn Fn(usize) -> bool,
    canvas: &mut Rect,
    wanted: &Wanted<'_>,
) {
    let free = Wanted {
        side: None,
        outer_sides: None,
        ..*wanted
    };
    let constrained = wanted.side.is_some() || wanted.outer_sides.is_some();
    let pick = |apart| {
        spot(out, containers, *canvas, wanted, apart)
            .filter(|s| !constrained || s.clear)
            .or_else(|| spot(out, containers, *canvas, &free, apart))
    };
    let Some(spot) = pick(true).or_else(|| pick(false)) else {
        return;
    };
    let Drawn {
        slot,
        ink,
        lines: placed,
        whole,
    } = drawn(wanted, spot);
    // The baseline is rounded to a whole unit, so the slot reaches as high as the ink does.
    let slot = if spot.length == whole {
        rect(
            i64::from(slot.x0),
            i64::from(slot.y0.min(ink.y0.max(slot.y0.saturating_sub(1024)))),
            i64::from(slot.x1),
            i64::from(slot.y1),
        )
    } else {
        slot
    };
    if wanted.border == Sides::default() {
        widen(canvas, slot, wanted.margin);
    } else {
        keep_border(canvas, slot, wanted.border);
    }
    let parent = holder(out, containers, slot, ink);
    let index = out.push(
        Item {
            role: Role::Label,
            rect: ink,
            slot,
            parent,
            edge: wanted.edge,
        },
        wanted.end.map_or(ItemRef::EdgeLabel(wanted.number), |to| {
            ItemRef::EndLabel(wanted.number, to)
        }),
    );
    for (line, x, y) in placed {
        if !line.is_blank() {
            out.ops.push(draw::glyphs(index, line, x, y, wanted.color));
        }
    }
}

/// Places an edge label directly at top-left `(x, y)` (used for certified curved/direct edges
/// where the label stands clear of the actual curve midpoint rather than an orthogonal leg).
pub(crate) fn place_at(out: &mut Out, text: &Text, x: i64, y: i64, number: usize, color: Rgb8) {
    let slot = rect(x, y, add(x, text.width), add(y, text.height()));
    let base_y = i64::from(tympan_model::text::whole(crate::block::to_i32(add(
        y, text.above,
    ))));
    let mut ink: Option<(i64, i64, i64, i64)> = None;
    let mut placed = Vec::with_capacity(text.lines.len());
    for (line, down, _) in &text.lines {
        let lx = add(x, text.overhang.0);
        let ly = add(base_y, *down);
        let run = line.unfitted;
        if run.x0 < run.x1 && run.y0 < run.y1 {
            let (x0, y0) = (add(lx, i64::from(run.x0)), add(ly, i64::from(run.y0)));
            let (x1, y1) = (add(lx, i64::from(run.x1)), add(ly, i64::from(run.y1)));
            ink = Some(ink.map_or((x0, y0, x1, y1), |(a, b, c, d)| {
                (a.min(x0), b.min(y0), c.max(x1), d.max(y1))
            }));
        }
        placed.push((line, lx, ly));
    }
    let ink_rect = ink.map_or(slot, |(x0, y0, x1, y1)| rect(x0, y0, x1, y1));
    let slot = rect(
        i64::from(slot.x0.min(ink_rect.x0)),
        i64::from(slot.y0.min(ink_rect.y0)),
        i64::from(slot.x1.max(ink_rect.x1)),
        i64::from(slot.y1.max(ink_rect.y1)),
    );
    let index = out.push(
        Item {
            role: Role::Label,
            rect: ink_rect,
            slot,
            parent: None,
            edge: None,
        },
        ItemRef::EdgeLabel(number),
    );
    for (line, lx, ly) in placed {
        if !line.is_blank() {
            out.ops.push(draw::glyphs(index, line, lx, ly, color));
        }
    }
}

/// Grows the canvas for a label past the padding on its right or lower side, so that the
/// padding stays whole.
fn keep_border(canvas: &mut Rect, slot: Rect, border: Sides) {
    let inner = within(*canvas, border);
    if slot.x1 > inner.x1 {
        canvas.x1 = rect(0, 0, up_whole(add(i64::from(slot.x1), border.right)), 0).x1;
    }
    if slot.y1 > inner.y1 {
        canvas.y1 = rect(0, 0, 0, up_whole(add(i64::from(slot.y1), border.bottom))).y1;
    }
}

/// Grows the canvas for a label the author moved, or one placed with no border to keep, its right or lower edge: room there as
/// much as the label keeps from the ends of a leg twice.
fn widen(canvas: &mut Rect, slot: Rect, margin: i64) {
    let edge = add(margin, margin);
    if slot.x1 > canvas.x1 {
        canvas.x1 = rect(0, 0, up_whole(add(i64::from(slot.x1), edge)), 0).x1;
    }
    if slot.y1 > canvas.y1 {
        canvas.y1 = rect(0, 0, 0, up_whole(add(i64::from(slot.y1), edge))).y1;
    }
}

/// The innermost container that holds the whole of a label.
fn holder(out: &Out, containers: &dyn Fn(usize) -> bool, slot: Rect, ink: Rect) -> Option<usize> {
    out.items
        .iter()
        .enumerate()
        .rev()
        .find(|(i, item)| {
            item.role == Role::Box
                && containers(*i)
                // Inside its border: a label on the border is not inside it.
                && tympan_kernel::geom::contains(item.slot, slot)
                && tympan_kernel::geom::contains(item.slot, ink)
        })
        .map(|(i, _)| i)
}

/// Moves a placed label by the author's offset. Every label is placed first, so that a nudge
/// moves no other.
pub(crate) fn nudge(
    out: &mut Out,
    containers: &dyn Fn(usize) -> bool,
    canvas: &mut Rect,
    (index, margin): (usize, i64),
    (dx, dy): (i64, i64),
) {
    let shift = |r: Rect| {
        rect(
            add(i64::from(r.x0), dx),
            add(i64::from(r.y0), dy),
            add(i64::from(r.x1), dx),
            add(i64::from(r.y1), dy),
        )
    };
    let Some(&old) = out.items.get(index) else {
        return;
    };
    let (slot, ink) = (shift(old.slot), shift(old.rect));
    let parent = holder(out, containers, slot, ink);
    widen(canvas, slot, margin);
    if let Some(item) = out.items.get_mut(index) {
        (item.slot, item.rect, item.parent) = (slot, ink, parent);
    }
    for op in out.ops.iter_mut().filter(|op| op.item == index) {
        if let OpKind::Glyphs { origin, .. } = &mut op.kind {
            origin.x = to_i32(add(i64::from(origin.x), dx));
            origin.y = to_i32(add(i64::from(origin.y), dy));
        }
    }
}
