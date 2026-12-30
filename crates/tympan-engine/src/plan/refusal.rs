//! The figures that have no plan, and how that is said.

use super::*;

/// Why a figure as a whole has no plan.
pub(super) fn unplannable(figure: &Figure) -> Option<Diagnostic> {
    // A sequence is drawn, and a plan has no kind of step for it yet.
    if figure.sequence().is_some() {
        return Some(refusal("a sequence is"));
    }
    if !figure.decor.zones.is_empty()
        || !figure.decor.callouts.is_empty()
        || figure
            .edges
            .iter()
            .any(|e| e.routing.style.is_some() || e.routing.join.is_some())
        || figure.boxes.iter().any(|b| {
            b.inside.slots.is_some()
                || b.look.custom_shape.is_some()
                || b.is_key
                || b.inside.kind == tympan_model::figure::BoxContentKind::Ellipsis
        })
    {
        return Some(refusal(
            "an editorial figure with zones, callouts, curves, or slots is",
        ));
    }
    let chart = figure
        .charts()
        .standalone()
        .map(|c| (&c.name, c.span, "a chart"));
    let timeline = figure.timeline();
    let timeline = timeline.map(|t| (&t.name, t.span, "a timeline"));
    if let Some((name, span, kind)) = chart.or(timeline) {
        let mut diagnostic = Diagnostic::new(
            Code::X004,
            format!(
                "The figure passed its checks, but it has no drawing plan: '{}' is {kind}, \
                 which an app shows as a picture. Write that with tympan render.",
                name.value
            ),
        );
        let item = ItemRef::Box(name.value.clone());
        diagnostic
            .subjects
            .push(figure.subject(Some(&item), "chart", span));
        return Some(diagnostic);
    }
    None
}

/// X004 for something a plan has no step for.
pub(super) fn refusal(what: &str) -> Diagnostic {
    Diagnostic::new(
        Code::X004,
        format!(
            "The figure passed its checks, but it has no drawing plan: {what} of a kind a plan \
             has no step for yet. Write a picture of the figure with tympan render."
        ),
    )
}
