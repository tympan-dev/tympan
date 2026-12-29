//! The pixel audit of the SVG writer: what the file paints, read back from its text and worked
//! out exactly, lies inside the rectangles of the items each entry names.
//!
//! An entry is written alone, so that everything after the paper is its own.

mod svg_support;

use svg_support::*;
use tympan_kernel::geom::contains;
use tympan_model::border::Broken;
use tympan_model::drawing::{Op, OpKind, bends};
use tympan_model::geom::{Point, Rect};
use tympan_model::kit::Stroke;

/// One scene unit in the fixed point used here: twenty decimal places.
const ONE: i128 = 100_000_000_000_000_000_000;

#[derive(Clone, Copy, Debug)]
struct Bounds {
    x0: i128,
    y0: i128,
    x1: i128,
    y1: i128,
}

impl Bounds {
    fn of(points: &[(i128, i128)]) -> Bounds {
        let xs = points.iter().map(|p| p.0);
        let ys = points.iter().map(|p| p.1);
        Bounds {
            x0: xs.clone().min().unwrap(),
            y0: ys.clone().min().unwrap(),
            x1: xs.max().unwrap(),
            y1: ys.max().unwrap(),
        }
    }

    fn grown(self, by: i128) -> Bounds {
        Bounds {
            x0: self.x0 - by,
            y0: self.y0 - by,
            x1: self.x1 + by,
            y1: self.y1 + by,
        }
    }

    fn inside(self, r: Rect) -> bool {
        let at = |v: i32| i128::from(v) * (ONE / 1024);
        at(r.x0) <= self.x0 && at(r.y0) <= self.y0 && self.x1 <= at(r.x1) && self.y1 <= at(r.y1)
    }
}

fn number(text: &str) -> i128 {
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text),
    };
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    assert!(part.len() <= 20, "{text}");
    let part: i128 = format!("{part:0<20}").parse().unwrap();
    sign * (whole.parse::<i128>().unwrap() * ONE + part)
}

/// Path data as commands and their numbers; every command is written with its letter.
fn commands(d: &str) -> Vec<(char, Vec<i128>)> {
    let mut found: Vec<(char, String)> = Vec::new();
    for c in d.chars() {
        if c.is_ascii_alphabetic() {
            found.push((c, String::new()));
        } else {
            found.last_mut().unwrap().1.push(c);
        }
    }
    found
        .into_iter()
        .map(|(c, args)| (c, args.split_whitespace().map(number).collect()))
        .collect()
}

/// Every point of a path, control points included: a curve stays within its control points,
/// and a quarter arc within its ends.
fn path_points(d: &str) -> Vec<(i128, i128)> {
    let mut points = Vec::new();
    for (command, args) in commands(d) {
        let args = if command == 'A' {
            &args[5..]
        } else {
            &args[..]
        };
        points.extend(args.chunks(2).map(|c| (c[0], c[1])));
    }
    points
}

/// The bounds of each thing a stroked line paints: each straight piece widened across, and each
/// quarter arc with its ends widened all round on the outer side only.
fn stroked(d: &str, half: i128) -> Vec<Bounds> {
    let mut pen = (0, 0);
    let mut pieces = Vec::new();
    // Which way the line is going: along a row or a column.
    let mut level = false;
    for (command, args) in &commands(d) {
        let to = (args[args.len() - 2], args[args.len() - 1]);
        match command {
            'M' => {}
            'L' => {
                let mut piece = Bounds::of(&[pen, to]);
                if pen.0 == to.0 {
                    (piece.x0, piece.x1) = (piece.x0 - half, piece.x1 + half);
                } else {
                    assert_eq!(pen.1, to.1, "a leg is horizontal or vertical");
                    (piece.y0, piece.y1) = (piece.y0 - half, piece.y1 + half);
                }
                if pen != to {
                    pieces.push(piece);
                    level = pen.1 == to.1;
                }
            }
            'A' => {
                let r = args[0];
                assert_eq!(args[1], r);
                assert_eq!(&args[2..4], &[0, 0], "the short arc");
                assert_eq!(((to.0 - pen.0).abs(), (to.1 - pen.1).abs()), (r, r));
                // The corner is where the pen was heading; the sweep must turn towards `to`.
                let corner = if level { (to.0, pen.1) } else { (pen.0, to.1) };
                level = !level;
                let turn = (corner.0 - pen.0).signum() * (to.1 - corner.1).signum()
                    - (corner.1 - pen.1).signum() * (to.0 - corner.0).signum();
                assert_eq!(args[4] == ONE, turn > 0, "sweep");
                // The stroke reaches `half` beyond the legs' lines, and no further than the
                // ends along them.
                let mut piece = Bounds::of(&[pen, to]);
                if corner.0 == piece.x0 {
                    piece.x0 -= half;
                } else {
                    piece.x1 += half;
                }
                if corner.1 == piece.y0 {
                    piece.y0 -= half;
                } else {
                    piece.y1 += half;
                }
                pieces.push(piece);
            }
            other => panic!("{other} in a route"),
        }
        pen = to;
    }
    pieces
}

/// Everything painted by the entry.
fn ink(op: &Op) -> Vec<Bounds> {
    let root = parse(&write(&drawing(vec![op.clone()]))).unwrap();
    let outlines: Vec<&Element> = root
        .all()
        .into_iter()
        .filter(|e| e.name == "defs")
        .flat_map(|e| e.all())
        .collect();
    let paper = root.children.iter().position(|e| e.name == "rect").unwrap();
    let mut found = Vec::new();
    for element in &root.children[paper + 1..] {
        let at = |e: &Element, key: &str| number(e.get(key).unwrap_or("0"));
        match element.name.as_str() {
            "rect" => {
                let (x, y) = (at(element, "x"), at(element, "y"));
                found.push(Bounds::of(&[
                    (x, y),
                    (x + at(element, "width"), y + at(element, "height")),
                ]));
            }
            "path" => {
                let d = element.get("d").unwrap();
                if element.get("stroke").is_some() {
                    found.extend(stroked(d, at(element, "stroke-width") / 2));
                } else {
                    found.push(Bounds::of(&path_points(d)));
                }
            }
            "g" => {
                let transform = element.get("transform").unwrap();
                let (shift, rest) = transform
                    .strip_prefix("translate(")
                    .unwrap()
                    .split_once(')')
                    .unwrap();
                let (dx, dy) = shift.split_once(' ').unwrap();
                let (dx, dy) = (number(dx), number(dy));
                let scale = rest.strip_prefix(" scale(").map(|s| {
                    let (sx, sy) = s.strip_suffix(')').unwrap().split_once(' ').unwrap();
                    assert_eq!(sy, format!("-{sx}"), "one scale, flipped");
                    number(sx)
                });
                for child in &element.children {
                    if let Some(scale) = scale {
                        assert_eq!(child.name, "use");
                        let id = &child.get("href").unwrap()[1..];
                        let def = outlines.iter().find(|e| e.get("id") == Some(id)).unwrap();
                        let (gx, gy) = (at(child, "x") / ONE, at(child, "y") / ONE);
                        let points: Vec<_> = path_points(def.get("d").unwrap())
                            .into_iter()
                            .map(|(x, y)| {
                                let (x, y) = (x / ONE + gx, y / ONE + gy);
                                (dx + scale * x, dy - scale * y)
                            })
                            .collect();
                        found.push(Bounds::of(&points));
                    } else {
                        assert_eq!(child.name, "path");
                        let points: Vec<_> = path_points(child.get("d").unwrap())
                            .into_iter()
                            .map(|(x, y)| (dx + x, dy + y))
                            .collect();
                        let half = child.get("stroke-width").map_or(0, |w| number(w) / 2);
                        found.push(Bounds::of(&points).grown(half));
                    }
                }
            }
            other => panic!("unexpected {other}"),
        }
    }
    found
}

#[track_caller]
fn assert_within(op: &Op, rects: &[Rect]) {
    let painted = ink(op);
    assert!(!painted.is_empty());
    for piece in painted {
        assert!(
            rects.iter().any(|r| piece.inside(*r)),
            "{piece:?} is outside {rects:?}"
        );
    }
}

/// The rectangles of a route's items: its legs, then its bends.
fn route_items(points: &[Point], radius: i32, width: i32) -> Vec<Rect> {
    let mut items = legs(points, width);
    items.extend(bends(points, radius, width).iter().flatten().map(|b| b.ink));
    items
}

/// The rectangles of a route's segments by the kernel RFC's segment convention: from `w / 2`
/// before the centre line, `w` wide, and at each turn to the far side of the corner square.
fn legs(points: &[Point], width: i32) -> Vec<Rect> {
    let before = width / 2;
    let after = width - before;
    let last = points.len() - 2;
    points
        .windows(2)
        .enumerate()
        .map(|(i, w)| {
            // The ends in order along the leg, and whether each is a turn.
            let (mut a, mut b) = ((w[0], i > 0), (w[1], i < last));
            if (a.0.x, a.0.y) > (b.0.x, b.0.y) {
                std::mem::swap(&mut a, &mut b);
            }
            let start = if a.1 { before } else { 0 };
            let end = if b.1 { after } else { 0 };
            if a.0.y == b.0.y {
                rect(a.0.x - start, a.0.y - before, b.0.x + end, a.0.y + after)
            } else {
                rect(a.0.x - before, a.0.y - start, a.0.x + after, b.0.y + end)
            }
        })
        .collect()
}

fn route(points: Vec<Point>, radius: i32, width: i32) -> Op {
    let mut op = a_route();
    if let OpKind::Route { color, .. } = op.kind {
        op.kind = OpKind::Route {
            points,
            radius,
            width,
            color,
            dash: None,
            stem: None,
            gaps: Vec::new(),
        };
    }
    op
}

/// Dash and gap.
const DASHED: Option<(i32, i32)> = Some((6 * U, 4 * U));

#[test]
fn a_box_paints_only_inside_its_rectangle() {
    let outer = rect(3 * U + 1, 5 * U, 43 * U, 26 * U + 3);
    let base = a_box();
    for radius in [-1, 0, 1, U, 8 * U, 11 * U, 500 * U] {
        for width in [0, 1, 1535, 9 * U, 10 * U + 513, 500 * U] {
            for (filled, dash) in [(false, None), (true, None), (false, DASHED), (true, DASHED)] {
                let mut op = base.clone();
                if let OpKind::Rect { fill, stroke, .. } = &base.kind {
                    op.kind = OpKind::Rect {
                        rect: outer,
                        radius,
                        fill: fill.filter(|_| filled),
                        stroke: stroke.map(|s| Stroke { width, ..s }),
                        dash: Broken::of(dash),
                        gaps: Vec::new(),
                    };
                }
                if width > 0 || filled {
                    assert_within(&op, &[outer]);
                }
            }
        }
    }
}

#[test]
fn a_sharp_route_stays_inside_its_legs() {
    let points = vec![u(100, 88), u(100, 130), u(60, 130), u(60, 90), u(80, 90)];
    assert_within(&route(points.clone(), 0, 1536), &legs(&points, 1536));
}

#[test]
fn a_rounded_route_stays_inside_its_items() {
    // Both turns, short legs that clamp the radius, odd lengths and odd widths.
    let shapes = [
        vec![u(10, 10), u(10, 40), u(90, 40), u(90, 70)],
        vec![u(90, 70), u(90, 40), u(10, 40), u(10, 10)],
        vec![u(10, 10), u(40, 10), u(40, 13), u(80, 13), u(80, 60)],
        vec![u(80, 60), p(80 * U, 57 * U - 1), p(50 * U + 1, 57 * U - 1)],
    ];
    for points in shapes {
        for width in [2, 1331, 1535, 1536, 3 * U] {
            for radius in [0, 1, 700, 8 * U, 100 * U] {
                let op = route(points.clone(), radius, width);
                let items = route_items(&points, radius, width);
                assert_eq!(op.items().len(), items.len());
                assert_within(&op, &items);
            }
        }
    }
}

#[test]
fn a_bend_has_its_radius_but_takes_no_more_than_half_a_leg() {
    let written = |radius, width| {
        write(&drawing(vec![route(
            vec![u(0, 0), u(0, 10), u(6, 10), u(6, 40)],
            radius,
            width,
        )]))
    };
    // A wide stroke: the middle leg is 6 long, so its bends take 3 each and do not cross.
    let wide = written(100 * U, 16 * U);
    assert!(
        wide.contains("d=\"M0 0L0 7A3 3 0 0 0 3 10L3 10A3 3 0 0 1 6 13L6 40\""),
        "{wide}"
    );
    let thin = written(2 * U, 1536);
    assert!(thin.contains("L0 8A2 2 0 0 0 2 10"), "{thin}");
    assert!(thin.contains("stroke-width=\"1.5\""), "{thin}");
    // 1331 sub-units is drawn as 1330.
    assert!(written(0, 1331).contains("stroke-width=\"1.298828125\""));
}

#[test]
fn a_route_without_a_turn_has_no_arc() {
    for points in [
        vec![u(0, 0), u(0, 10), u(0, 30)],
        vec![u(0, 0), u(0, 10), u(0, 10), u(9, 10)],
        vec![u(0, 0), u(0, 30), u(0, 10)],
    ] {
        let written = write(&drawing(vec![route(points, 8 * U, 1536)]));
        let d = written
            .split(" d=\"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        assert!(!d.contains('A'), "{d}");
    }
}

#[test]
fn glyphs_stay_inside_the_runs_ink() {
    // Sizes whose scale is not a short decimal, on a font of 1000 units.
    for size in [1, 7 * U + 1, 24 * U, 333 * U + 5] {
        let mut op = a_line_of_text();
        let line = run(&[1, 2, 3, 0, 1], size);
        let origin = p(48 * U + 1, 64 * U - 1);
        let ink = Rect {
            x0: origin.x + line.ink.x0,
            y0: origin.y + line.ink.y0,
            x1: origin.x + line.ink.x1,
            y1: origin.y + line.ink.y1,
        };
        assert!(contains(rect(-500 * U, -500 * U, 2000 * U, 500 * U), ink));
        if let OpKind::Glyphs { color, .. } = op.kind {
            op.kind = OpKind::Glyphs {
                line: line.into(),
                origin,
                color,
            };
        }
        assert_within(&op, &[ink]);
    }
}

/// The rectangles the items of each entry would have in a scene holding this drawing.
fn rectangles(op: &Op) -> Vec<Rect> {
    match &op.kind {
        OpKind::Rect { rect, .. } => vec![*rect],
        OpKind::Route {
            points,
            radius,
            width,
            ..
        } => route_items(points, *radius, *width),
        OpKind::Head { .. } | OpKind::Outline { .. } => {
            panic!("none here: audited in tests/audit")
        }
        OpKind::Polygon { points, .. } => {
            let xs = points.iter().map(|p| p.x);
            let ys = points.iter().map(|p| p.y);
            vec![rect(
                xs.clone().min().unwrap(),
                ys.clone().min().unwrap(),
                xs.max().unwrap(),
                ys.max().unwrap(),
            )]
        }
        OpKind::Glyphs { line, origin, .. } => vec![rect(
            origin.x + line.ink.x0,
            origin.y + line.ink.y0,
            origin.x + line.ink.x1,
            origin.y + line.ink.y1,
        )],
        OpKind::Curve { pieces, .. } => pieces
            .iter()
            .map(|p| tympan_kernel::curve::control_hull_ink(*p))
            .collect(),
        OpKind::Rule { .. } | OpKind::Line { .. } | OpKind::Dot { .. } | OpKind::Area { .. } => {
            panic!("this drawing holds no chart")
        }
        // The square is 48 across and its border, centred, adds three quarters of a unit.
        OpKind::Symbol { origin, .. } => {
            let edge = 24 * U + 768;
            vec![rect(
                origin.x - edge,
                origin.y - edge,
                origin.x + edge,
                origin.y + edge,
            )]
        }
    }
}

#[test]
fn every_kind_of_entry_stays_inside_its_rectangles() {
    for op in &everything().ops {
        assert_within(op, &rectangles(op));
    }
}

#[test]
fn the_audit_sees_ink_that_leaves() {
    let op = a_box();
    let OpKind::Rect { rect: outer, .. } = op.kind else {
        unreachable!()
    };
    let short = Rect {
        x1: outer.x1 - 1,
        ..outer
    };
    assert!(ink(&op).iter().any(|piece| !piece.inside(short)));
}
