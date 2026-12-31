//! What the kernel's stroke rules say, in a chart's words.

use super::common::group_name;
use crate::place;
use crate::stroke;
use tympan_kernel::{Finding, Rule, Scene};
use tympan_model::chart::Chart;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;
use tympan_model::geom::Rect;
use tympan_model::id::{ItemRef, ItemTable};

/// What a finding of the kernel's stroke rules says of the chart (G001, G002, G013); `None`
/// for any other rule. The kernel judges; how far a label has to move is computed here.
#[must_use]
pub fn stroke_finding(
    figure: &Figure,
    chart: &Chart,
    scene: &Scene,
    items: &ItemTable,
    finding: Finding,
) -> Option<Diagnostic> {
    let local_group = match finding.rule {
        Rule::StrokeOutsideCanvas | Rule::StrokeOutsideParent => finding.a,
        Rule::LabelOnStroke => finding.b?,
        Rule::OutsideCanvas
        | Rule::OutsideParent
        | Rule::BoxOverlap
        | Rule::LabelOverflow
        | Rule::LabelCollision
        | Rule::EdgeThroughBox
        | Rule::EdgeOverlap
        | Rule::EdgeOverLabel
        | Rule::RouteBroken
        | Rule::StrokeThroughBox
        | Rule::StrokeBroken
        | Rule::CurveThroughBox
        | Rule::CurveOverRoute
        | Rule::CurveOverLabel
        | Rule::CurvesMeet
        | Rule::RouteOffOutline
        | Rule::CurveBroken
        | Rule::ShapeOverflow
        | Rule::UnusedAllow => return None,
    };
    stroke_finding_in_group(figure, chart, scene, items, finding, local_group)
}

/// Like [`stroke_finding`], when the scene's strokes have been assigned a disjoint group range
/// per embedded chart and `local_group` is the group index within `chart`.
#[must_use]
pub fn stroke_finding_in_group(
    figure: &Figure,
    chart: &Chart,
    scene: &Scene,
    items: &ItemTable,
    finding: Finding,
    local_group: usize,
) -> Option<Diagnostic> {
    let (code, message, what) = match finding.rule {
        Rule::StrokeOutsideCanvas => (
            Code::G001,
            format!(
                "A line of {} reaches outside the canvas.",
                group_name(chart, local_group)
            ),
            None,
        ),
        Rule::StrokeOutsideParent => (
            Code::G002,
            format!(
                "A line of {} leaves the chart.",
                group_name(chart, local_group)
            ),
            None,
        ),
        Rule::LabelOnStroke => {
            let item = scene.items.get(finding.a)?;
            let group = finding.b?;
            let what = items.get(finding.a)?;
            let room = Rect {
                x0: item.rect.x0.min(item.slot.x0),
                y0: item.rect.y0.min(item.slot.y0),
                x1: item.rect.x1.max(item.slot.x1),
                y1: item.rect.y1.max(item.slot.y1),
            };
            let met = scene
                .strokes
                .iter()
                .find(|&&s| s.group == group && stroke::meets(s, room))?;
            let (dx, dy) = stroke::clearing(*met, room);
            let (distance, way) = match (dx, dy) {
                (0, y) if y < 0 => (y.saturating_neg(), "up"),
                (0, y) => (y, "down"),
                (x, _) if x < 0 => (x.saturating_neg(), "left"),
                (x, _) => (x, "right"),
            };
            let moved = match what {
                ItemRef::Chart(_, part) => chart.label_offset(*part).is_some(),
                ItemRef::Figure(_)
                | ItemRef::Box(_)
                | ItemRef::BoxLabel(_)
                | ItemRef::BoxNote(_)
                | ItemRef::Row(..)
                | ItemRef::Edge(_)
                | ItemRef::EdgeLabel(_)
                | ItemRef::EndLabel(..)
                | ItemRef::EdgeMark(_)
                | ItemRef::Step(_)
                | ItemRef::Sequence
                | ItemRef::Key(..) => false,
            };
            let remedy = if moved {
                "Change or take out its label_offset."
            } else if place::scatter::is(chart) {
                "Shorten the label, mark another point, or give the chart a larger `size`."
            } else {
                "Shorten the label."
            };
            let message = format!(
                "The label {} is less than 1 unit from {}; it would clear {} units {way}. \
                 {remedy}",
                figure.report_id(what),
                group_name(chart, local_group),
                distance.saturating_add(1023).div_euclid(1024),
            );
            (Code::G013, message, Some(what))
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
        | Rule::StrokeThroughBox
        | Rule::StrokeBroken
        | Rule::CurveThroughBox
        | Rule::CurveOverRoute
        | Rule::CurveOverLabel
        | Rule::CurvesMeet
        | Rule::RouteOffOutline
        | Rule::CurveBroken
        | Rule::ShapeOverflow
        | Rule::UnusedAllow => return None,
    };
    let mut diagnostic = Diagnostic::new(code, message);
    diagnostic
        .subjects
        .push(figure.subject(what, &chart.name.path, chart.name.span));
    Some(diagnostic)
}
