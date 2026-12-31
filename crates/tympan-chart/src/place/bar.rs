//! Bars: one for each value, from zero, side by side or piled, standing or lying.
//!
//! Everything here is in terms of a category axis and a value axis; [`Turn`] says which way
//! each runs on the page. A bar's ends are places on whole units rounded from exact sums, so
//! the parts of a stack meet and add up to its total.

use tympan_kernel::{Item, Role};
use tympan_model::chart::Chart;
use tympan_model::diag::Diagnostic;
use tympan_model::figure::Figure;
use tympan_model::geom::Rect;
use tympan_model::id::{ItemRef, ItemTable};
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;
use tympan_model::text::Measure;

use self::data::check;
use self::head::{categories, head, value_axis};
use self::job::{Job, Missed, Naming, Plan};
use self::labels::{axis_labels, gridlines};
use self::layout::{Room, lying, standing, title_under};
use self::marks::marks;
use self::names::{Named, level_names, series_names};
use self::paint::{Across, key_squares, paint, repaint, spans};
use self::piles::piles;
use self::texts::words;
use self::values::{Ground, values};
use crate::place::frame::{box_rect, source_line, titles};
use crate::place::geometry::{NOWHERE, U, up};
use crate::place::sheet::obstacles::Obstacles;
use crate::place::sheet::{Sheet, finished};
use crate::place::span;

mod data;
mod head;
mod job;
mod labels;
mod layout;
mod piles;
mod texts;
mod values;

pub(crate) use data::{fills, totalled};
mod marks;
mod names;
mod paint;

/// The most one bar is thick, alone and beside others of its group.
const WIDEST: i32 = 72 * U;
const WIDEST_GROUPED: i32 = 48 * U;
/// Between the bars of one group.
const INNER: i32 = 2 * U;
/// A lying bar, alone and beside others.
const THICK: i32 = 24 * U;
const THICK_GROUPED: i32 = 17 * U;
/// From a bar's end to its value.
const GAP: i32 = 6 * U;
/// The side of a key's square.
const KEY: i32 = 9 * U;

pub(super) fn place(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    check(figure, chart)?;
    let mut plan = Plan {
        axis: !chart.bars.values,
        naming: Naming::Direct,
    };
    loop {
        let (placed, missed) = drawn(figure, chart, kit, measure, plan)?;
        let standing = !chart.bars.horizontal && !chart.bars.stack;
        let naming = match plan.naming {
            Naming::Direct if missed.name && standing => Naming::Wrapped,
            Naming::Direct | Naming::Wrapped if missed.name => Naming::Key,
            same @ (Naming::Direct | Naming::Wrapped | Naming::Key) => same,
        };
        let next = Plan {
            axis: plan.axis || missed.value,
            naming,
        };
        if next.axis == plan.axis && next.naming == plan.naming {
            return Ok(placed);
        }
        plan = next;
    }
}

/// One drawing with `plan`.
fn drawn(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    measure: &dyn Measure,
    plan: Plan,
) -> Result<(Placed, Missed), Vec<Diagnostic>> {
    let mut missed = Missed::default();
    let mut sheet = Sheet {
        figure,
        measure,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let job = Job::of(figure, chart, kit, plan)?;
    let margin = kit.spacing.margin;
    sheet.table.push(ItemRef::Box(job.name.clone()));
    sheet.items.push(Item {
        role: Role::Box,
        rect: NOWHERE,
        slot: NOWHERE,
        parent: None,
        edge: None,
    });
    let (top, title_width) = titles(
        &mut sheet,
        figure,
        (&chart.name.value, chart.subtitle.as_ref()),
        kit,
        &job.styles.note,
    )?;
    let left = job.left;

    // Every text, before any place is chosen.
    let mut words = words(&job, &sheet)?;
    let mut head = head(&job, &mut sheet, &words.names, top)?;
    let mut axis = value_axis(&job, &sheet)?;
    let tick_width = axis.ticks.iter().map(|(_, s)| s.width()).max().unwrap_or(0);
    let categories = categories(&job, &sheet, tick_width)?;

    // The names of spans: in rows over standing bars, in a column beside lying ones.
    let span_names = span::names(&sheet, figure, chart, kit, &job.styles.strong)?;
    let span_column = span_names.iter().map(|n| n.set.width()).max().unwrap_or(0);
    let room = Room {
        words: &words,
        categories: &categories,
        span_column,
        tick_width,
    };
    let layout = if job.turn.across {
        lying(&job, &room, &head, top)?
    } else {
        standing(&job, &room, &span_names, &head, top)?
    };
    title_under(&job, &mut sheet, &mut head, &layout);
    let frame = Rect {
        x0: left,
        y0: head.box_top,
        x1: job.right,
        y1: layout.frame_bottom,
    };
    let canvas = Rect {
        x0: 0,
        y0: 0,
        x1: up(frame
            .x1
            .max(left.saturating_add(title_width))
            .saturating_add(margin.right)),
        y1: up(frame.y1.saturating_add(margin.bottom)),
    };
    if let Some(item) = sheet.items.first_mut() {
        item.rect = box_rect(figure, frame, canvas, margin, title_width);
        item.slot = item.rect;
    }

    let piles = piles(&job, &words, &axis, &layout)?;
    spans(&job, &mut sheet, span_names, &layout, &piles)?;
    let across = Across::of(&job, &piles, &layout);
    let mut painted = paint(&job, &mut sheet, &piles, &layout, &across)?;
    key_squares(&job, &mut sheet, &head.keys, &mut painted);
    let gridded: Vec<i128> = axis.ticks.iter().map(|(tick, _)| *tick).collect();
    let ticks = std::mem::take(&mut axis.ticks);
    axis_labels(&job, &mut sheet, categories.texts, ticks, &piles, &layout);

    // Values: past the bar's end, else just within it; a part of a pile within its own.
    let plot = Rect {
        x0: left,
        y0: top,
        x1: job.right,
        y1: layout.frame_bottom,
    };
    let value_ends = if chart.bars.values {
        let ground = Ground {
            job: &job,
            piles: &piles,
            lines: Obstacles::of(&sheet.ops, canvas.x1),
            plot,
        };
        let texts = (
            std::mem::take(&mut words.values),
            std::mem::take(&mut words.totals),
        );
        let written = values(&ground, &mut sheet, texts, &mut missed);
        if written.inside {
            repaint(&job, &mut sheet, painted);
        }
        written.ends
    } else {
        piles.all.iter().map(|b| b.far).collect()
    };

    let named = Named {
        job: &job,
        piles: &piles,
        layout: &layout,
        value_ends,
        canvas,
        plot,
    };
    // Names of the series, on their bars where each has a place, and of the keys.
    series_names(
        &named,
        &mut sheet,
        words.names,
        &head.keys,
        &mut words.levels,
        &mut missed,
    );
    level_names(&named, &mut sheet, words.levels);
    marks(&named, &mut sheet, words.marked);
    if plan.axis {
        gridlines(&job, &mut sheet, &gridded, &piles.values_at, &across);
    }

    // The first category's tint starts a hair inside the plot.
    let edge = layout.c_start.saturating_add(2 * U);
    span::starts(&mut sheet, figure, chart, kit, &[edge])?;
    let named = (&chart.name.value, chart.source.as_ref());
    let canvas = source_line(&mut sheet, figure, named, kit, canvas)?;
    let placed = finished(sheet, canvas, kit)?;
    Ok((placed.with_axis(axis.written), missed))
}
