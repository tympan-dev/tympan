//! The parts of a timeline, as a message names them.

use super::*;

/// What a message calls a part of a timeline, and where its source states it.
pub(crate) fn timed(figure: &Figure, item: &ItemRef) -> Option<(String, String, Span)> {
    let timeline = figure.timeline()?;
    let chart = (&timeline.name.path, timeline.span);
    let found = match item {
        ItemRef::Chart(_, ChartPart::Item(n)) => {
            let one = timeline.items.get(*n)?;
            (format!("'{}'", one.id), &one.label.path, one.label.span)
        }
        ItemRef::Chart(_, ChartPart::ItemLabel(n)) => {
            let one = timeline.items.get(*n)?;
            let name = format!("the words of '{}'", one.id);
            (name, &one.label.path, one.label.span)
        }
        ItemRef::Chart(_, ChartPart::Lane(n)) => {
            let lane = &timeline.lanes.get(*n)?.name;
            (
                format!("the name of a lane, {}", quoted(&lane.value)),
                &lane.path,
                lane.span,
            )
        }
        ItemRef::Chart(_, ChartPart::Line(n)) => {
            let label = timeline.lines.get(*n)?.label.as_ref()?;
            let name = format!("the name of a line, {}", quoted(&label.value));
            (name, &label.path, label.span)
        }
        ItemRef::Chart(_, ChartPart::Band(n)) => {
            let label = timeline.bands.get(*n)?.label.as_ref()?;
            let name = format!("the name of a band, {}", quoted(&label.value));
            (name, &label.path, label.span)
        }
        ItemRef::Chart(..) => (
            format!("the label {}", figure.report_id(item)),
            chart.0,
            chart.1,
        ),
        ItemRef::Box(id) => (format!("chart '{id}'"), chart.0, chart.1),
        ItemRef::Figure(_)
        | ItemRef::BoxLabel(_)
        | ItemRef::BoxNote(_)
        | ItemRef::Row(..)
        | ItemRef::Edge(_)
        | ItemRef::EdgeLabel(_)
        | ItemRef::EndLabel(..)
        | ItemRef::EdgeMark(_)
        | ItemRef::Step(_)
        | ItemRef::Sequence
        | ItemRef::Key(..) => return None,
    };
    Some((found.0, found.1.clone(), found.2))
}
