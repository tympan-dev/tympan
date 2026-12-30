//! The invariants the constructors hold.

use std::collections::BTreeSet;

use tympan_kernel::{Item, Rect, Role, Rule, Scene};
use tympan_model::diag::Code;
use tympan_model::drawing::{Dash, Drawing, Op, OpKind, Stem, Stretch, bends, dashes, parted};
use tympan_model::figure::{
    AllowedRule, Areas, AreasError, BoxDecl, Container, EdgeDecl, Figure, FigureError, FigureParts,
    Fraction, Grid, TrackSpec,
};
use tympan_model::geom::{PathCommand, Point};
use tympan_model::id::{ItemRef, ItemTable, Name, edge_ids};
use tympan_model::kit::{Feature, Rgb8, Stroke};
use tympan_model::outline::{BoxShape, Edge, Span as Reach};
use tympan_model::placed::{Placed, PlacedError};
use tympan_model::span::{LineIndex, Located, Position, Span};

fn name(text: &str) -> Name {
    Name::new(text).unwrap()
}

fn at<T>(value: T) -> Located<T> {
    Located::new(value, Span::default(), "x")
}

/// `"a a . / b c ."`: rows split by `/`.
fn cells(rows: &str) -> Vec<Vec<Option<Name>>> {
    rows.split('/')
        .map(|row| row.split_whitespace().map(Name::new).collect())
        .collect()
}

fn areas(rows: &str) -> Located<Areas> {
    at(Areas::new(cells(rows)).unwrap())
}

fn a_box(id: &str, inside: Option<&str>) -> BoxDecl {
    let mut decl = BoxDecl::new(at(name(id)), at(id.to_owned()));
    decl.container = inside.map(|rows| Container {
        grid: Grid::new(areas(rows)),
        heading: None,
    });
    decl
}

fn edge(from: &str, to: &str, id: Option<&str>) -> EdgeDecl {
    let mut decl = EdgeDecl::new(Span::default(), at(name(from)), at(name(to)));
    decl.id = id.map(|id| at(name(id)));
    decl
}

fn parts(rows: &str, boxes: Vec<BoxDecl>, edges: Vec<EdgeDecl>) -> FigureParts {
    FigureParts {
        file: "f.toml".into(),
        lines: LineIndex::new(""),
        title: None,
        subtitle: None,
        alt: None,
        kit: None,
        theme: None,
        edge_color: None,
        grid: Grid::new(areas(rows)),
        boxes,
        edges,
        zones: Vec::new(),
        callouts: Vec::new(),
        key: Vec::new(),
        key_card: Default::default(),
        allows: Vec::new(),
        warning_allows: Vec::new(),
        target: None,
        math: false,
        colors: Vec::new(),
        wrap: None,
        flow: None,
        imports: Vec::new(),
        shapes: Default::default(),
        imports_digest: String::new(),
    }
}

#[test]
fn a_name_matches_the_pattern() {
    for good in ["a", "box-1", "a_b", "z9"] {
        assert_eq!(name(good).as_str(), good);
    }
    for bad in ["", "1a", "-a", "_a", "A", "aB", "a b", "a.b", "é"] {
        assert_eq!(Name::new(bad), None, "{bad}");
    }
}

#[test]
fn a_line_index_counts_characters() {
    let lines = LineIndex::new("ab\n\"é→x\"\n\nz");
    let at = |offset| {
        let Position { line, column } = lines.position(offset);
        (line, column)
    };
    assert_eq!(at(0), (1, 1));
    assert_eq!(at(2), (1, 3)); // the newline itself
    assert_eq!(at(3), (2, 1));
    assert_eq!(at(4), (2, 2)); // é, two bytes
    assert_eq!(at(5), (2, 2)); // inside é
    assert_eq!(at(6), (2, 3)); // →, three bytes
    assert_eq!(at(9), (2, 4));
    assert_eq!(at(12), (3, 1));
    assert_eq!(at(13), (4, 1));
    assert_eq!(at(14), (4, 2));
    assert_eq!(at(999), (4, 2));
    assert_eq!(
        LineIndex::new("").position(5),
        Position { line: 1, column: 1 }
    );
}

#[test]
fn areas_are_rectangles_in_order_of_appearance() {
    let grid = areas("a a . / a a b / . c c").value;
    assert_eq!((grid.columns(), grid.rows()), (3, 3));
    let found: Vec<_> = grid
        .areas()
        .iter()
        .map(|a| (a.name.as_str(), a.column, a.row, a.columns, a.rows))
        .collect();
    assert_eq!(
        found,
        [("a", 0, 0, 2, 2), ("b", 2, 1, 1, 1), ("c", 1, 2, 2, 1)]
    );
    assert_eq!(grid.cell(2, 1), Some(&name("b")));
    assert_eq!(grid.cell(2, 0), None);
    assert_eq!(grid.cell(9, 9), None);

    assert_eq!(Areas::new(Vec::new()), Err(AreasError::Empty));
    assert_eq!(Areas::new(vec![Vec::new()]), Err(AreasError::Empty));
    assert_eq!(Areas::new(cells("a b / a")), Err(AreasError::RowLength(1)));
    for bad in ["a a / a .", "a . a", "a b / b a"] {
        assert!(matches!(
            Areas::new(cells(bad)),
            Err(AreasError::NotRectangle(_))
        ));
    }
}

#[test]
fn a_figure_places_every_box_once() {
    let boxes = || {
        vec![
            a_box("outer", Some("mid lone")),
            a_box("mid", Some("leaf")),
            a_box("leaf", None),
            a_box("lone", None),
        ]
    };
    let edges = vec![
        edge("leaf", "leaf", Some("again")),
        edge("lone", "outer", None),
    ];
    let figure = Figure::new(parts("outer", boxes(), edges)).unwrap();
    assert_eq!(figure.parent_of(&name("leaf")), Some(&name("mid")));
    assert_eq!(figure.parent_of(&name("outer")), None);
    assert_eq!(figure.box_named(&name("mid")).unwrap().label.value, "mid");
    assert_eq!(figure.report_id(&ItemRef::EdgeLabel(0)), "again.label");
    assert_eq!(figure.report_id(&ItemRef::Edge(1)), "lone>outer");
    assert_eq!(
        figure.report_id(&ItemRef::BoxNote(name("leaf"))),
        "leaf.note"
    );
    // Trying a fix takes the figure apart and checks it again.
    assert_eq!(Figure::new(figure.clone().into_parts()), Ok(figure));
}

#[test]
fn a_figure_with_a_broken_structure_cannot_be_made() {
    let errors = |p| Figure::new(p).unwrap_err();
    let leaf = |id| a_box(id, None);
    assert_eq!(
        errors(parts("a b", vec![leaf("a")], Vec::new())),
        [FigureError::UndeclaredArea {
            grid: None,
            name: name("b")
        }]
    );
    assert_eq!(
        errors(parts("a", vec![leaf("a"), leaf("b")], Vec::new())),
        [FigureError::NotPlaced(name("b"))]
    );
    assert_eq!(
        errors(parts(
            "a b",
            vec![a_box("a", Some("b")), leaf("b")],
            Vec::new()
        )),
        [FigureError::PlacedTwice(name("b"))]
    );
    assert_eq!(
        errors(parts("a", vec![leaf("a"), leaf("a")], Vec::new())),
        [FigureError::DuplicateBox(name("a"))]
    );
    // Two containers that hold each other are each named once and never reached.
    let ring = vec![leaf("a"), a_box("b", Some("c")), a_box("c", Some("b"))];
    assert_eq!(
        errors(parts("a", ring, Vec::new())),
        [
            FigureError::NotPlaced(name("b")),
            FigureError::NotPlaced(name("c"))
        ]
    );
    let edges = vec![
        edge("a", "z", Some("a")),
        edge("a", "a", Some("e")),
        edge("a", "a", Some("e")),
    ];
    assert_eq!(
        errors(parts("a", vec![leaf("a")], edges)),
        [
            FigureError::DuplicateEdgeId(0),
            FigureError::UnknownEndpoint(0),
            FigureError::DuplicateEdgeId(2)
        ]
    );
    let mut short = parts("a b", vec![leaf("a"), leaf("b")], Vec::new());
    short.grid.column_gaps = Some(vec![at(TrackSpec::Fit), at(TrackSpec::Fit)]);
    assert_eq!(errors(short), [FigureError::TrackCount(None)]);
}

#[test]
fn small_values_refuse_what_they_cannot_mean() {
    assert_eq!(Fraction::new(1, 0), None);
    assert_eq!(Fraction::new(4, 3), None);
    assert_eq!(Fraction::new(1, 3).unwrap().denominator(), 3);
    assert_eq!(Feature::new("tnum", 1).unwrap().tag(), *b"tnum");
    assert_eq!(Feature::new("kerning", 1), None);
    assert_eq!(Feature::new("é12", 1), None);
    assert_eq!(Span::new(4, 2).end(), 4);
    assert_eq!(
        AllowedRule::from_code(Code::G003).unwrap().rule(),
        Rule::BoxOverlap
    );
    assert_eq!(AllowedRule::from_code(Code::G010), None);
    assert_eq!(AllowedRule::from_code(Code::A001), None);
}

#[test]
fn a_placed_figure_fits_together() {
    let rect = Rect::new(0, 0, 10, 10).unwrap();
    let item = |role, edge| Item {
        role,
        rect,
        slot: rect,
        parent: None,
        edge,
    };
    let scene = Scene {
        canvas: rect,
        clearance: 0,
        items: vec![item(Role::Box, None), item(Role::Segment, Some(0))],
        edges: Vec::new(),
        allows: Vec::new(),
        strokes: Vec::new(),
        groups: Vec::new(),
    };
    let mut items = ItemTable::default();
    items.push(ItemRef::Box(name("a")));
    items.push(ItemRef::Edge(0));
    let route = |item, legs: i32| Op {
        item,
        parts: false,
        kind: OpKind::Route {
            points: (0..=legs).map(|x| Point { x, y: 0 }).collect(),
            radius: 0,
            width: 1,
            color: Rgb8 { r: 0, g: 0, b: 0 },
            dash: None,
            stem: None,
            gaps: Vec::new(),
        },
    };
    let drawing = |ops| Drawing {
        width: 10,
        height: 10,
        background: Rgb8 {
            r: 255,
            g: 255,
            b: 255,
        },
        ops,
    };
    let placed = |items, drawing| Placed::new(scene.clone(), items, drawing);
    assert_eq!(route(1, 3).items(), 1..4);
    assert!(placed(items.clone(), drawing(vec![route(1, 1)])).is_ok());
    assert_eq!(
        placed(items.clone(), drawing(vec![route(1, 2)])),
        Err(PlacedError::Op(0))
    );
    let mut wide = drawing(Vec::new());
    wide.width = 11;
    assert_eq!(placed(items, wide), Err(PlacedError::Canvas));
    assert_eq!(
        placed(ItemTable::default(), drawing(Vec::new())),
        Err(PlacedError::ItemCount)
    );
}

#[test]
fn a_bend_holds_its_curve_and_is_an_item() {
    let p = |x, y| Point { x, y };
    // Down, then right, then up; the last leg is short.
    let points = vec![p(0, 0), p(0, 100), p(60, 100), p(60, 90)];
    let found = bends(&points, 8, 3);
    let ink: Vec<_> = found.iter().flatten().map(|b| b.ink).collect();
    assert_eq!(
        ink,
        [
            // Strokes cover 1 before their centre line and 2 after it.
            Rect::new(-1, 92, 8, 102).unwrap(),
            Rect::new(55, 95, 62, 102).unwrap(),
        ]
    );
    let first = found[0].unwrap();
    assert_eq!((first.enter, first.leave), (p(0, 92), p(8, 100)));
    assert!(!first.clockwise);
    let op = |radius| Op {
        item: 5,
        parts: false,
        kind: OpKind::Route {
            points: points.clone(),
            radius,
            width: 3,
            color: Rgb8 { r: 0, g: 0, b: 0 },
            dash: None,
            stem: None,
            gaps: Vec::new(),
        },
    };
    assert_eq!(op(8).items(), 5..10);
    assert_eq!(op(0).items(), 5..8);
    // Straight on, back, slanted and nowhere: no bend.
    for corner in [p(0, 50), p(0, 120), p(3, 40), p(0, 0)] {
        assert_eq!(bends(&[p(0, 0), corner, p(0, 100)], 8, 3), [None]);
    }
    let far = [p(i32::MIN, 0), p(i32::MAX, 0), p(i32::MAX, i32::MAX)];
    let _ = bends(&far, i32::MAX, i32::MAX);
}

/// A dashed line is painted at its ends and round its bends, whatever its length.
#[test]
fn a_dashed_line_keeps_its_ends_and_bends() {
    const U: i32 = 1024;
    let dash = Dash {
        on: 6 * U,
        off: 4 * U,
        grid: 1,
    };
    let at = |x: i32, y: i32| Point { x: x * U, y: y * U };
    for length in 1..90 {
        let points = [at(0, 0), at(length, 0), at(length, length)];
        let stretches = dashes(&points, 8 * U, 2 * U, dash);
        let first = stretches.first().expect("a stretch");
        let last = stretches.last().expect("a stretch");
        assert_eq!(first.points.first(), points.first(), "{length}");
        assert_eq!(last.points.last(), points.last(), "{length}");
        // Every bend of the line is in one stretch, whole.
        let kept: Vec<_> = stretches.iter().flat_map(|s| &s.bends).collect();
        assert_eq!(kept.len(), 1, "{length}");
        for stretch in &stretches {
            assert_eq!(stretch.points.len(), stretch.bends.len() + 2, "{length}");
        }
        // No gap is longer than the pattern's own could be fitted to.
        for pair in stretches.windows(2) {
            let (a, b) = (pair[0].points[pair[0].points.len() - 1], pair[1].points[0]);
            let gap = (b.x - a.x).abs() + (b.y - a.y).abs();
            assert!(gap > 0 && gap <= 9 * U, "{length}: {gap}");
        }
    }
}

/// The points a path runs through, its curves in steps: a control may lie outside what is drawn.
fn along(path: &[PathCommand]) -> Vec<Point> {
    let mut points: Vec<Point> = Vec::new();
    for command in path {
        match *command {
            PathCommand::MoveTo(a) | PathCommand::LineTo(a) => points.push(a),
            PathCommand::CubicTo(a, b, c) => {
                let from = *points.last().expect("a start");
                for step in 1..=64_i64 {
                    let back = 64 - step;
                    let at = |p: i32, q: i32, r: i32, t: i32| {
                        let sum = i64::from(p) * back * back * back
                            + 3 * i64::from(q) * back * back * step
                            + 3 * i64::from(r) * back * step * step
                            + i64::from(t) * step * step * step;
                        i32::try_from((sum + (1 << 17)) >> 18).expect("a coordinate")
                    };
                    points.push(Point {
                        x: at(from.x, a.x, b.x, c.x),
                        y: at(from.y, a.y, b.y, c.y),
                    });
                }
            }
            PathCommand::QuadTo(..) => panic!("no outline has a quadratic curve"),
            PathCommand::Close => {}
        }
    }
    points
}

/// Its joins being round, the ink of an outline is what lies within half the border of its path:
/// every point of every shape keeps that far inside its box, however flat or tall
/// the box, at the kit's border widths and at widths and units as snapping leaves them.
#[test]
fn a_border_stays_in_its_box_whatever_the_box() {
    const U: i32 = 1024;
    let sides = [24, 40, 70, 108, 120, 176, 270, 600, 1400];
    // The kit's widths, and two that are no whole number of units.
    let strokes = [U, 2 * U, 3 * U, 1331, 2585];
    let units = [U, 621, 1613];
    let fill = Rgb8 { r: 0, g: 0, b: 0 };
    for name in BoxShape::names() {
        let shape = BoxShape::from_name(name).expect("a name");
        for (width, height) in sides.iter().flat_map(|&w| sides.map(|h| (w, h))) {
            // A cloud is only ever 1.7 to 2.6 times as wide as high: layout refuses the rest.
            if shape == BoxShape::Cloud && !(17 * height..=26 * height).contains(&(10 * width)) {
                continue;
            }
            for (stroke, unit) in strokes.iter().flat_map(|&s| units.map(|u| (s, u))) {
                // Off the whole unit, as a snapped box is.
                let rect = Rect {
                    x0: 77,
                    y0: 301,
                    x1: 77 + width * U + 13,
                    y1: 301 + height * U + 5,
                };
                let half = (stroke + 1) / 2;
                let radii = if matches!(shape, BoxShape::Document | BoxShape::Person) {
                    [0, 8 * U, 24 * U].as_slice()
                } else {
                    [0].as_slice()
                };
                for &radius in radii {
                    for painted in shape.paint(
                        rect,
                        unit,
                        radius,
                        fill,
                        Some(Stroke {
                            color: fill,
                            width: stroke,
                        }),
                    ) {
                        for p in along(&painted.path) {
                            assert!(
                                p.x - half >= rect.x0
                                    && p.x + half <= rect.x1
                                    && p.y - half >= rect.y0
                                    && p.y + half <= rect.y1,
                                "{name} {width}x{height} stroke {stroke} unit {unit} r {radius}: {p:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}

/// Every outline is drawn inside its box, border included, and touches it on every side.
#[test]
fn an_outline_stays_in_its_box() {
    const U: i32 = 1024;
    let rect = Rect {
        x0: 0,
        y0: 0,
        x1: 120 * U,
        y1: 70 * U,
    };
    for name in BoxShape::names() {
        let shape = BoxShape::from_name(name).expect("a name");
        assert_eq!(shape.name(), name);
        let fill = Rgb8 { r: 0, g: 0, b: 0 };
        let shapes = shape.paint(rect, U, 8 * U, fill, None);
        // Words alone have none.
        if shape == BoxShape::Text {
            assert!(shapes.is_empty() && shape.span(rect, Edge::Left).admits(30 * U));
            continue;
        }
        let points: Vec<Point> = shapes
            .iter()
            .flat_map(|s| &s.path)
            .flat_map(|c| match *c {
                PathCommand::MoveTo(a) | PathCommand::LineTo(a) => vec![a],
                PathCommand::CubicTo(_, _, a) | PathCommand::QuadTo(_, a) => vec![a],
                PathCommand::Close => Vec::new(),
            })
            .collect();
        for p in &points {
            assert!(p.x >= rect.x0 && p.x <= rect.x1, "{name}: {p:?}");
            assert!(p.y >= rect.y0 && p.y <= rect.y1, "{name}: {p:?}");
        }
        if shape != BoxShape::Rectangle {
            assert_eq!(points.iter().map(|p| p.x).min(), Some(rect.x0), "{name}");
            assert_eq!(points.iter().map(|p| p.x).max(), Some(rect.x1), "{name}");
            assert_eq!(points.iter().map(|p| p.y).min(), Some(rect.y0), "{name}");
        }
        assert!(shape.span(rect, Edge::Top).admits(60 * U), "{name}");
    }
}

/// What layout is promised: the size a shape asks for holds its content, a larger box still does
/// where the shape stretches, a side is of one kind at every size, and a span is on its side.
#[test]
fn a_shape_holds_what_it_was_sized_for() {
    const U: i64 = 1024;
    let kind = |span| match span {
        Reach::All(..) => 0,
        Reach::Point(_) => 1,
        Reach::Nothing => 2,
    };
    let rect = |w: i64, h: i64| Rect {
        x0: 0,
        y0: 0,
        x1: i32::try_from(w).expect("small"),
        y1: i32::try_from(h).expect("small"),
    };
    // No smaller than a kit's padding makes a box.
    let sizes = [(60, 60), (60, 90), (90, 60), (600, 60), (2000, 2000)];
    for name in BoxShape::names() {
        let shape = BoxShape::from_name(name).expect("a name");
        for (w, h) in sizes {
            let content = (w * U + 1, h * U + 3);
            let size = shape.size(content);
            assert!(shape.holds(size, content), "{name} {content:?} {size:?}");
            if shape.stretches() {
                assert!(shape.holds((size.0 + 7 * U, size.1), content), "{name}");
                assert!(shape.holds((size.0, size.1 + 7 * U), content), "{name}");
            }
            assert!(!shape.holds((size.0 / 2, size.1 / 2), content), "{name}");
            for side in [Edge::Top, Edge::Right, Edge::Bottom, Edge::Left] {
                let along = match side {
                    Edge::Top | Edge::Bottom => size.0,
                    Edge::Right | Edge::Left => size.1,
                };
                let span = shape.span(rect(size.0, size.1), side);
                let dummy = shape.span(rect(100 * U, 100 * U), side);
                assert_eq!(kind(span), kind(dummy), "{name} {side:?}");
                match span {
                    Reach::All(from, to) => {
                        assert!(0 <= from && from <= to && i64::from(to) <= along, "{name}");
                    }
                    Reach::Point(at) => assert!(i64::from(at) <= along, "{name}"),
                    Reach::Nothing => {}
                }
            }
        }
    }
}

/// The two paints of a stem are the whole line's pieces cut in two: dashes run on across the
/// change of colour, and the line's own paint reaches into the stem.
#[test]
fn a_stem_keeps_the_dashes_of_the_whole_line() {
    let at = |x, y| Point { x, y };
    let points = [at(0, 0), at(0, 100), at(100, 100)];
    let whole = dashes(
        &points,
        10,
        2,
        Dash {
            on: 6,
            off: 4,
            grid: 1,
        },
    );
    let stem = Stem {
        until: at(0, 53),
        at_end: false,
        color: Rgb8 { r: 1, g: 2, b: 3 },
    };
    let (own, shared) = parted(&points, &whole, stem, 2);
    let painted = |stretches: &[Stretch], y: i32| {
        stretches.iter().any(|s| {
            let (first, last) = (s.points[0], s.points[s.points.len() - 1]);
            first.x == 0 && first.y <= y && y < last.y
        })
    };
    for y in 0..89 {
        let had = painted(&whole, y);
        assert_eq!(painted(&shared, y), had && y < 53, "the stem at {y}");
        assert_eq!(painted(&own, y), had && y >= 51, "the line at {y}");
    }
}

/// A figure's edges made at random: among three boxes, some with an `id`.
fn some_edges(state: &mut u64) -> Vec<EdgeDecl> {
    let mut below = |n: u64| {
        *state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (*state >> 33) % n
    };
    let boxes = ["a", "b", "c"];
    let count = below(12);
    (0..count)
        .map(|i| {
            let (from, to) = (boxes[below(3) as usize], boxes[below(3) as usize]);
            let id = (below(4) == 0).then(|| format!("e{i}"));
            edge(from, to, id.as_deref())
        })
        .collect()
}

#[test]
fn edge_ids_are_all_different_and_keep_to_their_ends() {
    let mut state = 28;
    for _ in 0..2000 {
        let edges = some_edges(&mut state);
        let ids = edge_ids(&edges);
        let texts: BTreeSet<&str> = ids.iter().map(|id| id.text.as_str()).collect();
        assert_eq!(texts.len(), edges.len(), "{ids:?}");
        for (decl, id) in edges.iter().zip(&ids) {
            match &decl.id {
                Some(stated) => assert_eq!(id.text, stated.value.as_str()),
                None => {
                    let ends = format!("{}>{}", decl.from.value, decl.to.value);
                    assert!(id.text.starts_with(&ends), "{}", id.text);
                    assert_eq!(id.positional, id.text.contains('~'));
                    assert!(Name::new(&id.text).is_none(), "taken for a stated id");
                }
            }
        }
        // An edge with other ends, written anywhere, renames none.
        let at = edges.len() / 2;
        let mut more = edges.clone();
        more.insert(at, edge("d", "a", None));
        let mut after = edge_ids(&more);
        assert_eq!(after.remove(at).text, "d>a");
        assert_eq!(after, ids);
    }
}

#[test]
fn an_end_at_a_row_is_named_as_written() {
    let mut at_row = edge("loan", "member", None);
    at_row.from_row = Some(at("member_id".to_owned()));
    at_row.to_row = Some(at("id".to_owned()));
    let ids = edge_ids(&[at_row.clone()]);
    assert_eq!(ids[0].text, "loan.member_id>member.id");
    at_row.by_row = true;
    assert_eq!(edge_ids(&[at_row])[0].text, "loan.member_id.line");
}
