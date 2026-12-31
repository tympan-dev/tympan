//! The items of a chart an exception may name.

use tympan_model::id::{ChartPart, Drawn, FigurePart, ItemRef, Name};

/// What an `[[allow]]` of a chart figure may name: the figure's title, the chart, one of its
/// labels as a report names it, or one of its lines (`c.source`, `c.y` for the gridlines and axes,
/// `c.series[0]`, `c.line[0]`, `c.band[0]`, `c.mark[0]`).
pub(crate) fn named_in_a_chart(text: &str, chart: &Name) -> Option<ItemRef> {
    if text == "figure.title" {
        return Some(ItemRef::Figure(FigurePart::Title));
    }
    let rest = text.strip_prefix(chart.as_str())?;
    if rest.is_empty() {
        return Some(ItemRef::Box(chart.clone()));
    }
    let rest = rest.strip_prefix('.')?;
    let part = match rest {
        "subtitle" => ChartPart::Subtitle,
        "source" => ChartPart::Source,
        "y" => ChartPart::Drawn(Drawn::Grid),
        "x.title" => ChartPart::XTitle,
        "y.title" => ChartPart::YTitle,
        _ => {
            let (kind, rest) = rest.split_once('[')?;
            let (first, rest) = rest.split_once(']')?;
            let n = index(first)?;
            match (kind, rest) {
                ("x", "") => ChartPart::XTick(n),
                ("x", ".period") => ChartPart::XPeriod(n),
                ("x", ".total") => ChartPart::Total(n),
                ("y", "") => ChartPart::YTick(n),
                ("series", "") => ChartPart::Drawn(Drawn::Series(n)),
                ("series", ".label") => ChartPart::SeriesName(n),
                ("series", ".value") => ChartPart::SeriesValue(n),
                ("series", rest) => {
                    let row = rest.strip_prefix(".value[")?.strip_suffix(']')?;
                    ChartPart::Value(n, index(row)?)
                }
                ("line", "") => ChartPart::Drawn(Drawn::Line(n)),
                ("line", ".label") => ChartPart::Line(n),
                ("band", "") => ChartPart::Drawn(Drawn::Band(n)),
                ("band", ".label") => ChartPart::Band(n),
                ("mark", "") => ChartPart::Drawn(Drawn::Mark(n)),
                ("mark", ".label") => ChartPart::Mark(n),
                ("mark", ".note") => ChartPart::MarkNote(n),
                ("cell", "") => ChartPart::Cell(n),
                ("cell", ".value") => ChartPart::CellValue(n),
                ("key", ".swatch") => ChartPart::KeySwatch(n),
                ("key", ".label") => ChartPart::KeyLabel(n),
                _ => return None,
            }
        }
    };
    Some(ItemRef::Chart(chart.clone(), part))
}

/// An index as it is written: digits, no sign and no leading zero.
fn index(text: &str) -> Option<usize> {
    let n = text.parse::<usize>().ok()?;
    (n.to_string() == text).then_some(n)
}
