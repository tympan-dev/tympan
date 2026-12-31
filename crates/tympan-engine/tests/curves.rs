//! Lines that do not follow the axes (`route = "curve"` and `"direct"`) are items of the checked
//! scene: what they and their arrowheads meet is refused, in the figure and again on the pixel
//! grid, and they start on the outline that is drawn (#502).

use tympan_engine::{Options, Outcome, Want, run, run_drawing};
use tympan_model::chart::NoData;
use tympan_model::diag::Severity;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::{PathCommand, Point};

fn drawn(source: &str, want: Want) -> Outcome {
    let options = Options {
        theme: "",
        want,
        geometry: false,
    };
    run("figure.toml", source.as_bytes(), None, &options)
}

/// The errors of a run: code, message and whether every subject has its place in the file.
fn errors(outcome: &Outcome) -> Vec<(String, String, bool)> {
    let found = outcome.report.findings().diagnostics.iter();
    found
        .filter(|d| d.severity() == Severity::Error)
        .map(|d| {
            (
                d.code().to_string(),
                d.message.clone(),
                d.subjects.iter().all(|s| s.location.is_some()),
            )
        })
        .collect()
}

/// The one refusal of a figure, which writes nothing and names its line.
fn refusal(source: &str, code: &str) -> String {
    let outcome = drawn(source, Want::Svg);
    assert!(outcome.artifact.is_none());
    let found = errors(&outcome);
    let [(got, message, located)] = &found[..] else {
        panic!("{found:?}");
    };
    assert_eq!(got, code, "{message}");
    assert!(located, "{message}");
    message.clone()
}

#[test]
fn a_line_through_a_box_is_g006() {
    let outcome = drawn(include_str!("fixtures/curve-through-box.toml"), Want::Svg);
    assert!(outcome.artifact.is_none());
    let found = errors(&outcome);
    assert_eq!(found[0].0, "G006");
    assert!(found[0].1.contains("'orchard>cellar'"), "{found:?}");
    assert!(found[0].1.contains("box 'press'"), "{found:?}");
    // The words of the box are in the way too.
    assert_eq!(found[1].0, "G008");
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|(_, _, located)| *located));
}

#[test]
fn a_line_does_not_come_back_through_a_box_it_joins() {
    let back = include_str!("fixtures/curve-back-through-its-start.toml");
    let low = include_str!("fixtures/curve-back-along-its-start.toml");
    let corner = include_str!("fixtures/curve-back-over-its-corner.toml");
    let far = include_str!("fixtures/curve-through-its-end.toml");
    let figures = [
        (back, "barn"),
        (low, "barn"),
        (corner, "barn"),
        (far, "mill"),
    ];
    for (source, name) in figures {
        let outcome = drawn(source, Want::Svg);
        assert!(outcome.artifact.is_none());
        let found = errors(&outcome);
        let of_box = format!("comes back to box '{name}'");
        assert!(
            (found.iter()).any(|(code, m, at)| code == "G006" && m.contains(&of_box) && *at),
            "{found:?}"
        );
        // A whisker is a curve of another bow, and is held to the same.
        let whisker = source.replace("route = \"curve\"", "join = \"whisker\"");
        assert_ne!(whisker, source);
        let found = errors(&drawn(&whisker, Want::Svg));
        assert!(found.iter().any(|(code, ..)| code == "G006"), "{found:?}");
        // A straight line that would have to go through the box is refused as well.
        let direct = source.replace("route = \"curve\"", "route = \"direct\"");
        let found = errors(&drawn(&direct, Want::Svg));
        assert!(found.iter().any(|(code, ..)| code == "G006"), "{found:?}");
    }
    // From the side that faces the mill the same line is a good one.
    let good = back.replace("w:1/8", "e:1/8");
    assert_ne!(good, back);
    assert_eq!(errors(&drawn(&good, Want::Svg)), []);
}

#[test]
fn a_line_crosses_the_border_of_its_container_and_does_not_run_along_it() {
    let source = include_str!("fixtures/curve-along-its-container.toml");
    let message = refusal(source, "G006");
    assert!(message.contains("runs along the border"), "{message}");
    assert!(message.contains("'yard'"), "{message}");
    // Out over the right border the same line crosses it steeply.
    let near = source
        .replace("500]", "20]")
        .replace("mill\nyard .", ".\nyard mill");
    assert_ne!(near, source);
    assert_eq!(errors(&drawn(&near, Want::Svg)), []);
}

#[test]
fn a_route_that_bends_leaves_a_slanted_side_on_the_pixel_grid_too() {
    let source = include_str!("fixtures/route-bends-from-slanted-side.toml");
    assert_eq!(errors(&drawn(source, Want::Svg)), []);
    for width in [220, 260, 592] {
        let outcome = drawn(
            source,
            Want::SnappedSvg {
                width,
                upscale: true,
            },
        );
        assert_eq!(errors(&outcome), [], "{width}");
        assert!(outcome.artifact.is_some());
    }
}

#[test]
fn a_line_over_a_label_is_g008() {
    let message = refusal(include_str!("fixtures/curve-over-label.toml"), "G008");
    assert!(message.contains("'meadow>press'"), "{message}");
    assert!(message.contains("\"pears\""), "{message}");
}

#[test]
fn an_arrowhead_alone_is_judged_too() {
    let source = include_str!("fixtures/curve-head-over-label.toml");
    let message = refusal(source, "G008");
    assert!(message.contains("'meadow>press'"), "{message}");
    let headless = format!("{source}to_head = \"none\"\n");
    assert_eq!(errors(&drawn(&headless, Want::Svg)), []);
}

#[test]
fn two_lines_that_cross_flatter_than_thirty_degrees_are_g007() {
    let source = include_str!("fixtures/curves-cross-flat.toml");
    let message = refusal(source, "G007");
    assert!(message.contains("30 degrees"), "{message}");
    let steep = source.replace("row_gap = 16", "row_gap = 90");
    assert_ne!(steep, source);
    assert_eq!(errors(&drawn(&steep, Want::Svg)), []);
}

#[test]
fn two_lines_from_one_port_have_to_part_near_it() {
    let source = include_str!("fixtures/curves-along-from-one-port.toml");
    let message = refusal(source, "G007");
    assert!(message.contains("a port they share"), "{message}");
    let short = source.replace("gap = 640", "gap = 240");
    assert_ne!(short, source);
    assert_eq!(errors(&drawn(&short, Want::Svg)), []);
}

#[test]
fn a_collision_that_only_the_pixel_grid_makes_is_x002() {
    let source = include_str!("fixtures/curve-meets-label-when-snapped.toml");
    assert_eq!(errors(&drawn(source, Want::Svg)), []);
    let narrow = |width| {
        drawn(
            source,
            Want::SnappedSvg {
                width,
                upscale: false,
            },
        )
    };
    let refused = narrow(150);
    assert!(refused.artifact.is_none());
    let found = errors(&refused);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "X002");
    assert!(found[0].1.contains("G008"), "{found:?}");
    assert!(found[0].1.contains("'meadow>press'"), "{found:?}");
    assert!(narrow(168).artifact.is_some());
}

/// How far `p` is from the segment between `a` and `b`, in sub-units.
fn off(p: Point, (a, b): (Point, Point)) -> f64 {
    let at = |p: Point| (f64::from(p.x), f64::from(p.y));
    let ((px, py), (ax, ay), (bx, by)) = (at(p), at(a), at(b));
    let (dx, dy) = (bx - ax, by - ay);
    let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    let (x, y) = (px - ax - t * dx, py - ay - t * dy);
    (x * x + y * y).sqrt()
}

/// The sides of the symbols a drawing outlines: from where, to where and half the line's width.
fn outlines(ops: &[Op]) -> Vec<(Point, Point, f64)> {
    let mut sides = Vec::new();
    for op in ops {
        let OpKind::Symbol { origin, shapes } = &op.kind else {
            continue;
        };
        let placed = |p: Point| Point {
            x: origin.x + p.x,
            y: origin.y + p.y,
        };
        for shape in shapes {
            let Some(line) = &shape.stroke else {
                continue;
            };
            let half = f64::from(line.width) / 2.0;
            let points: Vec<Point> = (shape.path.iter())
                .filter_map(|c| match c {
                    PathCommand::MoveTo(p) | PathCommand::LineTo(p) => Some(placed(*p)),
                    _ => None,
                })
                .collect();
            sides.extend(points.windows(2).map(|w| (w[0], w[1], half)));
            let closing = points.last().zip(points.first());
            sides.extend(closing.map(|(a, b)| (*a, *b, half)));
        }
    }
    sides.retain(|(a, b, _)| a != b);
    sides
}

#[test]
fn a_line_leaves_a_slanted_side_where_it_is_drawn() {
    let source = include_str!("fixtures/curve-from-slanted-side.toml");
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let (outcome, checked) = run_drawing("figure.toml", source.as_bytes(), None, &NoData, &options);
    assert_eq!(errors(&outcome), []);
    let ops = checked.expect("a drawing").drawing.ops;
    let sides = outlines(&ops);
    assert!(sides.len() >= 4, "{sides:?}");
    let starts: Vec<Point> = (ops.iter())
        .filter_map(|op| match &op.kind {
            OpKind::Curve { pieces, .. } => pieces.first().map(|p| p.p0),
            _ => None,
        })
        .collect();
    assert_eq!(starts.len(), 2);
    for start in starts {
        let start = Point {
            x: start.x,
            y: start.y,
        };
        // On the ink of the outline; the rectangle around it is some eight units further out.
        let touches = |(a, b, half): &(Point, Point, f64)| off(start, (*a, *b)) <= *half;
        assert!(sides.iter().any(touches), "{start:?} of {sides:?}");
    }
}
