//! The lines of a sequence as the checker takes them, read from its drawing so that the snapped
//! drawing of a picture is judged by the same code, and what a finding about one says.

use tympan_kernel::{Finding, Rule, Scene, Stroke};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Drawing, OpKind, bends};
use tympan_model::figure::Figure;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::ItemTable;
use tympan_model::sequence::{Sequence, StepKind};

use crate::{add, half, sub};

/// The groups of lifelines are their participants'; an arrow's follow from here on, past the
/// most participants a source may name.
const ARROWS: usize = 64;

/// The group of the bars of participant `n` is this and `n`.
const BARS: usize = 32;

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

/// The piece whose square is a bar: down its middle, half its width short of each end.
fn bar(rect: Rect, group: usize) -> Stroke {
    let reach = half(sub(rect.x1, rect.x0));
    let x = add(rect.x0, reach);
    let top = add(rect.y0, reach).min(half(add(rect.y0, rect.y1)));
    let bottom = sub(rect.y1, reach).max(top);
    piece(Point { x, y: top }, Point { x, y: bottom }, reach, group)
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

/// Every line of a sequence's drawing, listed by group. A lifeline's group is its participant's
/// number and a bar's follows from it; the arrows and the lines between branches are numbered in
/// the order they are drawn. What holds a line is the box its entry names, the area of the
/// sequence or a frame.
///
/// The participants' boxes are painted first, so a later rectangle with a border on the item of
/// one is a bar of that participant.
#[must_use]
pub fn strokes(drawing: &Drawing) -> Vec<Stroke> {
    let mut all = Vec::new();
    let mut next = ARROWS;
    let mut last_rule: Option<(usize, usize)> = None;
    let mut boxes: Vec<usize> = Vec::new();
    for op in &drawing.ops {
        // What follows a line is of that line.
        let last = next.saturating_sub(1);
        let held = |mut stroke: Stroke| {
            stroke.parent = Some(op.item);
            stroke
        };
        match &op.kind {
            OpKind::Rule {
                from,
                to,
                width,
                group,
                ..
            } => {
                let group = if from.x == to.x {
                    *group
                } else if let Some((same, assigned)) = last_rule
                    && same == *group
                {
                    assigned
                } else {
                    let assigned = next;
                    next = next.saturating_add(1);
                    last_rule = Some((*group, assigned));
                    assigned
                };
                all.push(held(piece(*from, *to, half(add(*width, 1)), group)));
            }
            OpKind::Route {
                points,
                radius,
                width,
                ..
            } => {
                last_rule = None;
                let from = all.len();
                route(points, *radius, *width, next, &mut all);
                for stroke in all.iter_mut().skip(from) {
                    stroke.parent = Some(op.item);
                }
                next = next.saturating_add(1);
            }
            OpKind::Polygon { points, .. } => {
                if let [tip, one, two] = points.as_slice() {
                    let length = sub(tip.x, one.x);
                    let width = sub(two.y, one.y).saturating_abs();
                    let direction = length.signum();
                    let length = length.saturating_abs();
                    all.push(held(head(*tip, direction, length, width, last)));
                }
            }
            OpKind::Head {
                tip,
                direction,
                size,
                ..
            } => all.push(held(head(*tip, direction.0, size.length, size.width, last))),
            OpKind::Rect { rect, stroke, .. } => match boxes.iter().position(|&b| b == op.item) {
                Some(n) if stroke.is_some() => {
                    all.push(bar(*rect, BARS.saturating_add(n)));
                }
                Some(_) => {}
                None => boxes.push(op.item),
            },
            OpKind::Outline { .. } => boxes.push(op.item),
            OpKind::Glyphs { .. }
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
    let barred = group.checked_sub(BARS);
    if let Some(participant) = barred.and_then(|n| sequence.participants.get(n)) {
        return format!("an activation bar of {}", participant.name.value);
    }
    let mut next = ARROWS;
    for step in &sequence.steps {
        let (lines, what) = match &step.kind {
            // A message to oneself is drawn as two lines.
            StepKind::Message(m) if m.from == m.to => (2, "the arrow of"),
            StepKind::Message(_) => (1, "the arrow of"),
            StepKind::Else { .. } => (1, "the line over"),
            StepKind::Open { .. }
            | StepKind::End
            | StepKind::Note { .. }
            | StepKind::Gap { .. } => (0, ""),
        };
        next = next.saturating_add(lines);
        if group < next {
            return format!("{what} {}", step.id);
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
