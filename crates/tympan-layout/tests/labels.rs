//! Edge labels: where they stand, what they make room for, and what is said when they cannot.

mod grid_support;

use grid_support::*;
use tympan_kernel::{Item, Rect, Rule};
use tympan_layout::layout;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::OpKind;
use tympan_model::figure::{BoxDecl, Container, EdgeDecl, FigureParts, TrackSpec};
use tympan_model::geom::Point;
use tympan_model::id::ItemRef;
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;
use tympan_model::span::Span;

fn boxes(ids: &str) -> Vec<BoxDecl> {
    ids.chars().map(|c| leaf(&c.to_string(), "ab")).collect()
}

/// Edges written as `(from, to, label)`.
fn with(rows: &[&str], boxes: Vec<BoxDecl>, edges: &[(&str, &str, &str)]) -> FigureParts {
    let mut parts = parts(rows, boxes);
    parts.edges = edges
        .iter()
        .map(|(a, b, label)| {
            let mut edge = EdgeDecl::new(Span::new(0, 0), at(name(a), "from"), at(name(b), "to"));
            edge.labels.main = Some(at((*label).to_owned(), "edge.label"));
            edge
        })
        .collect();
    parts
}

fn place(parts: FigureParts) -> Placed {
    let kit = Kit::new(kit_parts()).expect("a kit");
    let placed = layout(&figure(parts), &kit, &Fake).expect("placed");
    assert_eq!(findings(&placed), []);
    placed
}

fn refused(parts: FigureParts) -> Vec<Diagnostic> {
    let kit = Kit::new(kit_parts()).expect("a kit");
    layout(&figure(parts), &kit, &Fake).expect_err("diagnostics")
}

fn codes(found: &[Diagnostic]) -> Vec<Code> {
    found.iter().map(Diagnostic::code).collect()
}

fn item(placed: &Placed, what: &ItemRef) -> Item {
    let i = placed.items().iter().position(|r| r == what);
    placed.scene().items[i.expect("an item")]
}

/// The room of edge `n`'s label, in units.
fn slot(placed: &Placed, n: usize) -> (i32, i32, i32, i32) {
    let Rect { x0, y0, x1, y1 } = item(placed, &ItemRef::EdgeLabel(n)).slot;
    (x0 / U, y0 / U, x1 / U, y1 / U)
}

/// The first corner of the route of edge `n`, in units.
fn corners(placed: &Placed, n: usize) -> Vec<(i32, i32)> {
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
        .nth(n)
        .expect("a route")
}

#[test]
fn a_label_stands_above_the_middle_of_a_level_line() {
    let placed = place(with(&["a b"], boxes("ab"), &[("a", "b", "yes")]));
    // Three letters of 6 by 12; the line is at 50, one unit thick, and the gap to it 4.
    assert_eq!(corners(&placed, 0), [(78, 50), (118, 50)]);
    assert_eq!(slot(&placed, 0), (89, 33, 107, 45));
    let label = item(&placed, &ItemRef::EdgeLabel(0));
    assert_eq!((label.parent, label.edge), (None, Some(0)));
}

#[test]
fn a_gap_grows_to_hold_its_label_and_no_more() {
    let placed = place(with(&["a b"], boxes("ab"), &[("a", "b", "ten letter")]));
    // 60 of text and the margin of 8 at both ends.
    assert_eq!(corners(&placed, 0), [(78, 50), (154, 50)]);
    assert_eq!(slot(&placed, 0), (86, 33, 146, 45));
}

#[test]
fn an_upright_line_has_its_label_to_the_right() {
    let placed = place(with(&["a", "b"], boxes("ab"), &[("a", "b", "yes")]));
    let line = corners(&placed, 0);
    let (left, top, _, bottom) = slot(&placed, 0);
    assert_eq!(left, line[0].0 + 4);
    assert_eq!(top + bottom, line[0].1 + line[1].1);
}

#[test]
fn a_fixed_gap_too_small_is_said_with_the_overflow() {
    let mut parts = with(&["a b"], boxes("ab"), &[("a", "b", "ten letter")]);
    parts.grid.column_gaps = Some(vec![at(TrackSpec::Fixed(40 * U), "figure.gap")]);
    let placed = {
        let kit = Kit::new(kit_parts()).expect("a kit");
        layout(&figure(parts), &kit, &Fake).expect("placed")
    };
    let found = findings(&placed);
    let overflow = found.iter().find(|f| f.rule == Rule::LabelOverflow);
    // 60 of text in the 40 of the gap less 4 at each end.
    assert_eq!(overflow.map(|f| (f.dx, f.dy)), Some((14 * U, 0)));
}

#[test]
fn the_labels_of_a_fork_stand_alike_and_apart() {
    let placed = place(with(
        &["a b", ". c", ". d"],
        boxes("abcd"),
        &[("a", "b", "one"), ("a", "c", "two"), ("a", "d", "six")],
    ));
    let slots = [0, 1, 2].map(|n| slot(&placed, n));
    // The same side of their own last legs, at the same distance, and in one column.
    for (n, s) in slots.iter().enumerate() {
        let end = *corners(&placed, n).last().expect("an end");
        assert_eq!((s.0, end.1 - s.3), (slots[0].0, 5), "{n}");
    }
}

#[test]
fn the_figure_may_name_the_leg_and_nudge_the_label() {
    let mut parts = with(&["a b", ". c"], boxes("abc"), &[("a", "c", "yes")]);
    let free = place(parts.clone());
    parts.edges[0].labels.offset = Some(at(Point { x: 2 * U, y: -U }, "edge[0].label_offset"));
    let nudged = place(parts.clone());
    let (a, b) = (slot(&free, 0), slot(&nudged, 0));
    assert_eq!(b, (a.0 + 2, a.1 - 1, a.2 + 2, a.3 - 1));

    parts.edges[0].labels.at = Some(at(
        std::num::NonZeroUsize::new(5).expect("five"),
        "edge[0].label_at",
    ));
    let found = refused(parts);
    assert_eq!(codes(&found), [Code::S013]);
}

#[test]
fn a_label_in_a_container_names_it_as_its_parent() {
    let mut outer = leaf("g", "ab");
    outer.inside.container = Some(Container {
        grid: grid(&["a b"]),
        heading: None,
    });
    let mut all = boxes("ab");
    all.push(outer);
    let placed = place(with(&["g"], all, &[("a", "b", "yes")]));
    let label = item(&placed, &ItemRef::EdgeLabel(0));
    let holder = label.parent.expect("a parent");
    assert_eq!(
        placed.items().iter().nth(holder),
        Some(&ItemRef::Box(name("g")))
    );
}

#[test]
fn an_unknown_text_role_is_said() {
    let mut parts = with(&["a b"], boxes("ab"), &[("a", "b", "yes")]);
    parts.edges[0].labels.role = Some(at(name("loud"), "edge[0].text"));
    assert_eq!(codes(&refused(parts)), [Code::K003]);
}
