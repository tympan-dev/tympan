//! Tests of the curve rules: each figure is right, then one thing about it is made wrong.

use alloc::vec;
use alloc::vec::Vec;

use super::*;
use crate::curve::control_hull_ink;
use crate::scene::{Allow, Curved, Edge, Refusal, Shape, admit};
use crate::shape::{PortSpan, ShapeEnvelope};
use crate::{SUBUNITS_PER_UNIT, check};

const U: i32 = SUBUNITS_PER_UNIT;

fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
    Rect {
        x0: x0 * U,
        y0: y0 * U,
        x1: x1 * U,
        y1: y1 * U,
    }
}

fn at(x: i32, y: i32) -> Point {
    Point { x: x * U, y: y * U }
}

fn item(role: Role, r: Rect) -> Item {
    Item {
        role,
        rect: r,
        slot: r,
        parent: None,
        edge: None,
    }
}

fn line(a: Point, b: Point) -> CurvePiece {
    CurvePiece {
        p0: a,
        p3: b,
        kind: CurveKind::Line,
        half: U,
    }
}

fn cubic(p0: Point, c1: Point, c2: Point, p3: Point) -> CurvePiece {
    CurvePiece {
        p0,
        p3,
        kind: CurveKind::Cubic { c1, c2 },
        half: U,
    }
}

fn cover(a: Rect, b: Rect) -> Rect {
    Rect {
        x0: a.x0.min(b.x0),
        y0: a.y0.min(b.y0),
        x1: a.x1.max(b.x1),
        y1: a.y1.max(b.y1),
    }
}

fn scene(items: Vec<Item>) -> Scene {
    Scene {
        canvas: rect(0, 0, 400, 200),
        clearance: 8 * U,
        items,
        edges: Vec::new(),
        allows: Vec::new(),
        strokes: Vec::new(),
        groups: Vec::new(),
        curved: Curved::default(),
    }
}

/// Boxes at the left (item 0) and the right (item 1), with their near sides at 90 and 300.
fn pair() -> Scene {
    scene(vec![
        item(Role::Box, rect(10, 80, 90, 120)),
        item(Role::Box, rect(300, 80, 380, 120)),
    ])
}

/// Adds a line from item 0 to item 1 and gives its item.
fn join(whole: &mut Scene, pieces: &[CurvePiece], head: Option<Head>) -> usize {
    join_ends(whole, (0, 1), pieces, head)
}

fn join_ends(
    whole: &mut Scene,
    (from, to): (usize, usize),
    pieces: &[CurvePiece],
    head: Option<Head>,
) -> usize {
    let ink = pieces
        .iter()
        .map(|p| control_hull_ink(*p))
        .chain(head.map(|h| h.ink))
        .reduce(cover)
        .unwrap();
    let index = whole.items.len();
    whole.items.push(item(Role::Curve, ink));
    whole.curved.curves.push(Curve {
        item: index,
        from,
        to,
        first: whole.curved.pieces.len(),
        count: pieces.len(),
        head,
        tail: None,
    });
    whole.curved.pieces.extend_from_slice(pieces);
    index
}

fn found(whole: &Scene) -> Vec<(Rule, usize, Option<usize>)> {
    check(&admit(whole.clone()).unwrap())
        .into_iter()
        .map(|f| (f.rule, f.a, f.b))
        .collect()
}

/// The head of a line that enters the right box level, at `y`.
fn head(y: i32) -> Head {
    Head {
        tip: at(300, y),
        ink: rect(292, y - 4, 300, y + 4),
    }
}

/// Straight from box to box at `y`, ending in its head.
fn level(y: i32) -> [CurvePiece; 1] {
    [line(at(90, y), at(293, y))]
}

#[test]
fn a_curve_between_its_boxes_is_clean() {
    let mut whole = pair();
    let s = cubic(at(90, 90), at(190, 90), at(190, 110), at(293, 110));
    join(&mut whole, &[s], Some(head(110)));
    assert_eq!(found(&whole), []);
}

#[test]
fn a_curve_or_its_head_near_another_box_is_found() {
    let mut whole = pair();
    whole.items.push(item(Role::Box, rect(180, 104, 220, 130)));
    let c = join(&mut whole, &level(100), Some(head(100)));
    // The ink ends at 101, 3 units above the box.
    assert_eq!(found(&whole), []);
    whole.items[2].rect.y0 = at(0, 102).y - 1;
    whole.items[2].slot = whole.items[2].rect;
    assert_eq!(found(&whole), [(Rule::CurveThroughBox, c, Some(2))]);
    // Only the head is near it: the stroke is 3 units off, the head's wing 0.
    whole.items[2].rect = rect(288, 104, 290, 130);
    whole.items[2].slot = whole.items[2].rect;
    let near = found(&whole);
    assert!(!near.contains(&(Rule::CurveThroughBox, c, Some(2))));
    whole.items[2].rect = rect(280, 104, 292, 130);
    whole.items[2].slot = whole.items[2].rect;
    assert!(found(&whole).contains(&(Rule::CurveThroughBox, c, Some(2))));
}

#[test]
fn a_box_round_an_end_is_not_in_the_way() {
    let mut whole = pair();
    whole.items = vec![
        item(Role::Box, rect(4, 70, 100, 130)),
        item(Role::Box, rect(10, 80, 90, 120)),
        item(Role::Box, rect(300, 80, 380, 120)),
    ];
    whole.items[1].parent = Some(0);
    join_ends(&mut whole, (1, 2), &level(100), Some(head(100)));
    assert_eq!(found(&whole), []);
}

#[test]
fn a_curve_near_a_label_is_found() {
    let mut whole = pair();
    whole.items.push(item(Role::Label, rect(180, 80, 220, 98)));
    let c = join(&mut whole, &level(100), Some(head(100)));
    assert_eq!(found(&whole), []);
    whole.items[2].rect.y1 += 1;
    whole.items[2].slot = whole.items[2].rect;
    assert_eq!(found(&whole), [(Rule::CurveOverLabel, c, Some(2))]);
}

#[test]
fn an_exception_excuses_a_curve() {
    let mut whole = pair();
    whole.items.push(item(Role::Label, rect(180, 80, 220, 100)));
    let c = join(&mut whole, &level(100), Some(head(100)));
    whole.allows.push(Allow {
        rule: Rule::CurveOverLabel,
        a: c,
        b: Some(2),
    });
    assert_eq!(found(&whole), []);
}

#[test]
fn curves_cross_at_thirty_degrees_or_are_found() {
    let boxes = || {
        scene(vec![
            item(Role::Box, rect(10, 80, 90, 120)),
            item(Role::Box, rect(300, 80, 380, 120)),
            item(Role::Box, rect(180, 10, 220, 30)),
            item(Role::Box, rect(180, 170, 220, 190)),
        ])
    };
    let mut whole = boxes();
    let straight = [line(at(90, 100), at(300, 100))];
    join(&mut whole, &straight, None);
    join_ends(&mut whole, (2, 3), &[line(at(200, 30), at(200, 170))], None);
    assert_eq!(found(&whole), []);
    // From the first box to the second again, crossing at under 30 degrees.
    let mut whole = boxes();
    let one = join(&mut whole, &[line(at(90, 85), at(300, 115))], None);
    let two = join(&mut whole, &[line(at(90, 115), at(300, 85))], None);
    assert_eq!(found(&whole), [(Rule::CurvesMeet, one, Some(two))]);
}

/// A route from the box above (item 2) down to the box below (item 3), with its mark: items 4
/// and 5. A line from item 0 to item 1 crosses it.
fn crossed(mark: Rect) -> Scene {
    let mut whole = pair();
    whole.items.push(item(Role::Box, rect(180, 10, 220, 30)));
    whole.items.push(item(Role::Box, rect(180, 170, 220, 190)));
    let of_route = |role, r| Item {
        edge: Some(0),
        ..item(role, r)
    };
    whole
        .items
        .push(of_route(Role::Segment, rect(199, 30, 201, 170)));
    whole.items.push(of_route(Role::Mark, mark));
    whole.edges.push(Edge {
        from: 2,
        to: 3,
        first: 4,
        count: 1,
        trunk: None,
    });
    whole
}

#[test]
fn a_curve_crosses_a_route_steeply_and_keeps_off_its_marks() {
    let low = rect(196, 162, 204, 170);
    let mut whole = crossed(low);
    join(&mut whole, &level(100), Some(head(100)));
    assert_eq!(found(&whole), []);
    // Along the segment for a while.
    let mut whole = crossed(low);
    let along = [
        line(at(90, 90), at(200, 90)),
        line(at(200, 90), at(200, 110)),
        line(at(200, 110), at(293, 110)),
    ];
    let c = join(&mut whole, &along, Some(head(110)));
    assert_eq!(found(&whole), [(Rule::CurveOverRoute, c, Some(4))]);
    // Through the mark at the end of the route, where no angle helps.
    let mut whole = crossed(low);
    let dip = [
        line(at(90, 100), at(150, 166)),
        line(at(150, 166), at(250, 166)),
        line(at(250, 166), at(293, 100)),
    ];
    let c = join(&mut whole, &dip, Some(head(100)));
    assert!(found(&whole).contains(&(Rule::CurveOverRoute, c, Some(5))));
}

/// `n` straight pieces from `a` to `b`, whole units apart.
fn cut(a: Point, b: Point, n: i32) -> Vec<CurvePiece> {
    let along = |i: i32| Point {
        x: a.x + (b.x - a.x) / n * i,
        y: a.y + (b.y - a.y) / n * i,
    };
    (0..n).map(|i| line(along(i), along(i + 1))).collect()
}

/// Two straight lines from one port to boxes at the right, `apart` units apart there.
fn fan(apart: i32) -> Scene {
    let mut whole = scene(vec![
        item(Role::Box, rect(10, 80, 90, 120)),
        item(Role::Box, rect(300, 60, 380, 96)),
        item(Role::Box, rect(300, 104, 380, 140)),
    ]);
    for (to, y) in [(1, 100 - apart / 2), (2, 100 + apart / 2)] {
        join_ends(&mut whole, (0, to), &cut(at(90, 100), at(300, y), 32), None);
    }
    whole
}

#[test]
fn lines_from_one_port_part_near_it_or_are_found() {
    assert_eq!(found(&fan(40)), []);
    // Still within a unit of one another 40 units on, past four clearances.
    assert_eq!(found(&fan(16)), [(Rule::CurvesMeet, 3, Some(4))]);
    // Two that part and come together again further on.
    let mut whole = pair();
    let one = join(&mut whole, &cut(at(90, 100), at(300, 100), 10), None);
    let mut round = cut(at(90, 100), at(111, 100), 1);
    round.push(line(at(111, 100), at(160, 60)));
    round.push(line(at(160, 60), at(190, 100)));
    round.extend(cut(at(190, 100), at(290, 100), 5));
    round.push(line(at(290, 100), at(300, 110)));
    let two = join(&mut whole, &round, None);
    assert_eq!(found(&whole), [(Rule::CurvesMeet, one, Some(two))]);
    // Two between the same two ports hide one another, however short they are.
    let mut whole = pair();
    let one = join(&mut whole, &cut(at(90, 100), at(300, 100), 10), None);
    let two = join(&mut whole, &cut(at(90, 100), at(300, 100), 10), None);
    assert_eq!(found(&whole), [(Rule::CurvesMeet, one, Some(two))]);
    whole.clearance = 200 * U;
    assert!(found(&whole).contains(&(Rule::CurvesMeet, one, Some(two))));
}

#[test]
fn a_head_is_clear_of_a_line_that_shares_only_the_other_port() {
    let boxes = || {
        scene(vec![
            item(Role::Box, rect(10, 80, 90, 120)),
            item(Role::Box, rect(300, 80, 380, 120)),
            item(Role::Box, rect(280, 170, 330, 190)),
        ])
    };
    let past = |x: i32| {
        [
            line(at(90, 100), at(110, 140)),
            line(at(110, 140), at(x, 140)),
            line(at(x, 140), at(x, 104)),
            line(at(x, 104), at(x, 170)),
        ]
    };
    // The second line passes under the head of the first at its far end.
    let mut whole = boxes();
    let first = cut(at(90, 100), at(293, 100), 1);
    let one = join(&mut whole, &first, Some(head(100)));
    let two = join_ends(&mut whole, (0, 2), &past(296), None);
    assert!(found(&whole).contains(&(Rule::CurvesMeet, one, Some(two))));
    // A line that comes to the same port may touch the head there.
    let mut whole = boxes();
    join(
        &mut whole,
        &cut(at(90, 90), at(293, 100), 1),
        Some(head(100)),
    );
    let up = [
        line(at(290, 170), at(290, 130)),
        line(at(290, 130), at(300, 100)),
    ];
    join_ends(&mut whole, (2, 1), &up, None);
    let near: Vec<_> = found(&whole);
    assert!(near.iter().all(|f| f.0 != Rule::CurvesMeet), "{near:?}");
    // Only there: a piece that comes from further off than four clearances is not at the port.
    let mut whole = boxes();
    let one = join(
        &mut whole,
        &cut(at(90, 100), at(293, 100), 1),
        Some(head(100)),
    );
    let two = join_ends(
        &mut whole,
        (2, 1),
        &[line(at(290, 170), at(300, 100))],
        None,
    );
    assert!(found(&whole).contains(&(Rule::CurvesMeet, one, Some(two))));
}

#[test]
fn two_heads_that_point_at_two_places_keep_apart() {
    let facing = |y: i32| {
        let mut whole = pair();
        whole
            .items
            .push(item(Role::Box, rect(200, y - 5, 285, y + 25)));
        let one = join(
            &mut whole,
            &[line(at(90, 100), at(293, 100))],
            Some(head(100)),
        );
        let back = Head {
            tip: at(285, y),
            ink: rect(285, y - 4, 293, y + 4),
        };
        let two = join_ends(
            &mut whole,
            (1, 2),
            &[line(at(300, y), at(292, y))],
            Some(back),
        );
        (whole, one, two)
    };
    // The two heads touch, and neither line comes near the head of the other.
    let (whole, one, two) = facing(108);
    assert_eq!(found(&whole), [(Rule::CurvesMeet, one, Some(two))]);
    let (whole, ..) = facing(110);
    assert_eq!(found(&whole), []);
}

/// The pair of #523: a curve that goes along a line and comes back, whose ends stand at a right
/// angle to it.
#[test]
fn a_curve_that_runs_along_a_line_does_not_cross_it() {
    let mut whole = scene(vec![
        item(Role::Box, rect(20, 10, 60, 30)),
        item(Role::Box, rect(100, 10, 160, 30)),
        item(Role::Box, rect(20, 170, 60, 190)),
    ]);
    let along = cubic(at(40, 30), at(40, 190), at(40, 190), at(140, 30));
    let one = join(&mut whole, &[along], None);
    let beside = line(
        Point {
            x: 40 * U + U / 2,
            y: 30 * U,
        },
        Point {
            x: 40 * U + U / 2,
            y: 170 * U,
        },
    );
    let two = join_ends(&mut whole, (0, 2), &[beside], None);
    assert!(found(&whole).contains(&(Rule::CurvesMeet, one, Some(two))));
}

#[test]
fn a_line_that_joins_nothing_is_broken() {
    let clean = {
        let mut whole = pair();
        join(&mut whole, &level(100), Some(head(100)));
        whole
    };
    assert_eq!(found(&clean), []);
    let broken = [(Rule::CurveBroken, 2, None)];
    // It starts clear of its box.
    let mut whole = clean.clone();
    whole.curved.pieces[0].p0.x += U;
    assert_eq!(found(&whole), broken);
    // It leaves its box inward.
    let mut whole = pair();
    let back = cubic(at(90, 100), at(80, 100), at(200, 100), at(293, 100));
    join(&mut whole, &[back], Some(head(100)));
    assert_eq!(found(&whole), broken);
    // It leaves outward and turns back to the inner side of its port.
    let mut whole = pair();
    let back = cubic(at(90, 100), at(190, 100), at(80, 100), at(293, 100));
    join(&mut whole, &[back], Some(head(100)));
    assert_eq!(found(&whole), broken);
    // Its head is not at the end of it.
    let mut whole = clean.clone();
    whole.curved.pieces[0].p3.x -= 2 * U;
    assert_eq!(found(&whole), broken);
    // Its pieces do not follow one another.
    let mut whole = pair();
    let gap = [
        line(at(90, 100), at(150, 100)),
        line(at(151, 100), at(300, 100)),
    ];
    join(&mut whole, &gap, None);
    assert_eq!(found(&whole), broken);
}

/// The left box as a parallelogram whose right side slants from (90, 80) to (70, 120), with
/// one port on that side.
fn slanted() -> Scene {
    let mut whole = pair();
    whole.items[0].slot = rect(32, 84, 68, 116);
    let ring = [at(30, 80), at(90, 80), at(70, 120), at(10, 120)];
    for i in 0..4 {
        whole
            .curved
            .boundaries
            .push(line(ring[i], ring[(i + 1) % 4]));
    }
    whole.curved.ports.push(PortSpan {
        a: at(90, 80),
        b: at(70, 120),
        nx: 2,
        ny: 1,
        on_boundary: 1,
    });
    whole.curved.shapes.push(Shape {
        item: 0,
        envelope: ShapeEnvelope {
            first_part: 0,
            part_count: 0,
            first_boundary: 0,
            boundary_count: 4,
            closed: true,
            first_port: 0,
            port_count: 1,
        },
    });
    whole
}

#[test]
fn a_line_starts_on_the_outline_that_is_drawn() {
    let mut whole = slanted();
    join(
        &mut whole,
        &[line(at(80, 100), at(293, 100))],
        Some(head(100)),
    );
    assert_eq!(found(&whole), []);
    // At the rectangle, ten units off the slanted side.
    let mut whole = slanted();
    let c = join(&mut whole, &level(100), Some(head(100)));
    assert_eq!(found(&whole), [(Rule::CurveBroken, c, None)]);
    // A port that is not on the outline is none.
    let mut whole = slanted();
    whole.curved.ports[0].a = at(90, 90);
    whole.curved.ports[0].b = at(90, 110);
    let c = join(&mut whole, &level(100), Some(head(100)));
    assert_eq!(found(&whole), [(Rule::CurveBroken, c, None)]);
}

#[test]
fn a_route_reaches_the_outline_or_is_carried_there() {
    let mut whole = slanted();
    whole.items.push(Item {
        edge: Some(0),
        ..item(Role::Segment, rect(90, 99, 300, 101))
    });
    whole.edges.push(Edge {
        from: 0,
        to: 1,
        first: 2,
        count: 1,
        trunk: None,
    });
    assert_eq!(found(&whole), [(Rule::RouteOffOutline, 2, Some(0))]);
    join_ends(&mut whole, (0, 2), &[line(at(80, 100), at(90, 100))], None);
    assert_eq!(found(&whole), []);
}

#[test]
fn an_outline_through_the_room_of_its_box_is_found() {
    let mut whole = slanted();
    assert_eq!(found(&whole), []);
    whole.items[0].slot = rect(32, 84, 80, 116);
    assert_eq!(found(&whole), [(Rule::ShapeOverflow, 0, None)]);
}

#[test]
fn a_curve_past_the_canvas_is_found_and_ink_past_its_item_is_refused() {
    let mut whole = pair();
    let over = cubic(at(90, 100), at(150, 250), at(240, 250), at(300, 100));
    let c = join(&mut whole, &[over], None);
    assert!(found(&whole).contains(&(Rule::OutsideCanvas, c, None)));
    whole.items[c].rect = whole.canvas;
    whole.items[c].slot = whole.canvas;
    assert_eq!(admit(whole).unwrap_err(), Refusal::BadCurve(0));
}

#[test]
fn a_curve_item_without_its_curve_is_refused() {
    let mut whole = pair();
    whole.items.push(item(Role::Curve, rect(100, 90, 120, 95)));
    assert!(admit(whole).is_err());
}

/// The findings that a line comes onto box `j`.
fn onto(whole: &Scene, line: usize, j: usize) -> bool {
    found(whole).contains(&(Rule::CurveThroughBox, line, Some(j)))
}

/// A line through these points, in whole units.
fn through(points: &[(i32, i32)]) -> Vec<CurvePiece> {
    points
        .windows(2)
        .map(|p| line(at(p[0].0, p[0].1), at(p[1].0, p[1].1)))
        .collect()
}

#[test]
fn a_line_does_not_come_back_to_a_box_it_ends_at() {
    // Out of the left side of the left box and over it to the right one.
    let round = |y: i32| {
        through(&[
            (10, 100),
            (5, 100),
            (5, y),
            (250, y),
            (250, 100),
            (300, 100),
        ])
    };
    let mut whole = pair();
    join(&mut whole, &round(70), None);
    assert_eq!(found(&whole), []);
    let mut whole = pair();
    let c = join(&mut whole, &round(90), None);
    assert_eq!(found(&whole), [(Rule::CurveThroughBox, c, Some(0))]);
    // Along the top of it, a unit off, and nearer.
    let mut whole = pair();
    join(&mut whole, &round(78), None);
    assert_eq!(found(&whole), []);
    whole.items[0].rect.y0 -= 1;
    whole.items[0].slot = whole.items[0].rect;
    assert!(onto(&whole, 2, 0));
    // Through the box it goes to, before it gets to its port.
    let mut whole = pair();
    let through_it = [(90, 100), (150, 100), (390, 90), (390, 100), (380, 100)];
    let c = join(&mut whole, &through(&through_it), None);
    assert_eq!(found(&whole), [(Rule::CurveThroughBox, c, Some(1))]);
    // Its head at the other end is over the box it starts at.
    let mut whole = pair();
    let mut far = head(100);
    let c = join(&mut whole, &level(100), Some(far));
    assert!(!onto(&whole, c, 0));
    far.ink.x0 = 90 * U + U / 2;
    whole.curved.curves[0].head = Some(far);
    assert!(onto(&whole, c, 0));
    whole.curved.curves[0] = Curve {
        from: 1,
        to: 0,
        head: None,
        tail: Some(far),
        ..whole.curved.curves[0]
    };
    assert!(onto(&whole, c, 0));
}

#[test]
fn a_line_from_a_box_to_itself_keeps_off_it_in_between() {
    let mut whole = pair();
    let clear = [(90, 90), (120, 90), (120, 110), (90, 110)];
    join_ends(&mut whole, (0, 0), &through(&clear), None);
    assert_eq!(found(&whole), []);
    let mut whole = pair();
    let over = [
        (90, 90),
        (120, 90),
        (120, 95),
        (80, 95),
        (120, 110),
        (90, 110),
    ];
    let c = join_ends(&mut whole, (0, 0), &through(&over), None);
    assert_eq!(found(&whole), [(Rule::CurveThroughBox, c, Some(0))]);
}

/// A container with a border of 2 units (item 0), a box in it (1) and one beside it (2).
fn holding() -> Scene {
    let mut whole = scene(vec![
        item(Role::Box, rect(20, 20, 220, 180)),
        item(Role::Box, rect(120, 80, 160, 120)),
        item(Role::Box, rect(300, 80, 380, 120)),
    ]);
    whole.items[0].slot = rect(22, 22, 218, 178);
    whole.items[1].parent = Some(0);
    whole
}

#[test]
fn a_line_into_a_container_stays_in_it() {
    let inward = |points: &[(i32, i32)]| {
        let mut whole = holding();
        let c = join_ends(&mut whole, (0, 1), &through(points), None);
        (onto(&whole, c, 0), found(&whole).len())
    };
    assert_eq!(inward(&[(20, 100), (30, 100), (120, 100)]), (false, 0));
    // Out over the top of it and back.
    let out = [(20, 100), (30, 100), (60, 10), (100, 100), (120, 100)];
    assert_eq!(inward(&out), (true, 1));
    // Onto its border, and just clear of it.
    let low = |y: i32| {
        [
            (20, 100),
            (30, 100),
            (30, y),
            (100, y),
            (100, 100),
            (120, 100),
        ]
    };
    assert_eq!(inward(&low(178)), (true, 1));
    assert_eq!(inward(&low(177)), (false, 0));
    // One long piece from the contact that swings out at the top.
    let mut whole = holding();
    let swing = cubic(at(20, 100), at(60, -80), at(80, -80), at(120, 100));
    let c = join_ends(&mut whole, (0, 1), &[swing], None);
    assert!(onto(&whole, c, 0));
}

#[test]
fn a_line_crosses_the_border_round_its_end_and_does_not_run_along_it() {
    let outward = |points: &[(i32, i32)]| {
        let mut whole = holding();
        let c = join_ends(&mut whole, (1, 2), &through(points), None);
        (onto(&whole, c, 0), found(&whole).len())
    };
    assert_eq!(outward(&[(160, 100), (300, 100)]), (false, 0));
    let by_way = |x: i32, y: i32| {
        [
            (160, 100),
            (x, 100),
            (x, y),
            (270, y),
            (270, 100),
            (300, 100),
        ]
    };
    // Along the right side, the top and the bottom, on the border and beside it.
    assert_eq!(outward(&by_way(219, 60)), (true, 1));
    assert_eq!(outward(&by_way(216, 60)), (false, 0));
    assert_eq!(outward(&by_way(200, 21)), (true, 1));
    assert_eq!(outward(&by_way(200, 179)), (true, 1));
    // Along the left side, and the same line the other way round.
    let left = [
        (120, 100),
        (21, 100),
        (21, 60),
        (30, 10),
        (270, 10),
        (270, 100),
        (300, 100),
    ];
    assert_eq!(outward(&left), (true, 1));
    let mut whole = holding();
    let mut back = by_way(219, 60);
    back.reverse();
    let c = join_ends(&mut whole, (2, 1), &through(&back), None);
    assert!(onto(&whole, c, 0));
}

#[test]
fn a_line_keeps_off_the_outline_it_left_and_the_room_beside_it_is_free() {
    let from_slant = |points: &[(i32, i32)]| {
        let mut whole = slanted();
        let c = join(&mut whole, &through(points), None);
        (onto(&whole, c, 0), found(&whole).len())
    };
    // Down between the slanted side and the rectangle.
    let beside = [(80, 100), (85, 100), (85, 118), (100, 130), (300, 100)];
    assert_eq!(from_slant(&beside), (false, 0));
    // Back through the slanted side, and out at the bottom.
    let back = [(80, 100), (100, 100), (69, 119), (100, 130), (300, 100)];
    assert_eq!(from_slant(&back), (true, 1));
    // To the room of the contents, all in the piece at the contact.
    let mut whole = slanted();
    whole.items[0].slot = rect(32, 84, 82, 90);
    let c = join(
        &mut whole,
        &through(&[(80, 100), (97, 67), (300, 100)]),
        None,
    );
    assert!(!onto(&whole, c, 0));
    whole.items[0].slot = rect(32, 84, 85, 90);
    assert!(onto(&whole, c, 0));
}

#[test]
fn a_line_that_never_leaves_the_rectangle_of_its_shape_is_found() {
    // Between the slanted side and the rectangle, clear of both: whether a line that never
    // leaves the rectangle is inside the outline is not told apart, so it is refused.
    let loops = |x: i32| {
        let mut whole = slanted();
        let points = [(75, 110), (x, 110), (x, 114), (73, 114)];
        let c = join_ends(&mut whole, (0, 0), &through(&points), None);
        onto(&whole, c, 0)
    };
    assert!(loops(85));
    assert!(!loops(92));
}

#[test]
fn a_line_crosses_a_drawn_outline_round_its_end_steeply() {
    let mut whole = slanted();
    whole.items[0].slot = rect(32, 84, 68, 116);
    let inner = Item {
        parent: Some(0),
        ..item(Role::Box, rect(40, 95, 56, 105))
    };
    whole.items.push(inner);
    let steep = through(&[(56, 100), (300, 100)]);
    let c = join_ends(&mut whole, (2, 1), &steep, None);
    assert!(!onto(&whole, c, 0));
    let mut whole = slanted();
    whole.items.push(inner);
    let along = through(&[(56, 100), (74, 100), (72, 116), (100, 130), (300, 100)]);
    let c = join_ends(&mut whole, (2, 1), &along, None);
    assert!(onto(&whole, c, 0));
    // From the outline to the box in it: out through the slanted side and in again.
    let mut whole = slanted();
    whole.items.push(inner);
    let c = join_ends(
        &mut whole,
        (0, 2),
        &through(&[(80, 100), (60, 100), (56, 100)]),
        None,
    );
    assert!(!onto(&whole, c, 0));
    let mut whole = slanted();
    whole.items.push(inner);
    let out = through(&[(80, 100), (65, 100), (85, 102), (65, 104), (56, 104)]);
    let c = join_ends(&mut whole, (0, 2), &out, None);
    assert!(onto(&whole, c, 0));
}
