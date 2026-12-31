//! The placed plan as drawn: bars and diamonds, then every word, then the arrows and the lines
//! under them.

use super::arrows;
use super::marks;
use tympan_kernel::{Edge, Item, Role};
use tympan_model::diag::Diagnostic;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::Stroke;
use tympan_model::timeline::Extent;

use super::measure::Ruler;
use super::model::{AIR, Failed, Laid, Lane, Looks, Side};
use super::plan::Job;
use super::words::{block, block_right_ink};
use crate::place::frame::{baseline, line_box};
use crate::place::geometry::{U, down, stretches};
use crate::place::sheet::{At, Sheet};

/// The bar or diamond of each item, as it was pushed: its number, its item, its rectangle, the
/// height of its row and the row's top.
pub(super) type Bars = Vec<(usize, usize, Rect, i32, i32)>;

pub(super) fn bars(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    lanes: &[Lane],
    laid: &[(usize, Laid)],
) -> Bars {
    let &Job {
        timeline,
        kit,
        ref name,
        ..
    } = job;
    let look = kit.timeline;
    let mut bars = Vec::new();
    for (n, one) in laid {
        let Some(item) = timeline.items.get(*n) else {
            continue;
        };
        let Some(lane) = lanes.get(item.lane) else {
            continue;
        };
        let above: i32 = lane.rows.iter().take(one.row).sum();
        let gaps = i32::try_from(one.row).unwrap_or(0);
        let row = lane
            .top
            .saturating_add(lane.inset)
            .saturating_add(above)
            .saturating_add(lane.gap.saturating_mul(gaps));
        let high = lane.rows.get(one.row).copied().unwrap_or(one.tall);
        let y0 = row.saturating_add(down(high.saturating_sub(one.tall) >> 1));
        let rect = Rect {
            x0: one.x0,
            y0,
            x1: one.x1,
            y1: y0.saturating_add(one.tall),
        };
        let border = kit.boxes.plain.stroke;
        let inner = Rect {
            x0: rect.x0.saturating_add(border),
            y0: rect.y0.saturating_add(border),
            x1: rect.x1.saturating_sub(border),
            y1: rect.y1.saturating_sub(border),
        };
        let index = sheet
            .table
            .push(ItemRef::Chart(name.clone(), ChartPart::Item(*n)));
        sheet.items.push(Item {
            role: Role::Box,
            rect,
            slot: if one.point { rect } else { inner },
            parent: Some(0),
            edge: None,
        });
        let kind = if one.point {
            let (x, y) = (rect.x0.midpoint(rect.x1), rect.y0.midpoint(rect.y1));
            let at = |x, y| Point { x, y };
            OpKind::Polygon {
                points: vec![
                    at(x, rect.y0),
                    at(rect.x1, y),
                    at(x, rect.y1),
                    at(rect.x0, y),
                ],
                fill: one.color.line,
            }
        } else {
            OpKind::Rect {
                rect,
                radius: look.radius.min(one.tall >> 1),
                fill: Some(one.color.fill),
                stroke: (border > 0).then_some(Stroke {
                    color: one.color.line,
                    width: border,
                }),
                dash: None,
                gaps: Vec::new(),
            }
        };
        sheet.ops.push(Op {
            item: index,
            parts: false,
            kind,
        });
        bars.push((*n, index, rect, high, row));
    }
    bars
}

/// The words of each item, inside its bar or beside it.
pub(super) fn item_words(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    laid: &mut [(usize, Laid)],
    bars: &Bars,
) {
    let Job { words, name, .. } = job;
    for ((n, one), &(_, bar, rect, high, row)) in laid.iter_mut().zip(bars) {
        let sets = std::mem::take(&mut one.words);
        let tall: i32 = sets.iter().map(|set| line_box(set, words)).sum();
        let top = if one.side == Side::Inside {
            rect.y0
                .saturating_add(rect.y1.saturating_sub(rect.y0).saturating_sub(tall) >> 1)
        } else {
            row.saturating_add(high.saturating_sub(tall) >> 1)
        };
        let what = ItemRef::Chart(name.clone(), ChartPart::ItemLabel(*n));
        // Words claim their ink and no room about it: a gridline runs up to their bar, and in
        // whole pixels a claim of the whole inside would meet it.
        let parent = if one.side == Side::Inside { bar } else { 0 };
        match one.side {
            Side::Inside => block(
                sheet,
                sets,
                words,
                (At::Centre, rect.x0.midpoint(rect.x1), top),
                one.color.text,
                parent,
                what,
            ),
            Side::Right => block(
                sheet,
                sets,
                words,
                (At::Ink, rect.x1.saturating_add(one.off), top),
                one.color.text,
                parent,
                what,
            ),
            Side::Left => block_right_ink(
                sheet,
                sets,
                words,
                (rect.x0.saturating_sub(one.off), top),
                one.color.text,
                parent,
                what,
            ),
        }
    }
}

pub(super) fn lane_names(job: &Job<'_>, sheet: &mut Sheet<'_>, lanes: &mut [Lane]) {
    let &Job {
        kit,
        ref strong,
        ref name,
        ..
    } = job;
    let left = kit.spacing.margin.left;
    for (n, lane) in lanes.iter_mut().enumerate() {
        let sets = std::mem::take(&mut lane.name);
        let tall: i32 = sets.iter().map(|set| line_box(set, strong)).sum();
        let line = lane
            .top
            .saturating_add(lane.bottom.saturating_sub(lane.top).saturating_sub(tall) >> 1);
        let what = ItemRef::Chart(name.clone(), ChartPart::Lane(n));
        block(
            sheet,
            sets,
            strong,
            (At::Ink, left, line),
            kit.palette.ink,
            0,
            what,
        );
    }
}

/// The ticks' marks and names, under the plot that ends at `bottom`.
pub(super) fn tick_names(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    ruler: &Ruler,
    (frame, bottom): (Rect, i32),
) -> Result<(), Failed> {
    let &Job {
        timeline,
        kit,
        base,
        ref note,
        ref strong,
        ref name,
        ..
    } = job;
    let scale = &ruler.scale;
    let place_x = |v: i128| ruler.x(v);
    let one = |d: Diagnostic| Failed::from(vec![d]);
    let (mut last_end, mut period_end) = (i32::MIN, i32::MIN);
    for (n, tick) in scale.ticks.iter().enumerate() {
        let at = down(place_x(tick.at)).saturating_add(U >> 1);
        sheet.rule((at, bottom), (at, bottom.saturating_add(5 * U)), base);
        // The year or day under the axis stands apart from the tick's own words, so that it is
        // shown also where they are not; it moves right of one before it that is in its way.
        if let Some(period) = &tick.period {
            let set = sheet
                .set_figures(period, strong, &timeline.name.path, timeline.span)
                .map_err(one)?;
            let from = at
                .saturating_sub(set.width() >> 1)
                .max(period_end.saturating_add(8 * U));
            let from = from.min(frame.x1.saturating_sub(set.width()));
            period_end = from.saturating_add(set.width());
            let y = bottom
                .saturating_add(26 * U)
                .saturating_add(baseline(&set, note));
            let middle = from.saturating_add(set.width() >> 1);
            let what = ItemRef::Chart(name.clone(), ChartPart::XPeriod(n));
            sheet.label(set, At::Centre, middle, y, kit.palette.ink, Some(0), what);
        }
        let set = sheet
            .set_figures(&tick.label, note, &timeline.name.path, timeline.span)
            .map_err(one)?;
        let half = set.width() >> 1;
        let (anchor, x) = if at.saturating_add(half) > frame.x1 {
            (At::Right, frame.x1)
        } else if at.saturating_sub(half) < frame.x0.saturating_add(U) {
            // Under a lane with a short name.
            (At::Ink, frame.x0)
        } else {
            (At::Centre, at)
        };
        let from = match anchor {
            At::Right => x.saturating_sub(set.width()),
            At::Ink | At::Left => x,
            At::Centre => x.saturating_sub(half),
        };
        if from < last_end.saturating_add(8 * U) {
            continue;
        }
        last_end = from.saturating_add(set.width());
        let y = bottom
            .saturating_add(8 * U)
            .saturating_add(baseline(&set, note));
        let what = ItemRef::Chart(name.clone(), ChartPart::XTick(n));
        sheet.label(set, anchor, x, y, kit.palette.muted, Some(0), what);
    }
    Ok(())
}

/// The arrows, round everything that is placed.
pub(super) fn arrows_round(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    lanes: &[Lane],
    bars: &Bars,
    plot: Rect,
    steps: &mut usize,
) -> Result<(Vec<Edge>, Looks), Failed> {
    let &Job {
        figure,
        timeline,
        kit,
        room,
        apart,
        ..
    } = job;
    let (top, bottom) = (plot.y0, plot.y1);
    let mut ends: Vec<Option<arrows::End>> = vec![None; timeline.items.len()];
    for &(n, index, rect, ..) in bars {
        let point = timeline
            .items
            .get(n)
            .is_some_and(|i| matches!(i.extent, Extent::Point { .. }));
        if let Some(slot) = ends.get_mut(n) {
            *slot = Some(arrows::End { index, rect, point });
        }
    }
    // Where rules are drawn across the plot: over the first lane, between lanes and at the axis.
    let mut rules: Vec<i32> = vec![down(top).saturating_add(U >> 1), bottom];
    let between = lanes.iter().skip(1);
    rules.extend(between.map(|lane| down(lane.top).saturating_add(U >> 1)));
    let (edges, mut looks) =
        arrows::draw(sheet, figure, timeline, kit, (&ends, plot, &rules), steps).map_err(
            |lost| {
                let lane = |n: usize| timeline.items.get(n).map_or(0, |i| i.lane);
                let between = |l: &arrows::Lost| {
                    let (a, b) = (lane(l.from), lane(l.to));
                    (a.min(b), a.max(b))
                };
                Failed {
                    lanes: lost.iter().map(between).collect(),
                    why: lost.into_iter().map(|l| l.why).collect(),
                    too_tall: false,
                }
            },
        )?;
    (looks.room, looks.apart) = (room.to_vec(), apart);
    Ok((edges, looks))
}

/// Gridlines run behind the bars and break only for words that stand on them. A bar with words
/// in it takes a line up to its edge and hides it: what is under it is not drawn, so that the
/// check finds no line under the words.
pub(super) fn gridlines(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    marks: &marks::Marks,
    ruler: &Ruler,
    lanes: &[Lane],
    (top, bottom): (i32, i32),
) {
    let &Job {
        kit, grid, base, ..
    } = job;
    let scale = &ruler.scale;
    let (start, end) = (ruler.start, ruler.end);
    let left = kit.spacing.margin.left;
    let place_x = |v: i128| ruler.x(v);
    let drawn = sheet.ops.len();
    let held: Vec<usize> = sheet
        .items
        .iter()
        .filter(|item| item.role == Role::Label)
        .filter_map(|item| item.parent.filter(|&p| p > 0))
        .collect();
    let taken: Vec<Rect> = sheet
        .items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| {
            let r = item.rect;
            if held.contains(&at) {
                Some(r)
            } else if item.role == Role::Label && item.parent.is_none_or(|p| p == 0) {
                Some(Rect {
                    x0: r.x0.saturating_sub(AIR),
                    y0: r.y0.saturating_sub(AIR),
                    x1: r.x1.saturating_add(AIR),
                    y1: r.y1.saturating_add(AIR),
                })
            } else {
                None
            }
        })
        .collect();
    marks.tint(sheet, kit, (top, bottom));
    for tick in &scale.ticks {
        let x = down(place_x(tick.at)).saturating_add(U >> 1);
        if marks.cover(x) {
            continue;
        }
        let across = taken.iter().filter(|r| r.x0 < x && x < r.x1);
        let spans = across.map(|r| (r.y0, r.y1)).collect();
        for (from, to) in stretches(top, bottom, spans) {
            sheet.rule((x, from), (x, to), grid);
        }
    }
    for lane in lanes.iter().skip(1) {
        let y = down(lane.top).saturating_add(U >> 1);
        let across = taken.iter().filter(|r| r.y0 < y && y < r.y1);
        let spans = across.map(|r| (r.x0, r.x1)).collect();
        for (from, to) in stretches(left, end, spans) {
            sheet.rule((from, y), (to, y), grid);
        }
    }
    sheet.rule(
        (left, down(top).saturating_add(U >> 1)),
        (end, down(top).saturating_add(U >> 1)),
        grid,
    );
    sheet.rule((start, bottom), (end, bottom), base);
    marks.rule(sheet, &taken, (top, bottom));
    let lines = sheet.ops.split_off(drawn);
    sheet.ops.splice(0..0, lines);
}
