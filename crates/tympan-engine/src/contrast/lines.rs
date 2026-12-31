//! The borders, routes, arrowheads and chart lines of a figure, each against what is behind it.

use super::*;

/// Every border, route, arrowhead, chart series line and reference line of the figure as placed,
/// against what is painted behind it: what W026 and `report.contrast[i].lines` both go by.
pub(super) fn lines(figure: &Figure, placed: &Placed, kit: &Kit) -> Vec<Judged> {
    let drawing = placed.drawing();
    let painted = Painted {
        figure,
        kit,
        placed,
        ops: &drawing.ops,
        paper: drawing.background,
    };
    let whole = drawing.ops.iter().enumerate().filter(|(_, op)| !op.parts);
    whole.filter_map(|(at, op)| painted.line(at, op)).collect()
}

/// The drawing whose lines are judged.
struct Painted<'a> {
    figure: &'a Figure,
    kit: &'a Kit,
    placed: &'a Placed,
    ops: &'a [Op],
    paper: Rgb8,
}

/// A line of `item` in `color` over `under`.
fn judged(item: ItemRef, color: Rgb8, under: Rgb8, have: u32) -> Judged {
    Judged {
        item,
        color,
        under,
        have,
        least: APCA_NON_TEXT,
    }
}

impl Painted<'_> {
    /// The line that the entry `op`, at `at`, draws, if it is one that is judged.
    fn line(&self, at: usize, op: &Op) -> Option<Judged> {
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
                let item = self.bordered(op.item)?;
                let sample = (i32::midpoint(rect.x0, rect.x1), rect.y0);
                Some(self.over(at, op.item, item, stroke.color, sample))
            }
            OpKind::Route {
                points,
                color,
                stem,
                ..
            } => {
                let item = self.placed.items().get(op.item)?;
                let mut worst = worst_polyline(self.ops, at, points, *color, self.paper)
                    .map(|(have, under)| (*color, have, under));
                if let Some(stem) = stem {
                    let end_leg = if stem.at_end {
                        points.len().checked_sub(2).and_then(|i| points.get(i..))
                    } else {
                        points.get(..2)
                    };
                    if let Some(leg) = end_leg
                        && let Some((have, under)) =
                            worst_polyline(self.ops, at, leg, stem.color, self.paper)
                        && worst.is_none_or(|(_, best, _)| have < best)
                    {
                        worst = Some((stem.color, have, under));
                    }
                }
                let (fg, have, under) = worst?;
                Some(judged(item.clone(), fg, under, have))
            }
            OpKind::Head {
                tip,
                direction,
                size,
                color,
                ..
            } => {
                let item = self.marked(op.item)?;
                let half = size.length.checked_div(2).unwrap_or(0);
                let sample = (
                    tip.x.saturating_sub(direction.0.saturating_mul(half)),
                    tip.y.saturating_sub(direction.1.saturating_mul(half)),
                );
                Some(self.over(at, op.item, item, *color, sample))
            }
            OpKind::Polygon { points, fill } => {
                let item = self.marked(op.item)?;
                if points.is_empty() {
                    return None;
                }
                Some(self.over(at, op.item, item, *fill, centroid(points)))
            }
            OpKind::Line {
                points,
                color,
                group,
                ..
            } if *group > 0 => {
                let (chart, local) = self.figure.charts().for_group(*group)?;
                let drawn = chart.drawn(local);
                if !matches!(drawn, Drawn::Series(_))
                    || is_panel_chart_drawn(self.figure, &chart.name.value, drawn)
                {
                    return None;
                }
                let (have, under) = worst_polyline(self.ops, at, points, *color, self.paper)?;
                let item = ItemRef::Chart(chart.name.value.clone(), ChartPart::Drawn(drawn));
                Some(judged(item, *color, under, have))
            }
            OpKind::Rule {
                from,
                to,
                color,
                group,
                dash,
                ..
            } => {
                let item = self.ruled(op.item, *group, dash.is_some())?;
                let mid = (i32::midpoint(from.x, to.x), i32::midpoint(from.y, to.y));
                let under = behind(self.ops, at, mid, self.paper);
                Some(judged(item, *color, under, lc(*color, under)))
            }
            OpKind::Rect { .. }
            | OpKind::Outline { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Area { .. }
            | OpKind::Line { .. }
            | OpKind::Dot { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => None,
        }
    }

    /// A line of `item` against what is behind `sample`, its own paint left aside.
    fn over(
        &self,
        at: usize,
        own: usize,
        item: ItemRef,
        color: Rgb8,
        sample: (i32, i32),
    ) -> Judged {
        let under = behind_excluding(self.ops, at, Some(own), sample, self.paper);
        judged(item, color, under, lc(color, under))
    }

    /// What has a border that is judged.
    fn bordered(&self, at: usize) -> Option<ItemRef> {
        let item = self.placed.items().get(at)?;
        match item {
            ItemRef::Box(name) => {
                if is_panel_box(self.figure, self.kit, name) {
                    return None;
                }
            }
            ItemRef::Key(n, KeyPart::Swatch) => {
                if is_panel_key(self.figure, *n) {
                    return None;
                }
            }
            ItemRef::Chart(_, ChartPart::Item(_)) => {}
            // Sequence frames/notes and empty cell outlines are quiet structural furniture.
            ItemRef::Figure(_)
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
                | ChartPart::Source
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
            ) => return None,
        }
        Some(item.clone())
    }

    /// The edge or step that an arrowhead or mark belongs to.
    fn marked(&self, at: usize) -> Option<ItemRef> {
        match self.placed.items().get(at)? {
            ItemRef::EdgeMark(n) => Some(ItemRef::Edge(*n)),
            ItemRef::Step(n) => Some(ItemRef::Step(*n)),
            ItemRef::Figure(_)
            | ItemRef::Box(_)
            | ItemRef::BoxLabel(_)
            | ItemRef::BoxNote(_)
            | ItemRef::Row(_, _, _)
            | ItemRef::Edge(_)
            | ItemRef::EdgeLabel(_)
            | ItemRef::EndLabel(_, _)
            | ItemRef::Chart(_, _)
            | ItemRef::Sequence
            | ItemRef::Key(_, _) => None,
        }
    }

    /// What a straight rule stands for: a key's swatch, or a dashed reference line of a chart
    /// or a timeline.
    fn ruled(&self, at: usize, group: usize, dashed: bool) -> Option<ItemRef> {
        let figure = self.figure;
        match self.placed.items().get(at) {
            Some(ItemRef::Key(n, KeyPart::Swatch)) => {
                (!is_panel_key(figure, *n)).then_some(ItemRef::Key(*n, KeyPart::Swatch))
            }
            _ if group > 0 && dashed => {
                if let Some((chart, local)) = figure.charts().for_group(group) {
                    let drawn = chart.drawn(local);
                    let name = &chart.name.value;
                    let judged = matches!(drawn, Drawn::Line(_))
                        && !is_panel_chart_drawn(figure, name, drawn);
                    return judged.then(|| ItemRef::Chart(name.clone(), ChartPart::Drawn(drawn)));
                }
                let timeline = figure.timeline()?;
                let idx = group.checked_sub(1).filter(|i| *i < timeline.lines.len())?;
                let drawn = Drawn::Line(idx);
                let name = &timeline.name.value;
                (!is_panel_chart_drawn(figure, name, drawn))
                    .then(|| ItemRef::Chart(name.clone(), ChartPart::Drawn(drawn)))
            }
            _ => None,
        }
    }
}

/// The middle of a polygon's corners.
fn centroid(points: &[Point]) -> (i32, i32) {
    let (mut sx, mut sy) = (0_i64, 0_i64);
    for p in points {
        sx = sx.saturating_add(i64::from(p.x));
        sy = sy.saturating_add(i64::from(p.y));
    }
    let count = i64::try_from(points.len()).unwrap_or(1).max(1);
    let cx = i32::try_from(sx.checked_div(count).unwrap_or(0)).unwrap_or(0);
    let cy = i32::try_from(sy.checked_div(count).unwrap_or(0)).unwrap_or(0);
    (cx, cy)
}

/// Whether `name` is a box whose border uses the kit's `panel` role (an uncoloured container,
/// an embedded chart card, or a box styled/coloured as `panel`), which is deliberately faint.
fn is_panel_box(figure: &Figure, kit: &Kit, name: &Name) -> bool {
    let panel = kit
        .palette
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
    if let Some(color) = &b.look.color {
        return color.value.as_str() == GRIDLINES;
    }
    let style_color = if let Some(style) = &b.look.style {
        kit.box_style(style.value.as_str()).and_then(|s| s.color)
    } else if b.inside.container.is_some() {
        kit.boxes.container.color
    } else {
        kit.boxes.plain.color
    };
    panel.is_some() && style_color == panel
}

/// Whether a `[[key]]` entry uses the `panel` colour role.
fn is_panel_key(figure: &Figure, index: usize) -> bool {
    figure
        .decor
        .key
        .get(index)
        .and_then(|k| k.color.as_ref())
        .is_some_and(|c| c.value.as_str() == GRIDLINES)
}

/// Whether a chart series or reference line explicitly chose the `panel` colour role.
fn is_panel_chart_drawn(figure: &Figure, chart_name: &Name, drawn: Drawn) -> bool {
    match drawn {
        Drawn::Series(n) => figure
            .charts()
            .named(chart_name)
            .and_then(|c| c.series.get(n))
            .and_then(|s| s.color.as_ref())
            .is_some_and(|c| c.value.as_str() == GRIDLINES),
        Drawn::Line(n) => figure
            .charts()
            .named(chart_name)
            .and_then(|c| c.overlays.lines.get(n))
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
