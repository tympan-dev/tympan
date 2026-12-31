//! What stands above and around the plot: the keys, the titles of the axes, the ticks of the
//! value axis and the category names.

use std::borrow::Cow;
use tympan_model::chart::{Number, XColumn};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::text::literal;

use super::KEY;
use super::job::{Counts, Extent, Job, Naming, Styles};
use super::texts::{Texts, set_text, wrapped};
use crate::place::frame::{baseline, line_box};
use crate::place::geometry::{U, down, up};
use crate::place::sheet::{At, Set, Sheet};
use crate::place::words::with_unit;
use crate::scale;

/// What is above the plot.
pub(super) struct Head {
    pub(super) plot_top: i32,
    /// Where the chart's box starts: at the keys, when they rise into the gap below the head.
    pub(super) box_top: i32,
    /// Where each key's square starts.
    pub(super) keys: Vec<(i32, i32)>,
    /// The title of a standing chart's category axis, to be placed under its names.
    pub(super) under_title: Option<Set>,
    pub(super) title_room: i32,
}

/// Lays the keys and the axis titles under the subtitle that ends at `top`.
pub(super) fn head(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    names: &[Vec<Set>],
    top: i32,
) -> Result<Head, Vec<Diagnostic>> {
    let &Job {
        chart,
        kit,
        plan,
        turn,
        left,
        right,
        styles: Styles { ref note, .. },
        ref name,
        ..
    } = job;
    let margin = kit.spacing.margin;
    let named = job.named();
    let one = |d: Diagnostic| vec![d];
    // Room above the plot.
    let line = up(note.line_height);
    let mut plot_top = top.saturating_add(8 * U);
    // The line of keys belongs to the subtitle: right under it, with the room below.
    let mut keys = Vec::new();
    // Where the chart's box starts: at the keys, when they rise into the gap below the head.
    let mut box_top = top;
    if named && plan.naming == Naming::Key {
        let gap = up(kit.spacing.title_gap);
        // Without a subtitle there is only the title to sit under, whose capitals are large:
        // half the gap stays.
        let under = match &chart.subtitle {
            Some(_) => gap,
            None if top > margin.top => gap >> 1,
            None => 0,
        };
        let (mut x, mut y) = (left, top.saturating_sub(under).saturating_add(4 * U));
        box_top = down(y);
        for set in names.iter().filter_map(|n| n.first()) {
            let wide = set.width().saturating_add(KEY).saturating_add(6 * U);
            if x > left && x.saturating_add(wide) > right {
                x = left;
                y = y.saturating_add(line);
            }
            keys.push((x, y));
            x = x.saturating_add(wide).saturating_add(16 * U);
        }
        plot_top = y
            .saturating_add(line)
            .saturating_add(gap)
            .saturating_add(4 * U);
    }
    if let Some(title) = &chart.y.title {
        let written = sheet
            .set(&title.value, note, &title.path, title.span)
            .map_err(one)?;
        let y = top.saturating_add(baseline(&written, note));
        let deep = line_box(&written, note);
        let what = ItemRef::Chart(name.clone(), ChartPart::YTitle);
        sheet.label(written, At::Left, left, y, kit.palette.muted, Some(0), what);
        plot_top = plot_top.saturating_add(up(deep).saturating_add(8 * U));
    }
    // The title of the category axis heads the names of lying bars and stands under those of
    // standing ones.
    let mut under_title = None;
    let mut title_room = 0;
    if let Some(title) = &chart.x.title {
        let written = sheet
            .set(&title.value, note, &title.path, title.span)
            .map_err(one)?;
        let deep = up(line_box(&written, note)).saturating_add(4 * U);
        if turn.across {
            let y = plot_top.saturating_add(baseline(&written, note));
            let what = ItemRef::Chart(name.clone(), ChartPart::XTitle);
            sheet.label(written, At::Left, left, y, kit.palette.muted, Some(0), what);
            plot_top = plot_top.saturating_add(deep);
        } else {
            title_room = deep;
            under_title = Some(written);
        }
    }
    Ok(Head {
        plot_top,
        box_top,
        keys,
        under_title,
        title_room,
    })
}

/// The value axis: its ticks as set and as written, and the ends of what it shows.
pub(super) struct ValueAxis {
    pub(super) ticks: Vec<(i128, Set)>,
    pub(super) written: Vec<String>,
    pub(super) low: i128,
    pub(super) high: i128,
}

/// The value axis of a try that draws it, else the ends of what is shown.
pub(super) fn value_axis(job: &Job<'_>, sheet: &Sheet<'_>) -> Result<ValueAxis, Vec<Diagnostic>> {
    let &Job {
        chart,
        plan,
        extent: Extent { low, high, .. },
        styles: Styles { ref note, .. },
        ..
    } = job;
    // Room at the sides.
    let mut ticks = Vec::new();
    let mut axis = Vec::new();
    let (mut low_end, mut high_end) = (low, high);
    let from = chart.y.from.as_ref().map(|n| n.value.parts());
    let to = chart.y.to.as_ref().map(|n| n.value.parts());
    if plan.axis {
        let step = scale::axis_step(
            (low, high.max(low.saturating_add(1))),
            from.is_some(),
            to.is_some(),
            6,
            crate::place::yaxis::steps_that_fit(chart),
            crate::place::yaxis::grain(chart),
        );
        low_end = from.unwrap_or_else(|| low.div_euclid(step.max(1)).saturating_mul(step));
        high_end = to.unwrap_or_else(|| scale::up(high, step).saturating_mul(step));
        let decimals = Number::from_parts(step).map_or(0, Number::places);
        let mut all = scale::multiples(low_end, high_end, step)
            .into_iter()
            .peekable();
        while let Some(tick) = all.next() {
            let text = Number::from_parts(tick)
                .map_or_else(String::new, |v| scale::minus(&v.written(decimals)));
            // A unit is seen at least once: on the last label of the axis.
            let shown = if all.peek().is_none() {
                with_unit(chart, text.clone())
            } else {
                text.clone()
            };
            let mut written = set_text(job, sheet, &shown, note)?;
            written.even(sheet.measure, &shown, note);
            ticks.push((tick, written));
            axis.push(text);
        }
    } else {
        low_end = from.unwrap_or(low_end);
        high_end = to.unwrap_or(high_end);
    }
    if high_end <= low_end {
        high_end = low_end.saturating_add(Number::ONE.parts());
    }
    Ok(ValueAxis {
        ticks,
        written: axis,
        low: low_end,
        high: high_end,
    })
}

/// The category names, the room each has and the lines of the most.
pub(super) struct Categories {
    pub(super) texts: Texts,
    pub(super) room: i32,
    pub(super) lines: i32,
}

/// The category names beside a value axis whose labels are `tick_width` wide.
pub(super) fn categories(
    job: &Job<'_>,
    sheet: &Sheet<'_>,
    tick_width: i32,
) -> Result<Categories, Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        turn,
        counts: Counts { count, .. },
        left,
        width,
        right,
        ref name,
        styles: Styles { ref note, .. },
        ..
    } = job;
    // The category axis's labels.
    let categories: &[String] = match &chart.x.values {
        XColumn::Names(all) => all,
        XColumn::Numbers(_) | XColumn::Times { .. } => &[],
    };
    let room_for_names = |w: i32| w.saturating_sub(left).saturating_mul(2).div_euclid(5);
    let category_room = if turn.across {
        room_for_names(right)
    } else {
        width
            .saturating_sub(tick_width)
            .checked_div(count)
            .unwrap_or(0)
            .saturating_sub(8 * U)
    };
    let mut texts = Texts {
        categories: Vec::new(),
        widest: 0,
    };
    for category in categories {
        // A category is data: in a figure with math its dollar sign is still one.
        let category = if figure.settings.math {
            Cow::Owned(literal(category))
        } else {
            Cow::Borrowed(category.as_str())
        };
        let sets = wrapped(sheet, &category, note, category_room, chart)?;
        texts.widest = sets.iter().map(Set::width).fold(texts.widest, i32::max);
        texts.categories.push(sets);
    }
    // Category names are never turned, thinned or cut: where they do not fit, say so.
    if !turn.across && texts.widest > category_room {
        let units = |v: i32| v.saturating_add(U - 1).div_euclid(U);
        let message = format!(
            "chart.{name}: the category names are up to {} units wide and each of {count} \
             categories has {}; set `horizontal = true`, shorten them or give a larger `size`.",
            units(texts.widest),
            units(category_room.max(0)),
        );
        let mut diagnostic = Diagnostic::new(Code::G002, message);
        diagnostic
            .subjects
            .push(figure.subject(None, &chart.name.path, chart.name.span));
        return Err(vec![diagnostic]);
    }
    let lines_of = if texts.categories.iter().any(|c| c.len() > 1) {
        2
    } else {
        1
    };

    Ok(Categories {
        texts,
        room: category_room,
        lines: lines_of,
    })
}
