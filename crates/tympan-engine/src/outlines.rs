//! Boxes with a shape ([vocabulary RFC, "Shapes"]). Layout and the checker see their
//! rectangles; here the outline takes the place of the rectangle in the drawing, and a line that
//! ends where the outline is not is refused.
//!
//! [vocabulary RFC, "Shapes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-vocabulary.md#shapes

use tympan_kernel::Rect;
use tympan_model::border::join;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Drawing, Op, OpKind};
use tympan_model::figure::{BoxDecl, Figure};
use tympan_model::geom::Point;
use tympan_model::id::{ItemRef, KeyPart, Name};
use tympan_model::kit::{BoxStyle, Kit};
use tympan_model::outline::{BoxShape, Edge};
use tympan_model::placed::Placed;

/// One unit in the sub-units of a figure's drawing.
const UNIT: i32 = 1024;

/// The shape of a box: that of its style. A container is a rectangle.
fn shape_of(kit: &Kit, decl: &BoxDecl) -> BoxShape {
    decl.look
        .style
        .as_ref()
        .and_then(|name| kit.box_style(name.value.as_str()))
        .map_or(BoxShape::Rectangle, |style: &BoxStyle| style.shape)
}

fn named(figure: &Figure, kit: &Kit, name: &Name) -> BoxShape {
    figure
        .box_named(name)
        .map_or(BoxShape::Rectangle, |decl| shape_of(kit, decl))
}

/// The placed figure with every shaped box drawn as its outline, and with no gap of a dashed
/// border where a line ends: what is judged and written.
#[must_use]
pub fn dressed(figure: &Figure, kit: &Kit, placed: Placed) -> Placed {
    let drawing = placed.drawing();
    let mut ops: Vec<Op> = drawing
        .ops
        .iter()
        .map(|op| {
            let mut op = op.clone();
            if let OpKind::Rect {
                rect,
                radius,
                fill: Some(fill),
                stroke,
                ref dash,
                ..
            } = op.kind
            {
                let shape = match placed.items().get(op.item) {
                    Some(ItemRef::Box(name)) => named(figure, kit, name),
                    Some(ItemRef::Key(n, KeyPart::Swatch)) => figure
                        .decor
                        .key
                        .get(*n)
                        .and_then(|k| k.shape.as_ref())
                        .map_or(BoxShape::Rectangle, |s| s.value),
                    _ => BoxShape::Rectangle,
                };
                if shape != BoxShape::Rectangle {
                    op.kind = OpKind::Outline {
                        rect,
                        shape,
                        unit: UNIT,
                        radius,
                        fill,
                        stroke,
                        dash: dash.clone(),
                    };
                }
            }
            op
        })
        .collect();
    join(&mut ops);
    let drawing = Drawing {
        ops,
        ..drawing.clone()
    };
    // Only the kinds of entries changed, so the parts still fit one another.
    placed.with_drawing(drawing).unwrap_or(placed)
}

/// Where each edge's line ends at its `from` box and at its `to` box: the tip of the head there,
/// or the end of the line.
fn ends(figure: &Figure, placed: &Placed) -> Vec<[Option<Point>; 2]> {
    let mut lines: Vec<[Option<Point>; 2]> = figure.edges.iter().map(|_| [None, None]).collect();
    let ops = &placed.drawing().ops;
    for op in ops {
        if let OpKind::Route { points, .. } = &op.kind
            && let Some(&ItemRef::Edge(n)) = placed.items().get(op.item)
            && let Some(ends) = lines.get_mut(n)
        {
            *ends = [points.first().copied(), points.last().copied()];
        }
    }
    for op in ops {
        let tip = match &op.kind {
            OpKind::Polygon { points, .. } => points.first().copied(),
            OpKind::Head { tip, .. } => Some(*tip),
            OpKind::Rect { .. }
            | OpKind::Outline { .. }
            | OpKind::Route { .. }
            | OpKind::Curve { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Symbol { .. }
            | OpKind::Rule { .. }
            | OpKind::Line { .. }
            | OpKind::Dot { .. }
            | OpKind::Area { .. } => None,
        };
        let (Some(tip), Some(&ItemRef::EdgeMark(n))) = (tip, placed.items().get(op.item)) else {
            continue;
        };
        if let Some([from, to]) = lines.get_mut(n)
            && let (Some(a), Some(b)) = (*from, *to)
        {
            let away = |p: Point| {
                let across = i64::from(p.x).saturating_sub(i64::from(tip.x));
                let down = i64::from(p.y).saturating_sub(i64::from(tip.y));
                across
                    .saturating_abs()
                    .saturating_add(down.saturating_abs())
            };
            if away(a) < away(b) {
                *from = Some(tip);
            } else {
                *to = Some(tip);
            }
        }
    }
    lines
}

/// The side of `rect` that `at` lies on, and where along it.
fn side(rect: Rect, at: Point) -> Option<(Edge, i32)> {
    if at.y == rect.y0 {
        Some((Edge::Top, at.x))
    } else if at.y == rect.y1 {
        Some((Edge::Bottom, at.x))
    } else if at.x == rect.x0 {
        Some((Edge::Left, at.y))
    } else if at.x == rect.x1 {
        Some((Edge::Right, at.y))
    } else {
        None
    }
}

/// What to do about a line that misses the outline on that side.
fn advice(shape: BoxShape, edge: Edge, port: &str) -> String {
    match (shape, edge) {
        (BoxShape::Document, Edge::Bottom) => {
            format!("Set {port} = \"s:1/4\" for the foot's lowest point, or another side.")
        }
        _ => {
            let side = match edge {
                Edge::Top => "n",
                Edge::Right => "e",
                Edge::Bottom => "s",
                Edge::Left => "w",
            };
            format!("Set {port} = \"{side}:1/2\" for the middle of that side, or another side.")
        }
    }
}

/// G017 for every end of a line that is not on the outline of its box.
pub(crate) fn findings(figure: &Figure, placed: &Placed) -> Vec<Diagnostic> {
    let rects: Vec<(&Name, BoxShape, Rect)> = placed
        .drawing()
        .ops
        .iter()
        .filter_map(|op| match (&op.kind, placed.items().get(op.item)) {
            (OpKind::Outline { rect, shape, .. }, Some(ItemRef::Box(name))) => {
                Some((name, *shape, *rect))
            }
            _ => None,
        })
        .collect();
    if rects.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for ((n, decl), [from, to]) in figure.edges.iter().enumerate().zip(ends(figure, placed)) {
        for (name, at, port) in [(&decl.from, from, "from_port"), (&decl.to, to, "to_port")] {
            let Some(&(_, shape, rect)) = rects.iter().find(|(b, ..)| **b == name.value) else {
                continue;
            };
            let Some((edge, along)) = at.and_then(|p| side(rect, p)) else {
                continue;
            };
            if shape.span(rect, edge).admits(along) {
                continue;
            }
            let mut diagnostic = Diagnostic::new(
                Code::G017,
                format!(
                    "edge '{}' ends on the {} '{}' where its outline is not. {}",
                    figure.report_id(&ItemRef::Edge(n)),
                    shape.name(),
                    name.value.as_str(),
                    advice(shape, edge, port),
                ),
            );
            diagnostic.subjects.push(figure.subject(
                Some(&ItemRef::Edge(n)),
                &name.path,
                name.span,
            ));
            found.push(diagnostic);
        }
    }
    found
}
