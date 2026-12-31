//! Compares the route rules and `crossings` with an oracle written from the kernel RFC, over
//! generated scenes that mix well drawn routes with broken ones. The oracle shares no arithmetic
//! with the kernel: an item is the set of columns and the set of rows of unit cells it covers,
//! and every definition is restated on those sets. A cell is one scene unit, so "closer than a
//! unit" is "touching once one of the two is grown by a cell", and the amounts are found by
//! moving one of them a cell at a time. The kernel is given the scenes in sub-units. The
//! generator is seeded, so a failure repeats.

use tympan_kernel::{
    Allow, Edge, Finding, INK_GAP, Item, Rect, Role, Rule, Scene, admit, check, crossings,
};

/// (rank of the rule, a, b, dx, dy): tuples sort in report order.
type Row = (usize, usize, Option<usize>, i32, i32);

const THROUGH_BOX: usize = 0;
const OVERLAP: usize = 1;
const OVER_LABEL: usize = 2;
const BROKEN: usize = 3;
const UNUSED: usize = 4;
const RULES: [Rule; 5] = [
    Rule::EdgeThroughBox,
    Rule::EdgeOverlap,
    Rule::EdgeOverLabel,
    Rule::RouteBroken,
    Rule::UnusedAllow,
];

// ---- the oracle -------------------------------------------------------------------------

/// The unit cells of a rectangle: bit `n` of `columns` is the column `[n, n + 1)`.
#[derive(Clone, Copy, PartialEq)]
struct Cells {
    columns: u64,
    rows: u64,
}

fn run_of(low: i32, high: i32) -> u64 {
    (low..high).fold(0, |set, n| set | (1_u64 << n))
}

fn cells(r: Rect) -> Cells {
    let (columns, rows) = (run_of(r.x0, r.x1), run_of(r.y0, r.y1));
    if columns == 0 || rows == 0 {
        Cells {
            columns: 0,
            rows: 0,
        }
    } else {
        Cells { columns, rows }
    }
}

fn common(a: Cells, b: Cells) -> Option<(i32, i32)> {
    let (columns, rows) = (a.columns & b.columns, a.rows & b.rows);
    (columns != 0 && rows != 0).then(|| (count(columns), count(rows)))
}

/// How many cells `a` has to move along the line, the shorter way, to share none with `b` when
/// each cell of `a` also counts the `grown` cells on both sides.
fn shift(a: u64, b: u64, grown: u32) -> i32 {
    // In the middle of the word: what a move pushes out of it could not have met `b`.
    let (a, b) = (u128::from(a) << 32, u128::from(b) << 32);
    let reach = |set: u128| (0..=grown).fold(set, |all, n| all | (set << n) | (set >> n));
    (0..96)
        .find(|&n| reach(a << n) & b == 0 || reach(a >> n) & b == 0)
        .unwrap()
}

/// The two shifts that would part `a` from `b` by `grown` cells, if they are nearer than that:
/// each axis alone.
fn nearer(a: Cells, b: Cells, grown: u32) -> Option<(i32, i32)> {
    let (dx, dy) = (
        shift(a.columns, b.columns, grown),
        shift(a.rows, b.rows, grown),
    );
    (dx > 0 && dy > 0).then_some((dx, dy))
}

fn count(set: u64) -> i32 {
    i32::try_from(set.count_ones()).unwrap()
}

fn first_of(set: u64) -> u32 {
    set.trailing_zeros()
}

fn last_of(set: u64) -> u32 {
    63 - set.leading_zeros()
}

/// A segment seen along itself: the cells along its length, and across it.
#[derive(Clone, Copy)]
struct Stroke {
    lies_across: bool,
    along: u64,
    width: u64,
}

fn stroke(r: Rect) -> Option<Stroke> {
    let c = cells(r);
    let lies_across = match count(c.columns).cmp(&count(c.rows)) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => return None,
    };
    let (along, width) = if lies_across {
        (c.columns, c.rows)
    } else {
        (c.rows, c.columns)
    };
    (width != 0).then_some(Stroke {
        lies_across,
        along,
        width,
    })
}

/// The end of `a` (false: low, true: high) at which `a` and `b` form a corner, if they do: one
/// lies across and one down, equally wide, and what they share is, in each, a whole end as long
/// as the width.
fn corner(a: Rect, b: Rect) -> Option<bool> {
    let (s, t) = (stroke(a)?, stroke(b)?);
    let (ca, cb) = (cells(a), cells(b));
    let shared = Cells {
        columns: ca.columns & cb.columns,
        rows: ca.rows & cb.rows,
    };
    let square = count(shared.columns) == count(s.width) && count(shared.rows) == count(s.width);
    if s.lies_across == t.lies_across || count(s.width) != count(t.width) || !square {
        return None;
    }
    let end_of = |seg: Stroke| {
        let used = if seg.lies_across {
            shared.columns
        } else {
            shared.rows
        };
        if first_of(used) == first_of(seg.along) {
            Some(false)
        } else if last_of(used) == last_of(seg.along) {
            Some(true)
        } else {
            None
        }
    };
    end_of(t)?;
    end_of(s)
}

/// Whether the whole of one end of the segment lies on a side of the box: every cell just beyond
/// the end is the box's, or (from inside) every last cell of the segment is and none beyond.
fn on_side(segment: Rect, high: bool, boxed: Rect, inside_too: bool) -> bool {
    let Some(s) = stroke(segment) else {
        return false;
    };
    let b = cells(boxed);
    let (along, across) = if s.lies_across {
        (b.columns, b.rows)
    } else {
        (b.rows, b.columns)
    };
    let (last, beyond) = if high {
        let n = last_of(s.along);
        (1_u64 << n, 1_u64 << (n + 1))
    } else {
        let n = first_of(s.along);
        (1_u64 << n, 1_u64 << (n - 1))
    };
    let beside = across & s.width == s.width;
    let from_outside = along & beyond != 0 && along & last == 0;
    let from_inside = along & last != 0 && along & beyond == 0;
    beside && (from_outside || (inside_too && from_inside))
}

/// Whether `h` lies across, `v` down, and each has at least its own width of cells beyond the
/// other on both sides.
fn crosses(h: Rect, v: Rect) -> bool {
    let (Some(a), Some(d)) = (stroke(h), stroke(v)) else {
        return false;
    };
    let past = |long: u64, over: u64, width: u64| {
        let before = long & ((1_u64 << first_of(over)) - 1);
        let after = long >> (last_of(over) + 1);
        count(before) >= count(width) && count(after) >= count(width)
    };
    a.lies_across
        && !d.lies_across
        && past(a.along, d.width, a.width)
        && past(d.along, a.width, d.width)
}

fn is_ancestor(scene: &Scene, a: usize, mut d: usize) -> bool {
    while let Some(p) = scene.items[d].parent {
        if p == a {
            return true;
        }
        d = p;
    }
    false
}

/// What item `i` of an edge's ends is on: whether the first and the last segment reach their
/// boxes.
fn ends(scene: &Scene, edge: Edge) -> (bool, bool) {
    let last = edge.first + edge.count - 1;
    let from_inside = is_ancestor(scene, edge.from, edge.to);
    let to_inside = is_ancestor(scene, edge.to, edge.from);
    let from = scene.items[edge.from].rect;
    let to = scene.items[edge.to].rect;
    let head = scene.items[edge.first].rect;
    let tail = scene.items[last].rect;
    if edge.count == 1 {
        let starts: Vec<bool> = [false, true]
            .into_iter()
            .filter(|e| on_side(head, *e, from, from_inside))
            .collect();
        let arrives = [false, true].into_iter().any(|e| {
            on_side(head, e, to, to_inside) && (starts.is_empty() || starts.contains(&!e))
        });
        (!starts.is_empty(), arrives)
    } else {
        let free = |seg: Rect, next: Rect, boxed: Rect, inside: bool| {
            [false, true]
                .into_iter()
                .any(|e| on_side(seg, e, boxed, inside) && corner(seg, next) != Some(e))
        };
        (
            free(head, scene.items[edge.first + 1].rect, from, from_inside),
            free(tail, scene.items[last - 1].rect, to, to_inside),
        )
    }
}

/// Whether two edges ask for one trunk and share a box at one end.
fn one_trunk(a: Edge, b: Edge) -> bool {
    a.trunk.is_some() && a.trunk == b.trunk && (a.from == b.from || a.to == b.to)
}

/// The segments of an edge, from the end asked for.
fn legs(edge: Edge, from_start: bool) -> Vec<usize> {
    let mut run: Vec<usize> = (edge.first..edge.first + edge.count).collect();
    if !from_start {
        run.reverse();
    }
    run
}

/// Whether every cell of `inner` is one of `outer`'s.
fn covers(outer: Rect, inner: Rect) -> bool {
    outer.x0 <= inner.x0 && outer.y0 <= inner.y0 && inner.x1 <= outer.x1 && inner.y1 <= outer.y1
}

/// The pairs of segments, of `a` and of `b`, that run as one line from the given end.
fn as_one(scene: &Scene, a: Edge, b: Edge, from_start: bool) -> Vec<(usize, usize)> {
    let shared = if from_start {
        a.from == b.from
    } else {
        a.to == b.to
    };
    let (one, two) = (legs(a, from_start), legs(b, from_start));
    let at = |n: usize| scene.items[n].rect;
    let held = |x: usize, y: usize| covers(at(x), at(y));
    let same = one
        .iter()
        .zip(&two)
        .take_while(|&(&x, &y)| held(x, y) && held(y, x))
        .count();
    let one_port = held(one[0], two[0]) || held(two[0], one[0]);
    if !shared || (same == 0 && !one_port) {
        return Vec::new();
    }
    let mut pairs = Vec::new();
    for &x in one.iter().take(same + 1) {
        for &y in two.iter().take(same + 1) {
            pairs.push((x, y));
        }
    }
    if let (Some(&x), Some(&y)) = (one.get(same), two.get(same)) {
        if held(y, x) {
            pairs.extend(one.get(same + 1).map(|&next| (next, y)));
        }
        if held(x, y) {
            pairs.extend(two.get(same + 1).map(|&next| (x, next)));
        }
    }
    pairs
}

/// The segments an item stands on: itself, or the first and last one a mark meets.
fn stands_on(scene: &Scene, i: usize) -> Vec<usize> {
    let item = scene.items[i];
    if item.role == Role::Segment {
        return vec![i];
    }
    let edge = scene.edges[item.edge.unwrap()];
    let met: Vec<usize> = legs(edge, true)
        .into_iter()
        .filter(|&s| common(cells(item.rect), cells(scene.items[s].rect)).is_some())
        .collect();
    met.first().into_iter().chain(met.last()).copied().collect()
}

/// Whether item `i` is the head of its edge at the given end.
fn head_at(scene: &Scene, i: usize, from_start: bool) -> bool {
    let item = scene.items[i];
    let edge = scene.edges[item.edge.unwrap()];
    let (leg, boxed) = if from_start {
        (edge.first, edge.from)
    } else {
        (edge.first + edge.count - 1, edge.to)
    };
    item.role == Role::Mark
        && common(cells(item.rect), cells(scene.items[leg].rect)).is_some()
        && nearer(cells(item.rect), cells(scene.items[boxed].rect), 1).is_some()
}

/// Whether items `i` and `j` are where two edges of one trunk run as one line.
fn share_trunk(scene: &Scene, i: usize, j: usize) -> bool {
    let (x, y) = (scene.items[i], scene.items[j]);
    let (a, b) = (scene.edges[x.edge.unwrap()], scene.edges[y.edge.unwrap()]);
    if a.trunk.is_none() || a.trunk != b.trunk {
        return false;
    }
    let is_head = |k: usize| head_at(scene, k, true) || head_at(scene, k, false);
    let port = |from_start| !as_one(scene, a, b, from_start).is_empty();
    let same = x.rect == y.rect;
    // A head of `m`, against what item `other` of `theirs` stands on.
    let head_over = |m: usize, mine: Edge, other: usize, theirs: Edge| {
        let on = stands_on(scene, other);
        let within = |from_start: bool| {
            let run = as_one(scene, theirs, mine, from_start);
            let p = legs(theirs, from_start)
                .iter()
                .zip(legs(mine, from_start))
                .take_while(|&(&s, t)| scene.items[s].rect == scene.items[t].rect)
                .count();
            !run.is_empty()
                && on
                    .iter()
                    .all(|&s| legs(theirs, from_start).iter().take(p + 1).any(|&t| t == s))
        };
        let arriving = head_at(scene, m, false) && within(false);
        let twin = (0..scene.items.len()).any(|k| {
            let other_mark = scene.items[k];
            other_mark.role == Role::Mark
                && other_mark.edge == scene.items[other].edge
                && other_mark.rect == scene.items[m].rect
        });
        !on.is_empty() && (arriving || (twin && within(true)))
    };
    match (is_head(i), is_head(j)) {
        (true, true) => {
            (same && (port(true) || port(false)))
                || (port(false) && head_at(scene, i, false) && head_at(scene, j, false))
        }
        (true, false) => head_over(i, a, j, b),
        (false, true) => head_over(j, b, i, a),
        (false, false) => {
            let pairs: Vec<_> = [as_one(scene, a, b, true), as_one(scene, a, b, false)].concat();
            let (one, two) = (stands_on(scene, i), stands_on(scene, j));
            !one.is_empty()
                && !two.is_empty()
                && one
                    .iter()
                    .all(|&s| two.iter().all(|&t| pairs.contains(&(s, t))))
        }
    }
}

fn painted(item: &Item) -> bool {
    matches!(item.role, Role::Segment | Role::Mark)
}

/// The cells that must lie between item `i` of a route and box `j`: one, but none where the two
/// are meant to meet, which is the route's mark or end segment at the box it joins.
fn apart_from(scene: &Scene, i: usize, j: usize) -> u32 {
    let item = scene.items[i];
    let edge = scene.edges[item.edge.unwrap()];
    let joined = if item.role == Role::Mark {
        [edge.from, edge.to].contains(&j)
    } else {
        [
            (edge.first, edge.from),
            (edge.first + edge.count - 1, edge.to),
        ]
        .contains(&(i, j))
    };
    u32::from(!joined)
}

/// Every violation of a route rule, excused or not.
fn violations(scene: &Scene) -> Vec<Row> {
    let mut out = Vec::new();
    for (i, item) in scene.items.iter().enumerate().filter(|(_, x)| painted(x)) {
        let e = item.edge.unwrap();
        let edge = scene.edges[e];
        let ink = cells(item.rect);
        for (j, other) in scene.items.iter().enumerate() {
            match other.role {
                Role::Box => {
                    let around = is_ancestor(scene, j, edge.from) || is_ancestor(scene, j, edge.to);
                    let met = if !around {
                        nearer(ink, cells(other.rect), apart_from(scene, i, j))
                    } else if item.role == Role::Segment {
                        // The first side of the border that the segment runs along.
                        sides_along(item.rect, other.rect, other.slot)
                            .into_iter()
                            .find_map(|side| nearer(ink, cells(side), 1))
                    } else {
                        None
                    };
                    if let Some((dx, dy)) = met {
                        out.push((THROUGH_BOX, i, Some(j), dx, dy));
                    }
                }
                Role::Label => {
                    // The room: all the columns and rows from the first to the last of either.
                    let (r, s) = (other.rect, other.slot);
                    let room = Rect {
                        x0: r.x0.min(s.x0),
                        y0: r.y0.min(s.y0),
                        x1: r.x1.max(s.x1),
                        y1: r.y1.max(s.y1),
                    };
                    if let Some((dx, dy)) = nearer(ink, cells(room), 1) {
                        out.push((OVER_LABEL, i, Some(j), dx, dy));
                    }
                }
                Role::Curve => {}
                Role::Segment | Role::Mark => {
                    let f = other.edge.unwrap();
                    let segments = item.role == Role::Segment && other.role == Role::Segment;
                    let crossing = segments
                        && (crosses(item.rect, other.rect) || crosses(other.rect, item.rect));
                    if i < j
                        && e != f
                        && !share_trunk(scene, i, j)
                        && !crossing
                        && let Some((dx, dy)) = nearer(ink, cells(other.rect), 1)
                    {
                        out.push((OVERLAP, i, Some(j), dx, dy));
                    }
                }
            }
        }
        let own = |s: &usize| (edge.first..edge.first + edge.count).contains(s);
        if item.role == Role::Mark {
            let on = stands_on(scene, i);
            if on.is_empty() {
                out.push((BROKEN, i, None, 0, 0));
                continue;
            }
            let (lo, hi) = (on[0], *on.last().unwrap());
            let touches_or_meets = |a: Rect, b: Rect| {
                let gx = (b.x0 - a.x1).max(a.x0 - b.x1);
                let gy = (b.y0 - a.y1).max(a.y0 - b.y1);
                (gx <= 0 && gy <= 0).then(|| common(cells(a), cells(b)).unwrap_or((0, 0)))
            };
            for (j, other) in scene.items.iter().enumerate() {
                if other.edge != item.edge {
                    continue;
                }
                match other.role {
                    Role::Segment => {
                        if (j < hi.saturating_sub(1) || j > lo + 1)
                            && let Some((dx, dy)) = touches_or_meets(item.rect, other.rect)
                        {
                            out.push((BROKEN, i, Some(j), dx, dy));
                        }
                    }
                    Role::Mark => {
                        if j > i {
                            let on2 = stands_on(scene, j);
                            if !on2.is_empty() {
                                let (lo2, hi2) = (on2[0], *on2.last().unwrap());
                                let disjoint = hi < lo2 || hi2 < lo;
                                let any_head = head_at(scene, i, true)
                                    || head_at(scene, i, false)
                                    || head_at(scene, j, true)
                                    || head_at(scene, j, false);
                                if (disjoint || any_head)
                                    && let Some((dx, dy)) = touches_or_meets(item.rect, other.rect)
                                {
                                    out.push((BROKEN, i, Some(j), dx, dy));
                                }
                            }
                        }
                    }
                    Role::Box | Role::Label | Role::Curve => {}
                }
            }
            continue;
        }
        for j in (i + 1..scene.items.len()).filter(own) {
            if j == i + 1 {
                if corner(item.rect, scene.items[j].rect).is_none() {
                    out.push((BROKEN, i, Some(j), 0, 0));
                }
            } else if let Some((dx, dy)) = common(ink, cells(scene.items[j].rect)) {
                out.push((BROKEN, i, Some(j), dx, dy));
            }
        }
    }
    for edge in &scene.edges {
        let (starts, arrives) = ends(scene, *edge);
        if !starts {
            out.push((BROKEN, edge.first, Some(edge.from), 0, 0));
        }
        if !arrives {
            out.push((BROKEN, edge.first + edge.count - 1, Some(edge.to), 0, 0));
        }
    }
    out.sort_unstable();
    // A self-loop can miss its one box at both ends: one finding.
    out.dedup();
    out
}

fn oracle_crossings(scene: &Scene) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (i, a) in scene.items.iter().enumerate() {
        for (j, b) in scene.items.iter().enumerate() {
            if i != j
                && a.role == Role::Segment
                && b.role == Role::Segment
                && a.edge != b.edge
                && crosses(a.rect, b.rect)
            {
                let (e, f) = (a.edge.unwrap(), b.edge.unwrap());
                out.push((e.min(f), e.max(f)));
            }
        }
    }
    out.sort_unstable();
    out
}

/// The scene in sub-units, a cell to the unit.
fn in_sub_units(scene: &Scene) -> Scene {
    let grow = |r: Rect| Rect {
        x0: r.x0 * INK_GAP,
        y0: r.y0 * INK_GAP,
        x1: r.x1 * INK_GAP,
        y1: r.y1 * INK_GAP,
    };
    let mut out = scene.clone();
    out.canvas = grow(out.canvas);
    for item in &mut out.items {
        item.rect = grow(item.rect);
        item.slot = grow(item.slot);
    }
    out
}

/// The sides of the border between `outer` and `inner` that run the way the segment does: top
/// and bottom for one that is not higher than wide, left and right for one not wider than high.
fn sides_along(segment: Rect, outer: Rect, inner: Rect) -> Vec<Rect> {
    let (wide, high) = (segment.x1 - segment.x0, segment.y1 - segment.y0);
    let mut sides = Vec::new();
    if wide >= high {
        sides.push(Rect {
            y1: inner.y0,
            ..outer
        });
        sides.push(Rect {
            y0: inner.y1,
            ..outer
        });
    }
    if high >= wide {
        sides.push(Rect {
            x1: inner.x0,
            ..outer
        });
        sides.push(Rect {
            x0: inner.x1,
            ..outer
        });
    }
    sides
}

fn rank(rule: Rule) -> Option<usize> {
    RULES.iter().position(|r| *r == rule)
}

fn oracle(scene: &Scene, all: &[Row]) -> Vec<Row> {
    let names = |allow: &Allow, v: &Row| {
        let mut named: Vec<usize> = std::iter::once(allow.a).chain(allow.b).collect();
        let mut hit: Vec<usize> = std::iter::once(v.1).chain(v.2).collect();
        named.sort_unstable();
        hit.sort_unstable();
        allow.rule == RULES[v.0] && named == hit
    };
    let mut out: Vec<Row> = all
        .iter()
        .filter(|v| !scene.allows.iter().any(|a| names(a, v)))
        .copied()
        .collect();
    for (k, allow) in scene.allows.iter().enumerate() {
        if !all.iter().any(|v| names(allow, v)) {
            out.push((UNUSED, k, None, 0, 0));
        }
    }
    out
}

// ---- the generator ----------------------------------------------------------------------

/// xorshift64.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(n).unwrap()).unwrap()
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    fn within(&mut self, low: i32, high: i32) -> i32 {
        low + i32::try_from(self.below(usize::try_from(high - low).unwrap() + 1)).unwrap()
    }
}

/// Four places for a box, `[x, x + 10)` by `[y, y + 10)`, with gaps of 16 between them.
const SITES: [(i32, i32); 4] = [(6, 6), (32, 6), (6, 32), (32, 32)];

/// The centre line of a route: the points it turns at, ends included.
type Path = Vec<(i32, i32)>;

/// A way from site `a` to site `b` (indexes into [`SITES`]), usually a good one. `lane` picks
/// the lines inside the boxes' sides and gaps that the route uses.
fn path(random: &mut Random, a: usize, b: usize) -> Path {
    let (ax, ay) = SITES[a];
    let (bx, by) = SITES[b];
    // Offsets at which a stroke of width 2 stays within a side.
    let (p, q) = (random.within(1, 9), random.within(1, 9));
    let gap = random.within(2, 14);
    if a == b {
        // A U out of the right side.
        let (low, high) = (random.within(1, 4), random.within(6, 9));
        let out = ax + 10 + random.within(2, 8);
        return vec![
            (ax + 10, ay + low),
            (out, ay + low),
            (out, ay + high),
            (ax + 10, ay + high),
        ];
    }
    if ay == by {
        let (left, right) = if ax < bx {
            (ax + 10, bx)
        } else {
            (ax, bx + 10)
        };
        if random.one_in(3) {
            // Over the top, or under, through a lane.
            let above = random.one_in(2);
            let lane = if above {
                random.within(2, 4)
            } else {
                ay + 10 + random.within(2, 8)
            };
            let side = if above { ay } else { ay + 10 };
            return vec![
                (ax + p, side),
                (ax + p, lane),
                (bx + q, lane),
                (bx + q, side),
            ];
        }
        if random.one_in(2) || p == q {
            return vec![(left, ay + p), (right, ay + p)];
        }
        let middle = left.min(right) + gap;
        return vec![
            (left, ay + p),
            (middle, ay + p),
            (middle, by + q),
            (right, by + q),
        ];
    }
    let (top, bottom) = if ay < by {
        (ay + 10, by)
    } else {
        (ay, by + 10)
    };
    if ax == bx {
        if random.one_in(2) || p == q {
            return vec![(ax + p, top), (ax + p, bottom)];
        }
        let middle = top.min(bottom) + gap;
        return vec![
            (ax + p, top),
            (ax + p, middle),
            (bx + q, middle),
            (bx + q, bottom),
        ];
    }
    // Diagonal: one elbow, or two through the horizontal gap.
    let near = if ax < bx { ax + 10 } else { ax };
    if random.one_in(2) {
        vec![(near, ay + p), (bx + q, ay + p), (bx + q, bottom)]
    } else {
        let middle = top.min(bottom) + gap;
        vec![
            (ax + p, top),
            (ax + p, middle),
            (bx + q, middle),
            (bx + q, bottom),
        ]
    }
}

/// The segment rectangles of a path at stroke width 2: a unit either side of the centre line,
/// and a unit further at each turn.
fn rects(path: &Path) -> Vec<Rect> {
    let n = path.len() - 1;
    (0..n)
        .map(|s| {
            let (from, to) = (path[s], path[s + 1]);
            let before = i32::from(s > 0);
            let after = i32::from(s + 1 < n);
            let span = |a: i32, b: i32| {
                if a < b {
                    (a - before, b + after)
                } else {
                    (b - after, a + before)
                }
            };
            if from.1 == to.1 {
                let (x0, x1) = span(from.0, to.0);
                Rect {
                    x0,
                    y0: from.1 - 1,
                    x1,
                    y1: from.1 + 1,
                }
            } else {
                let (y0, y1) = span(from.1, to.1);
                Rect {
                    x0: from.0 - 1,
                    y0,
                    x1: from.0 + 1,
                    y1,
                }
            }
        })
        .collect()
}

/// An arrowhead under the last stretch of a path, outside the box it arrives at.
fn head(path: &Path) -> Rect {
    let (from, to) = (path[path.len() - 2], path[path.len() - 1]);
    let along = |a: i32, b: i32| if a < b { (b - 3, b) } else { (b, b + 3) };
    if from.1 == to.1 {
        let (x0, x1) = along(from.0, to.0);
        Rect {
            x0,
            y0: to.1 - 2,
            x1,
            y1: to.1 + 2,
        }
    } else {
        let (y0, y1) = along(from.1, to.1);
        Rect {
            x0: to.0 - 2,
            y0,
            x1: to.0 + 2,
            y1,
        }
    }
}

fn item(role: Role, rect: Rect, parent: Option<usize>, edge: Option<usize>) -> Item {
    Item {
        role,
        rect,
        slot: rect,
        parent,
        edge,
    }
}

/// Moves one side of a rectangle by up to three units, keeping it well formed and inside the
/// cells the oracle can count.
fn nudge(random: &mut Random, r: &mut Rect) {
    let by = random.within(1, 3) * if random.one_in(2) { 1 } else { -1 };
    match random.below(6) {
        0 => r.x0 = (r.x0 + by).clamp(1, r.x1),
        1 => r.x1 = (r.x1 + by).clamp(r.x0, 62),
        2 => r.y0 = (r.y0 + by).clamp(1, r.y1),
        3 => r.y1 = (r.y1 + by).clamp(r.y0, 62),
        // The whole rectangle, across or down.
        4 => {
            let by = by.clamp(1 - r.x0, 62 - r.x1);
            (r.x0, r.x1) = (r.x0 + by, r.x1 + by);
        }
        _ => {
            let by = by.clamp(1 - r.y0, 62 - r.y1);
            (r.y0, r.y1) = (r.y0 + by, r.y1 + by);
        }
    }
}

fn generate(random: &mut Random) -> Scene {
    let mut items: Vec<Item> = SITES
        .iter()
        .map(|&(x, y)| {
            let rect = Rect {
                x0: x,
                y0: y,
                x1: x + 10,
                y1: y + 10,
            };
            item(Role::Box, rect, None, None)
        })
        .collect();
    // Sometimes the first site is a container, and its child the endpoint of some edges.
    let nested = random.one_in(4);
    if nested {
        let rect = Rect {
            x0: 9,
            y0: 9,
            x1: 13,
            y1: 13,
        };
        items.push(item(Role::Box, rect, Some(0), None));
        // The container has a border.
        let outer = items[0].rect;
        items[0].slot = Rect {
            x0: outer.x0 + 1,
            y0: outer.y0 + 1,
            x1: outer.x1 - 1,
            y1: outer.y1 - 1,
        };
    }
    for _ in 0..random.below(3) {
        let (x, y) = (random.within(1, 48), random.within(1, 48));
        let rect = Rect {
            x0: x,
            y0: y,
            x1: x + random.within(1, 8),
            y1: y + random.within(1, 4),
        };
        let mut label = item(Role::Label, rect, None, None);
        if random.one_in(4) {
            nudge(random, &mut label.slot);
        }
        items.push(label);
    }
    let mut edges: Vec<Edge> = Vec::new();
    let count = 1 + random.below(3);
    let shared = random.below(SITES.len());
    for e in 0..count {
        let trunked = random.one_in(3);
        let mut a = if trunked {
            shared
        } else {
            random.below(SITES.len())
        };
        let mut b = random.below(SITES.len());
        let (mut from, mut to) = (a, b);
        let mut points = path(random, a, b);
        if nested && random.one_in(3) {
            // Between the container's left side and the child, from inside; or from the child
            // out through the container to another box.
            let y = random.within(10, 12);
            if random.one_in(2) {
                (from, to) = (0, 4);
                points = vec![(6, y), (9, y)];
            } else {
                a = 0;
                b = 1;
                (from, to) = (4, b);
                points = vec![(13, y), (32, y)];
            }
            if random.one_in(2) {
                (from, to) = (to, from);
                points.reverse();
            }
        }
        if trunked && random.one_in(2) {
            // Run exactly as an earlier edge from the same box does.
            if let Some(prior) = edges.iter().position(|x| x.from == from) {
                let prior = edges[prior];
                to = prior.to;
                let copied: Vec<Item> = (prior.first..prior.first + prior.count)
                    .map(|i| Item {
                        edge: Some(e),
                        ..items[i]
                    })
                    .collect();
                edges.push(Edge {
                    from,
                    to,
                    first: items.len(),
                    ..prior
                });
                let mut copied = copied;
                if random.one_in(2) {
                    let k = random.below(copied.len());
                    let mut rect = copied[k].rect;
                    if rect.x1 - rect.x0 > rect.y1 - rect.y0 {
                        rect.x1 += random.within(1, 4);
                    } else {
                        rect.y1 += random.within(1, 4);
                    }
                    copied[k].rect = rect;
                    copied[k].slot = rect;
                }
                items.extend(copied);
                continue;
            }
        }
        let first = items.len();
        let segments = rects(&points);
        for &rect in &segments {
            items.push(item(Role::Segment, rect, None, Some(e)));
        }
        edges.push(Edge {
            from,
            to,
            first,
            count: segments.len(),
            trunk: trunked.then(|| u32::from(random.one_in(5))),
        });
        if random.one_in(2) {
            items.push(item(Role::Mark, head(&points), None, Some(e)));
        }
    }
    // Break about half the scenes, in one or two places.
    if random.one_in(2) {
        for _ in 0..=random.below(2) {
            let i = random.below(items.len());
            match random.below(8) {
                // Exchange the ends of an edge, or give it another box.
                0 => {
                    let e = random.below(edges.len());
                    let edge = &mut edges[e];
                    (edge.from, edge.to) = (edge.to, edge.from);
                    if random.one_in(2) {
                        edge.to = random.below(SITES.len());
                    }
                }
                _ if items[i].role == Role::Box => {}
                _ => {
                    let mut rect = items[i].rect;
                    nudge(random, &mut rect);
                    items[i].rect = rect;
                    items[i].slot = rect;
                }
            }
        }
    }
    let mut scene = Scene {
        canvas: Rect {
            x0: 0,
            y0: 0,
            x1: 63,
            y1: 63,
        },
        clearance: 0,
        items,
        edges,
        allows: Vec::new(),
        strokes: Vec::new(),
        groups: Vec::new(),
        curved: tympan_kernel::Curved::default(),
    };
    scene.allows = allows_for(random, &scene);
    scene
}

/// Exceptions that name real violations (some in the other order), and near misses.
fn allows_for(random: &mut Random, scene: &Scene) -> Vec<Allow> {
    let mut out = Vec::new();
    let every = random.one_in(4);
    for v in violations(scene) {
        if !every && !random.one_in(6) {
            continue;
        }
        let (mut a, mut b) = (v.1, v.2);
        if let Some(second) = b
            && random.one_in(2)
        {
            (a, b) = (second, Some(a));
        }
        let mut rule = RULES[v.0];
        if !every {
            match random.below(6) {
                0 => rule = RULES[random.below(UNUSED)],
                1 => a = random.below(scene.items.len()),
                2 => b = (!random.one_in(2)).then(|| random.below(scene.items.len())),
                _ => {}
            }
        }
        out.push(Allow { rule, a, b });
    }
    out
}

#[derive(Default)]
struct Reached {
    rules: [u32; RULES.len()],
    /// Of the G009 findings: a joint, a self-meeting, an end, a loose mark.
    breaks: [u32; 4],
    clean: u32,
    excused: u32,
    crossed: u32,
    marks: u32,
    trunks: u32,
    nested: u32,
}

#[test]
fn route_rules_agree_with_the_oracle() {
    let mut random = Random(0x7479_6d70_616e_0012);
    let mut reached = Reached::default();
    for case in 0..12_000 {
        let scene = generate(&mut random);
        let admitted = admit(in_sub_units(&scene)).unwrap();
        let findings: Vec<Finding> = check(&admitted);
        // The box and label rules have their own oracle.
        let got: Vec<Row> = findings
            .iter()
            .filter_map(|f| rank(f.rule).map(|r| (r, f.a, f.b, f.dx / INK_GAP, f.dy / INK_GAP)))
            .collect();
        let all = violations(&scene);
        assert_eq!(got, oracle(&scene, &all), "case {case}: {scene:?}");
        let crossed = crossings(&admitted);
        assert_eq!(crossed, oracle_crossings(&scene), "case {case}: {scene:?}");
        tally(&mut reached, &scene, &findings, &got, &all, &crossed);
    }
    // The comparison means nothing unless the generator reaches every outcome.
    let Reached {
        rules,
        breaks,
        clean,
        excused,
        crossed,
        marks,
        trunks,
        nested,
    } = reached;
    assert!(rules.iter().all(|&n| n > 100), "rules: {rules:?}");
    assert!(breaks.iter().all(|&n| n > 50), "breaks: {breaks:?}");
    assert!(clean > 600, "clean scenes: {clean}");
    assert!(excused > 100, "passed through exceptions: {excused}");
    assert!(crossed > 100, "clean scenes with a crossing: {crossed}");
    assert!(marks > 100, "overlaps with a mark: {marks}");
    assert!(trunks > 50, "clean scenes with a shared trunk: {trunks}");
    assert!(nested > 30, "clean scenes reaching an ancestor: {nested}");
}

fn tally(
    reached: &mut Reached,
    scene: &Scene,
    findings: &[Finding],
    got: &[Row],
    all: &[Row],
    crossed: &[(usize, usize)],
) {
    for row in got {
        reached.rules[row.0] += 1;
        if row.0 == BROKEN {
            let kind = match row.2 {
                None => 3,
                Some(j) if scene.items[j].role == Role::Box => 2,
                Some(j) if j == row.1 + 1 => 0,
                Some(_) => 1,
            };
            reached.breaks[kind] += 1;
        }
        if row.0 == OVERLAP
            && [Some(row.1), row.2]
                .iter()
                .any(|i| scene.items[i.unwrap()].role == Role::Mark)
        {
            reached.marks += 1;
        }
    }
    if !findings.is_empty() {
        return;
    }
    reached.clean += 1;
    reached.excused += u32::from(!all.is_empty());
    reached.crossed += u32::from(!crossed.is_empty());
    let edges = &scene.edges;
    reached.trunks += u32::from(
        edges
            .iter()
            .enumerate()
            .any(|(e, a)| edges[..e].iter().any(|b| one_trunk(*a, *b))),
    );
    reached.nested += u32::from(
        edges
            .iter()
            .any(|e| is_ancestor(scene, e.from, e.to) || is_ancestor(scene, e.to, e.from)),
    );
}
