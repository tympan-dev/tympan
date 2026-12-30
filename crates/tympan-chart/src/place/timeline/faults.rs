//! Why a timeline cannot be placed.

use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::timeline::Timeline;

use super::words::units;

/// G004: an item whose words find no place.
pub(super) fn no_place(figure: &Figure, timeline: &Timeline, n: usize, short: i32) -> Diagnostic {
    let item = timeline.items.get(n);
    let id = item.map_or("", |i| i.id.as_str());
    let message = format!(
        "The words of '{id}' find no place: they are {} units wider than the room right or left \
         of it. Make the chart wider with `size`, or break the label with `\\n`.",
        units(short)
    );
    let mut diagnostic = Diagnostic::new(Code::G004, message);
    if let Some(item) = item {
        let what = ItemRef::Chart(timeline.name.value.clone(), ChartPart::ItemLabel(n));
        diagnostic
            .subjects
            .push(figure.subject(Some(&what), &item.label.path, item.label.span));
    }
    diagnostic
}

/// G004: names so long, or a chart so narrow, that no plot is left.
pub(super) fn no_room(figure: &Figure, timeline: &Timeline) -> Diagnostic {
    let message = "The names of the lanes leave no room for the time axis. Make the chart wider \
                   with `size`, or break a name with `\\n`."
        .to_owned();
    let mut diagnostic = Diagnostic::new(Code::G004, message);
    let what = ItemRef::Box(timeline.name.value.clone());
    diagnostic
        .subjects
        .push(figure.subject(Some(&what), &timeline.name.path, timeline.span));
    diagnostic
}
