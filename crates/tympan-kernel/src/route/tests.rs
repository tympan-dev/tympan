use alloc::vec;
use alloc::vec::Vec;

use super::*;
use crate::check;
use crate::scene::{Allow, admit};

/// The unit of these tests: one scene unit, which is also [`INK_GAP`].
const U: i32 = crate::INK_GAP;

/// A rectangle in scene units.
fn r(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
    Rect {
        x0: x0 * U,
        y0: y0 * U,
        x1: x1 * U,
        y1: y1 * U,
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

fn boxed(rect: Rect) -> Item {
    item(Role::Box, rect, None, None)
}

fn child(rect: Rect, parent: usize) -> Item {
    item(Role::Box, rect, Some(parent), None)
}

fn label(rect: Rect) -> Item {
    item(Role::Label, rect, None, None)
}

fn seg(e: usize, rect: Rect) -> Item {
    item(Role::Segment, rect, None, Some(e))
}

fn mark(e: usize, rect: Rect) -> Item {
    item(Role::Mark, rect, None, Some(e))
}

fn edge(from: usize, to: usize, first: usize, count: usize) -> Edge {
    Edge {
        from,
        to,
        first,
        count,
        trunk: None,
    }
}

fn scene(items: Vec<Item>, edges: Vec<Edge>) -> Scene {
    Scene {
        canvas: r(-50, -50, 100, 100),
        clearance: 0,
        items,
        edges,
        allows: Vec::new(),
        strokes: Vec::new(),
        groups: Vec::new(),
        curved: crate::Curved::default(),
    }
}

fn admitted(scene: Scene) -> Admitted {
    match admit(scene) {
        Ok(admitted) => admitted,
        Err(refusal) => panic!("refused: {refusal:?}"),
    }
}

fn run(scene: Scene) -> Vec<Finding> {
    check(&admitted(scene))
}

fn hit(rule: Rule, a: usize, b: usize, dx: i32, dy: i32) -> Finding {
    Finding {
        rule,
        a,
        b: Some(b),
        dx: dx * U,
        dy: dy * U,
    }
}

fn cut(a: usize, b: usize) -> Finding {
    hit(Rule::RouteBroken, a, b, 0, 0)
}

/// Passes once every finding is excused by name.
fn excused(mut scene: Scene) {
    let findings = run(scene.clone());
    assert!(!findings.is_empty());
    scene.allows = findings
        .iter()
        .map(|f| Allow {
            rule: f.rule,
            a: f.a,
            b: f.b,
        })
        .collect();
    assert_eq!(run(scene), []);
}

/// Two boxes side by side, 0..10 and 30..40, joined by a stroke of width 2.
fn straight(rect: Rect) -> Scene {
    scene(
        vec![
            boxed(r(0, 0, 10, 10)),
            boxed(r(30, 0, 40, 10)),
            seg(0, rect),
        ],
        vec![edge(0, 1, 2, 1)],
    )
}

#[test]
fn a_straight_route_reaches_both_borders() {
    assert_eq!(run(straight(r(10, 4, 30, 6))), []);
    // Along the sides' ends is still on the side.
    assert_eq!(run(straight(r(10, 0, 30, 2))), []);
    // One short at either end.
    assert_eq!(run(straight(r(11, 4, 30, 6))), [cut(2, 0)]);
    assert_eq!(run(straight(r(10, 4, 29, 6))), [cut(2, 1)]);
    // Half the stroke hangs off the side, or only a corner point is shared.
    assert_eq!(run(straight(r(10, 9, 30, 11))), [cut(2, 0), cut(2, 1)]);
    assert_eq!(run(straight(r(10, 10, 30, 12))), [cut(2, 0), cut(2, 1)]);
    excused(straight(r(10, 4, 29, 6)));
}

#[test]
fn the_reverse_direction_is_the_same_route() {
    let mut back = straight(r(10, 4, 30, 6));
    back.edges = vec![edge(1, 0, 2, 1)];
    assert_eq!(run(back), []);
}

#[test]
fn a_segment_no_longer_than_its_stroke_has_no_direction() {
    let close = |right: i32| {
        scene(
            vec![
                boxed(r(0, 0, 10, 10)),
                boxed(r(right, 0, right + 10, 10)),
                seg(0, r(10, 4, right, 6)),
            ],
            vec![edge(0, 1, 2, 1)],
        )
    };
    assert_eq!(run(close(13)), []);
    assert_eq!(run(close(12)), [cut(2, 0), cut(2, 1)]);
    // Without width there is no ink, and no route.
    assert_eq!(run(straight(r(10, 4, 30, 4))), [cut(2, 0), cut(2, 1)]);
}

/// From the right side of box 0 to the top of box 1: across, then down.
fn elbow(across: Rect, down: Rect) -> Scene {
    scene(
        vec![
            boxed(r(0, 0, 10, 10)),
            boxed(r(30, 20, 40, 30)),
            seg(0, across),
            seg(0, down),
        ],
        vec![edge(0, 1, 2, 2)],
    )
}

#[test]
fn consecutive_segments_share_the_corner_square() {
    let across = r(10, 4, 36, 6);
    assert_eq!(run(elbow(across, r(34, 4, 36, 20))), []);
    let apart = [cut(2, 3)];
    // Not extended into the corner, extended too far, in the middle, a gap, other width.
    assert_eq!(run(elbow(r(10, 4, 35, 6), r(34, 4, 36, 20))), apart);
    assert_eq!(run(elbow(r(10, 4, 37, 6), r(34, 4, 36, 20))), apart);
    assert_eq!(run(elbow(across, r(34, 3, 36, 20))), apart);
    assert_eq!(run(elbow(across, r(34, 7, 36, 20))), apart);
    assert_eq!(run(elbow(across, r(33, 4, 36, 20))), apart);
    excused(elbow(r(10, 4, 35, 6), r(34, 4, 36, 20)));
}

#[test]
fn a_route_must_leave_by_the_end_that_is_not_joined() {
    // The first segment's joined end is on `from`; its free end is in the air.
    let wrong = scene(
        vec![
            boxed(r(36, 0, 46, 10)),
            boxed(r(30, 20, 40, 30)),
            seg(0, r(12, 4, 36, 6)),
            seg(0, r(34, 4, 36, 20)),
        ],
        vec![edge(0, 1, 2, 2)],
    );
    // The second leg also lies along the side of `from`, which only the first may touch.
    let flush = hit(Rule::EdgeThroughBox, 3, 0, 1, 7);
    assert_eq!(run(wrong), [flush, cut(2, 0)]);
    // The same mirrored, so that the joined end is the left one.
    let mirrored = scene(
        vec![
            boxed(r(-46, 0, -36, 10)),
            boxed(r(-40, 20, -30, 30)),
            seg(0, r(-36, 4, -12, 6)),
            seg(0, r(-36, 4, -34, 20)),
        ],
        vec![edge(0, 1, 2, 2)],
    );
    let flush = hit(Rule::EdgeThroughBox, 3, 0, 1, 7);
    assert_eq!(run(mirrored), [flush, cut(2, 0)]);
}

#[test]
fn a_jog_shorter_than_the_stroke_makes_its_neighbours_meet() {
    let jog = |down: i32| {
        scene(
            vec![
                boxed(r(0, 0, 10, 20)),
                boxed(r(40, 0, 50, 20)),
                seg(0, r(10, 4, 26, 8)),
                seg(0, r(22, 4, 26, 8 + down)),
                seg(0, r(22, 4 + down, 40, 8 + down)),
            ],
            vec![edge(0, 1, 2, 3)],
        )
    };
    // A centre line one stroke long is the shortest that keeps them apart.
    assert_eq!(run(jog(4)), []);
    assert_eq!(run(jog(3)), [hit(Rule::RouteBroken, 2, 4, 4, 1)]);
}

#[test]
fn collinear_or_reversing_segments_do_not_join() {
    let split = scene(
        vec![
            boxed(r(0, 0, 10, 10)),
            boxed(r(30, 0, 40, 10)),
            seg(0, r(10, 4, 21, 6)),
            seg(0, r(19, 4, 30, 6)),
        ],
        vec![edge(0, 1, 2, 2)],
    );
    assert_eq!(run(split), [cut(2, 3)]);
}

#[test]
fn a_route_does_not_meet_itself() {
    // Out, down, back left and up through the first segment.
    let looped = scene(
        vec![
            boxed(r(0, 0, 10, 10)),
            boxed(r(0, 40, 40, 50)),
            seg(0, r(10, 4, 31, 6)),
            seg(0, r(29, 4, 31, 21)),
            seg(0, r(19, 19, 31, 21)),
            seg(0, r(19, 0, 21, 21)),
            seg(0, r(19, 0, 39, 2)),
            seg(0, r(37, 0, 39, 40)),
        ],
        vec![edge(0, 1, 2, 6)],
    );
    let crossed = hit(Rule::RouteBroken, 2, 5, 2, 2);
    assert_eq!(run(looped.clone()), [crossed]);
    assert_eq!(crossings(&admitted(looped.clone())), []);
    excused(looped);
}

#[test]
fn a_self_loop_is_a_u() {
    let looped = scene(
        vec![
            boxed(r(0, 0, 10, 20)),
            seg(0, r(10, 4, 21, 6)),
            seg(0, r(19, 4, 21, 16)),
            seg(0, r(10, 14, 21, 16)),
        ],
        vec![edge(0, 0, 1, 3)],
    );
    assert_eq!(run(looped), []);
    let stub = scene(
        vec![boxed(r(0, 0, 10, 20)), seg(0, r(10, 4, 21, 6))],
        vec![edge(0, 0, 1, 1)],
    );
    assert_eq!(run(stub), [cut(1, 0)]);
}

#[test]
fn a_route_reaches_an_ancestor_from_inside_or_outside() {
    let nested = |from: usize, to: usize, rect: Rect| {
        scene(
            vec![
                boxed(r(0, 0, 60, 40)),
                child(r(30, 10, 40, 20), 0),
                seg(0, rect),
            ],
            vec![edge(from, to, 2, 1)],
        )
    };
    let inside = r(0, 14, 30, 16);
    assert_eq!(run(nested(0, 1, inside)), []);
    assert_eq!(run(nested(1, 0, inside)), []);
    assert_eq!(run(nested(1, 0, r(40, 14, 60, 16))), []);
    assert_eq!(run(nested(1, 0, r(40, 14, 59, 16))), [cut(2, 0)]);
    // The child is an ordinary endpoint: entering it to reach its far side is G006.
    let through = run(nested(0, 1, r(0, 14, 40, 16)));
    assert_eq!(through, [hit(Rule::EdgeThroughBox, 2, 1, 10, 6), cut(2, 1)]);
}

#[test]
fn a_route_stops_at_borders_and_passes_only_ancestors() {
    let mut blocked = straight(r(10, 4, 30, 6));
    blocked.items.push(boxed(r(15, 0, 18, 5)));
    let through = hit(Rule::EdgeThroughBox, 2, 3, 9, 2);
    assert_eq!(run(blocked.clone()), [through]);
    excused(blocked);
    // Its own endpoint, entered by one.
    let deep = straight(r(10, 4, 31, 6));
    assert_eq!(
        run(deep),
        [hit(Rule::EdgeThroughBox, 2, 1, 1, 6), cut(2, 1)]
    );
    // A container of one endpoint is crossed freely.
    let held = scene(
        vec![
            boxed(r(0, 0, 20, 10)),
            child(r(0, 0, 10, 10), 0),
            boxed(r(30, 0, 40, 10)),
            seg(0, r(10, 4, 30, 6)),
        ],
        vec![edge(1, 2, 3, 1)],
    );
    assert_eq!(run(held), []);
    // So is the mark.
    let mut marked = straight(r(10, 4, 30, 6));
    marked.items.push(mark(0, r(27, 2, 31, 8)));
    assert_eq!(run(marked), [hit(Rule::EdgeThroughBox, 3, 1, 1, 8)]);
}

#[test]
fn a_mark_hangs_on_its_own_route() {
    let mut marked = straight(r(10, 4, 30, 6));
    marked.items.push(mark(0, r(27, 2, 30, 8)));
    assert_eq!(run(marked.clone()), []);
    marked.items[3] = mark(0, r(27, 6, 30, 8));
    let loose = Finding {
        rule: Rule::RouteBroken,
        a: 3,
        b: None,
        dx: 0,
        dy: 0,
    };
    assert_eq!(run(marked.clone()), [loose]);
    excused(marked);
}

#[test]
fn a_route_stays_off_every_label() {
    let mut over = straight(r(10, 4, 30, 6));
    over.items
        .push(item(Role::Label, r(14, 0, 20, 4), None, Some(0)));
    assert_eq!(run(over.clone()), [hit(Rule::EdgeOverLabel, 2, 3, 11, 1)]);
    over.items[3] = item(Role::Label, r(14, 0, 20, 3), None, Some(0));
    assert_eq!(run(over.clone()), []);
    over.items[3] = item(Role::Label, r(14, 0, 20, 5), None, Some(0));
    assert_eq!(run(over.clone()), [hit(Rule::EdgeOverLabel, 2, 3, 11, 2)]);
    excused(over);
    // The slot counts as well as the ink.
    let mut slot = straight(r(10, 4, 30, 6));
    slot.items.push(Item {
        slot: r(14, 0, 20, 6),
        ..label(r(14, 0, 20, 3))
    });
    assert_eq!(run(slot), [hit(Rule::EdgeOverLabel, 2, 3, 11, 3)]);
}

/// Two edges, each one straight segment between its own two boxes.
fn two(first: Rect, second: Rect) -> Scene {
    let ends = |s: Rect| {
        // In units again, for `r`.
        let s = Rect {
            x0: s.x0 / U,
            y0: s.y0 / U,
            x1: s.x1 / U,
            y1: s.y1 / U,
        };
        if s.x1 - s.x0 > s.y1 - s.y0 {
            (
                boxed(r(s.x0 - 3, s.y0, s.x0, s.y1)),
                boxed(r(s.x1, s.y0, s.x1 + 3, s.y1)),
            )
        } else {
            (
                boxed(r(s.x0, s.y0 - 3, s.x1, s.y0)),
                boxed(r(s.x0, s.y1, s.x1, s.y1 + 3)),
            )
        }
    };
    let (a, b) = ends(first);
    let (c, d) = ends(second);
    scene(
        vec![a, b, c, d, seg(0, first), seg(1, second)],
        vec![edge(0, 1, 4, 1), edge(2, 3, 5, 1)],
    )
}

fn overlap(dx: i32, dy: i32) -> Finding {
    hit(Rule::EdgeOverlap, 4, 5, dx, dy)
}

#[test]
fn a_crossing_is_counted_and_is_not_an_overlap() {
    let across = r(0, 20, 40, 22);
    let through = two(across, r(10, 10, 12, 30));
    assert_eq!(run(through.clone()), []);
    assert_eq!(crossings(&admitted(through)), [(0, 1)]);
    // Exactly its own width past on each side is enough.
    let least = two(across, r(10, 18, 12, 24));
    assert_eq!(run(least.clone()), []);
    assert_eq!(crossings(&admitted(least)), [(0, 1)]);
    // One less, on any side, reads as a junction.
    for (short, dx, dy) in [
        (r(10, 19, 12, 30), 13, 4),
        (r(10, 10, 12, 23), 13, 4),
        (r(1, 10, 3, 30), 4, 11),
        (r(37, 10, 39, 30), 4, 11),
    ] {
        let junction = two(across, short);
        assert_eq!(run(junction.clone()), [overlap(dx, dy)], "{short:?}");
        assert_eq!(crossings(&admitted(junction)), []);
    }
}

/// The G007 findings alone: here each edge's own boxes can sit on the other's line.
fn overlaps(first: Rect, second: Rect) -> Vec<Finding> {
    let mut findings = run(two(first, second));
    findings.retain(|f| f.rule == Rule::EdgeOverlap);
    findings
}

#[test]
fn parallel_strokes_may_not_meet_at_all() {
    let first = r(0, 20, 40, 22);
    // Partly over each other, in length and in width.
    assert_eq!(overlaps(first, r(30, 21, 70, 23)), [overlap(11, 2)]);
    assert_eq!(overlaps(first, r(39, 20, 70, 22)), [overlap(2, 3)]);
    // Flank against flank is one line of double width; a unit between is enough.
    assert_eq!(overlaps(first, r(0, 22, 40, 24)), [overlap(41, 1)]);
    assert_eq!(run(two(first, r(0, 23, 40, 25))), []);
    assert_eq!(run(two(first, r(47, 20, 70, 22))), []);
    excused(two(first, r(30, 21, 70, 23)));
}

#[test]
fn marks_of_two_edges_may_not_meet() {
    let mut heads = two(r(0, 20, 40, 22), r(0, 26, 40, 28));
    heads.items.push(mark(0, r(30, 18, 34, 23)));
    heads.items.push(mark(1, r(30, 24, 34, 30)));
    assert_eq!(run(heads.clone()), []);
    // Two heads that touch.
    heads.items[6] = mark(0, r(30, 18, 34, 24));
    assert_eq!(run(heads.clone()), [hit(Rule::EdgeOverlap, 6, 7, 5, 1)]);
    heads.items[7] = mark(1, r(30, 23, 34, 30));
    assert_eq!(run(heads.clone()), [hit(Rule::EdgeOverlap, 6, 7, 5, 2)]);
    // On the other edge's line, even where two segments would be a crossing.
    heads.items[7] = mark(1, r(30, 21, 32, 30));
    assert_eq!(
        run(heads),
        [
            hit(Rule::EdgeOverlap, 4, 7, 11, 2),
            hit(Rule::EdgeOverlap, 6, 7, 3, 4),
        ]
    );
    let mut upright = two(r(0, 20, 40, 22), r(0, 40, 40, 42));
    upright.items.push(mark(1, r(10, 10, 12, 41)));
    assert_eq!(run(upright), [hit(Rule::EdgeOverlap, 4, 6, 13, 13)]);
}

/// Two edges of one trunk among four boxes, with their legs and marks, as G007 sees them: the
/// pairs of items it reports. Box 0 is left of the lines and box 1 right of them.
fn trunk_pairs(
    ends: [(usize, usize); 2],
    first: &[Rect],
    second: &[Rect],
    marks: &[(usize, Rect)],
) -> Vec<(usize, usize)> {
    let mut items = vec![
        boxed(r(0, 0, 10, 20)),
        boxed(r(40, 0, 50, 20)),
        boxed(r(0, -40, 10, -20)),
        boxed(r(60, 0, 70, 20)),
    ];
    let mut edges = Vec::new();
    for (e, legs) in [first, second].into_iter().enumerate() {
        let (from, to) = ends[e];
        let mut joined = edge(from, to, items.len(), legs.len());
        joined.trunk = Some(1);
        edges.push(joined);
        items.extend(legs.iter().map(|&rect| seg(e, rect)));
    }
    items.extend(marks.iter().map(|&(e, rect)| mark(e, rect)));
    run(scene(items, edges))
        .into_iter()
        .filter(|f| f.rule == Rule::EdgeOverlap)
        .filter_map(|f| f.b.map(|b| (f.a, b)))
        .collect()
}

#[test]
fn a_trunk_is_one_line_only_until_it_parts() {
    let straight = [r(10, 9, 40, 11)];
    let turns = [r(10, 9, 22, 11), r(20, 9, 22, 31), r(20, 29, 42, 31)];
    let fork = |second: &[Rect]| trunk_pairs([(0, 1), (0, 3)], &straight, second, &[]);
    assert_eq!(fork(&turns), []);
    // The branch comes back up and ends on the line it left.
    let back = [turns[0], turns[1], turns[2], r(40, 9, 42, 31)];
    assert_eq!(fork(&back), [(4, 8)]);
    // One trunk name and one box, but two ports.
    let beside = [r(10, 11, 22, 13), r(20, 11, 22, 31), r(20, 29, 42, 31)];
    assert_eq!(fork(&beside), [(4, 5), (4, 6)]);
}

#[test]
fn a_head_lies_on_a_trunk_mate_only_where_both_arrive() {
    let first = [r(10, 9, 40, 11)];
    let joining = [r(24, -20, 26, 11), r(24, 9, 40, 11)];
    let head = [(0, r(36, 8, 40, 12))];
    let pairs = |to| trunk_pairs([(0, 1), (2, to)], &first, &joining, &head);
    assert_eq!(pairs(1), []);
    // The second edge goes on to another box: the head reads as its own.
    assert_eq!(pairs(3), [(4, 5), (4, 6), (6, 7)]);
    // Both leave one port and run on: the head of the one that arrives is on the other.
    let further = [r(10, 9, 60, 11)];
    let under = trunk_pairs([(0, 1), (0, 3)], &first, &further, &head);
    assert_eq!(under, [(5, 6)]);
}

#[test]
fn only_a_trunk_with_a_shared_box_may_share_a_line() {
    // Two edges from box 0 that run together.
    let fork = |first: Option<u32>, second: Option<u32>, from: usize, to: usize| {
        let mut s = scene(
            vec![
                boxed(r(0, 0, 10, 10)),
                boxed(r(30, 0, 40, 10)),
                boxed(r(0, 0, 10, 10)),
                boxed(r(30, 0, 40, 10)),
                seg(0, r(10, 4, 30, 6)),
                seg(1, r(10, 4, 30, 6)),
            ],
            vec![edge(0, 1, 4, 1), edge(from, to, 5, 1)],
        );
        s.edges[0].trunk = first;
        s.edges[1].trunk = second;
        // The coincident boxes are not the subject here.
        run(s)
            .into_iter()
            .filter(|f| f.rule == Rule::EdgeOverlap)
            .count()
    };
    assert_eq!(fork(Some(1), Some(1), 0, 3), 0);
    assert_eq!(fork(Some(1), Some(1), 2, 1), 0);
    assert_eq!(fork(Some(1), Some(1), 2, 3), 1);
    assert_eq!(fork(Some(1), Some(2), 0, 1), 1);
    assert_eq!(fork(Some(1), None, 0, 1), 1);
    assert_eq!(fork(None, None, 0, 1), 1);
}

#[test]
fn crossings_are_sorted_pairs_of_edges() {
    let mut s = two(r(10, 0, 12, 40), r(20, 0, 22, 40));
    s.items.push(boxed(r(-3, 20, 0, 22)));
    s.items.push(boxed(r(40, 20, 43, 22)));
    s.items.push(seg(2, r(0, 20, 40, 22)));
    s.edges.push(edge(6, 7, 8, 1));
    assert_eq!(run(s.clone()), []);
    assert_eq!(crossings(&admitted(s)), [(0, 2), (1, 2)]);
}

/// The least gap is one unit, on either axis, and one sub-unit less is a finding. The four ways
/// ink can touch: a line along a box, two lines side by side, two heads, and a line at a bend.
#[test]
fn ink_keeps_a_unit_apart_from_what_it_does_not_join() {
    let found =
        |scene: Scene, rule: Rule| run(scene).into_iter().filter(|f| f.rule == rule).count();
    // A line along a box that is not its own.
    let beside = |top: i32| {
        let mut s = straight(r(10, 4, 30, 6));
        let mut other = boxed(r(15, 6, 25, 12));
        other.rect.y0 = top;
        other.slot = other.rect;
        s.items.push(other);
        s
    };
    assert_eq!(found(beside(7 * U), Rule::EdgeThroughBox), 0);
    assert_eq!(found(beside(7 * U - 1), Rule::EdgeThroughBox), 1);
    assert_eq!(found(beside(6 * U), Rule::EdgeThroughBox), 1);
    // The same for a label.
    let under = |top: i32| {
        let mut s = straight(r(10, 4, 30, 6));
        let mut text = label(r(15, 6, 25, 12));
        text.rect.y0 = top;
        text.slot = text.rect;
        s.items.push(text);
        s
    };
    assert_eq!(found(under(7 * U), Rule::EdgeOverLabel), 0);
    assert_eq!(found(under(7 * U - 1), Rule::EdgeOverLabel), 1);
    // Two lines side by side.
    let pair = |top: i32| {
        let mut s = two(r(0, 20, 40, 22), r(0, 30, 40, 32));
        let rect = Rect {
            y0: top,
            y1: top + 2 * U,
            ..s.items[5].rect
        };
        s.items[5] = seg(1, rect);
        s
    };
    assert_eq!(found(pair(23 * U), Rule::EdgeOverlap), 0);
    assert_eq!(found(pair(23 * U - 1), Rule::EdgeOverlap), 1);
    assert_eq!(found(pair(22 * U), Rule::EdgeOverlap), 1);
    // Two arrowheads, and a line that passes a bend or a head: a mark never crosses, so the
    // unit holds where a segment alone would be crossing.
    let heads = |left: i32| {
        let mut s = two(r(0, 20, 40, 22), r(0, 40, 40, 42));
        s.items.push(mark(0, r(30, 18, 34, 24)));
        s.items.push(mark(1, r(34, 18, 40, 41)));
        s.items[7].rect.x0 = left;
        s.items[7].slot = s.items[7].rect;
        s
    };
    assert_eq!(
        run(heads(35 * U))
            .into_iter()
            .filter(|f| (f.a, f.b) == (6, Some(7)))
            .count(),
        0
    );
    assert_eq!(
        run(heads(35 * U - 1))
            .into_iter()
            .filter(|f| (f.a, f.b) == (6, Some(7)))
            .count(),
        1
    );
}

#[test]
fn what_joins_a_box_may_touch_it_and_not_enter_it() {
    let mut joined = straight(r(10, 4, 30, 6));
    // A head against its target, and a dot against its source.
    joined.items.push(mark(0, r(27, 2, 30, 8)));
    joined.items.push(mark(0, r(10, 2, 13, 8)));
    assert_eq!(run(joined.clone()), []);
    joined.items[3] = mark(0, r(27, 2, 31, 8));
    assert_eq!(run(joined), [hit(Rule::EdgeThroughBox, 3, 1, 1, 8)]);
}

/// Inside a box that holds an end, a leg may cross the border and may not run along it.
#[test]
fn a_leg_crosses_an_enclosing_border_and_does_not_run_along_it() {
    let in_frame = |line: Rect| {
        let mut s = straight(line);
        let parent = s.items.len();
        let mut frame = boxed(r(0, 0, 40, 30));
        frame.slot = r(2, 2, 38, 28);
        s.items.push(frame);
        s.items[0].parent = Some(parent);
        s.items[1].parent = Some(parent);
        // Parents come first.
        s.items.rotate_right(1);
        for item in &mut s.items[1..3] {
            item.parent = Some(0);
        }
        s.edges[0] = Edge {
            from: 1,
            to: 2,
            first: 3,
            ..s.edges[0]
        };
        s
    };
    let along = |line: Rect| {
        run(in_frame(line))
            .into_iter()
            .filter(|f| (f.rule, f.b) == (Rule::EdgeThroughBox, Some(0)))
            .map(|f| (f.dx, f.dy))
            .collect::<Vec<_>>()
    };
    // One unit inside the border is clear; nearer is not, nor on it, nor just outside.
    assert_eq!(along(r(10, 3, 30, 5)), []);
    assert_eq!(along(r(10, 2, 30, 4)).len(), 1);
    assert_eq!(along(r(10, 0, 30, 2)).len(), 1);
    assert_eq!(along(r(10, 25, 30, 27)), []);
    assert_eq!(along(r(10, 26, 30, 28)).len(), 1);
    // Outside the box, a unit away is clear and touching is not.
    assert_eq!(along(r(10, 31, 30, 33)), []);
    assert_eq!(along(r(10, 30, 30, 32)).len(), 1);
    // Across the left and right borders, at right angles.
    assert_eq!(along(r(0, 10, 40, 12)), []);
}

#[test]
fn a_mark_keeps_off_its_own_earlier_legs_and_bends() {
    // 3-leg U-shaped route: seg 2 across, seg 3 down, seg 4 across into target box.
    let mut s = Scene {
        canvas: r(0, 0, 80, 80),
        clearance: 0,
        items: vec![
            boxed(r(0, 10, 10, 20)),
            boxed(r(0, 30, 10, 40)),
            seg(0, r(10, 14, 30, 16)),
            seg(0, r(28, 14, 30, 36)),
            seg(0, r(10, 34, 30, 36)),
        ],
        edges: vec![Edge {
            from: 0,
            to: 1,
            first: 2,
            count: 3,
            trunk: None,
        }],
        allows: Vec::new(),
        strokes: Vec::new(),
        groups: Vec::new(),
        curved: crate::Curved::default(),
    };
    // Head on leg 4 touching box 1 and clear of leg 2 and the bend: passes.
    s.items.push(mark(0, r(10, 32, 14, 38)));
    assert_eq!(run(s.clone()), []);
    // Extend head up to touch leg 2 (y=16): RouteBroken with (0, 0).
    s.items[5] = mark(0, r(10, 16, 14, 38));
    assert_eq!(
        run(s.clone())
            .into_iter()
            .filter(|f| f.rule == Rule::RouteBroken)
            .collect::<Vec<_>>(),
        [hit(Rule::RouteBroken, 5, 2, 0, 0)]
    );
    // Overlap leg 2 by 1 unit: span becomes [2, 4], so both non-consecutive legs 2 and 4 report.
    s.items[5] = mark(0, r(10, 15, 14, 38));
    assert_eq!(
        run(s.clone())
            .into_iter()
            .filter(|f| f.rule == Rule::RouteBroken)
            .collect::<Vec<_>>(),
        [
            hit(Rule::RouteBroken, 5, 2, 4, 1),
            hit(Rule::RouteBroken, 5, 4, 4, 2),
        ]
    );
    // A head on leg 4 touching a bend mark on legs 3..4: RouteBroken with (0, 0).
    s.items[5] = mark(0, r(10, 32, 16, 38));
    s.items.push(mark(0, r(16, 30, 30, 36)));
    assert_eq!(
        run(s)
            .into_iter()
            .filter(|f| f.rule == Rule::RouteBroken)
            .collect::<Vec<_>>(),
        [hit(Rule::RouteBroken, 5, 6, 0, 0)]
    );
}
