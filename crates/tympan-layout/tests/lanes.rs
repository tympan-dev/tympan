//! Lanes, self-loops, trunks and the ways round: the corners they take.

mod grid_support;

use std::num::NonZeroUsize;

use grid_support::*;
use tympan_layout::layout;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::OpKind;
use tympan_model::figure::{BoxDecl, Container, EdgeDecl, FigureParts, Lane};
use tympan_model::id::ItemRef;
use tympan_model::kit::{ArrowHead, Kit, KitParts};
use tympan_model::placed::Placed;
use tympan_model::span::Span;

fn kit() -> Kit {
    let mut kit: KitParts = kit_parts();
    kit.edges.default.head = Some(ArrowHead {
        length: 6 * U,
        width: 6 * U,
    });
    Kit::new(kit).expect("a kit")
}

/// Boxes named by the letters of `ids`, each 54 by 52.
fn boxes(ids: &str) -> Vec<BoxDecl> {
    ids.chars().map(|c| leaf(&c.to_string(), "ab")).collect()
}

fn with(rows: &[&str], boxes: Vec<BoxDecl>, edges: &[(&str, &str, Option<Lane>)]) -> FigureParts {
    let mut parts = parts(rows, boxes);
    parts.edges = edges
        .iter()
        .map(|(a, b, lane)| {
            let mut edge = EdgeDecl::new(Span::new(0, 0), at(name(a), "from"), at(name(b), "to"));
            edge.routing.lane = lane.map(|l| at(l, "edge.lane"));
            edge
        })
        .collect();
    parts
}

fn place(parts: FigureParts) -> Placed {
    let placed = layout(&figure(parts), &kit(), &Fake).expect("placed");
    assert_eq!(findings(&placed), []);
    placed
}

fn refused(parts: FigureParts) -> Vec<Diagnostic> {
    layout(&figure(parts), &kit(), &Fake).expect_err("diagnostics")
}

/// The drawn corners of every route, in units.
fn routes(placed: &Placed) -> Vec<Vec<(i32, i32)>> {
    placed
        .drawing()
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Route { points, .. } => {
                Some(points.iter().map(|p| (p.x / U, p.y / U)).collect())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_back_edge_runs_below_the_pipeline() {
    let placed = place(with(
        &["a b c"],
        boxes("abc"),
        &[("c", "a", Some(Lane::Below))],
    ));
    let found = &routes(&placed)[0];
    // Down from c, back along the lane, and up into a.
    assert_eq!(found.len(), 4, "{found:?}");
    assert_eq!(
        (found[0].1, found[1].1, found[2].1),
        (76, found[1].1, found[1].1)
    );
    assert!(found[1].1 > 76 && found[0].0 > found[3].0, "{found:?}");
}

#[test]
fn two_back_edges_take_a_track_each_the_first_nearest() {
    let placed = place(with(
        &["a b c"],
        boxes("abc"),
        &[("b", "a", Some(Lane::Below)), ("c", "a", Some(Lane::Below))],
    ));
    let found = routes(&placed);
    assert!(found[0][1].1 < found[1][1].1, "{found:?}");
    // The outer one arrives at a to the left of the inner one, so they do not cross.
    assert!(found[1][3].0 < found[0][3].0, "{found:?}");
}

#[test]
fn a_skip_runs_above() {
    let placed = place(with(
        &["a b c"],
        boxes("abc"),
        &[("a", "c", Some(Lane::Above))],
    ));
    let found = &routes(&placed)[0];
    assert_eq!(found.len(), 4, "{found:?}");
    assert!(found[1].1 < found[0].1, "{found:?}");
}

#[test]
fn a_lane_may_run_through_an_inner_gap() {
    let placed = place(with(
        &["a b", "c d"],
        boxes("abcd"),
        &[("a", "b", Some(Lane::Row(NonZeroUsize::MIN)))],
    ));
    let found = &routes(&placed)[0];
    // Between the first row, which ends at 76, and the second.
    assert!(found[1].1 > 76 && found[1].1 < 112, "{found:?}");
    let none = with(
        &["a b"],
        boxes("ab"),
        &[(
            "a",
            "b",
            Some(Lane::Column(NonZeroUsize::MIN.saturating_add(4))),
        )],
    );
    assert_eq!(refused(none)[0].code(), Code::S013);
}

#[test]
fn a_self_loop_takes_the_top_right_corner() {
    let placed = place(with(&["a"], boxes("a"), &[("a", "a", None)]));
    let found = &routes(&placed)[0];
    assert_eq!(found.len(), 5, "{found:?}");
    // Out of the top, over the corner, and back into the right side.
    let (first, last) = (found[0], found[4]);
    assert!(found[1].1 < first.1 && found[2].0 > last.0 && last.1 > first.1);
}

#[test]
fn a_lane_inside_a_container_stays_inside_it() {
    let mut outer = leaf("g", "ab");
    outer.inside.container = Some(Container {
        grid: grid(&["a b c"]),
        heading: None,
    });
    let mut all = boxes("abc");
    all.push(outer);
    let placed = place(with(&["g"], all, &[("c", "a", Some(Lane::Below))]));
    let found = &routes(&placed)[0];
    let holder = placed.scene().items[0].rect;
    assert!(found[1].1 < holder.y1 / U, "{found:?}");
}

#[test]
fn edges_of_one_trunk_leave_as_one_line() {
    let mut parts = with(
        &["a b", ". c"],
        boxes("abc"),
        &[("a", "b", None), ("a", "c", None)],
    );
    for edge in &mut parts.edges {
        edge.routing.trunk = Some(at(name("out"), "edge.trunk"));
    }
    let placed = place(parts);
    let found = routes(&placed);
    // Both from one port, parting at the turn.
    assert_eq!(found[0][0], found[1][0], "{found:?}");
    assert!(placed.scene().edges.iter().all(|e| e.trunk == Some(0)));
}

#[test]
fn a_self_loop_leaves_a_straight_line_in_the_middle_of_its_side() {
    // Straight lines end on both sides of b, so whichever corner the loop takes has one.
    let placed = place(with(
        &["a b c"],
        boxes("abc"),
        &[("a", "b", None), ("b", "c", None), ("b", "b", None)],
    ));
    let routes = routes(&placed);
    let middle = routes[0][0].1;
    assert_eq!(routes[1][0].1, middle, "{routes:?}");
    // The boxes are 52 tall: the lines run half way down, and the loop comes back above.
    let end = routes[2].last().expect("an end").1;
    assert_eq!(middle - routes[2][0].1, 26, "{routes:?}");
    assert!(end < middle, "{routes:?}");
}

#[test]
fn a_self_loop_takes_a_corner_no_straight_line_uses() {
    let placed = place(with(
        &["a b"],
        boxes("ab"),
        &[("a", "b", None), ("a", "a", None)],
    ));
    let routes = routes(&placed);
    // Out of the top and back into the left side.
    let (first, last) = (routes[1][0], routes[1][routes[1].len() - 1]);
    assert!(last.0 < first.0 && last.1 < routes[0][0].1, "{routes:?}");
}

#[test]
fn a_line_keeps_the_kit_clearance_from_a_heading_it_passes() {
    let mut office = leaf("o", "wwwwwwwwww");
    office.inside.container = Some(Container {
        grid: grid(&["a"]),
        heading: None,
    });
    let placed = place(with(
        &["o d"],
        vec![office, leaf("a", "abcdefghij"), leaf("d", "ab")],
        &[("d", "a", Some(Lane::Above))],
    ));
    let rect = |id: &str| {
        let what = ItemRef::Box(name(id));
        let index = placed
            .items()
            .iter()
            .position(|r| *r == what)
            .expect("a box");
        placed.scene().items[index].rect
    };
    // The heading is ten characters of 7 units, from the container's padding and border.
    let heading_ends = rect("o").x0 / U + 21 + 70;
    let found = &routes(&placed)[0];
    let down = found[found.len() - 1].0;
    assert!(
        down >= heading_ends + 12,
        "{found:?}, heading ends {heading_ends}"
    );
    assert!(down < rect("a").x1 / U, "{found:?}");
}
