//! Tests of the stroke rules. The predicate has an oracle that shares nothing with it: the
//! segment's parameter range is clipped by each side of the grown label in exact fractions.

use alloc::vec;
use alloc::vec::Vec;

use super::*;
use crate::scene::{Allow, Item, Refusal, STROKE_LIMIT, admit};
use crate::{COORD_LIMIT, SUBUNITS_PER_UNIT, check};

const U: i32 = SUBUNITS_PER_UNIT;

fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
    Rect { x0, y0, x1, y1 }
}

fn at(x: i32, y: i32) -> Point {
    Point { x, y }
}

fn stroke(a: Point, b: Point, half: i32, group: usize) -> Stroke {
    Stroke {
        a,
        b,
        half,
        parent: None,
        group,
    }
}

/// Whether some `t` in [0, 1] puts the point `a + t (b - a)` strictly inside `label` grown by
/// `half + INK_GAP`. Each side bounds `t` strictly from one end, kept as a fraction with a
/// denominator above zero.
fn clipped(s: Stroke, r: Rect) -> bool {
    if r.x0 >= r.x1 || r.y0 >= r.y1 {
        return false;
    }
    let grow = i64::from(s.half) + i64::from(INK_GAP);
    let (x0, y0) = (i64::from(r.x0) - grow, i64::from(r.y0) - grow);
    let (x1, y1) = (i64::from(r.x1) + grow, i64::from(r.y1) + grow);
    let (ax, ay) = (i64::from(s.a.x), i64::from(s.a.y));
    let (dx, dy) = (i64::from(s.b.x) - ax, i64::from(s.b.y) - ay);
    // The open range of t is (low.0 / low.1, high.0 / high.1).
    let (mut low, mut high) = ((-1_i64, 1_i64), (2_i64, 1_i64));
    for (p, q) in [(-dx, ax - x0), (dx, x1 - ax), (-dy, ay - y0), (dy, y1 - ay)] {
        // p t < q
        if p == 0 {
            if q <= 0 {
                return false;
            }
        } else if p > 0 {
            if q * high.1 < high.0 * p {
                high = (q, p);
            }
        } else if -q * low.1 > low.0 * -p {
            low = (-q, -p);
        }
    }
    // The open range is not empty and reaches into [0, 1].
    low.0 * high.1 < high.0 * low.1 && low.0 < low.1 && high.0 > 0
}

#[test]
fn agrees_with_clipping_on_a_small_grid() {
    let v = |n: i32| n * U;
    let mut labels = Vec::new();
    for x0 in 0..5 {
        for x1 in x0..5 {
            for y0 in 0..5 {
                for y1 in y0..5 {
                    labels.push(rect(v(x0), v(y0), v(x1), v(y1)));
                }
            }
        }
    }
    let mut hits = 0_u32;
    for n in 0..625 {
        let (ax, ay, bx, by) = (n % 5, n / 5 % 5, n / 25 % 5, n / 125);
        for half in 0..2 {
            let s = stroke(at(v(ax), v(ay)), at(v(bx), v(by)), v(half), 0);
            for &r in &labels {
                assert_eq!(stroke_meets(s, r), clipped(s, r), "{s:?} {r:?}");
                hits += u32::from(stroke_meets(s, r));
            }
        }
    }
    assert!(hits > 100_000);
}

#[test]
fn the_gap_is_exact_on_each_side() {
    let label = rect(10 * U, 10 * U, 12 * U, 12 * U);
    let half = 512;
    let near = 10 * U - U - half;
    let far = 12 * U + U + half;
    for (upright, edge, inward) in [
        (true, near, 1),
        (true, far, -1),
        (false, near, 1),
        (false, far, -1),
    ] {
        let line = |c: i32| {
            if upright {
                stroke(at(c, 0), at(c, 20 * U), half, 0)
            } else {
                stroke(at(0, c), at(20 * U, c), half, 0)
            }
        };
        assert!(!stroke_meets(line(edge), label));
        assert!(stroke_meets(line(edge + inward), label));
    }
}

#[test]
fn a_slanted_line_is_judged_by_its_normal() {
    // Grown by one unit the label is (-1, -1) to (3, 3) in units: the line x + y = 6 passes
    // through its corner (3, 3), and both spans overlap.
    let label = rect(0, 0, 2 * U, 2 * U);
    let line = |sum: i32| stroke(at(0, sum), at(sum, 0), 0, 0);
    assert!(!stroke_meets(line(6 * U), label));
    assert!(stroke_meets(line(6 * U - 1), label));
}

#[test]
fn each_corner_counts() {
    // A diagonal that cuts off one corner only of the grown label, for each of the four.
    let label = rect(U, U, 9 * U, 9 * U);
    let cut =
        |ax: i32, ay: i32, bx: i32, by: i32| stroke(at(ax * U, ay * U), at(bx * U, by * U), 0, 0);
    for piece in [
        cut(-1, 2, 2, -1),
        cut(8, -1, 11, 2),
        cut(11, 8, 8, 11),
        cut(2, 11, -1, 8),
    ] {
        assert!(stroke_meets(piece, label), "{piece:?}");
    }
}

#[test]
fn extreme_coordinates_do_not_saturate() {
    let c = COORD_LIMIT;
    let label = rect(-c, -c, c, c);
    let s = stroke(at(-c, -c), at(c, c), 1 << 20, 0);
    assert!(stroke_meets(s, label));
    let corner = rect(c - 2, -c, c, -c + 2);
    assert!(!stroke_meets(stroke(at(-c, -c), at(c, c), 0, 0), corner));
}

fn label(r: Rect) -> Item {
    Item {
        role: Role::Label,
        rect: r,
        slot: r,
        parent: None,
        edge: None,
    }
}

fn boxed(r: Rect) -> Item {
    Item {
        role: Role::Box,
        rect: r,
        slot: r,
        parent: None,
        edge: None,
    }
}

fn scene(items: Vec<Item>, strokes: Vec<Stroke>) -> Scene {
    Scene {
        canvas: rect(0, 0, 100 * U, 100 * U),
        clearance: 0,
        items,
        edges: Vec::new(),
        allows: Vec::new(),
        strokes,
        groups: Vec::new(),
        curved: crate::Curved::default(),
    }
}

fn run(scene: Scene) -> Vec<Finding> {
    check(&admit(scene).unwrap())
}

#[test]
fn one_finding_for_each_label_and_group() {
    let labels = vec![
        label(rect(10 * U, 10 * U, 20 * U, 14 * U)),
        label(rect(10 * U, 50 * U, 20 * U, 54 * U)),
    ];
    let level = |y: i32, group: usize| stroke(at(2 * U, y * U), at(40 * U, y * U), U, group);
    // Group 0 meets the first label twice, group 2 both labels, group 1 neither.
    let strokes = vec![
        level(11, 0),
        level(12, 0),
        level(30, 1),
        level(13, 2),
        level(52, 2),
        level(53, 2),
    ];
    let found = run(scene(labels, strokes));
    let pairs: Vec<_> = found.iter().map(|f| (f.rule, f.a, f.b)).collect();
    assert_eq!(
        pairs,
        vec![
            (Rule::LabelOnStroke, 0, Some(0)),
            (Rule::LabelOnStroke, 0, Some(2)),
            (Rule::LabelOnStroke, 1, Some(2)),
        ]
    );
    assert!(found.iter().all(|f| f.dx == 0 && f.dy == 0));
}

#[test]
fn an_exception_names_a_group_and_excuses_all_of_it() {
    let items = vec![label(rect(10 * U, 10 * U, 20 * U, 14 * U))];
    let level = |y: i32, group: usize| stroke(at(2 * U, y * U), at(40 * U, y * U), U, group);
    let mut whole = scene(items, vec![level(11, 7), level(12, 7), level(13, 8)]);
    whole.allows = vec![
        Allow {
            rule: Rule::LabelOnStroke,
            a: 0,
            b: Some(7),
        },
        Allow {
            rule: Rule::LabelOnStroke,
            a: 0,
            b: Some(9),
        },
    ];
    let pairs: Vec<_> = run(whole).iter().map(|f| (f.rule, f.a, f.b)).collect();
    assert_eq!(
        pairs,
        vec![
            (Rule::LabelOnStroke, 0, Some(8)),
            (Rule::UnusedAllow, 1, None),
        ]
    );
}

#[test]
fn an_exception_does_not_swap_a_label_and_a_group() {
    // Label 1 meets group 0; an exception about label 0 and group 1 does not excuse it.
    let items = vec![
        label(rect(40 * U, 40 * U, 41 * U, 41 * U)),
        label(rect(10 * U, 10 * U, 20 * U, 14 * U)),
    ];
    let line = stroke(at(2 * U, 12 * U), at(30 * U, 12 * U), U, 0);
    let mut whole = scene(items, vec![line]);
    whole.allows = vec![Allow {
        rule: Rule::LabelOnStroke,
        a: 0,
        b: Some(1),
    }];
    let pairs: Vec<_> = run(whole).iter().map(|f| (f.rule, f.a, f.b)).collect();
    assert_eq!(
        pairs,
        vec![
            (Rule::LabelOnStroke, 1, Some(0)),
            (Rule::UnusedAllow, 0, None),
        ]
    );
}

#[test]
fn a_stroke_stays_in_the_canvas_and_in_its_box() {
    let area = boxed(rect(10 * U, 10 * U, 90 * U, 90 * U));
    let held = |a: Point, b: Point, group: usize| Stroke {
        parent: Some(0),
        ..stroke(a, b, U, group)
    };
    let inside = held(at(11 * U, 11 * U), at(89 * U, 89 * U), 0);
    assert!(run(scene(vec![area], vec![inside])).is_empty());
    // One sub-unit past the box's left side, twice: one finding.
    let out = held(at(11 * U - 1, 20 * U), at(30 * U, 20 * U), 1);
    let found = run(scene(vec![area], vec![inside, out, out]));
    assert_eq!(found, vec![finding(Rule::StrokeOutsideParent, 1, Some(0))]);
    // Past the canvas on the right.
    let gone = stroke(at(20 * U, 20 * U), at(99 * U + 1, 20 * U), U, 3);
    let found = run(scene(vec![area], vec![gone]));
    assert_eq!(found, vec![finding(Rule::StrokeOutsideCanvas, 3, None)]);
}

#[test]
fn admit_refuses_each_malformed_stroke() {
    let area = boxed(rect(0, 0, 50 * U, 50 * U));
    let good = stroke(at(U, U), at(2 * U, U), 0, 5);
    let refused = |strokes: Vec<Stroke>| {
        admit(scene(vec![area, label(rect(U, U, 2 * U, 2 * U))], strokes)).err()
    };
    assert_eq!(refused(vec![good]), None);
    for bad in [
        stroke(at(COORD_LIMIT + 1, U), at(U, U), 0, 5),
        stroke(at(U, U), at(U, -COORD_LIMIT - 1), 0, 5),
        stroke(at(U, U), at(U, U), -1, 5),
        stroke(at(U, U), at(U, U), (1 << 20) + 1, 5),
        stroke(at(U, U), at(U, U), 0, 1024),
        Stroke {
            parent: Some(1),
            ..good
        },
        Stroke {
            parent: Some(2),
            ..good
        },
    ] {
        assert_eq!(refused(vec![bad]), Some(Refusal::BadStroke(0)), "{bad:?}");
    }
    // Groups do not go back, and a group has one parent.
    let earlier = Stroke { group: 4, ..good };
    let elsewhere = Stroke {
        parent: Some(0),
        ..good
    };
    assert_eq!(refused(vec![earlier, good]), None);
    assert_eq!(refused(vec![good, earlier]), Some(Refusal::BadStroke(1)));
    assert_eq!(refused(vec![good, elsewhere]), Some(Refusal::BadStroke(1)));
    assert_eq!(refused(vec![good; STROKE_LIMIT]), None);
    assert_eq!(
        refused(vec![good; STROKE_LIMIT + 1]),
        Some(Refusal::TooManyStrokes)
    );
}

#[test]
fn stroke_through_box_and_broken_arrows() {
    use crate::scene::{GROUP_LIMIT, StrokeGroup, StrokeGroupKind};

    let boxed = |r: Rect, parent| Item {
        role: Role::Box,
        rect: r,
        slot: r,
        parent,
        edge: None,
    };
    let area = boxed(rect(0, 0, 100 * U, 100 * U), None);
    let frame = boxed(rect(5 * U, 5 * U, 95 * U, 95 * U), Some(0));
    let note = boxed(rect(40 * U, 40 * U, 60 * U, 60 * U), Some(1));
    let line0 = Stroke {
        a: at(20 * U, 10 * U),
        b: at(20 * U, 90 * U),
        half: U / 2,
        parent: Some(0),
        group: 0,
    };
    let line1 = Stroke {
        a: at(80 * U, 10 * U),
        b: at(80 * U, 90 * U),
        half: U / 2,
        parent: Some(0),
        group: 1,
    };
    let good_arrow = Stroke {
        a: at(20 * U, 20 * U),
        b: at(80 * U, 20 * U),
        half: U / 2,
        parent: Some(1),
        group: 2,
    };
    let groups = vec![
        StrokeGroup {
            group: 0,
            kind: StrokeGroupKind::PassBox,
        },
        StrokeGroup {
            group: 1,
            kind: StrokeGroupKind::PassBox,
        },
        StrokeGroup {
            group: 2,
            kind: StrokeGroupKind::Arrow {
                from_group: 0,
                to_group: 1,
            },
        },
    ];
    let mut s = scene(vec![area, frame, note], vec![line0, line1, good_arrow]);
    s.groups = groups.clone();
    assert_eq!(run(s), []);

    let through_note = Stroke {
        a: at(20 * U, 50 * U),
        b: at(80 * U, 50 * U),
        half: U / 2,
        parent: Some(1),
        group: 2,
    };
    let mut s2 = scene(vec![area, frame, note], vec![line0, line1, through_note]);
    s2.groups = groups.clone();
    assert_eq!(run(s2), vec![finding(Rule::StrokeThroughBox, 2, Some(2))]);

    let short_arrow = Stroke {
        a: at(20 * U, 20 * U),
        b: at(75 * U, 20 * U),
        half: U / 2,
        parent: Some(1),
        group: 2,
    };
    let mut s3 = scene(vec![area, frame, note], vec![line0, line1, short_arrow]);
    s3.groups = groups;
    assert_eq!(run(s3), vec![finding(Rule::StrokeBroken, 2, None)]);

    // Group admission checks: out of range, duplicate/non-increasing, bad arrow target, too many.
    let mut bad = scene(vec![area], Vec::new());
    bad.groups = vec![StrokeGroup {
        group: GROUP_LIMIT,
        kind: StrokeGroupKind::Line,
    }];
    assert_eq!(admit(bad).err(), Some(Refusal::BadGroup(0)));
    let mut dup = scene(vec![area], Vec::new());
    dup.groups = vec![
        StrokeGroup {
            group: 1,
            kind: StrokeGroupKind::Line,
        },
        StrokeGroup {
            group: 1,
            kind: StrokeGroupKind::PassBox,
        },
    ];
    assert_eq!(admit(dup).err(), Some(Refusal::BadGroup(1)));
    let mut bad_target = scene(vec![area], Vec::new());
    bad_target.groups = vec![StrokeGroup {
        group: 0,
        kind: StrokeGroupKind::Arrow {
            from_group: 0,
            to_group: GROUP_LIMIT,
        },
    }];
    assert_eq!(admit(bad_target).err(), Some(Refusal::BadGroup(0)));
    let mut many = scene(vec![area], Vec::new());
    many.groups = (0..=GROUP_LIMIT)
        .map(|g| StrokeGroup {
            group: g.min(GROUP_LIMIT - 1),
            kind: StrokeGroupKind::Line,
        })
        .collect();
    assert_eq!(admit(many).err(), Some(Refusal::TooManyGroups));
}
