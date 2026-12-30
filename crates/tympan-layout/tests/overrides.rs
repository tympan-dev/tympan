//! Overrides to the sub-unit: what each moves, and that it moves nothing else.

mod grid_support;

use grid_support::*;
use tympan_kernel::Rect;
use tympan_layout::layout;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::OpKind;
use tympan_model::figure::{
    Align, Alignment, BoxDecl, Container, EdgeDecl, FigureParts, Fraction, Port, PortAt, Side,
    TrackSpec,
};
use tympan_model::geom::Point;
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

fn edge(from: &str, to: &str) -> EdgeDecl {
    EdgeDecl::new(Span::new(0, 0), at(name(from), "from"), at(name(to), "to"))
}

/// Three boxes over three, joined across and down, each edge with a label.
fn six(change: impl Fn(&mut FigureParts)) -> FigureParts {
    let boxes = "abcdef"
        .chars()
        .map(|c| leaf(&c.to_string(), "ab"))
        .collect();
    let mut parts = parts(&["a b c", "d e f"], boxes);
    parts.edges = [("a", "b"), ("b", "c"), ("a", "d"), ("d", "f"), ("e", "c")]
        .iter()
        .map(|(a, b)| {
            let mut edge = edge(a, b);
            edge.labels.main = Some(at("go".to_owned(), "edge.label"));
            edge
        })
        .collect();
    change(&mut parts);
    parts
}

fn change_box(parts: &mut FigureParts, id: &str, change: impl Fn(&mut BoxDecl)) {
    for decl in parts.boxes.iter_mut().filter(|b| b.name.value == name(id)) {
        change(decl);
    }
}

fn place(parts: FigureParts) -> Placed {
    layout(&figure(parts), &kit(), &Fake).expect("placed")
}

fn refused(parts: FigureParts) -> Vec<Diagnostic> {
    layout(&figure(parts), &kit(), &Fake).expect_err("diagnostics")
}

fn rects(placed: &Placed, what: &ItemRef) -> Vec<Rect> {
    placed
        .items()
        .iter()
        .zip(&placed.scene().items)
        .filter(|(found, _)| *found == what)
        .map(|(_, item)| item.rect)
        .collect()
}

fn boxed(placed: &Placed, id: &str) -> Rect {
    rects(placed, &ItemRef::Box(name(id)))[0]
}

/// The corners of each route, in sub-units, in the order of the edges.
fn routes(placed: &Placed) -> Vec<Vec<(i32, i32)>> {
    placed
        .drawing()
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Route { points, .. } => Some(points.iter().map(|p| (p.x, p.y)).collect()),
            _ => None,
        })
        .collect()
}

#[test]
fn half_a_unit_moves_one_box_by_512_and_nothing_else() {
    let plain = place(six(|_| {}));
    let nudged = place(six(|parts| {
        change_box(parts, "b", |b| {
            b.geometry.offset = Some(at(Point { x: 512, y: 0 }, "box.b.offset"));
        });
    }));
    assert_eq!(findings(&nudged), []);
    for id in ["a", "c", "d", "e", "f"] {
        assert_eq!(boxed(&nudged, id), boxed(&plain, id), "{id}");
    }
    let (was, is) = (boxed(&plain, "b"), boxed(&nudged, "b"));
    assert_eq!(
        (is.x0, is.y0, is.x1, is.y1),
        (was.x0 + 512, was.y0, was.x1 + 512, was.y1)
    );
    // The routes that do not touch b are as they were, labels included.
    for n in [2, 3, 4] {
        assert_eq!(routes(&nudged)[n], routes(&plain)[n], "edge {n}");
        let label = ItemRef::EdgeLabel(n);
        assert_eq!(rects(&nudged, &label), rects(&plain, &label), "label {n}");
    }
    assert_eq!(routes(&nudged)[0][1].0, routes(&plain)[0][1].0 + 512);
    assert_eq!(nudged.scene().canvas, plain.scene().canvas);
}

#[test]
fn a_nudged_label_moves_alone() {
    let plain = place(six(|_| {}));
    let nudged = place(six(|parts| {
        parts.edges[0].labels.offset = Some(at(Point { x: 512, y: -1024 }, "edge.label_offset"));
    }));
    let first = ItemRef::EdgeLabel(0);
    let (was, is) = (rects(&plain, &first)[0], rects(&nudged, &first)[0]);
    assert_eq!((is.x0 - was.x0, is.y0 - was.y0), (512, -1024));
    for n in 1..5 {
        let label = ItemRef::EdgeLabel(n);
        assert_eq!(rects(&nudged, &label), rects(&plain, &label), "label {n}");
    }
    assert_eq!(routes(&nudged), routes(&plain));
}

#[test]
fn a_nudged_container_takes_its_children() {
    let made = |offset: Option<Point>| {
        let mut outer = leaf("o", "");
        outer.inside.container = Some(Container {
            grid: grid(&["a b"]),
            heading: None,
        });
        outer.geometry.offset = offset.map(|o| at(o, "box.o.offset"));
        place(parts(
            &["o c"],
            vec![outer, leaf("a", "ab"), leaf("b", "ab"), leaf("c", "ab")],
        ))
    };
    let (plain, nudged) = (made(None), made(Some(Point { x: 0, y: 3 * U })));
    for id in ["o", "a", "b"] {
        assert_eq!(boxed(&nudged, id).y0, boxed(&plain, id).y0 + 3 * U, "{id}");
    }
    assert_eq!(boxed(&nudged, "c"), boxed(&plain, "c"));
}

#[test]
fn align_places_a_box_in_its_cell_at_its_own_size() {
    let made = |x: Align, y: Align| {
        let mut parts = parts(&["a", "b"], vec![leaf("a", "ab"), leaf("b", "abcdefgh")]);
        parts.grid.rows = Some(vec![
            at(TrackSpec::Fixed(90 * U), "rows[0]"),
            at(TrackSpec::Fit, "rows[1]"),
        ]);
        change_box(&mut parts, "a", |a| {
            a.geometry.align = Some(at(Alignment { x, y }, "box.a.align"));
        });
        place(parts)
    };
    let filled = boxed(&made(Align::Stretch, Align::Stretch), "a");
    let cell = boxed(&made(Align::Stretch, Align::Stretch), "b");
    assert_eq!((filled.x0, filled.x1), (cell.x0, cell.x1));
    assert_eq!(filled.y1 - filled.y0, 90 * U);
    let start = boxed(&made(Align::Start, Align::Start), "a");
    let end = boxed(&made(Align::End, Align::End), "a");
    assert_eq!((start.x0, start.y0), (cell.x0, filled.y0));
    assert_eq!((end.x1, end.y1), (cell.x1, filled.y1));
    assert_eq!(start.x1 - start.x0, 54 * U);
    let middle = boxed(&made(Align::Center, Align::Center), "a");
    assert_eq!(middle.x0 + middle.x1, cell.x0 + cell.x1);
    assert_eq!(middle.y0 + middle.y1, filled.y0 + filled.y1);
}

#[test]
fn ports_stand_where_they_are_put() {
    let placed = place(six(|parts| {
        let port = |side, at_side| Port { side, at: at_side };
        let third = PortAt::Fraction(Fraction::new(1, 3).expect("a third"));
        parts.edges[0].from_end.port = Some(at(port(Side::E, third), "edge.from_port"));
        parts.edges[0].to_end.port =
            Some(at(port(Side::W, PortAt::Offset(-4 * U)), "edge.to_port"));
    }));
    let (a, b) = (boxed(&placed, "a"), boxed(&placed, "b"));
    let route = &routes(&placed)[0];
    let third = (a.y0 + (a.y1 - a.y0) / 3) / U * U;
    assert_eq!(route[0], (a.x1, third));
    assert_eq!(route[route.len() - 1].1, (b.y0 + b.y1) / 2 - 4 * U);
}

#[test]
fn a_route_runs_through_its_waypoints() {
    let through = |points: &[(i32, i32)]| {
        let mut parts = parts(&["a b"], vec![leaf("a", "ab"), leaf("b", "ab")]);
        let mut wire = edge("a", "b");
        let points = points.iter().map(|&(x, y)| Point { x: x * U, y: y * U });
        wire.routing.via = Some(at(points.collect(), "edge.via"));
        parts.edges = vec![wire];
        parts
    };
    // a is 24..76 by 24..76, b 116..168.
    let placed = place(through(&[(40, 100), (150, 100)]));
    let units: Vec<(i32, i32)> = routes(&placed)[0]
        .iter()
        .map(|&(x, y)| (x / U, y / U))
        .collect();
    assert_eq!(units, [(40, 76), (40, 100), (150, 100), (150, 82)]);
    // Outside the canvas, which does not grow for them, and the checker says so.
    assert_eq!(placed.scene().canvas.y1, 100 * U);
    assert!(!findings(&placed).is_empty());
    // Inside it, the margin of 24 is kept below the line.
    let inside = place(through(&[(40, 99), (150, 99)]));
    assert_eq!(inside.scene().canvas.y1, (99 + 24) * U);
    assert!(findings(&inside).is_empty());
    let off = refused(through(&[(100, 100)]));
    assert_eq!(off[0].code(), Code::S017, "{off:?}");
    let short = refused(through(&[(40, 79), (150, 79)]));
    assert_eq!(short[0].code(), Code::G010, "{short:?}");
    let corner = refused(through(&[(25, 100), (150, 100)]));
    assert_eq!(corner[0].code(), Code::G009, "{corner:?}");
}

#[test]
fn a_self_loop_cannot_leave_by_a_side() {
    let mut parts = parts(&["a"], vec![leaf("a", "ab")]);
    let mut wire = edge("a", "a");
    let port = Port {
        side: Side::W,
        at: PortAt::Auto,
    };
    wire.from_end.port = Some(at(port, "edge.from_port"));
    parts.edges = vec![wire];
    let found = refused(parts);
    assert_eq!(found[0].code(), Code::G012);
    assert!(found[0].message.contains("from_port = \"w\""), "{found:?}");
}

#[test]
fn a_port_offset_and_a_waypoint_are_exact_to_the_sub_unit() {
    let mut parts = parts(&["a b"], vec![leaf("a", "ab"), leaf("b", "ab")]);
    let mut wire = edge("a", "b");
    let port = |side, by| Port {
        side,
        at: PortAt::Offset(by),
    };
    wire.from_end.port = Some(at(port(Side::E, 512), "edge.from_port"));
    wire.to_end.port = Some(at(port(Side::W, 512), "edge.to_port"));
    parts.edges = vec![wire.clone()];
    let placed = place(parts.clone());
    let a = boxed(&placed, "a");
    assert_eq!(routes(&placed)[0][0].1, (a.y0 + a.y1) / 2 + 512);
    wire.from_end.port = None;
    wire.to_end.port = None;
    let through = [Point {
        x: 40 * U + 512,
        y: 100 * U,
    }];
    let back = Point {
        x: 150 * U,
        y: 100 * U,
    };
    wire.routing.via = Some(at(vec![through[0], back], "edge.via"));
    parts.edges = vec![wire];
    let placed = place(parts);
    assert_eq!(routes(&placed)[0][0].0, 40 * U + 512);
    assert_eq!(routes(&placed)[0][1].0, 40 * U + 512);
}
