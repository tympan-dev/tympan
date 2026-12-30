//! What the findings share.

use tympan_model::chart::Chart;
use tympan_model::id::Drawn as Lines;

/// A scene unit; a data line is wider.
pub(super) const UNIT: i32 = 1024;

/// The most diagnostics of one code of one run.
pub(super) const SHOWN: usize = 10;

/// A group of lines as a source names it.
pub(super) fn group_name(chart: &Chart, group: usize) -> String {
    let id = &chart.name.value;
    match chart.drawn(group) {
        Lines::Grid => format!("the gridlines of {id}"),
        Lines::Series(n) => format!("{id}.series[{n}]"),
        Lines::Line(n) => format!("{id}.line[{n}]"),
        Lines::Mark(n) => format!("the point of {id}.mark[{n}]"),
        Lines::Band(n) => format!("{id}.band[{n}]"),
    }
}
