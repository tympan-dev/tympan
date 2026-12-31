//! The bars of a drawing, and labels that touch them.

use super::common::SHOWN;
use crate::place;
use crate::scale;
use crate::stroke;
use tympan_kernel::{Role, Scene};
use tympan_model::chart::{Chart, Kind};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::Rect;
use tympan_model::id::{ChartPart, ItemRef, ItemTable};
use tympan_model::kit::Rgb8;

/// The fill of each bar, in drawing order, with its series and row.
pub(super) fn bars<'a>(
    chart: &'a Chart,
    drawing: &'a Drawing,
) -> impl Iterator<Item = ((usize, usize), Rect, Rgb8)> + 'a {
    let which = match chart.kind {
        Kind::Bar => place::fills(chart),
        Kind::Line | Kind::Area | Kind::Scatter | Kind::Heatmap | Kind::Waffle => Vec::new(),
    };
    let fills = drawing.ops.iter().filter_map(|op| match &op.kind {
        OpKind::Polygon { points, fill } => {
            let (a, b) = (points.first()?, points.get(2)?);
            let rect = Rect {
                x0: a.x.min(b.x),
                y0: a.y.min(b.y),
                x1: a.x.max(b.x),
                y1: a.y.max(b.y),
            };
            Some((rect, *fill))
        }
        OpKind::Rule { .. }
        | OpKind::Line { .. }
        | OpKind::Area { .. }
        | OpKind::Dot { .. }
        | OpKind::Rect { .. }
        | OpKind::Route { .. }
        | OpKind::Head { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Outline { .. }
        | OpKind::Curve { .. }
        | OpKind::Symbol { .. } => None,
    });
    which
        .into_iter()
        .zip(
            fills.skip(
                chart
                    .overlays
                    .bands
                    .len()
                    .saturating_add(chart.overlays.spans.len()),
            ),
        )
        .map(|(of, (rect, fill))| (of, rect, fill))
}

/// G013 for a label that touches a bar: it stands wholly outside every bar, or wholly inside
/// the one whose value it is.
pub(super) fn on_bars(
    figure: &Figure,
    chart: &Chart,
    scene: &Scene,
    items: &ItemTable,
    drawing: &Drawing,
) -> Vec<Diagnostic> {
    let fills: Vec<_> = bars(chart, drawing).collect();
    let mut found = Vec::new();
    for (n, item) in scene.items.iter().enumerate() {
        if item.role != Role::Label || found.len() >= SHOWN {
            continue;
        }
        let Some(what) = items.get(n) else { continue };
        let r = item.rect;
        let own = match what {
            ItemRef::Chart(_, ChartPart::Value(series, row)) => Some((*series, *row)),
            ItemRef::Chart(..)
            | ItemRef::Figure(_)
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
            | ItemRef::Key(..) => None,
        };
        let touched = fills.iter().find(|(of, f, _)| {
            let gap = stroke::INK_GAP;
            let meets = r.x0.saturating_sub(gap) < f.x1
                && f.x0 < r.x1.saturating_add(gap)
                && r.y0.saturating_sub(gap) < f.y1
                && f.y0 < r.y1.saturating_add(gap);
            let inside = r.x0 >= f.x0.saturating_add(gap)
                && r.x1 <= f.x1.saturating_sub(gap)
                && r.y0 >= f.y0.saturating_add(gap)
                && r.y1 <= f.y1.saturating_sub(gap);
            meets && !(inside && own == Some(*of))
        });
        if let Some(((series, row), _, _)) = touched {
            let mut diagnostic = Diagnostic::new(
                Code::G013,
                format!(
                    "The label {} touches the bar of {}.series[{series}] at {}. Shorten the \
                     label, or give the chart a larger `size`.",
                    figure.report_id(what),
                    chart.name.value,
                    scale::moment(&chart.x.values, *row),
                ),
            );
            diagnostic
                .subjects
                .push(figure.subject(Some(what), &chart.name.path, chart.name.span));
            found.push(diagnostic);
        }
    }
    found
}
