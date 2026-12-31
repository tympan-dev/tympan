//! Spans of the x axis: their tints and their names.

use crate::place::colors::{band_role, wash};
use crate::place::frame::{line_box, too_wide};
use crate::place::geometry::{U, bounds, up};
use crate::place::groups::band_group;
use crate::place::sheet::{At, Set, Sheet};
use tympan_model::chart::Chart;
use tympan_model::diag::Diagnostic;
use tympan_model::drawing::OpKind;
use tympan_model::figure::Figure;
use tympan_model::geom::Rect;
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::{Kit, Rgb8, TextStyle};

/// How much of its hue a span's tint takes, as a band's does.
/// The least room between two names in one row.
const APART: i32 = 12 * U;

/// The tint of each span, in the order the source gives them.
pub(super) fn tints(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
) -> Result<Vec<Rgb8>, Vec<Diagnostic>> {
    chart
        .overlays
        .spans
        .iter()
        .map(|span| {
            let color = band_role(figure, chart, kit, span.color.as_ref()).map_err(|d| vec![d])?;
            Ok(wash(kit, color.line))
        })
        .collect()
}

/// A name of spans, set, with the span it stands at: the widest of those that carry it.
pub(super) struct Name {
    pub(super) span: usize,
    pub(super) set: Set,
    pub(super) color: Rgb8,
}

/// The name of every label the spans carry, once.
pub(super) fn names(
    sheet: &Sheet<'_>,
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    style: &TextStyle,
) -> Result<Vec<Name>, Vec<Diagnostic>> {
    let one = |d: Diagnostic| vec![d];
    let wide = |n: usize| {
        chart.overlays.spans.get(n).map_or(0, |s| {
            let (from, to) = s.x.value;
            to.saturating_sub(from)
        })
    };
    let text = |n: usize| {
        let label = chart.overlays.spans.get(n).and_then(|s| s.label.as_ref());
        label.map(|l| l.value.as_str())
    };
    let mut all = Vec::new();
    for (n, span) in chart.overlays.spans.iter().enumerate() {
        let Some(label) = &span.label else { continue };
        let same =
            (0..chart.overlays.spans.len()).filter(|&m| text(m) == Some(label.value.as_str()));
        // The first of the widest: the others share its tint and need no name of their own.
        let widest = same.reduce(|a, b| if wide(b) > wide(a) { b } else { a });
        if widest != Some(n) {
            continue;
        }
        let color = band_role(figure, chart, kit, span.color.as_ref()).map_err(one)?;
        let set = sheet
            .set(&label.value, style, &label.path, label.span)
            .map_err(one)?;
        all.push(Name {
            span: n,
            set,
            color: color.text,
        });
    }
    Ok(all)
}

/// How high one row of names is: a line, or more where a name holds a tall formula.
pub(super) fn row_height(names: &[Name], style: &TextStyle) -> i32 {
    let boxes = names.iter().map(|name| line_box(&name.set, style));
    up(boxes.max().unwrap_or(style.line_height))
}

/// The left end and the row of each name, and how many rows they take.
type Rows = (Vec<(i32, usize)>, usize);

/// The names set in rows over the plot, each centred on its span and kept between `low` and
/// `high`.
pub(super) fn rows(
    figure: &Figure,
    chart: &Chart,
    names: &[Name],
    middle: impl Fn(usize) -> i32,
    (low, high): (i32, i32),
) -> Result<Rows, Vec<Diagnostic>> {
    let room = high.saturating_sub(low);
    let mut lefts = Vec::with_capacity(names.len());
    for name in names {
        let width = name.set.width();
        if width > room {
            let label = chart
                .overlays
                .spans
                .get(name.span)
                .and_then(|s| s.label.as_ref());
            let (path, span) = label.map_or((chart.name.path.as_str(), chart.span), |l| {
                (l.path.as_str(), l.span)
            });
            return Err(vec![too_wide(figure, (path, span), width, room, false)]);
        }
        let left = middle(name.span).saturating_sub(width >> 1);
        lefts.push(left.clamp(low, high.saturating_sub(width)));
    }
    let mut order: Vec<usize> = (0..names.len()).collect();
    order.sort_by_key(|&n| lefts.get(n).copied());
    // Where each row is free from.
    let mut free: Vec<i32> = Vec::new();
    let mut placed = vec![(0, 0); names.len()];
    for n in order {
        let (Some(&left), Some(name)) = (lefts.get(n), names.get(n)) else {
            continue;
        };
        let row = free.iter().position(|&f| f <= left).unwrap_or(free.len());
        let next = left.saturating_add(name.set.width()).saturating_add(APART);
        match free.get_mut(row) {
            Some(f) => *f = next,
            None => free.push(next),
        }
        if let Some(slot) = placed.get_mut(n) {
            *slot = (left, row);
        }
    }
    Ok((placed, free.len()))
}

/// Writes the names in their rows: the first row's top is at `top`, and `lift` is from the top
/// of a line box to its baseline.
pub(super) fn label(
    sheet: &mut Sheet<'_>,
    chart: &Chart,
    names: Vec<Name>,
    placed: &[(i32, usize)],
    top: i32,
    style: &TextStyle,
    lift: impl Fn(&Set) -> i32,
) {
    let line = row_height(&names, style);
    for (name, &(left, row)) in names.into_iter().zip(placed) {
        let row = i32::try_from(row).unwrap_or(0);
        let y = top
            .saturating_add(row.saturating_mul(line))
            .saturating_add(lift(&name.set));
        let at = chart.overlays.bands.len().saturating_add(name.span);
        let what = ItemRef::Chart(chart.name.value.clone(), ChartPart::Band(at));
        sheet.label(name.set, At::Left, left, y, name.color, Some(0), what);
    }
}

/// A rule where each span starts, in the colour of its tint, broken where a label stands. The
/// tints are the first filled shapes of the sheet, every span's in each plot in turn, and
/// `edges` is where each plot starts: a span that starts there has no rule.
pub(super) fn starts(
    sheet: &mut Sheet<'_>,
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    edges: &[i32],
) -> Result<(), Vec<Diagnostic>> {
    let spans = &chart.overlays.spans;
    if spans.is_empty() {
        return Ok(());
    }
    let tints: Vec<(usize, Rect)> = (sheet.ops.iter().enumerate())
        .filter_map(|(n, op)| match &op.kind {
            OpKind::Polygon { points, .. } => Some((n, bounds(points))),
            _ => None,
        })
        .take(spans.len().saturating_mul(edges.len()))
        .collect();
    let Some(&(last, _)) = tints.last() else {
        return Ok(());
    };
    let mut rules = Vec::new();
    for (n, &(_, tint)) in tints.iter().enumerate() {
        let at = n.checked_rem(spans.len()).unwrap_or(0);
        let plot = n.checked_div(spans.len()).unwrap_or(0);
        let (Some(span), Some(&edge)) = (spans.get(at), edges.get(plot)) else {
            continue;
        };
        let start = if chart.bars.horizontal {
            tint.y0
        } else {
            tint.x0
        };
        if start <= edge {
            continue;
        }
        let color = band_role(figure, chart, kit, span.color.as_ref()).map_err(|d| vec![d])?;
        let mut rule = if chart.bars.horizontal {
            sheet.broken((tint.x0, tint.x1), &[tint.y0], color.line, 2 * U)
        } else {
            sheet.upright((tint.y0, tint.y1), tint.x0, color.line)
        };
        let part = band_group(chart, chart.overlays.bands.len().saturating_add(at));
        for op in &mut rule {
            // Not a gridline: it keeps its colour over the tint.
            if let OpKind::Rule { group, .. } = &mut op.kind {
                *group = part;
            }
        }
        rules.append(&mut rule);
    }
    let after = last.saturating_add(1);
    sheet.ops.splice(after..after, rules);
    Ok(())
}
