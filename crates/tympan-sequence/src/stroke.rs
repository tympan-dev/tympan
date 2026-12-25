//! The lines of a sequence as the checker takes them, read from its drawing so that the snapped
//! drawing of a picture is judged by the same code, and what a finding about one says.

use tympan_kernel::{Finding, Rule, Scene, Stroke};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Drawing, OpKind, bends};
use tympan_model::figure::Figure;
use tympan_model::geom::Point;
use tympan_model::id::ItemTable;
use tympan_model::sequence::{Sequence, StepKind};

use crate::{add, half, sub};

/// The groups of lifelines are their participants'; an arrow's follow from here on, past the
/// most participants a source may name.
const ARROWS: usize = 64;

/// How far along the way from a corner to its chord the middle of a bend is, in hundredths:
/// one less the cosine of 45 degrees.
const MIDDLE: i32 = 29;

fn piece(a: Point, b: Point, half: i32, group: usize) -> Stroke {
    Stroke {
        a,
        b,
        half,
        parent: Some(0),
        group,
    }
}

/// The pieces of one line with its bends: each leg between the bends, and each bend as the two
/// chords of its quarter circle, which stays within a unit of them.
fn route(points: &[Point], radius: i32, width: i32, group: usize, out: &mut Vec<Stroke>) {
    let thick = half(add(width, 1));
    let turns = bends(points, radius, width);
    let Some(&first) = points.first() else {
        return;
    };
    let mut from = first;
    for (n, &corner) in points.iter().skip(1).enumerate() {
        let Some(bend) = turns.get(n).copied().flatten() else {
            out.push(piece(from, corner, thick, group));
            from = corner;
            continue;
        };
        out.push(piece(from, bend.enter, thick, group));
        let toward = |corner: i32, enter: i32, leave: i32| {
            let both = add(sub(enter, corner), sub(leave, corner));
            add(corner, both.saturating_mul(MIDDLE).div_euclid(100))
        };
        let middle = Point {
            x: toward(corner.x, bend.enter.x, bend.leave.x),
            y: toward(corner.y, bend.enter.y, bend.leave.y),
        };
        out.push(piece(bend.enter, middle, thick, group));
        out.push(piece(middle, bend.leave, thick, group));
        from = bend.leave;
    }
}

/// A head that arrives level at `tip`: a piece whose square holds the head's box.
fn head(tip: Point, direction: i32, length: i32, width: i32, group: usize) -> Stroke {
    let reach = half(add(width, 1));
    let back = |by: i32| Point {
        x: sub(tip.x, by.saturating_mul(direction)),
        y: tip.y,
    };
    let near = reach.min(half(length));
    let far = sub(length, reach).max(near);
    piece(back(far), back(near), reach, group)
}

/// Every line of a sequence's drawing, listed by group: a lifeline's number is its
/// participant's, and the arrows are numbered in the order they are drawn.
#[must_use]
pub fn strokes(drawing: &Drawing) -> Vec<Stroke> {
    let mut all = Vec::new();
    let mut next = ARROWS;
    for op in &drawing.ops {
        // What follows a line is of that line.
        let last = next.saturating_sub(1);
        match &op.kind {
            OpKind::Rule {
                from,
                to,
                width,
                group,
                ..
            } => all.push(piece(*from, *to, half(add(*width, 1)), *group)),
            OpKind::Route {
                points,
                radius,
                width,
                ..
            } => {
                route(points, *radius, *width, next, &mut all);
                next = next.saturating_add(1);
            }
            OpKind::Polygon { points, .. } => {
                if let [tip, one, two] = points.as_slice() {
                    let length = sub(tip.x, one.x);
                    let width = sub(two.y, one.y).saturating_abs();
                    let direction = length.signum();
                    all.push(head(*tip, direction, length.saturating_abs(), width, last));
                }
            }
            OpKind::Head {
                tip,
                direction,
                size,
                ..
            } => all.push(head(*tip, direction.0, size.length, size.width, last)),
            OpKind::Rect { .. }
            | OpKind::Outline { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Line { .. }
            | OpKind::Area { .. }
            | OpKind::Dot { .. }
            | OpKind::Symbol { .. } => {}
        }
    }
    all.sort_by_key(|s| s.group);
    all
}

/// What a group of lines is, for a message: a lifeline, or the arrow of a step.
fn called(sequence: &Sequence, group: usize) -> String {
    if let Some(participant) = sequence.participants.get(group) {
        return format!("the lifeline of {}", participant.name.value);
    }
    let mut next = ARROWS;
    for step in &sequence.steps {
        let StepKind::Message(message) = &step.kind else {
            continue;
        };
        // A message to oneself is drawn as two lines.
        let lines = if message.from == message.to { 2 } else { 1 };
        next = next.saturating_add(lines);
        if group < next {
            return format!("the arrow of {}", step.id);
        }
    }
    "a line".to_owned()
}

/// What a finding of the kernel's stroke rules says of a sequence (G001, G002, G013); `None`
/// for any other rule. Nothing of a sequence is placed by its author, so a finding here is a
/// fault of the stage, and says so.
#[must_use]
pub fn stroke_finding(
    figure: &Figure,
    sequence: &Sequence,
    scene: &Scene,
    items: &ItemTable,
    finding: Finding,
) -> Option<Diagnostic> {
    let (code, message, item) = match finding.rule {
        Rule::StrokeOutsideCanvas => (
            Code::G001,
            format!(
                "{} reaches outside the canvas.",
                called(sequence, finding.a)
            ),
            None,
        ),
        Rule::StrokeOutsideParent => (
            Code::G002,
            format!(
                "{} leaves the sequence's area.",
                called(sequence, finding.a)
            ),
            None,
        ),
        Rule::LabelOnStroke => {
            let _ = scene.items.get(finding.a)?;
            let item = items.get(finding.a)?;
            let group = finding.b?;
            (
                Code::G013,
                format!(
                    "The words of {} are less than 1 unit from {}.",
                    figure.report_id(item),
                    called(sequence, group)
                ),
                Some(item),
            )
        }
        Rule::OutsideCanvas
        | Rule::OutsideParent
        | Rule::BoxOverlap
        | Rule::LabelOverflow
        | Rule::LabelCollision
        | Rule::EdgeThroughBox
        | Rule::EdgeOverlap
        | Rule::EdgeOverLabel
        | Rule::RouteBroken
        | Rule::UnusedAllow => return None,
    };
    let message = format!(
        "{message} Nothing of a sequence is placed by hand: this is a fault of Tympan; shorten \
         the words to work around it."
    );
    let mut diagnostic = Diagnostic::new(code, message);
    diagnostic.subjects.push(figure.subject(
        item,
        "sequence.steps",
        tympan_model::span::Span::default(),
    ));
    Some(diagnostic)
}
