//! Edges: exact corners, arrowheads and items, and what is refused.

mod grid_support;

use grid_support::*;
use tympan_kernel::{Rect, Role};
use tympan_layout::layout;
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::drawing::OpKind;
use tympan_model::figure::{
    BoxDecl, Container, EdgeColor, EdgeDecl, FigureParts, Port, PortAt, Side, TrackSpec,
};
use tympan_model::geom::Point;
use tympan_model::id::ItemRef;
use tympan_model::kit::{ArrowHead, Kit, KitParts};
use tympan_model::placed::Placed;
use tympan_model::span::Span;

/// The test kit with an arrowhead 6 long and 6 wide.
fn kit_with_head() -> KitParts {
    let mut kit = kit_parts();
    kit.edges.default.head = Some(ArrowHead {
        length: 6 * U,
        width: 6 * U,
    });
    kit
}

/// Boxes named by the letters of `ids`, each 54 by 52.
fn boxes(ids: &str) -> Vec<BoxDecl> {
    ids.chars().map(|c| leaf(&c.to_string(), "ab")).collect()
}

fn edge(from: &str, to: &str) -> EdgeDecl {
    EdgeDecl::new(Span::new(0, 0), at(name(from), "from"), at(name(to), "to"))
}

fn with(rows: &[&str], boxes: Vec<BoxDecl>, edges: &[(&str, &str)]) -> FigureParts {
    let mut parts = parts(rows, boxes);
    parts.edges = edges.iter().map(|(a, b)| edge(a, b)).collect();
    parts
}

fn container(id: &str, rows: &[&str]) -> BoxDecl {
    let mut decl = leaf(id, "ab");
    decl.inside.container = Some(Container {
        grid: grid(rows),
        heading: None,
    });
    decl
}

fn place(parts: FigureParts) -> Placed {
    let kit = Kit::new(kit_with_head()).expect("a kit");
    let placed = layout(&figure(parts), &kit, &Fake).expect("placed");
    assert_eq!(findings(&placed), []);
    placed
}

fn refused(parts: FigureParts) -> Vec<Diagnostic> {
    let kit = Kit::new(kit_with_head()).expect("a kit");
    layout(&figure(parts), &kit, &Fake).expect_err("diagnostics")
}

fn in_units(points: &[Point]) -> Vec<(i32, i32)> {
    points
        .iter()
        .map(|p| {
            assert_eq!((p.x % U, p.y % U), (0, 0));
            (p.x / U, p.y / U)
        })
        .collect()
}

/// The drawn corners of every route, in edge order.
fn routes(placed: &Placed) -> Vec<Vec<(i32, i32)>> {
    placed
        .drawing()
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Route { points, .. } => Some(in_units(points)),
            _ => None,
        })
        .collect()
}

fn heads(placed: &Placed) -> Vec<Vec<(i32, i32)>> {
    placed
        .drawing()
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Polygon { points, .. } => Some(in_units(points)),
            _ => None,
        })
        .collect()
}

#[test]
fn neighbours_are_joined_by_a_straight_line() {
    let placed = place(with(&["a b"], boxes("ab"), &[("a", "b")]));
    assert_eq!(routes(&placed), [vec![(78, 50), (112, 50)]]);
    assert_eq!(heads(&placed), [vec![(118, 50), (112, 53), (112, 47)]]);

    let scene = placed.scene();
    let of = |what: &ItemRef| {
        let i = placed.items().iter().position(|r| r == what);
        scene.items[i.expect("an item")]
    };
    // The segment runs to the border, under the head.
    let line = of(&ItemRef::Edge(0));
    assert_eq!(line.role, Role::Segment);
    assert_eq!(
        line.rect,
        Rect {
            x0: 78 * U,
            y0: 50 * U - U / 2,
            x1: 118 * U,
            y1: 50 * U + U / 2,
        }
    );
    let head = of(&ItemRef::EdgeMark(0));
    assert_eq!(head.role, Role::Mark);
    assert_eq!(
        head.rect,
        Rect {
            x0: 112 * U,
            y0: 47 * U,
            x1: 118 * U,
            y1: 53 * U,
        }
    );
    assert_eq!(scene.edges.len(), 1);
}

#[test]
fn a_straight_line_may_cross_empty_cells() {
    let placed = place(with(&["a . b"], boxes("ab"), &[("a", "b")]));
    assert_eq!(routes(&placed), [vec![(78, 50), (152, 50)]]);
}

#[test]
fn a_z_turns_in_the_middle_of_a_gap_grown_for_it() {
    let placed = place(with(&["a x", "y b"], boxes("abxy"), &[("a", "b")]));
    // The column gap grows from 40 to 44: 22 each side of the track.
    assert_eq!(
        routes(&placed),
        [vec![(78, 50), (100, 50), (100, 134), (116, 134)]]
    );
    // Two bends after the three legs, then the head.
    let items: Vec<Role> = placed
        .items()
        .iter()
        .zip(&placed.scene().items)
        .filter(|(r, _)| matches!(r, ItemRef::Edge(0) | ItemRef::EdgeMark(0)))
        .map(|(_, item)| item.role)
        .collect();
    use Role::{Mark, Segment};
    assert_eq!(items, [Segment, Segment, Segment, Mark, Mark, Mark]);
}

#[test]
fn a_z_may_turn_in_a_row_gap() {
    let placed = place(with(&["a x y", "z w b"], boxes("abxyzw"), &[("a", "b")]));
    assert_eq!(
        routes(&placed),
        [vec![(51, 76), (51, 98), (239, 98), (239, 114)]]
    );
}

#[test]
fn two_routes_in_one_gap_take_two_tracks() {
    let placed = place(with(
        &["a x", "b y", "z c", "w d"],
        boxes("abcdxyzw"),
        &[("a", "c"), ("b", "d")],
    ));
    // The gap is 56: tracks 12 apart, centred. The first turns on the far one, so that
    // neither crosses the other's last leg.
    assert_eq!(
        routes(&placed),
        [
            vec![(78, 50), (112, 50), (112, 218), (128, 218)],
            vec![(78, 134), (100, 134), (100, 302), (128, 302)],
        ]
    );
}

#[test]
fn three_branches_to_one_side_leave_as_one_stem() {
    let placed = place(with(
        &[". b", "a c", ". d"],
        boxes("abcd"),
        &[("a", "b"), ("a", "c"), ("a", "d")],
    ));
    assert_eq!(
        routes(&placed),
        [
            vec![(78, 134), (100, 134), (100, 50), (128, 50)],
            vec![(78, 134), (128, 134)],
            vec![(78, 134), (100, 134), (100, 218), (128, 218)],
        ]
    );
}

#[test]
fn the_two_halves_of_a_fork_turn_on_one_line() {
    let placed = place(with(
        &["a b", "a c"],
        boxes("abc"),
        &[("a", "b"), ("a", "c")],
    ));
    assert_eq!(
        routes(&placed),
        [
            vec![(78, 92), (100, 92), (100, 50), (128, 50)],
            vec![(78, 92), (100, 92), (100, 134), (128, 134)],
        ]
    );
}

#[test]
fn ports_move_to_make_a_line_straight() {
    // The store is taller than its neighbour; the lines still run level.
    let mut tall = leaf("a", "ab");
    tall.geometry.min_height = Some(at(120 * U, "min_height"));
    let placed = place(with(
        &["a b", "a c"],
        vec![tall, leaf("b", "ab"), leaf("c", "ab")],
        &[("a", "b"), ("a", "c")],
    ));
    for route in routes(&placed) {
        assert_eq!(route.len(), 2);
        assert_eq!(route[0].1, route[1].1);
    }
}

#[test]
fn an_edge_into_a_container_ends_at_its_border() {
    let placed = place(with(
        &["a g"],
        vec![leaf("a", "ab"), container("g", &["b"]), leaf("b", "ab")],
        &[("a", "g")],
    ));
    // The container is 94 by 124; `a` sits at its middle.
    assert_eq!(routes(&placed), [vec![(78, 86), (112, 86)]]);
    assert_eq!(heads(&placed)[0][0], (118, 86));
}

#[test]
fn an_edge_between_boxes_in_sibling_containers_crosses_both_borders() {
    let placed = place(with(
        &["g h"],
        vec![
            container("g", &["a"]),
            container("h", &["b"]),
            leaf("a", "ab"),
            leaf("b", "ab"),
        ],
        &[("a", "b")],
    ));
    assert_eq!(routes(&placed), [vec![(99, 101), (175, 101)]]);
}

#[test]
fn edge_color_defaults_to_neutral_and_honours_target_and_source() {
    let run = |mode: Option<EdgeColor>| {
        let mut blue = leaf("b", "ab");
        blue.look.color = Some(at(name("blue"), "color"));
        let mut parts = with(
            &["a b c"],
            vec![leaf("a", "ab"), blue, leaf("c", "ab")],
            &[],
        );
        parts.style.edge_color = mode.map(|m| at(m, "figure.edge_color"));
        let mut jade = edge("b", "c");
        jade.look.color = Some(at(name("jade"), "edge[2].color"));
        parts.edges = vec![edge("a", "b"), edge("b", "a"), jade];
        let placed = place(parts);
        let colors: Vec<u8> = placed
            .drawing()
            .ops
            .iter()
            .filter_map(|op| match &op.kind {
                OpKind::Route { color, .. } => Some(color.g),
                _ => None,
            })
            .collect();
        (colors, placed)
    };
    // Default is neutral (g=0); explicit color on edge[2] (jade, g=20) always wins.
    let (neutral, placed) = run(None);
    assert_eq!(neutral, [0, 0, 20]);
    assert_eq!(run(Some(EdgeColor::Neutral)).0, [0, 0, 20]);
    // Target mode: a->b takes b's blue (10), b->a takes a's neutral (0), b->c keeps jade (20).
    assert_eq!(run(Some(EdgeColor::Target)).0, [10, 0, 20]);
    // Source mode: a->b takes a's neutral (0), b->a takes b's blue (10), b->c keeps jade (20).
    assert_eq!(run(Some(EdgeColor::Source)).0, [0, 10, 20]);
    // There and back again: two level lines, apart.
    let routes = routes(&placed);
    assert_eq!(routes[0][0].1, routes[0][1].1);
    assert_eq!(routes[1][0].1, routes[1][1].1);
    assert_ne!(routes[0][0].1, routes[1][0].1);
}

#[test]
fn a_port_leaves_from_the_side_and_place_it_names() {
    let mut parts = with(&[". b", "a ."], boxes("ab"), &[("a", "b")]);
    parts.edges[0].from_end.port = Some(at(
        Port {
            side: Side::E,
            at: PortAt::Offset(-10 * U),
        },
        "edge[0].from_port",
    ));
    assert_eq!(
        routes(&place(parts)),
        [vec![(78, 124), (145, 124), (145, 82)]]
    );
}

fn codes(found: &[Diagnostic]) -> Vec<Code> {
    found.iter().map(Diagnostic::code).collect()
}

#[test]
fn a_box_two_tracks_away_is_gone_round() {
    let placed = place(with(&["a x b"], boxes("abx"), &[("a", "b")]));
    let found = &routes(&placed)[0];
    // Out of the bottom, under x, and up into b.
    assert_eq!(found.len(), 4, "{found:?}");
    assert_eq!((found[0].1, found[1].1 > 76), (76, true), "{found:?}");
    assert_eq!(found[1].1, found[2].1);
}

#[test]
fn what_has_no_way_is_said_and_nothing_is_drawn() {
    // Every lost edge is named, not only the first.
    let found = refused(with(
        &["g"],
        vec![container("g", &["a"]), leaf("a", "ab")],
        &[("a", "g"), ("g", "a")],
    ));
    assert_eq!(codes(&found), [Code::G012; 2]);
}

#[test]
fn a_fixed_gap_too_small_to_turn_in_is_a_misfit() {
    let mut parts = with(&["a x", "y b"], boxes("abxy"), &[("a", "b")]);
    parts.grid.column_gaps = Some(vec![at(TrackSpec::Fixed(12 * U), "figure.column_gap")]);
    parts.grid.row_gaps = Some(vec![at(TrackSpec::Fixed(12 * U), "figure.row_gap")]);
    let found = refused(parts);
    assert_eq!(codes(&found), [Code::G010]);
    assert!(found[0].measurements.get("shortfall") > Some(Units(0)));
}

#[test]
fn an_unknown_edge_style_is_refused() {
    let mut parts = with(&["a b"], boxes("ab"), &[("a", "b")]);
    parts.edges[0].look.style = Some(at(name("bold"), "edge[0].style"));
    assert_eq!(codes(&refused(parts)), [Code::K003]);
}

/// A line that goes round the outside keeps the margin, as a box does: the canvas grows right
/// of and below it, and everything moves to make room left of and above it.
#[test]
fn a_line_round_the_outside_keeps_the_margin() {
    let margin = Kit::new(kit_with_head()).expect("a kit").spacing.margin;
    let round = |rows: &[&str], (from, to): (&str, &str), port: Side, at_from: bool| {
        let mut parts = with(rows, boxes("ab"), &[(from, to)]);
        let asked = Some(at(
            Port {
                side: port,
                at: PortAt::Auto,
            },
            "port",
        ));
        if at_from {
            parts.edges[0].from_end.port = asked;
        } else {
            parts.edges[0].to_end.port = asked;
        }
        let placed = place(parts);
        let canvas = placed.scene().canvas;
        for op in &placed.drawing().ops {
            let OpKind::Route { points, .. } = &op.kind else {
                continue;
            };
            for p in points {
                assert!(p.x >= margin.left && p.y >= margin.top, "{p:?}");
                assert!(
                    p.x <= canvas.x1 - margin.right && p.y <= canvas.y1 - margin.bottom,
                    "{p:?} in {canvas:?}"
                );
            }
        }
    };
    round(&["a b"], ("a", "b"), Side::E, false);
    round(&["a", "b"], ("b", "a"), Side::S, true);
}

/// A kit of square boxes gives a line no corner radius to keep off by: it stands as far from a
/// corner all the same. The two boxes are level over 6 units only, at the corner of each, so
/// the line turns.
#[test]
fn a_square_box_keeps_its_lines_off_its_corners() {
    let mut kit = kit_with_head();
    kit.boxes.plain.radius = 0;
    for style in kit.boxes.named.values_mut() {
        style.radius = 0;
    }
    let mut parts = with(&["a b"], boxes("ab"), &[("a", "b")]);
    parts.boxes[1].geometry.offset = Some(at(Point { x: 0, y: 46 * U }, "offset"));
    let kit = Kit::new(kit).expect("a kit");
    let placed = layout(&figure(parts), &kit, &Fake).expect("placed");
    let ends = placed
        .drawing()
        .ops
        .iter()
        .find_map(|op| match &op.kind {
            OpKind::Route { points, .. } => Some(points.clone()),
            _ => None,
        })
        .expect("a route");
    assert!(ends.len() > 2, "{ends:?}");
}

/// Lines of one trunk in different colours share their stem in the kit's neutral; in one colour
/// they keep it.
#[test]
fn a_stem_of_two_colours_is_neutral() {
    let stems = |second: &str| {
        let mut parts = with(&[". a .", "b . c"], boxes("abc"), &[("a", "b"), ("a", "c")]);
        for (edge, color) in parts.edges.iter_mut().zip(["blue", second]) {
            edge.routing.trunk = Some(at(name("t"), "trunk"));
            edge.look.color = Some(at(name(color), "color"));
            edge.from_end.port = Some(at(
                Port {
                    side: Side::S,
                    at: PortAt::Auto,
                },
                "from_port",
            ));
        }
        place(parts)
            .drawing()
            .ops
            .iter()
            .filter_map(|op| match &op.kind {
                OpKind::Route { stem, .. } => Some(stem.map(|s| s.color)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(stems("blue"), [None, None]);
    let neutral = Kit::new(kit_with_head())
        .expect("a kit")
        .palette
        .neutral
        .line;
    assert_eq!(stems("jade"), [Some(neutral), Some(neutral)]);
}
