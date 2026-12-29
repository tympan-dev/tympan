//! W002 and W026: text and lines with too little perceptual contrast against what is painted
//! behind them, by APCA-W3 `|L^c|` in exact integers and lookup tables ([diagnostics RFC,
//! "Diagnostic codes"]; [the look RFC]). The built-in kit's pairs are tested to pass; this is
//! for a kit that does not, and for a pairing no test lists.
//!
//! [diagnostics RFC, "Diagnostic codes"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#diagnostic-codes
//! [the look RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-look.md

use std::collections::BTreeSet;
pub(crate) use tympan_model::contrast::{
    APCA_BODY, APCA_NON_TEXT, apca_lc, apca_threshold, ratio, solid_ink,
};

use tympan_model::diag::{Code, Contrast, Diagnostic, Nearest, Ratio};
use tympan_model::drawing::{Op, OpKind, area_outline};
use tympan_model::figure::Figure;
use tympan_model::geom::Point;
use tympan_model::id::{ChartPart, Drawn, ItemRef, KeyPart, Name};
use tympan_model::kit::{Kit, Rgb8};
use tympan_model::placed::Placed;
use tympan_model::span::Span;
use tympan_model::text::Line;

/// The role that draws gridlines and faint structural rims: its line is meant to be faint.
pub(crate) const GRIDLINES: &str = "panel";

/// The most W002 or W026 diagnostics of one theme.
const SHOWN: usize = 6;

/// Formats an APCA `|L^c|` value (in tenths) as a plain decimal: `600` -> `"60"`, `754` -> `"75.4"`.
pub(crate) fn format_lc(tenths: u32) -> String {
    let whole = tenths.saturating_div(10);
    let part = tenths.checked_rem(10).unwrap_or_default();
    if part == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{part}")
    }
}

/// Unsigned APCA perceptual contrast `|L^c|` in tenths.
pub(crate) fn lc(fg: Rgb8, bg: Rgb8) -> u32 {
    apca_lc(fg, bg).unsigned_abs()
}

/// Whether a point is inside a closed outline: a level ray from it crosses the outline an odd
/// number of times.
fn inside(outline: &[Point], (x, y): (i32, i32)) -> bool {
    let (x, y) = (i64::from(x), i64::from(y));
    let next = outline.iter().cycle().skip(1);
    let crossings = outline.iter().zip(next).filter(|(a, b)| {
        let (ax, ay) = (i64::from(a.x), i64::from(a.y));
        let (bx, by) = (i64::from(b.x), i64::from(b.y));
        if (ay > y) == (by > y) {
            return false;
        }
        // Which side of the segment the point is on, the segment taken upwards.
        let along = (bx.saturating_sub(ax)).saturating_mul(y.saturating_sub(ay));
        let across = (x.saturating_sub(ax)).saturating_mul(by.saturating_sub(ay));
        (across < along) == (by > ay)
    });
    crossings.count() & 1 == 1
}

/// What is painted behind a point before the op at `at`, optionally skipping ops belonging to
/// `skip_item` (so a double-painted border such as a table's sees the outside ground).
fn behind_excluding(
    ops: &[Op],
    at: usize,
    skip_item: Option<usize>,
    (x, y): (i32, i32),
    paper: Rgb8,
) -> Rgb8 {
    let holds = |r: &tympan_kernel::Rect| r.x0 <= x && x <= r.x1 && r.y0 <= y && y <= r.y1;
    let painted = ops.iter().take(at).rev().find_map(|op| {
        if skip_item == Some(op.item) {
            return None;
        }
        // A chart's bars and bands are four corners of a rectangle.
        if let OpKind::Polygon { points, fill } = &op.kind
            && let [a, _, c, _] = points.as_slice()
        {
            let rect = tympan_kernel::Rect {
                x0: a.x.min(c.x),
                y0: a.y.min(c.y),
                x1: a.x.max(c.x),
                y1: a.y.max(c.y),
            };
            return holds(&rect).then_some(*fill);
        }
        if let OpKind::Area {
            upper, lower, fill, ..
        } = &op.kind
        {
            return inside(&area_outline(upper, lower), (x, y)).then_some(*fill);
        }
        let (rect, fill) = match &op.kind {
            OpKind::Rect { rect, fill, .. } => (rect, *fill),
            OpKind::Outline { rect, fill, .. } => (rect, Some(*fill)),
            OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Rule { .. }
            | OpKind::Line { .. }
            | OpKind::Dot { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => return None,
        };
        fill.filter(|_| holds(rect))
    });
    painted.unwrap_or(paper)
}

/// What is painted behind a point before the op at `at`.
fn behind(ops: &[Op], at: usize, point: (i32, i32), paper: Rgb8) -> Rgb8 {
    behind_excluding(ops, at, None, point, paper)
}

pub(crate) fn hex(c: Rgb8) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// The span of what declares an item's text or line.
fn declared(figure: &Figure, item: &ItemRef) -> Span {
    let span = match item {
        ItemRef::Box(name) | ItemRef::BoxLabel(name) | ItemRef::BoxNote(name) => {
            figure.box_named(name).map(|b| b.label.span)
        }
        ItemRef::Row(name, row, part) => figure
            .box_named(name)
            .and_then(|b| b.table.as_ref()?.word(row, *part))
            .map(|(_, at)| at.span),
        ItemRef::Edge(n)
        | ItemRef::EdgeLabel(n)
        | ItemRef::EdgeMark(n)
        | ItemRef::EndLabel(n, _) => figure
            .edges
            .get(*n)
            .map(|e| e.span)
            .or_else(|| figure.timeline().map(|t| t.name.span)),
        ItemRef::Step(n) => figure
            .sequence()
            .and_then(|s| s.steps.get(*n))
            .map(|step| step.span),
        ItemRef::Key(n, _) => figure.key.get(*n).map(|k| k.label.span),
        ItemRef::Chart(name, part) => match part {
            ChartPart::Drawn(Drawn::Series(n)) => figure.chart_named(name).and_then(|c| {
                c.series
                    .get(*n)
                    .map(|s| s.column.span)
                    .or(Some(c.name.span))
            }),
            ChartPart::Drawn(Drawn::Line(n)) => figure
                .chart_named(name)
                .and_then(|c| c.lines.get(*n).map(|l| l.y.span).or(Some(c.name.span)))
                .or_else(|| {
                    figure.timeline().and_then(|t| {
                        t.lines
                            .get(*n)
                            .map(|l| l.x.written.span)
                            .or(Some(t.name.span))
                    })
                }),
            ChartPart::Item(n) => figure
                .timeline()
                .and_then(|t| t.items.get(*n).map(|i| i.span).or(Some(t.name.span))),
            ChartPart::Subtitle
            | ChartPart::YTitle
            | ChartPart::XTitle
            | ChartPart::XTick(_)
            | ChartPart::XPeriod(_)
            | ChartPart::YTick(_)
            | ChartPart::PanelXTick(_, _)
            | ChartPart::PanelXPeriod(_, _)
            | ChartPart::PanelYTick(_, _)
            | ChartPart::SeriesName(_)
            | ChartPart::SeriesValue(_)
            | ChartPart::Line(_)
            | ChartPart::Band(_)
            | ChartPart::Mark(_)
            | ChartPart::MarkNote(_)
            | ChartPart::Value(_, _)
            | ChartPart::Total(_)
            | ChartPart::ItemLabel(_)
            | ChartPart::Lane(_)
            | ChartPart::Cell(_)
            | ChartPart::CellValue(_)
            | ChartPart::KeySwatch(_)
            | ChartPart::KeyLabel(_)
            | ChartPart::Drawn(Drawn::Grid | Drawn::Mark(_) | Drawn::Band(_)) => figure
                .chart_named(name)
                .map(|c| c.name.span)
                .or_else(|| figure.timeline().map(|t| t.name.span)),
        },
        ItemRef::Figure | ItemRef::Sequence => None,
    };
    span.unwrap_or_else(|| Span::new(0, 0))
}

/// The APCA threshold for a shaped line: judged at its word em size (`line.em`, so math
/// subscripts and fractions read with their base) and the lightest weight among its base-size runs.
fn text_threshold(line: &Line) -> u32 {
    let size = if line.em > 0 {
        line.em
    } else {
        line.runs().map(|run| run.size).min().unwrap_or(0)
    };
    let weight = line
        .runs()
        .filter(|run| run.size >= size)
        .map(|run| run.instance.weight)
        .min()
        .or_else(|| line.runs().map(|run| run.instance.weight).min())
        .unwrap_or(400);
    apca_threshold(size, weight)
}

/// One text or line of a figure as it is judged.
struct Judged {
    /// The item it stands for.
    item: ItemRef,
    color: Rgb8,
    under: Rgb8,
    /// Measured APCA `|L^c|` in tenths.
    have: u32,
    /// Required APCA `|L^c|` in tenths.
    least: u32,
}

/// Every text of the figure as placed, against what is painted behind it: what W002 and the
/// report's `contrast` both go by.
fn texts<'a>(placed: &'a Placed) -> impl Iterator<Item = Judged> + 'a {
    let drawing = placed.drawing();
    drawing.ops.iter().enumerate().filter_map(|(at, op)| {
        if op.parts {
            return None;
        }
        let OpKind::Glyphs { line, color, .. } = &op.kind else {
            return None;
        };
        let item = placed.items().get(op.item)?.clone();
        let ink = placed.scene().items.get(op.item)?.rect;
        let centre = (i32::midpoint(ink.x0, ink.x1), i32::midpoint(ink.y0, ink.y1));
        let under = behind(&drawing.ops, at, centre, drawing.background);
        Some(Judged {
            item,
            color: *color,
            under,
            have: lc(*color, under),
            least: text_threshold(line),
        })
    })
}

/// Whether `name` is a box whose border uses the kit's `panel` role (an uncoloured container,
/// an embedded chart card, or a box styled/coloured as `panel`), which is deliberately faint.
fn is_panel_box(figure: &Figure, kit: &Kit, name: &Name) -> bool {
    let panel = kit
        .colors
        .iter()
        .find(|(n, _)| n.as_str() == GRIDLINES)
        .map(|(_, role)| *role);
    let Some(b) = figure.box_named(name) else {
        return false;
    };
    if b.is_chart {
        return true;
    }
    if let Some(color) = &b.color {
        return color.value.as_str() == GRIDLINES;
    }
    let style_color = if let Some(style) = &b.style {
        kit.box_style(style.value.as_str()).and_then(|s| s.color)
    } else if b.container.is_some() {
        kit.container.color
    } else {
        kit.plain.color
    };
    panel.is_some() && style_color == panel
}

/// Whether a `[[key]]` entry uses the `panel` colour role.
fn is_panel_key(figure: &Figure, index: usize) -> bool {
    figure
        .key
        .get(index)
        .and_then(|k| k.color.as_ref())
        .is_some_and(|c| c.value.as_str() == GRIDLINES)
}

/// Whether a chart series or reference line explicitly chose the `panel` colour role.
fn is_panel_chart_drawn(figure: &Figure, chart_name: &Name, drawn: Drawn) -> bool {
    match drawn {
        Drawn::Series(n) => figure
            .chart_named(chart_name)
            .and_then(|c| c.series.get(n))
            .and_then(|s| s.color.as_ref())
            .is_some_and(|c| c.value.as_str() == GRIDLINES),
        Drawn::Line(n) => figure
            .chart_named(chart_name)
            .and_then(|c| c.lines.get(n))
            .and_then(|l| l.color.as_ref())
            .or_else(|| {
                figure
                    .timeline()
                    .and_then(|t| t.lines.get(n))
                    .and_then(|l| l.color.as_ref())
            })
            .is_some_and(|c| c.value.as_str() == GRIDLINES),
        Drawn::Grid | Drawn::Mark(_) | Drawn::Band(_) => true,
    }
}

/// Worst `(have, under)` of `color` across the midpoints of consecutive `points`.
fn worst_polyline(
    ops: &[Op],
    at: usize,
    points: &[Point],
    color: Rgb8,
    paper: Rgb8,
) -> Option<(u32, Rgb8)> {
    let mut worst: Option<(u32, Rgb8)> = None;
    for pair in points.windows(2) {
        let [a, b] = *pair else {
            continue;
        };
        if a == b {
            continue;
        }
        let mid = (i32::midpoint(a.x, b.x), i32::midpoint(a.y, b.y));
        let under = behind(ops, at, mid, paper);
        let have = lc(color, under);
        if worst.is_none_or(|(best, _)| have < best) {
            worst = Some((have, under));
        }
    }
    worst
}

/// Every border, route, arrowhead, chart series line and reference line of the figure as placed,
/// against what is painted behind it: what W026 and `report.contrast[i].lines` both go by.
fn lines(figure: &Figure, placed: &Placed, kit: &Kit) -> Vec<Judged> {
    let drawing = placed.drawing();
    let paper = drawing.background;
    let mut out = Vec::new();
    for (at, op) in drawing.ops.iter().enumerate() {
        if op.parts {
            continue;
        }
        match &op.kind {
            OpKind::Rect {
                rect,
                stroke: Some(stroke),
                ..
            }
            | OpKind::Outline {
                rect,
                stroke: Some(stroke),
                ..
            } if stroke.width > 0 => {
                let Some(item) = placed.items().get(op.item) else {
                    continue;
                };
                match item {
                    ItemRef::Box(name) => {
                        if is_panel_box(figure, kit, name) {
                            continue;
                        }
                    }
                    ItemRef::Key(n, KeyPart::Swatch) => {
                        if is_panel_key(figure, *n) {
                            continue;
                        }
                    }
                    ItemRef::Chart(_, ChartPart::Item(_)) => {}
                    // Sequence frames/notes and empty cell outlines are quiet structural furniture.
                    ItemRef::Figure
                    | ItemRef::BoxLabel(_)
                    | ItemRef::BoxNote(_)
                    | ItemRef::Row(_, _, _)
                    | ItemRef::Edge(_)
                    | ItemRef::EdgeLabel(_)
                    | ItemRef::EndLabel(_, _)
                    | ItemRef::EdgeMark(_)
                    | ItemRef::Step(_)
                    | ItemRef::Sequence
                    | ItemRef::Key(_, KeyPart::Label)
                    | ItemRef::Chart(
                        _,
                        ChartPart::Subtitle
                        | ChartPart::YTitle
                        | ChartPart::XTitle
                        | ChartPart::XTick(_)
                        | ChartPart::XPeriod(_)
                        | ChartPart::YTick(_)
                        | ChartPart::PanelXTick(_, _)
                        | ChartPart::PanelXPeriod(_, _)
                        | ChartPart::PanelYTick(_, _)
                        | ChartPart::SeriesName(_)
                        | ChartPart::SeriesValue(_)
                        | ChartPart::Line(_)
                        | ChartPart::Band(_)
                        | ChartPart::Mark(_)
                        | ChartPart::MarkNote(_)
                        | ChartPart::Value(_, _)
                        | ChartPart::Total(_)
                        | ChartPart::ItemLabel(_)
                        | ChartPart::Lane(_)
                        | ChartPart::Cell(_)
                        | ChartPart::CellValue(_)
                        | ChartPart::KeySwatch(_)
                        | ChartPart::KeyLabel(_)
                        | ChartPart::Drawn(_),
                    ) => continue,
                }
                let sample = (i32::midpoint(rect.x0, rect.x1), rect.y0);
                let under = behind_excluding(&drawing.ops, at, Some(op.item), sample, paper);
                out.push(Judged {
                    item: item.clone(),
                    color: stroke.color,
                    under,
                    have: lc(stroke.color, under),
                    least: APCA_NON_TEXT,
                });
            }
            OpKind::Route {
                points,
                color,
                stem,
                ..
            } => {
                let Some(item) = placed.items().get(op.item) else {
                    continue;
                };
                let mut worst = worst_polyline(&drawing.ops, at, points, *color, paper)
                    .map(|(have, under)| (*color, have, under));
                if let Some(stem) = stem {
                    let end_leg = if stem.at_end {
                        points.len().checked_sub(2).and_then(|i| points.get(i..))
                    } else {
                        points.get(..2)
                    };
                    if let Some(leg) = end_leg
                        && let Some((have, under)) =
                            worst_polyline(&drawing.ops, at, leg, stem.color, paper)
                        && worst.is_none_or(|(_, best, _)| have < best)
                    {
                        worst = Some((stem.color, have, under));
                    }
                }
                if let Some((fg, have, under)) = worst {
                    out.push(Judged {
                        item: item.clone(),
                        color: fg,
                        under,
                        have,
                        least: APCA_NON_TEXT,
                    });
                }
            }
            OpKind::Head {
                tip,
                direction,
                size,
                color,
                ..
            } => {
                let Some(raw) = placed.items().get(op.item) else {
                    continue;
                };
                let item = match raw {
                    ItemRef::EdgeMark(n) => ItemRef::Edge(*n),
                    ItemRef::Step(n) => ItemRef::Step(*n),
                    ItemRef::Figure
                    | ItemRef::Box(_)
                    | ItemRef::BoxLabel(_)
                    | ItemRef::BoxNote(_)
                    | ItemRef::Row(_, _, _)
                    | ItemRef::Edge(_)
                    | ItemRef::EdgeLabel(_)
                    | ItemRef::EndLabel(_, _)
                    | ItemRef::Chart(_, _)
                    | ItemRef::Sequence
                    | ItemRef::Key(_, _) => continue,
                };
                let half = size.length.checked_div(2).unwrap_or(0);
                let sample = (
                    tip.x.saturating_sub(direction.0.saturating_mul(half)),
                    tip.y.saturating_sub(direction.1.saturating_mul(half)),
                );
                let under = behind_excluding(&drawing.ops, at, Some(op.item), sample, paper);
                out.push(Judged {
                    item,
                    color: *color,
                    under,
                    have: lc(*color, under),
                    least: APCA_NON_TEXT,
                });
            }
            OpKind::Polygon { points, fill } => {
                let Some(raw) = placed.items().get(op.item) else {
                    continue;
                };
                let item = match raw {
                    ItemRef::EdgeMark(n) => ItemRef::Edge(*n),
                    ItemRef::Step(n) => ItemRef::Step(*n),
                    ItemRef::Figure
                    | ItemRef::Box(_)
                    | ItemRef::BoxLabel(_)
                    | ItemRef::BoxNote(_)
                    | ItemRef::Row(_, _, _)
                    | ItemRef::Edge(_)
                    | ItemRef::EdgeLabel(_)
                    | ItemRef::EndLabel(_, _)
                    | ItemRef::Chart(_, _)
                    | ItemRef::Sequence
                    | ItemRef::Key(_, _) => continue,
                };
                if points.is_empty() {
                    continue;
                }
                let (mut sx, mut sy) = (0_i64, 0_i64);
                for p in points {
                    sx = sx.saturating_add(i64::from(p.x));
                    sy = sy.saturating_add(i64::from(p.y));
                }
                let count = i64::try_from(points.len()).unwrap_or(1).max(1);
                let cx = i32::try_from(sx.checked_div(count).unwrap_or(0)).unwrap_or(0);
                let cy = i32::try_from(sy.checked_div(count).unwrap_or(0)).unwrap_or(0);
                let under = behind_excluding(&drawing.ops, at, Some(op.item), (cx, cy), paper);
                out.push(Judged {
                    item,
                    color: *fill,
                    under,
                    have: lc(*fill, under),
                    least: APCA_NON_TEXT,
                });
            }
            OpKind::Line {
                points,
                color,
                group,
                ..
            } if *group > 0 => {
                let Some((chart, local)) = figure.chart_for_group(*group) else {
                    continue;
                };
                let drawn = chart.drawn(local);
                if !matches!(drawn, Drawn::Series(_))
                    || is_panel_chart_drawn(figure, &chart.name.value, drawn)
                {
                    continue;
                }
                if let Some((have, under)) = worst_polyline(&drawing.ops, at, points, *color, paper)
                {
                    out.push(Judged {
                        item: ItemRef::Chart(chart.name.value.clone(), ChartPart::Drawn(drawn)),
                        color: *color,
                        under,
                        have,
                        least: APCA_NON_TEXT,
                    });
                }
            }
            OpKind::Rule {
                from,
                to,
                color,
                group,
                dash,
                ..
            } => {
                let item = match placed.items().get(op.item) {
                    Some(ItemRef::Key(n, KeyPart::Swatch)) => {
                        if is_panel_key(figure, *n) {
                            continue;
                        }
                        ItemRef::Key(*n, KeyPart::Swatch)
                    }
                    _ if *group > 0 && dash.is_some() => {
                        if let Some((chart, local)) = figure.chart_for_group(*group) {
                            let drawn = chart.drawn(local);
                            if !matches!(drawn, Drawn::Line(_))
                                || is_panel_chart_drawn(figure, &chart.name.value, drawn)
                            {
                                continue;
                            }
                            ItemRef::Chart(chart.name.value.clone(), ChartPart::Drawn(drawn))
                        } else if let Some(timeline) = figure.timeline()
                            && let Some(idx) = group.checked_sub(1)
                            && idx < timeline.lines.len()
                        {
                            let drawn = Drawn::Line(idx);
                            if is_panel_chart_drawn(figure, &timeline.name.value, drawn) {
                                continue;
                            }
                            ItemRef::Chart(timeline.name.value.clone(), ChartPart::Drawn(drawn))
                        } else {
                            continue;
                        }
                    }
                    _ => continue,
                };
                let mid = (i32::midpoint(from.x, to.x), i32::midpoint(from.y, to.y));
                let under = behind(&drawing.ops, at, mid, paper);
                out.push(Judged {
                    item,
                    color: *color,
                    under,
                    have: lc(*color, under),
                    least: APCA_NON_TEXT,
                });
            }
            OpKind::Rect { .. }
            | OpKind::Outline { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Area { .. }
            | OpKind::Line { .. }
            | OpKind::Dot { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => {}
        }
    }
    out
}

/// Makes `entry` the nearest if it has less to spare than what is: its contrast is a smaller
/// part of what it needs, or the same part and a smaller contrast.
fn nearer(nearest: &mut Option<(u32, u32, ItemRef)>, entry: &Judged) {
    let closer = nearest.as_ref().is_none_or(|&(have, least, _)| {
        let this = u64::from(entry.have).saturating_mul(u64::from(least));
        let that = u64::from(have).saturating_mul(u64::from(entry.least));
        this < that || (this == that && entry.have < have)
    });
    if closer {
        *nearest = Some((entry.have, entry.least, entry.item.clone()));
    }
}

/// Whether `bg` is one of the kit's `solid` fills (used for dark-theme Variant B solids whose
/// label text is `kit.ink` rather than `kit.paper`).
fn is_solid_bg(kit: &Kit, bg: Rgb8) -> bool {
    kit.neutral.solid == bg || kit.colors.values().any(|role| role.solid == bg)
}

/// The text and line of each measure that is nearest to being too faint, in one theme.
pub(crate) fn measured(figure: &Figure, placed: &Placed, kit: &Kit, theme: &str) -> Contrast {
    let paper = placed.drawing().background;
    let (mut on_fill, mut on_paper, mut on_solid, mut on_lines) = (None, None, None, None);
    for text in texts(placed) {
        let nearest = if text.under == paper {
            &mut on_paper
        } else if text.color == paper || (text.color == kit.ink && is_solid_bg(kit, text.under)) {
            &mut on_solid
        } else {
            &mut on_fill
        };
        nearer(nearest, &text);
    }
    for line in lines(figure, placed, kit) {
        nearer(&mut on_lines, &line);
    }
    let said = |nearest: Option<(u32, u32, ItemRef)>| {
        let (have, least, item) = nearest?;
        Some(Nearest {
            ratio: Ratio(have),
            needs: Ratio(least),
            id: figure.report_id(&item),
        })
    };
    Contrast {
        theme: theme.to_owned(),
        text_on_fill: said(on_fill),
        text_on_paper: said(on_paper),
        paper_on_solid: said(on_solid),
        lines: said(on_lines),
    }
}

/// Collects W002 or W026 findings for one category of judged items: one for each distinct pair
/// of colours (up to `SHOWN`), plus every item whose finding is excused by an `[[allow]]`.
fn collect_findings(
    figure: &Figure,
    code: Code,
    items: impl IntoIterator<Item = Judged>,
    format_message: impl Fn(&str, &(String, String), u32, u32) -> String,
) -> Vec<Diagnostic> {
    let (mut said, mut excused) = (BTreeSet::new(), BTreeSet::new());
    let mut open = 0_usize;
    let mut found = Vec::new();
    for Judged {
        item,
        color,
        under,
        have,
        least,
    } in items
    {
        if have >= least {
            continue;
        }
        let pair = (hex(color), hex(under));
        let name = figure.report_id(&item);
        let message = format_message(&name, &pair, have, least);
        let mut diagnostic = Diagnostic::new(code, message);
        diagnostic
            .subjects
            .push(figure.subject(Some(&item), &name, declared(figure, &item)));
        // An excused item stands for itself: the next of the same colours is still said, since
        // its exception names one item and not the pair.
        if figure.accepting(&diagnostic).is_some() {
            if excused.insert(name) {
                found.push(diagnostic);
            }
        } else if open < SHOWN && said.insert(pair) {
            open = open.saturating_add(1);
            found.push(diagnostic);
        }
    }
    found
}

/// W002 and W026 for the figure as placed in one theme: one for each pair of colours, at the
/// first text or line set in them.
pub(crate) fn findings(
    figure: &Figure,
    placed: &Placed,
    kit: &Kit,
    theme: &str,
) -> Vec<Diagnostic> {
    let mut found = collect_findings(
        figure,
        Code::W002,
        texts(placed),
        |name, pair, have, least| {
            format!(
                "The text of '{name}' is {} on {}, a contrast of Lc {} in the {theme} theme; \
             text of its size and weight needs Lc {}. Choose another `color`, or change the kit's theme.",
                pair.0,
                pair.1,
                format_lc(have),
                format_lc(least),
            )
        },
    );
    found.extend(collect_findings(
        figure,
        Code::W026,
        lines(figure, placed, kit),
        |name, pair, have, least| {
            format!(
                "The line of '{name}' is {} on {}, a contrast of Lc {} in the {theme} theme; \
                 borders and routes need Lc {}. Choose another `color`, or change the kit's theme.",
                pair.0,
                pair.1,
                format_lc(have),
                format_lc(least),
            )
        },
    ));
    found
}

#[cfg(test)]
mod tests {
    use tympan_model::chart::NoData;
    use tympan_text::Fonts;

    use super::*;

    #[test]
    fn an_area_is_behind_what_is_in_it_and_not_beside_it() {
        let at = |x: i32, y: i32| Point { x, y };
        let shade = |r: u8| Rgb8 { r, g: 0, b: 0 };
        // Over zero, which is at 50, and then under it.
        let ops = [Op {
            item: 0,
            parts: false,
            kind: OpKind::Area {
                upper: vec![at(0, 10), at(40, 10), at(60, 90), at(100, 90)],
                lower: vec![at(0, 50), at(100, 50)],
                fill: shade(9),
                group: 1,
            },
        }];
        for (point, inside) in [
            ((20, 30), true),
            ((80, 70), true),
            ((80, 30), false),
            ((20, 70), false),
            ((20, 5), false),
            ((-5, 30), false),
            ((105, 70), false),
        ] {
            let paper = shade(1);
            let wanted = if inside { shade(9) } else { paper };
            assert_eq!(behind(&ops, 1, point, paper), wanted, "{point:?}");
        }
    }

    #[test]
    fn what_is_reported_is_the_least_over_the_texts_and_lines_of_every_gallery_figure() {
        let gallery = [
            include_str!("../../../gallery/tympan/01-bakery-bread.toml"),
            include_str!("../../../gallery/tympan/02-library-return.toml"),
            include_str!("../../../gallery/tympan/03-museum-ticket.toml"),
            include_str!("../../../gallery/tympan/04-parcel-lockers.toml"),
            include_str!("../../../gallery/tympan/05-school-timetable.toml"),
            include_str!("../../../gallery/tympan/06-greenhouse.toml"),
            include_str!("../../../gallery/tympan/07-book-loan-states.toml"),
            include_str!("../../../gallery/tympan/08-bike-hub.toml"),
            include_str!("../../../gallery/tympan/09-seed-library.toml"),
            include_str!("../../../gallery/tympan/10-ferry-terminal.toml"),
            include_str!("../../../gallery/tympan/11-kayak-out.toml"),
        ];
        for (source, theme) in gallery.iter().flat_map(|g| [(g, "light"), (g, "dark")]) {
            let figure = tympan_source::parse_with("f.toml", source.as_bytes(), &NoData).unwrap();
            let kit = tympan_kit::builtin(theme).unwrap();
            let fonts = Fonts::new(&kit.fonts).with_math(kit.math.filter(|_| figure.math));
            let placed = tympan_layout::layout(&figure, &kit, &fonts).unwrap();
            let said = measured(&figure, &placed, &kit, theme);
            // Text: the nearest reported in each bucket has the smallest ratio-to-threshold
            // (have / least) among all texts in that bucket.
            let paper = placed.drawing().background;
            let least_by_margin = |pred: &dyn Fn(&Judged) -> bool| -> Option<(u32, u32)> {
                let mut best: Option<(u32, u32)> = None;
                for t in texts(&placed).filter(|t| pred(t)) {
                    let closer = best.is_none_or(|(have, least)| {
                        let this = u64::from(t.have).saturating_mul(u64::from(least));
                        let that = u64::from(have).saturating_mul(u64::from(t.least));
                        this < that || (this == that && t.have < have)
                    });
                    if closer {
                        best = Some((t.have, t.least));
                    }
                }
                best
            };
            let pair = |n: Option<Nearest>| n.map(|n| (n.ratio.0, n.needs.0));
            assert_eq!(
                pair(said.text_on_paper),
                least_by_margin(&|t| t.under == paper),
                "{theme}: {source}"
            );
            let on_solid_text = |t: &Judged| {
                t.under != paper
                    && (t.color == paper || (t.color == kit.ink && is_solid_bg(&kit, t.under)))
            };
            assert_eq!(
                pair(said.paper_on_solid),
                least_by_margin(&on_solid_text),
                "{theme}: {source}"
            );
            assert_eq!(
                pair(said.text_on_fill),
                least_by_margin(&|t| t.under != paper && !on_solid_text(t)),
                "{theme}: {source}"
            );
            // Lines: all lines share APCA_NON_TEXT, so the reported measure is the minimum.
            let least_line = lines(&figure, &placed, &kit)
                .into_iter()
                .map(|l| l.have)
                .min();
            assert_eq!(
                said.lines.map(|n| n.ratio.0),
                least_line,
                "{theme}: {source}"
            );
        }
    }
}
