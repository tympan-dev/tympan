use alloc::vec;
use alloc::vec::Vec;

use super::*;
use crate::check;
use crate::scene::{Allow, admit};

fn r(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
    Rect { x0, y0, x1, y1 }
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
        dx,
        dy,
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
    assert_eq!(run(wrong), [cut(2, 0)]);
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
    assert_eq!(run(mirrored), [cut(2, 0)]);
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
    assert_eq!(through, [hit(Rule::EdgeThroughBox, 2, 1, 10, 2), cut(2, 1)]);
}

#[test]
fn a_route_stops_at_borders_and_passes_only_ancestors() {
    let mut blocked = straight(r(10, 4, 30, 6));
    blocked.items.push(boxed(r(15, 0, 18, 5)));
    let through = hit(Rule::EdgeThroughBox, 2, 3, 3, 1);
    assert_eq!(run(blocked.clone()), [through]);
    excused(blocked);
    // Its own endpoint, entered by one.
    let deep = straight(r(10, 4, 31, 6));
    assert_eq!(
        run(deep),
        [hit(Rule::EdgeThroughBox, 2, 1, 1, 2), cut(2, 1)]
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
    assert_eq!(run(marked), [hit(Rule::EdgeThroughBox, 3, 1, 1, 6)]);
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
    assert_eq!(run(over.clone()), []);
    over.items[3] = item(Role::Label, r(14, 0, 20, 5), None, Some(0));
    assert_eq!(run(over.clone()), [hit(Rule::EdgeOverLabel, 2, 3, 6, 1)]);
    excused(over);
    // The slot counts as well as the ink.
    let mut slot = straight(r(10, 4, 30, 6));
    slot.items.push(Item {
        slot: r(14, 0, 20, 6),
        ..label(r(14, 0, 20, 3))
    });
    assert_eq!(run(slot), [hit(Rule::EdgeOverLabel, 2, 3, 6, 2)]);
}

/// Two edges, each one straight segment between its own two boxes.
fn two(first: Rect, second: Rect) -> Scene {
    let ends = |s: Rect| {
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
    for short in [
        r(10, 19, 12, 30),
        r(10, 10, 12, 23),
        r(1, 10, 3, 30),
        r(37, 10, 39, 30),
    ] {
        let junction = two(across, short);
        assert_eq!(run(junction.clone()), [overlap(2, 2)], "{short:?}");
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
    assert_eq!(overlaps(first, r(30, 21, 70, 23)), [overlap(10, 1)]);
    assert_eq!(overlaps(first, r(39, 20, 70, 22)), [overlap(1, 2)]);
    // Flank against flank, and end to end with room between.
    assert_eq!(run(two(first, r(0, 22, 40, 24))), []);
    assert_eq!(run(two(first, r(46, 20, 70, 22))), []);
    excused(two(first, r(30, 21, 70, 23)));
}

#[test]
fn marks_of_two_edges_may_not_meet() {
    let mut heads = two(r(0, 20, 40, 22), r(0, 26, 40, 28));
    heads.items.push(mark(0, r(30, 18, 34, 24)));
    heads.items.push(mark(1, r(30, 24, 34, 30)));
    assert_eq!(run(heads.clone()), []);
    heads.items[7] = mark(1, r(30, 23, 34, 30));
    assert_eq!(run(heads.clone()), [hit(Rule::EdgeOverlap, 6, 7, 4, 1)]);
    // On the other edge's line, even where two segments would be a crossing.
    heads.items[7] = mark(1, r(30, 21, 32, 30));
    assert_eq!(
        run(heads),
        [
            hit(Rule::EdgeOverlap, 4, 7, 2, 1),
            hit(Rule::EdgeOverlap, 6, 7, 2, 3),
        ]
    );
    let mut upright = two(r(0, 20, 40, 22), r(0, 40, 40, 42));
    upright.items.push(mark(1, r(10, 10, 12, 41)));
    assert_eq!(run(upright), [hit(Rule::EdgeOverlap, 4, 6, 2, 2)]);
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
