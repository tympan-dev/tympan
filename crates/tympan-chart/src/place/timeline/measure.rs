//! Every item measured, in the order written: its bar, its words and the sides they may take.

use super::axis;
use tympan_model::diag::Diagnostic;
use tympan_model::kit::ColorRole;
use tympan_model::timeline::Extent;

use super::faults::{no_place, no_room};
use super::model::{ARROW_ROOM, Failed, LEAST_BAR, NAMES, Side, Taken};
use super::plan::Job;
use super::words::{fit_label, role_of};
use crate::place::geometry::{U, down, up};
use crate::place::sheet::{Set, Sheet};

/// One item as measured.
pub(super) struct Measured {
    pub(super) n: usize,
    pub(super) lane: usize,
    pub(super) x0: i32,
    pub(super) x1: i32,
    pub(super) point: bool,
    pub(super) begins: i128,
    pub(super) sets: Vec<Set>,
    pub(super) high: i32,
    pub(super) color: ColorRole,
    pub(super) out: bool,
    pub(super) into: bool,
    pub(super) sides: Vec<(Side, Taken)>,
}

/// The axis along the page.
pub(super) struct Ruler {
    pub(super) start: i32,
    /// Where the last date stands.
    pub(super) end: i32,
    /// The length of the plot.
    pub(super) plot: i32,
    pub(super) scale: axis::Axis,
}

impl Ruler {
    pub(super) fn x(&self, v: i128) -> i32 {
        self.start.saturating_add(self.scale.along(v, self.plot))
    }

    /// The whole unit nearest `x`.
    pub(super) fn whole(x: i32) -> i32 {
        down(x.saturating_add(U >> 1))
    }
}

/// The plot between the lanes' names and the chart's right side, with the axis over it.
pub(super) fn ruler(
    job: &Job<'_>,
    sheet: &Sheet<'_>,
    names_wide: i32,
    right: i32,
) -> Result<Ruler, Failed> {
    let &Job {
        figure,
        timeline,
        kit,
        ref note,
        ref strong,
        ..
    } = job;
    let look = kit.timeline;
    let left = kit.spacing.margin.left;
    let one = |d: Diagnostic| Failed::from(vec![d]);
    let start = down(left.saturating_add(names_wide).saturating_add(NAMES)).saturating_add(U >> 1);
    // A milestone at the end of the axis keeps half its diamond inside the chart.
    let mut end = down(right.saturating_sub(look.diamond >> 1)).saturating_sub(U >> 1);
    // It also ends early enough for the last tick's words to stand centred under their tick.
    // Fewer ticks may fit a shorter axis, so this is asked again until nothing overhangs.
    let mut turns: i32 = 0;
    let (scale, plot) = loop {
        let plot = end.saturating_sub(start);
        if plot < 120 * U {
            return Err(one(no_room(figure, timeline)));
        }
        let scale = axis::of(timeline, plot);
        let mut over = 0;
        if let Some(tick) = scale.ticks.last() {
            let at = start.saturating_add(scale.along(tick.at, plot));
            let mut half = 0;
            for (words, style) in [(Some(&tick.label), note), (tick.period.as_ref(), strong)] {
                if let Some(words) = words {
                    let set = sheet
                        .set_figures(words, style, &timeline.name.path, timeline.span)
                        .map_err(one)?;
                    half = half.max(set.width() >> 1);
                }
            }
            over = at
                .saturating_add(half)
                .saturating_add(U)
                .saturating_sub(right);
        }
        turns = turns.saturating_add(1);
        if over <= 0 || turns > 4 {
            break (scale, plot);
        }
        end = down(end.saturating_sub(up(over))).saturating_sub(U >> 1);
    };
    Ok(Ruler {
        start,
        end,
        plot,
        scale,
    })
}

/// How far words stand from an item: where an arrow passes between them and `apart`, further.
pub(super) fn off(job: &Job<'_>, arrow: bool) -> i32 {
    let look = job.kit.timeline;
    if arrow && job.apart {
        look.gap.max(ARROW_ROOM)
    } else {
        job.kit.edges.default.label_gap.min(look.gap)
    }
}

/// The items' measures, or G004 for each whose words find no place.
pub(super) fn measure_items(
    job: &Job<'_>,
    sheet: &Sheet<'_>,
    (ruler, right): (&Ruler, i32),
    (colors, lanes): (&[ColorRole], usize),
) -> Result<Vec<Measured>, Failed> {
    let arrows_of = job.timeline.arrows();
    let mut measured = Vec::new();
    let mut unplaced = Vec::new();
    for (n, item) in job.timeline.items.iter().enumerate() {
        let item_of = (n, item);
        match measure_item(job, sheet, (ruler, right), item_of, (colors, &arrows_of))? {
            _ if item.lane >= lanes => {}
            Ok(one) => measured.push(one),
            Err(why) => unplaced.push(why),
        }
    }
    if !unplaced.is_empty() {
        return Err(unplaced.into());
    }
    Ok(measured)
}

/// An item's bar or diamond: its sides.
pub(super) fn reach(
    job: &Job<'_>,
    ruler: &Ruler,
    item: &tympan_model::timeline::Item,
) -> (i32, i32) {
    let look = job.kit.timeline;
    let (start, end) = (ruler.start, ruler.end);
    let place_x = |v: i128| ruler.x(v);
    let whole = Ruler::whole;
    let point = matches!(item.extent, Extent::Point { .. });
    if point {
        let middle = whole(place_x(item.begins()));
        let half = look.diamond >> 1;
        (middle.saturating_sub(half), middle.saturating_add(half))
    } else {
        // A bar stops half the gap short of each of its dates, so that one stretch of work
        // and the next stand in one row with the gap between them.
        let inset = look.gap >> 1;
        let a = whole(place_x(item.begins())).saturating_add(inset);
        let b = whole(place_x(item.ends())).saturating_sub(inset);
        if b.saturating_sub(a) < LEAST_BAR {
            // Centred on the stretch, and inside the axis also at its ends.
            let middle = whole(a.saturating_add(b) >> 1);
            let first = middle
                .saturating_sub(LEAST_BAR >> 1)
                .min(down(end).saturating_sub(LEAST_BAR))
                .max(up(start));
            (first, first.saturating_add(LEAST_BAR))
        } else {
            (a, b)
        }
    }
}

/// One item's measure, or the G004 for its words.
pub(super) fn measure_item(
    job: &Job<'_>,
    sheet: &Sheet<'_>,
    (ruler, right): (&Ruler, i32),
    (n, item): (usize, &tympan_model::timeline::Item),
    (colors, arrows_of): (&[ColorRole], &[(usize, usize)]),
) -> Result<Result<Measured, Diagnostic>, Failed> {
    let &Job {
        figure,
        timeline,
        kit,
        turned,
        ref words,
        ..
    } = job;
    let look = kit.timeline;
    let start = ruler.start;
    let away = |gap: i32| {
        look.gap
            .max(kit.edges.default.label_gap.saturating_mul(2))
            .max(gap.saturating_mul(2))
    };
    let one = |d: Diagnostic| Failed::from(vec![d]);
    let point = matches!(item.extent, Extent::Point { .. });
    let color = match &item.color {
        Some(c) => role_of(figure, kit, &c.value, &c.path, c.span).map_err(one)?,
        None => colors
            .get(item.lane)
            .copied()
            .unwrap_or(kit.palette.neutral),
    };
    let (x0, x1) = reach(job, ruler, item);
    let (sets, wide, inked, high, fits) = fit_label(
        sheet,
        &item.label,
        words,
        point,
        x1.saturating_sub(x0),
        look.padding,
    )
    .map_err(one)?;
    // Outside words sit close to their own item (at most the kit's label gap) and keep at
    // least twice that gap from the next item on the row, so they read as belonging to their
    // bar rather than the one beside them. Where an arrow needs to pass between an item and
    // its words, they stand off further on that side and keep twice as far from the next item.
    let out = arrows_of.iter().any(|&(from, _)| from == n);
    let into = arrows_of.iter().any(|&(_, to)| to == n);
    let extent = wide.max(inked);
    let right_off = off(job, out);
    let left_off = off(job, into);
    let after = x1.saturating_add(right_off);
    let before = x0.saturating_sub(left_off);
    let mut sides = Vec::new();
    if fits {
        sides.push((
            Side::Inside,
            Taken {
                x0,
                x1,
                left: look.gap,
                right: look.gap,
            },
        ));
    } else {
        if after.saturating_add(extent) <= right {
            sides.push((
                Side::Right,
                Taken {
                    x0,
                    x1: after.saturating_add(extent),
                    left: look.gap,
                    right: away(right_off),
                },
            ));
        }
        if before.saturating_sub(extent) >= start {
            sides.push((
                Side::Left,
                Taken {
                    x0: before.saturating_sub(extent),
                    x1,
                    left: away(left_off),
                    right: look.gap,
                },
            ));
        }
    }
    if turned.contains(&n) {
        sides.sort_by_key(|&(side, _)| side == Side::Right);
    }
    if sides.is_empty() {
        let room = right
            .saturating_sub(after)
            .max(before.saturating_sub(start));
        let why = no_place(figure, timeline, n, extent.saturating_sub(room));
        return Ok(Err(why));
    }
    Ok(Ok(Measured {
        n,
        lane: item.lane,
        x0,
        x1,
        point,
        begins: item.begins(),
        sets,
        high,
        color,
        out,
        into,
        sides,
    }))
}
