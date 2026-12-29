//! Charts from data: scales, ticks, exact positions, label placement and the drawing of a chart
//! ([charts RFC]). The crate does no I/O and takes its measurements through the model's
//! `Measure`, as layout does.
//!
//! [`place`] builds the scene and the drawing; the kernel judges the scene as it does a
//! diagram's, and [`findings`] adds what it cannot yet see: a label on a line.
//!
//! [charts RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-charts.md#design-and-boundaries

mod apart;
mod leaders;
mod place;
pub mod scale;
pub mod stroke;

use std::collections::BTreeSet;
use tympan_kernel::{Finding, Role, Rule, Scene};
use tympan_model::chart::{Chart, Kind, Number, Series, XColumn};
use tympan_model::diag::{ChartSummary, Code, Diagnostic, SeriesSummary};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, Drawn as Lines, ItemRef, ItemTable};
use tympan_model::kit::Rgb8;
use tympan_model::placed::Placed;
use tympan_model::span::Span;

pub use apart::tenths as distance_to_the_eye;
pub use place::{
    MIN_STEP_APART, Widening, default_size, diverging_ramp, pick_text_color, place, place_timeline,
    sequential_ramp, timeline_findings, timeline_stroke_finding, tints, tones, widenings,
};

/// A scene unit; a data line is wider.
const UNIT: i32 = 1024;

/// The most diagnostics of one code of one run.
const SHOWN: usize = 10;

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
                if group
                    >= chart
                        .series
                        .len()
                        .saturating_add(chart.lines.len())
                        .saturating_add(1)
                {
                    match chart.drawn(group) {
                        Lines::Band(_) => "Shorten its label, or give the chart a larger `size`.",
                        Lines::Grid | Lines::Series(_) | Lines::Line(_) | Lines::Mark(_) => {
                            "Mark fewer points, or give the chart a larger `size`."
                        }
                    }
                } else {
                    "Set `end_label = false` on it."
                },
            ),
        );
        subject(&mut diagnostic, None);
        found.push(diagnostic);
    }
    found.extend(on_bars(figure, chart, scene, items, drawing));
    found.extend(left_out(figure, chart, scene, items));
    found.extend(counted_twice(figure, chart));
    found.extend(unnamed(figure, chart));
    found
}

/// W015: a bar chart or heat map that writes its values has some with no room, and did not write
/// them.
fn left_out(
    figure: &Figure,
    chart: &Chart,
    scene: &Scene,
    items: &ItemTable,
) -> Option<Diagnostic> {
    if chart.kind == Kind::Heatmap {
        let spec = chart.heatmap.as_ref()?;
        if !spec.values {
            return None;
        }
        let written: BTreeSet<&ItemRef> = (0..scene.items.len())
            .filter_map(|n| items.get(n))
            .collect();
        let part = |idx| ItemRef::Chart(chart.name.value.clone(), ChartPart::CellValue(idx));
        let mut missing: Vec<String> = place::cells::filled_cell_names(spec)
            .into_iter()
            .filter(|(idx, _)| !written.contains(&part(*idx)))
            .map(|(_, label)| label)
            .collect();
        let all = missing.len();
        if all == 0 {
            return None;
        }
        let rest = all.saturating_sub(SHOWN);
        missing.truncate(SHOWN);
        let more = if rest == 0 {
            String::new()
        } else {
            format!(" and {rest} more")
        };
        let mut diagnostic = Diagnostic::new(
            Code::W015,
            format!(
                "{all} cell value{} of {} {} no room and {} not written: {}{more}. Give the chart \
                 a larger `size`, or set `values = false`.",
                if all == 1 { "" } else { "s" },
                chart.name.value,
                if all == 1 { "has" } else { "have" },
                if all == 1 { "is" } else { "are" },
                missing.join(", "),
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(None, &chart.name.path, chart.name.span));
        return Some(diagnostic);
    }
    if chart.kind != Kind::Bar || !chart.bars.values {
        return None;
    }
    let written: BTreeSet<&ItemRef> = (0..scene.items.len())
        .filter_map(|n| items.get(n))
        .collect();
    let part = |part| ItemRef::Chart(chart.name.value.clone(), part);
    let XColumn::Names(categories) = &chart.x else {
        return None;
    };
    let category = |row: usize| categories.get(row).map_or("", String::as_str);
    let mut missing = Vec::new();
    for (series, row) in place::fills(chart) {
        // A zero in a stack has no segment to label, and the total says the sum.
        let zero = chart
            .series
            .get(series)
            .and_then(|s| s.values.get(row).copied().flatten())
            .is_some_and(|v| v.parts() == 0);
        if chart.bars.stack && zero {
            continue;
        }
        if !written.contains(&part(ChartPart::Value(series, row))) {
            let name = chart.series.get(series).map_or("", |s| &s.column.value);
            missing.push(format!("{name} of {}", category(row)));
        }
    }
    for row in place::totalled(chart) {
        if !written.contains(&part(ChartPart::Total(row))) {
            missing.push(format!("the total of {}", category(row)));
        }
    }
    let all = missing.len();
    if all == 0 {
        return None;
    }
    let rest = all.saturating_sub(SHOWN);
    missing.truncate(SHOWN);
    let more = if rest == 0 {
        String::new()
    } else {
        format!(" and {rest} more")
    };
    let mut diagnostic = Diagnostic::new(
        Code::W015,
        format!(
            "{all} value{} of {} {} no room and {} not written: {}{more}. The value axis is \
             drawn so that the bars can still be read. Give the chart a larger `size`, set \
             `horizontal = true`, or drop `values`.",
            if all == 1 { "" } else { "s" },
            chart.name.value,
            if all == 1 { "has" } else { "have" },
            if all == 1 { "is" } else { "are" },
            missing.join(", "),
        ),
    );
    diagnostic
        .subjects
        .push(figure.subject(None, &chart.name.path, chart.name.span));
    Some(diagnostic)
}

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
                ItemRef::Figure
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
        | Rule::UnusedAllow => return None,
    };
    let mut diagnostic = Diagnostic::new(code, message);
    diagnostic
        .subjects
        .push(figure.subject(what, &chart.name.path, chart.name.span));
    Some(diagnostic)
}

/// The fill of each bar, in drawing order, with its series and row.
fn bars<'a>(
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
        .zip(fills.skip(chart.bands.len().saturating_add(chart.spans.len())))
        .map(|(of, (rect, fill))| (of, rect, fill))
}

/// G013 for a label that touches a bar: it stands wholly outside every bar, or wholly inside
/// the one whose value it is.
fn on_bars(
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
            | ItemRef::Figure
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
                    scale::moment(&chart.x, *row),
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

/// W007: two reference lines, or a line and the edge of a band, with less than a unit of paper
/// between their ink, which read as one. A warning: the drawing is true to the data.
fn merged(figure: &Figure, chart: &Chart, drawing: &Drawing) -> Vec<Diagnostic> {
    // The height of each reference line with its half width, and of each edge of a band.
    let mut lines = Vec::new();
    let mut edges = Vec::new();
    let mut bands = 0_usize;
    let mut spans = 0_usize;
    // Panels draw each span once each.
    let plots = if chart.panels { chart.series.len() } else { 1 };
    let tints = chart.spans.len().saturating_mul(plots);
    for op in &drawing.ops {
        match &op.kind {
            OpKind::Rule {
                from,
                width,
                group,
                dash: Some(_),
                ..
            } => {
                let n = group.saturating_sub(chart.series.len().saturating_add(1));
                lines.push((from.y, *width >> 1, n));
            }
            // The spans are the first fills, then the bands; bars and keys follow.
            OpKind::Polygon { .. } if spans < tints => {
                spans = spans.saturating_add(1);
            }
            OpKind::Polygon { points, .. } if bands < chart.bands.len() => {
                edges.extend(points.first().map(|p| (p.y, bands)));
                edges.extend(points.get(2).map(|p| (p.y, bands)));
                bands = bands.saturating_add(1);
            }
            OpKind::Rule { .. }
            | OpKind::Line { .. }
            | OpKind::Dot { .. }
            | OpKind::Rect { .. }
            | OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Outline { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => {}
        }
    }
    // Panels repeat every line: the first panel's say how they lie to one another.
    if chart.panels {
        lines.sort_unstable_by_key(|&(y, _, n)| (n, y));
        lines.dedup_by_key(|&mut (_, _, n)| n);
    }
    lines.sort_unstable();
    let near = |a: i32, b: i32, ink: i32| {
        a.abs_diff(b) < ink.saturating_add(stroke::INK_GAP).unsigned_abs()
    };
    let level = |n: usize| {
        let y = chart.lines.get(n).map(|l| &l.y);
        y.map(|y| (y.path.clone(), y.span, y.value.written(y.value.places())))
    };
    let mut found = Vec::new();
    let mut warn = |one: (String, Span, String), two: (String, Span, String), what: &str| {
        let mut diagnostic = Diagnostic::new(
            Code::W007,
            format!(
                "{} ({}) and {what}{} ({}) are drawn too close to tell apart.",
                one.0, one.2, two.0, two.2
            ),
        );
        for (path, span, _) in [one, two] {
            diagnostic.subjects.push(figure.subject(None, &path, span));
        }
        found.push(diagnostic);
    };
    for pair in lines.windows(2) {
        if let [(y0, h0, a), (y1, h1, b)] = *pair
            && near(y0, y1, h0.saturating_add(h1))
            && let (Some(one), Some(two)) = (level(a.min(b)), level(a.max(b)))
        {
            warn(one, two, "");
        }
    }
    for &(y, half, n) in &lines {
        let close = edges.iter().find(|&&(edge, _)| near(y, edge, half));
        if let Some(&(_, band)) = close
            && let Some(one) = level(n)
            && let Some(b) = chart.bands.get(band)
        {
            let (low, high) = b.y.value;
            let range = format!(
                "{} to {}",
                low.written(low.places()),
                high.written(high.places())
            );
            warn(one, (b.y.path.clone(), b.y.span, range), "an edge of ");
        }
    }
    figure.keep_most(&mut found, SHOWN);
    found
}

/// The least distance, in tenths of an `OKLab` hundredth, between two colours an author gives two
/// series. The kit's own hues are at least 150 apart.
const APART: u32 = 100;

/// Whether two colours look nearly alike: nearer than W008 lets two series be.
#[must_use]
pub fn alike_to_the_eye(a: Rgb8, b: Rgb8) -> bool {
    apart::tenths(a, b) < APART
}

/// W008: two series (or waffle parts) whose colours the author stated, and which are the same
/// or look nearly so. The colours Tympan gives never warn.
fn alike(figure: &Figure, chart: &Chart, drawing: &Drawing) -> Vec<Diagnostic> {
    // Panels share a hue on purpose: each has its heading.
    if chart.panels || chart.kind == Kind::Heatmap {
        return Vec::new();
    }
    if chart.kind == Kind::Waffle {
        return alike_waffle(figure, chart, drawing);
    }
    let drawn = |n: usize| {
        drawing.ops.iter().find_map(|op| match &op.kind {
            OpKind::Line {
                width,
                color,
                group,
                ..
            } if *width > UNIT && *group == n.saturating_add(1) => Some(*color),
            // A layer of a stack is its fill alone.
            OpKind::Area { fill, group, .. }
                if chart.bars.stack && *group == n.saturating_add(1) =>
            {
                Some(*fill)
            }
            OpKind::Line { .. }
            | OpKind::Rule { .. }
            | OpKind::Dot { .. }
            | OpKind::Rect { .. }
            | OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Outline { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => None,
        })
    };
    let drawn = |n: usize| {
        if place::scatter::is(chart) {
            place::scatter::color_of(&drawing.ops, n.saturating_add(1))
        } else {
            drawn(n)
        }
    };
    let filled: Vec<_> = bars(chart, drawing).collect();
    let stated: Vec<_> = chart
        .series
        .iter()
        .enumerate()
        .filter_map(|(n, s)| {
            let color = drawn(n).or_else(|| {
                let bar = filled.iter().find(|(of, _, _)| of.0 == n);
                bar.map(|b| b.2)
            });
            Some((n, s.color.as_ref()?, color?))
        })
        .collect();
    let mut found = Vec::new();
    for (at, (n, second, color)) in stated.iter().enumerate() {
        let near = stated.iter().take(at).find_map(|(m, first, other)| {
            // The layers of a stack are named in place: only two that touch are confused.
            if place::stack::is(chart) && n.abs_diff(*m) > 1 {
                return None;
            }
            let distance = apart::tenths(*color, *other);
            (distance < APART).then_some((first, distance))
        });
        let Some((first, distance)) = near else {
            continue;
        };
        let how = if distance == 0 {
            "are the same colour".to_owned()
        } else {
            format!(
                "look nearly alike ({}.{} apart, under {})",
                distance.div_euclid(10),
                distance.rem_euclid(10),
                APART.div_euclid(10)
            )
        };
        let mut diagnostic = Diagnostic::new(
            Code::W008,
            format!(
                "{} ({}) and {} ({}) {how}. Give one another colour, or remove `color` and \
                 Tympan picks colours that differ.",
                first.path, first.value, second.path, second.value
            ),
        );
        for color in [first, second] {
            diagnostic
                .subjects
                .push(figure.subject(None, &color.path, color.span));
        }
        found.push(diagnostic);
    }
    figure.keep_most(&mut found, SHOWN);
    found
}

/// W008 for waffle parts whose colours the author stated.
fn alike_waffle(figure: &Figure, chart: &Chart, drawing: &Drawing) -> Vec<Diagnostic> {
    let Some(spec) = &chart.waffle else {
        return Vec::new();
    };
    let swatch_fills: Vec<Rgb8> = drawing
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Rect {
                fill: Some(color),
                stroke: None,
                ..
            } => Some(*color),
            OpKind::Rect { .. }
            | OpKind::Line { .. }
            | OpKind::Rule { .. }
            | OpKind::Dot { .. }
            | OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Outline { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => None,
        })
        .collect();
    // Swatch rects follow the filled cells, one per part.
    let total_filled: usize = spec
        .parts
        .iter()
        .fold(0_usize, |acc, p| acc.saturating_add(p.count.value));
    let stated: Vec<_> = spec
        .parts
        .iter()
        .enumerate()
        .filter_map(|(n, p)| {
            let color = swatch_fills.get(total_filled.saturating_add(n)).copied()?;
            Some((p.color.as_ref()?, color))
        })
        .collect();
    let mut found = Vec::new();
    for (at, (second, color)) in stated.iter().enumerate() {
        let near = stated.iter().take(at).find_map(|(first, other)| {
            let distance = apart::tenths(*color, *other);
            (distance < APART).then_some((first, distance))
        });
        let Some((first, distance)) = near else {
            continue;
        };
        let how = if distance == 0 {
            "are the same colour".to_owned()
        } else {
            format!(
                "look nearly alike ({}.{} apart, under {})",
                distance.div_euclid(10),
                distance.rem_euclid(10),
                APART.div_euclid(10)
            )
        };
        let mut diagnostic = Diagnostic::new(
            Code::W008,
            format!(
                "{} ({}) and {} ({}) {how}. Give one another colour, or remove `color` and \
                 Tympan picks colours that differ.",
                first.path, first.value, second.path, second.value
            ),
        );
        for color in [first, second] {
            diagnostic
                .subjects
                .push(figure.subject(None, &color.path, color.span));
        }
        found.push(diagnostic);
    }
    figure.keep_most(&mut found, SHOWN);
    found
}

/// One step of a series as drawn: the two rows it joins, its ends and the width of its line.
struct Drawn {
    rows: (usize, usize),
    a: Point,
    b: Point,
    width: i32,
}

/// The steps of series `n`, by their rows, rising. The drawing has a line for each unbroken run
/// of two values or more, in order.
fn steps(chart: &Chart, drawing: &Drawing, n: usize) -> Vec<Drawn> {
    let Some(series) = chart.series.get(n) else {
        return Vec::new();
    };
    let rows: Vec<usize> = series
        .values
        .iter()
        .enumerate()
        .filter_map(|(row, v)| v.map(|_| row))
        .collect();
    let runs = rows.chunk_by(|a, b| a.checked_add(1) == Some(*b));
    let lines = drawing.ops.iter().filter_map(|op| match &op.kind {
        OpKind::Line {
            points,
            width,
            group,
            ..
        } if *width > UNIT && *group == n.saturating_add(1) => Some((points, *width)),
        OpKind::Line { .. }
        | OpKind::Rule { .. }
        | OpKind::Dot { .. }
        | OpKind::Rect { .. }
        | OpKind::Route { .. }
        | OpKind::Head { .. }
        | OpKind::Polygon { .. }
        | OpKind::Area { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Outline { .. }
        | OpKind::Curve { .. }
        | OpKind::Symbol { .. } => None,
    });
    let mut all = Vec::new();
    for (run, (points, width)) in runs.filter(|r| r.len() > 1).zip(lines) {
        for (rows, ends) in run.windows(2).zip(points.windows(2)) {
            if let ([from, to], [a, b]) = (rows, ends) {
                all.push(Drawn {
                    rows: (*from, *to),
                    a: *a,
                    b: *b,
                    width,
                });
            }
        }
    }
    all
}

/// W010: a series that lies under later ones along more than half of its length, where a
/// reader cannot see it. Series that agree for a stretch and then part are ordinary.
fn hidden(figure: &Figure, chart: &Chart, drawing: &Drawing) -> Vec<Diagnostic> {
    let drawn: Vec<_> = (0..chart.series.len())
        .map(|n| steps(chart, drawing, n))
        .collect();
    let mut found = Vec::new();
    for (n, own) in drawn.iter().enumerate() {
        let (mut length, mut under) = (0_u64, 0_u64);
        let mut covering = Vec::new();
        let mut span: Option<(usize, usize)> = None;
        for &Drawn { rows, a, b, width } in own {
            let long = u64::from(a.x.abs_diff(b.x));
            length = length.saturating_add(long);
            // Nearer than half a width, at both ends: more than half of its ink is covered.
            let near = |p: Point, q: Point| p.y.abs_diff(q.y) <= (width >> 1).unsigned_abs();
            let over = drawn
                .iter()
                .enumerate()
                .skip(n.saturating_add(1))
                // A series has one step at most for a pair of rows: it is looked up, since every
                // step of every later series is too much to read for each ([#241]).
                //
                // [#241]: https://github.com/tympan-dev/tympan/issues/241
                .find(|(_, later)| {
                    later
                        .binary_search_by_key(&rows, |s| s.rows)
                        .ok()
                        .and_then(|i| later.get(i))
                        .is_some_and(|s| near(a, s.a) && near(b, s.b))
                });
            let Some((m, _)) = over else { continue };
            under = under.saturating_add(long);
            if !covering.contains(&m) {
                covering.push(m);
            }
            span = Some((span.map_or(rows.0, |s| s.0), rows.1));
        }
        let Some((from, to)) = span else { continue };
        if under.saturating_mul(2) <= length {
            continue;
        }
        let Some(series) = chart.series.get(n) else {
            continue;
        };
        covering.sort_unstable();
        let above: Vec<String> = covering
            .iter()
            .map(|m| format!("{}.series[{m}]", chart.name.value))
            .collect();
        let percent = under.saturating_mul(100).checked_div(length).unwrap_or(100);
        let mut diagnostic = Diagnostic::new(
            Code::W010,
            format!(
                "{}.series[{n}] lies under {} along {percent}% of its length, between {} and {}: \
                 it cannot be seen there. Chart them apart, or draw one of them only where \
                 they differ.",
                chart.name.value,
                above.join(" and "),
                scale::moment(&chart.x, from),
                scale::moment(&chart.x, to),
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(None, &series.column.path, series.column.span));
        found.push(diagnostic);
    }
    figure.keep_most(&mut found, SHOWN);
    found
}

/// W009: neighbouring points of a series in one column of device pixels, the chart drawn
/// `pixels` wide. All are drawn, but not all can be seen.
#[must_use]
pub fn crowded(
    figure: &Figure,
    chart: &Chart,
    drawing: &Drawing,
    pixels: u32,
) -> Option<Diagnostic> {
    crowded_in(figure, chart, drawing, drawing.width, pixels)
}

/// Like [`crowded`], when `chart` is embedded in a wider canvas of `canvas_width` sub-units
/// exported `pixels` wide.
#[must_use]
pub fn crowded_in(
    figure: &Figure,
    chart: &Chart,
    drawing: &Drawing,
    canvas_width: i32,
    pixels: u32,
) -> Option<Diagnostic> {
    // Points hide one another whatever the width: `covered` judges them.
    if place::scatter::is(chart) {
        return None;
    }
    let canvas = u64::try_from(canvas_width).ok().filter(|&w| w > 0)?;
    let column = |x: i32| {
        u64::try_from(x)
            .unwrap_or(0)
            .saturating_mul(u64::from(pixels))
            .checked_div(canvas)
            .unwrap_or(0)
    };
    let (mut shared, mut pairs, mut least) = (0_usize, 0_usize, u64::MAX);
    for op in &drawing.ops {
        let (points, group) = match &op.kind {
            OpKind::Line {
                points,
                width,
                group,
                ..
            } if *width > UNIT => (points, group),
            // A layer of a stack is its fill alone.
            OpKind::Area { upper, group, .. } if place::stack::is(chart) => (upper, group),
            OpKind::Line { .. }
            | OpKind::Area { .. }
            | OpKind::Rule { .. }
            | OpKind::Dot { .. }
            | OpKind::Rect { .. }
            | OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Outline { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => continue,
        };
        if !(1..=chart.series.len()).contains(group) {
            continue;
        }
        for pair in points.windows(2) {
            if let [a, b] = pair {
                pairs = pairs.saturating_add(1);
                if column(a.x) == column(b.x) {
                    shared = shared.saturating_add(1);
                }
                let step = u64::from(a.x.abs_diff(b.x));
                if step > 0 {
                    least = least.min(step);
                }
            }
        }
    }
    if shared == 0 {
        return None;
    }
    let enough = canvas.div_ceil(least.max(1));
    let mut diagnostic = Diagnostic::new(
        Code::W009,
        format!(
            "{shared} of {pairs} steps between neighbouring points fall within one column of \
             pixels at {pixels} pixels wide: every point is drawn, but not every one can be \
             seen. Export {enough} pixels wide or more, or give the data at coarser steps."
        ),
    );
    diagnostic
        .subjects
        .push(figure.subject(None, &chart.name.path, chart.name.span));
    Some(diagnostic)
}

/// W009 for a scatter chart: points that others hide.
fn covered(figure: &Figure, chart: &Chart, drawing: &Drawing) -> Option<Diagnostic> {
    if !place::scatter::is(chart) {
        return None;
    }
    let points = place::scatter::drawn(chart, &drawing.ops);
    let hidden = place::scatter::hidden(&points);
    if hidden == 0 {
        return None;
    }
    let mut diagnostic = Diagnostic::new(
        Code::W009,
        format!(
            "{hidden} of {} points {} under others, with less than a quarter of {} to be seen: \
             every point is drawn, but not every one can be seen. Give the chart a larger \
             `size`, or a log scale where the data crowds at one end.",
            points.len(),
            if hidden == 1 { "lies" } else { "lie" },
            if hidden == 1 { "it" } else { "each" },
        ),
    );
    diagnostic
        .subjects
        .push(figure.subject(None, &chart.name.path, chart.name.span));
    Some(diagnostic)
}

/// The key that would read a column of numbers as Unix time, `"unix"` or `"unix-ms"`, when it
/// looks like one: whole numbers, rising, within 2001 to 2100. An x with a unit is a number.
#[must_use]
pub fn looks_like_unix_time(chart: &Chart) -> Option<&'static str> {
    let XColumn::Numbers(all) = &chart.x else {
        return None;
    };
    if matches!(chart.kind, Kind::Bar | Kind::Heatmap | Kind::Waffle)
        || chart.x_unit.is_some()
        || all.len() < 2
    {
        return None;
    }
    let (first, last) = (all.iter().min()?.parts(), all.iter().max()?.parts());
    let one = Number::ONE.parts();
    if all.iter().any(|n| n.parts().rem_euclid(one) != 0) {
        return None;
    }
    // 2001-01-01 and 2101-01-01, in seconds from 1970.
    let within = |per: i128| {
        let from = one.saturating_mul(per).saturating_mul(978_307_200);
        let to = one.saturating_mul(per).saturating_mul(4_133_980_800);
        first >= from && last < to
    };
    if within(1) {
        Some("unix")
    } else {
        within(1000).then_some("unix-ms")
    }
}

/// W016: numbers along x that look like Unix time are never drawn as times without a word.
fn unix_like(figure: &Figure, chart: &Chart) -> Option<Diagnostic> {
    let kind = looks_like_unix_time(chart)?;
    let mut diagnostic = Diagnostic::new(
        Code::W016,
        format!(
            "The x of {} looks like Unix time and is drawn as plain numbers. If it is a time, \
             give x the key time = \"{kind}\", and it is drawn as UTC.",
            chart.name.value
        ),
    );
    let column = &chart.x_column;
    diagnostic
        .subjects
        .push(figure.subject(None, &column.path, column.span));
    Some(diagnostic)
}

/// A group of lines as a source names it.
fn group_name(chart: &Chart, group: usize) -> String {
    let id = &chart.name.value;
    match chart.drawn(group) {
        Lines::Grid => format!("the gridlines of {id}"),
        Lines::Series(n) => format!("{id}.series[{n}]"),
        Lines::Line(n) => format!("{id}.line[{n}]"),
        Lines::Mark(n) => format!("the point of {id}.mark[{n}]"),
        Lines::Band(n) => format!("{id}.band[{n}]"),
    }
}

/// W019: a series of a stack that is, exactly and in every row, the sum of all the others.
fn counted_twice(figure: &Figure, chart: &Chart) -> Option<Diagnostic> {
    if !chart.bars.stack
        || matches!(chart.kind, Kind::Line | Kind::Heatmap | Kind::Waffle)
        || chart.series.len() < 3
    {
        return None;
    }
    let value = |s: &Series, row: usize| s.values.get(row).copied().flatten().map(Number::parts);
    let rows: Option<Vec<i128>> = (0..chart.x.len())
        .map(|row| {
            let mut parts = chart.series.iter().map(|s| value(s, row));
            parts.try_fold(0_i128, |sum, v| sum.checked_add(v?))
        })
        .collect();
    let sums = rows?;
    let is_total = |series: &Series| {
        let mut rows = sums.iter().enumerate();
        rows.all(|(row, sum)| value(series, row).and_then(|v| v.checked_mul(2)) == Some(*sum))
    };
    let (n, total) = chart.series.iter().enumerate().find(|(_, s)| is_total(s))?;
    // Beside one other that is ever more than nothing it is that one's equal, not a total.
    let others = chart
        .series
        .iter()
        .enumerate()
        .filter(|(m, s)| *m != n && s.values.iter().flatten().any(|v| v.parts() != 0));
    if others.count() < 2 {
        return None;
    }
    let mut diagnostic = Diagnostic::new(
        Code::W019,
        format!(
            "{}.series[{n}], column `{}`, is in every row the sum of the other series, so the \
             stack counts everything twice. Take it out: the top of the stack is the total.",
            chart.name.value, total.column.value
        ),
    );
    diagnostic
        .subjects
        .push(figure.subject(None, &total.column.path, total.column.span));
    Some(diagnostic)
}

/// W020: the ranges inside another or round one that have no name, so that nobody can tell what
/// each step of the tint stands for.
fn unnamed(figure: &Figure, chart: &Chart) -> Vec<Diagnostic> {
    let holds = |n: usize| chart.ranges.iter().any(|r| r.inside == Some(n));
    let ranges = chart.ranges.iter().enumerate();
    ranges
        .filter(|(n, r)| r.label.is_none() && (r.inside.is_some() || holds(*n)))
        .map(|(_, range)| {
            let mut diagnostic = Diagnostic::new(
                Code::W020,
                format!(
                    "{}: the range `{}` to `{}` is one of several inside one another and has no \
                     `label`, so nobody can tell what its tint stands for. Give it one.",
                    range.low.path, range.low.value, range.high.value
                ),
            );
            diagnostic
                .subjects
                .push(figure.subject(None, &range.low.path, range.low.span));
            diagnostic
        })
        .collect()
}

/// The columns of a stack of areas whose names are not in their layers but at the right.
fn named_at_right(chart: &Chart, placed: &Placed) -> Vec<String> {
    if !place::stack::is(chart) {
        return Vec::new();
    }
    let ends = placed.drawing().ops.iter().filter_map(|op| match &op.kind {
        OpKind::Area { upper, .. } => upper.last().map(|p| p.x),
        OpKind::Line { .. }
        | OpKind::Rule { .. }
        | OpKind::Dot { .. }
        | OpKind::Rect { .. }
        | OpKind::Route { .. }
        | OpKind::Head { .. }
        | OpKind::Polygon { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Outline { .. }
        | OpKind::Curve { .. }
        | OpKind::Symbol { .. } => None,
    });
    let Some(end) = ends.max() else {
        return Vec::new();
    };
    let items = placed.scene().items.iter().enumerate();
    items
        .filter(|(_, item)| item.rect.x0 > end)
        .filter_map(|(n, _)| {
            let ItemRef::Chart(_, ChartPart::SeriesName(n)) = placed.items().get(n)? else {
                return None;
            };
            chart.series.get(*n)
        })
        .map(|s| s.column.value.clone())
        .collect()
}

/// What a report says a chart holds.
#[must_use]
pub fn summary(chart: &Chart, placed: &Placed) -> ChartSummary {
    let cells = place::cells::cell_summary(chart);
    let (domain, steps, rows, tested_only) = match chart.kind {
        Kind::Heatmap => {
            let (domain, steps, rows, has_values) = match &chart.heatmap {
                Some(spec) => {
                    let scale = place::cells::HeatmapScale::of(spec);
                    (
                        Some(scale.domain_strings()),
                        scale.step_strings(),
                        spec.data_rows,
                        spec.values,
                    )
                }
                None => (None, Vec::new(), 0, false),
            };
            let tested = has_values.then_some(Code::W015).into_iter().collect();
            (domain, steps, rows, tested)
        }
        Kind::Waffle => {
            let rows = chart.waffle.as_ref().map_or(0, |w| w.parts.len());
            (None, Vec::new(), rows, vec![Code::W008])
        }
        Kind::Line | Kind::Bar | Kind::Area | Kind::Scatter => {
            let tested = [
                Code::G013,
                Code::G016,
                Code::W007,
                Code::W008,
                Code::W009,
                Code::W010,
            ]
            .into_iter()
            .chain((chart.kind == Kind::Bar).then_some(Code::W015))
            .chain((chart.kind != Kind::Bar).then_some(Code::W016))
            .chain((chart.bars.stack && chart.kind != Kind::Line).then_some(Code::W019))
            .chain(
                chart
                    .ranges
                    .iter()
                    .any(|r| r.inside.is_some())
                    .then_some(Code::W020),
            )
            .collect();
            (None, Vec::new(), chart.x.len(), tested)
        }
    };
    ChartSummary {
        id: chart.name.value.to_string(),
        kind: match chart.kind {
            Kind::Line => "line",
            Kind::Bar => "bar",
            Kind::Area => "area",
            Kind::Scatter => "scatter",
            Kind::Heatmap => "heatmap",
            Kind::Waffle => "waffle",
        }
        .to_owned(),
        rows,
        series: chart
            .series
            .iter()
            .map(|s| SeriesSummary {
                column: s.column.value.clone(),
                drawn: s.values.iter().flatten().count(),
                missing: s.values.iter().filter(|v| v.is_none()).count(),
                missing_at_end: s.values.iter().rev().take_while(|v| v.is_none()).count(),
            })
            .collect(),
        named_at_right: named_at_right(chart, placed),
        cells,
        domain,
        steps,
        tested_only,
    }
}
