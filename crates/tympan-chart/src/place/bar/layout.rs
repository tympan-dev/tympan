//! Where the plot lies: along the categories and along the values.

use tympan_model::diag::Diagnostic;
use tympan_model::id::{ChartPart, ItemRef};

use super::head::{Categories, Head};
use super::job::{Counts, Extent, Job, Naming, Styles};
use super::texts::Words;
use super::{GAP, THICK, THICK_GROUPED};
use crate::place::frame::baseline;
use crate::place::geometry::{U, down, up};
use crate::place::look::SIZE;
use crate::place::sheet::{At, Sheet};
use crate::place::span;

/// The names beside and above the plot, as the layout weighs them.
pub(super) struct Room<'a> {
    pub(super) words: &'a Words,
    pub(super) categories: &'a Categories,
    pub(super) span_column: i32,
    pub(super) tick_width: i32,
}

/// The plot's extent, and what a span's tint needs from the layout.
pub(super) struct Layout {
    pub(super) c_start: i32,
    pub(super) c_end: i32,
    pub(super) v_start: i32,
    pub(super) v_end: i32,
    pub(super) frame_bottom: i32,
    /// Where the rows of span names start, and each name's place in them.
    pub(super) span_top: i32,
    pub(super) span_places: Vec<(i32, usize)>,
    /// What a span's tint covers from top to bottom under standing bars.
    pub(super) span_bounds: (i32, i32),
    /// Where a lying span's tint starts.
    pub(super) names_edge: i32,
}

/// The column a standing chart keeps at its right, for the names of a pile, of lines and of
/// bands.
pub(super) fn right_column(job: &Job<'_>, words: &Words) -> i32 {
    if job.turn.across {
        0
    } else if right_names(job) {
        words.level_width.max(words.name_width)
    } else {
        words.level_width.max(0)
    }
}

/// Whether a standing pile is named in a column at its right.
pub(super) fn right_names(job: &Job<'_>) -> bool {
    !job.turn.across && job.stack && job.named() && job.plan.naming != Naming::Key
}

/// The room a value takes past the end of its bar.
pub(super) fn value_room(job: &Job<'_>, words: &Words) -> i32 {
    if job.chart.bars.values {
        words.value_width.saturating_add(GAP)
    } else {
        0
    }
}

/// The plot of lying bars below `plot_top`.
pub(super) fn lying(
    job: &Job<'_>,
    room: &Room<'_>,
    head: &Head,
    top: i32,
) -> Result<Layout, Vec<Diagnostic>> {
    let &Job {
        chart,
        plan,
        stack,
        counts:
            Counts {
                count,
                beside,
                inners,
                ..
            },
        left,
        right,
        extent: Extent {
            negative, positive, ..
        },
        ..
    } = job;
    let &Room {
        words,
        categories,
        span_column,
        tick_width,
    } = room;
    let named = job.named();
    let widest = categories.texts.widest;
    let lines_of = categories.lines;
    let levels = &words.levels;
    let mut plot_top = head.plot_top;
    let line = up(job.styles.note.line_height);
    let value_room = value_room(job, words);
    let after_names = if named && !stack && plan.naming != Naming::Key {
        words.name_width.saturating_add(GAP)
    } else {
        0
    };
    let marks_after = if words.marked.is_empty() {
        0
    } else {
        words.mark_width.saturating_add(14 * U)
    };
    let names_edge = left.saturating_add(widest).saturating_add(4 * U);
    if widest > categories.room {
        return Err(job.too_long(widest));
    }
    let names_end = left.saturating_add(widest);
    let mut x0 = names_end.saturating_add(10 * U);
    if negative {
        x0 = x0.saturating_add(value_room);
    }
    let x1 = right
        .saturating_sub(if positive {
            value_room.saturating_add(after_names).max(tick_width >> 1)
        } else {
            // The zero line stands at this end: its ink stays in the chart.
            (tick_width >> 1).max(U)
        })
        .saturating_sub(marks_after)
        .saturating_sub(if span_column > 0 {
            span_column.saturating_add(16 * U)
        } else {
            0
        });
    // Names of the lines stand above the plot, a row each.
    let rows = i32::try_from(levels.len()).unwrap_or(0);
    plot_top = plot_top.saturating_add(rows.saturating_mul(line));
    if stack && named && plan.naming != Naming::Key {
        plot_top = plot_top.saturating_add(line.saturating_add(6 * U));
    }
    let bottom_labels = if plan.axis {
        line.saturating_add(6 * U)
    } else {
        0
    };
    let thick = if beside > 1 { THICK_GROUPED } else { THICK };
    let group = beside.saturating_mul(thick).saturating_add(inners);
    let between = group.saturating_mul(2).div_euclid(5).clamp(12 * U, 28 * U);
    let pitch = group.saturating_add(between).max(if lines_of > 1 {
        line.saturating_mul(2).saturating_add(8 * U)
    } else {
        line.saturating_add(8 * U)
    });
    let natural = pitch.saturating_mul(count);
    let foot = match &chart.layout.size {
        Some(size) => top.saturating_add(up(size.value.1)),
        None => plot_top
            .saturating_add(natural)
            .saturating_add(bottom_labels),
    };
    let lowest = foot.saturating_sub(bottom_labels);
    Ok(Layout {
        c_start: plot_top,
        c_end: lowest,
        v_start: x0,
        v_end: x1,
        frame_bottom: foot,
        span_top: 0,
        span_places: Vec::new(),
        span_bounds: (0, 0),
        names_edge,
    })
}

/// The plot of standing bars below `plot_top`, with the rows of span names over it.
pub(super) fn standing(
    job: &Job<'_>,
    room: &Room<'_>,
    span_names: &[span::Name],
    head: &Head,
    top: i32,
) -> Result<Layout, Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        plan,
        stack,
        counts: Counts { count, .. },
        left,
        right,
        extent: Extent {
            positive, hangs, ..
        },
        styles: Styles { ref strong, .. },
        ..
    } = job;
    let &Room {
        words,
        categories,
        tick_width,
        ..
    } = room;
    let named = job.named();
    let marked = &words.marked;
    let lines_of = categories.lines;
    let title_room = head.title_room;
    let mut plot_top = head.plot_top;
    let line = up(job.styles.note.line_height);
    let column = right_column(job, words);
    let mut x0 = left;
    if plan.axis {
        x0 = x0.saturating_add(tick_width).saturating_add(10 * U);
    }
    let x1 = right.saturating_sub(if column > 0 {
        column.saturating_add(16 * U)
    } else {
        0
    });
    let height = up(chart.layout.size.as_ref().map_or(SIZE.1, |s| s.value.1));
    let frame_foot = top.saturating_add(height);
    let foot = frame_foot.saturating_sub(title_room);
    let bottom_labels = line.saturating_mul(lines_of).saturating_add(6 * U);
    let room = down(x1.saturating_sub(x0).checked_div(count).unwrap_or(0));
    let middle = |n: usize| {
        let (from, to) = chart.overlays.spans.get(n).map_or((0, 0), |s| s.x.value);
        let halves = from.saturating_add(to).saturating_add(1);
        let half = i128::from(room >> 1);
        x0.saturating_add(i32::try_from(halves.saturating_mul(half)).unwrap_or(0))
    };
    let (span_places, rows) = span::rows(figure, chart, span_names, middle, (x0, x1))?;
    let span_top = plot_top;
    if rows > 0 {
        let rows = i32::try_from(rows).unwrap_or(0);
        plot_top = plot_top
            .saturating_add(rows.saturating_mul(up(strong.line_height)))
            .saturating_add(8 * U);
    }
    let under_names = plot_top;
    // Names over the first group stand a line above its values.
    if named && !stack && plan.naming != Naming::Key {
        let tall = if plan.naming == Naming::Wrapped { 2 } else { 1 };
        plot_top = plot_top.saturating_add(line.saturating_mul(tall).saturating_add(4 * U));
    }
    if !marked.is_empty() {
        plot_top = plot_top.saturating_add(line.saturating_mul(2));
    }
    let room = if chart.bars.values { 18 * U } else { 0 };
    let head = if positive { room } else { 0 };
    // Below a value that hangs, the names keep the distance they have below the zero line.
    let tail = if hangs { 24 * U } else { 0 };
    let v0 = plot_top.saturating_add(head);
    let mut v1 = foot.saturating_sub(bottom_labels).saturating_sub(tail);
    // With nothing above zero, the names stand over the zero line.
    let mut v0 = v0;
    if !positive {
        v0 = plot_top.saturating_add(bottom_labels);
        // Room under the lowest tick's label, which is centred on the plot's end.
        let under = if plan.axis { line >> 1 } else { U };
        v1 = foot.saturating_sub(tail.max(under));
    }
    Ok(Layout {
        c_start: x0,
        c_end: x1,
        v_start: v0,
        v_end: v1,
        frame_bottom: frame_foot,
        span_top,
        span_places,
        span_bounds: (under_names, v0.max(v1)),
        names_edge: left
            .saturating_add(categories.texts.widest)
            .saturating_add(4 * U),
    })
}

/// Places the category axis's title under a standing chart's names, `title_room` above the
/// frame's foot.
pub(super) fn title_under(job: &Job<'_>, sheet: &mut Sheet<'_>, head: &mut Head, layout: &Layout) {
    let Some(written) = head.under_title.take() else {
        return;
    };
    let middle = layout.c_start.saturating_add(layout.c_end) >> 1;
    let y = layout
        .frame_bottom
        .saturating_sub(head.title_room)
        .saturating_add(2 * U)
        .saturating_add(baseline(&written, &job.styles.note));
    let what = ItemRef::Chart(job.name.clone(), ChartPart::XTitle);
    sheet.label(
        written,
        At::Centre,
        middle,
        y,
        job.kit.palette.muted,
        Some(0),
        what,
    );
}
