//! What a chart breaks or should be warned of, beyond what the kernel judges.

use self::bars::on_bars;
use self::colors::alike;
use self::common::{SHOWN, group_name};
use self::data::{counted_twice, unix_like, unnamed};
use self::points::covered;
use self::room::left_out;
use self::rules::merged;
use self::series::hidden;
use crate::leaders;
use crate::place;
use crate::stroke;
use tympan_kernel::Scene;
use tympan_model::chart::Chart;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::Drawing;
use tympan_model::figure::Figure;
use tympan_model::id::{Drawn as Lines, ItemTable};

mod bars;
mod colors;
mod common;
mod data;
mod points;
mod room;
mod rules;
mod series;
mod strokes;

pub use colors::alike_to_the_eye;
pub use data::looks_like_unix_time;
pub use points::{crowded, crowded_in};
pub use strokes::{stroke_finding, stroke_finding_in_group};

/// What a chart's lines break: a G002 for one that leaves the chart's box, and a G013 for each
/// pair of a label and a group of lines closer than [`stroke::INK_GAP`]. Tested code, not the
/// proved kernel: a report says so in `tested_only`.
#[must_use]
pub fn findings(
    figure: &Figure,
    chart: &Chart,
    scene: &Scene,
    items: &ItemTable,
    drawing: &Drawing,
) -> Vec<Diagnostic> {
    let subject = |diagnostic: &mut Diagnostic, what| {
        diagnostic
            .subjects
            .push(figure.subject(what, &chart.name.path, chart.name.span));
    };
    let strokes = stroke::strokes(drawing);
    if strokes.len() > stroke::MAX_STROKES {
        let mut diagnostic = Diagnostic::new(
            Code::S016,
            format!(
                "The chart is {} straight pieces of line, past the {} that are checked.",
                strokes.len(),
                stroke::MAX_STROKES
            ),
        );
        subject(&mut diagnostic, None);
        return vec![diagnostic];
    }
    let mut found = Vec::new();
    found.extend(merged(figure, chart, drawing));
    found.extend(alike(figure, chart, drawing));
    found.extend(hidden(figure, chart, drawing));
    found.extend(unix_like(figure, chart));
    found.extend(covered(figure, chart, drawing));
    found.extend(leaders_crossing(figure, chart, drawing));
    found.extend(on_bars(figure, chart, scene, items, drawing));
    found.extend(left_out(figure, chart, scene, items));
    found.extend(counted_twice(figure, chart));
    found.extend(unnamed(figure, chart));
    found
}

/// G016: a line from a name to what it names that runs over another line.
fn leaders_crossing(figure: &Figure, chart: &Chart, drawing: &Drawing) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    for (group, over) in leaders::over(&drawing.ops, place::scatter::crossed(chart))
        .into_iter()
        .take(SHOWN)
    {
        let mut diagnostic = Diagnostic::new(
            Code::G016,
            format!(
                "The line from {} to its name runs over {}. {}",
                group_name(chart, group),
                group_name(chart, over),
                leader_remedy(chart, group),
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(None, &chart.name.path, chart.name.span));
        found.push(diagnostic);
    }
    found
}

/// What to do about the crossing leader of `group`.
fn leader_remedy(chart: &Chart, group: usize) -> &'static str {
    let named = chart
        .series
        .len()
        .saturating_add(chart.overlays.lines.len())
        .saturating_add(1);
    if group < named {
        return "Set `end_label = false` on it.";
    }
    match chart.drawn(group) {
        Lines::Band(_) => "Shorten its label, or give the chart a larger `size`.",
        Lines::Grid | Lines::Series(_) | Lines::Line(_) | Lines::Mark(_) => {
            "Mark fewer points, or give the chart a larger `size`."
        }
    }
}
