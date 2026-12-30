//! The bars themselves: how thick they are, where each starts and ends, and their paint.

use std::collections::BTreeSet;
use tympan_model::chart::Number;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::OpKind;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, ItemRef};

use super::head::ValueAxis;
use super::job::{Counts, Job, Styles, Turn, corners};
use super::layout::Layout;
use super::names::centred;
use super::texts::Words;
use super::{KEY, THICK, THICK_GROUPED, WIDEST, WIDEST_GROUPED};
use crate::place::colors::role;
use crate::place::frame::baseline;
use crate::place::geometry::{U, down, mix, up};
use crate::place::groups::level_group;
use crate::place::look::{LEVEL, LEVEL_DASH};
use crate::place::sheet::{At, Sheet};
use crate::place::span;
use crate::scale;

/// How far a value reaches from zero along `length`, on whole units.
pub(super) struct Scale {
    pub(super) low: i128,
    pub(super) high: i128,
    /// The coordinate of zero.
    pub(super) zero: i32,
    pub(super) length: i32,
    /// Values grow towards smaller coordinates, as they do upwards.
    pub(super) upward: bool,
}

impl Scale {
    pub(super) fn at(&self, value: i128) -> i32 {
        let from_low = scale::along(value, self.low, self.high, self.length).unwrap_or(0);
        let of_zero = scale::along(0, self.low, self.high, self.length).unwrap_or(0);
        let from_zero = from_low.saturating_sub(of_zero);
        let place = if self.upward {
            self.zero.saturating_sub(from_zero)
        } else {
            self.zero.saturating_add(from_zero)
        };
        down(place.saturating_add(U >> 1))
    }
}

/// One bar, or one part of a pile.
#[derive(Clone, Copy)]
pub(super) struct Bar {
    pub(super) series: usize,
    pub(super) row: usize,
    pub(super) value: Number,
    /// Its place along the categories.
    pub(super) c0: i32,
    pub(super) c1: i32,
    /// Its ends along the values: the one towards zero first.
    pub(super) near: i32,
    pub(super) far: i32,
}

impl Bar {
    pub(super) fn middle(&self) -> i32 {
        self.c0.saturating_add(self.c1) >> 1
    }
}

/// Every bar of the plot, with what placed them.
pub(super) struct Piles {
    pub(super) all: Vec<Bar>,
    pub(super) shapes: Vec<Rect>,
    pub(super) values_at: Scale,
    /// The room of each category, and the thickness of a bar.
    pub(super) pitch: i32,
    pub(super) thick: i32,
    pub(super) zero: i32,
}

/// The bars of the values of `axis` in the plot of `layout`, or G002 where they do not fit.
pub(super) fn piles(
    job: &Job<'_>,
    words: &Words,
    axis: &ValueAxis,
    layout: &Layout,
) -> Result<Piles, Vec<Diagnostic>> {
    let &Job {
        turn,
        stack,
        counts:
            Counts {
                count,
                beside,
                inners,
                ..
            },
        ..
    } = job;
    let &Layout {
        c_start,
        c_end,
        v_start,
        v_end,
        ..
    } = layout;
    // Each category's room, and the bars in it.
    let pitch = down(
        c_end
            .saturating_sub(c_start)
            .checked_div(count)
            .unwrap_or(0),
    );
    let thick = thickness(job, layout, pitch)?;
    let group = beside.saturating_mul(thick).saturating_add(inners);
    let (low_end, high_end) = (axis.low, axis.high);
    let lead = down(pitch.saturating_sub(group) >> 1);
    let length = v_end.saturating_sub(v_start).abs();
    let of_zero = scale::along(0, low_end, high_end, length).unwrap_or(0);
    let zero = if turn.across {
        v_start.saturating_add(of_zero)
    } else {
        v_end.saturating_sub(of_zero)
    };
    let values_at = Scale {
        low: low_end,
        high: high_end,
        zero: down(zero.saturating_add(U >> 1)),
        length,
        upward: !turn.across,
    };
    let zero = values_at.zero;

    let room = Room {
        first: c_start.saturating_add(lead),
        pitch,
        thick,
    };
    let mut all = bars(job, &words.bars, &values_at, room);
    if stack {
        part_piles(&mut all);
    }
    let shapes: Vec<Rect> = all
        .iter()
        .map(|b| turn.rect(b.c0, b.c1, b.near, b.far))
        .collect();
    Ok(Piles {
        all,
        shapes,
        values_at,
        pitch,
        thick,
        zero,
    })
}

/// How thick a bar is in categories `pitch` apart, or G002 where the bars do not fit.
fn thickness(job: &Job<'_>, layout: &Layout, pitch: i32) -> Result<i32, Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        turn,
        counts:
            Counts {
                count,
                beside,
                inners,
                ..
            },
        ref name,
        ..
    } = job;
    let &Layout { v_start, v_end, .. } = layout;
    let widest = if turn.across {
        if beside > 1 { THICK_GROUPED } else { THICK }
    } else if beside > 1 {
        WIDEST_GROUPED
    } else {
        WIDEST
    };
    let parts = if turn.across { 70 } else { 62 };
    let share = pitch.saturating_mul(parts).div_euclid(100);
    let thick = down(
        share
            .saturating_sub(inners)
            .checked_div(beside)
            .unwrap_or(0)
            .min(widest),
    );
    if thick < 2 * U || v_end.saturating_sub(v_start).saturating_abs() < 16 * U {
        let message = format!(
            "chart.{name}: {count} categories of {beside} bars do not fit; give the chart a \\
             larger `size`{}.",
            if turn.across {
                ""
            } else {
                " or set `horizontal = true`"
            }
        );
        let mut diagnostic = Diagnostic::new(Code::G002, message);
        diagnostic
            .subjects
            .push(figure.subject(None, &chart.name.path, chart.name.span));
        return Err(vec![diagnostic]);
    }
    Ok(thick)
}

/// Where the bars of a category stand along it.
#[derive(Clone, Copy)]
struct Room {
    /// The near edge of the first category's first bar.
    first: i32,
    pitch: i32,
    thick: i32,
}

/// A bar for each value of `which`, from zero, or on the pile below it in a stack.
fn bars(job: &Job<'_>, which: &[(usize, usize)], values_at: &Scale, room: Room) -> Vec<Bar> {
    let &Job {
        chart,
        stack,
        counts: Counts { inner, .. },
        ..
    } = job;
    let Room {
        first,
        pitch,
        thick,
    } = room;
    let zero = values_at.zero;
    let mut all: Vec<Bar> = Vec::with_capacity(which.len());
    let mut piles = (0_i128, 0_i128);
    let mut last_row = usize::MAX;
    for &(n, row) in which {
        let Some(value) = chart
            .series
            .get(n)
            .and_then(|s| s.values.get(row).copied().flatten())
        else {
            continue;
        };
        if row != last_row {
            piles = (0, 0);
            last_row = row;
        }
        let at = i32::try_from(row).unwrap_or(0);
        let start = first.saturating_add(at.saturating_mul(pitch));
        let slot = if stack {
            0
        } else {
            i32::try_from(n).unwrap_or(0)
        };
        let c0 = start.saturating_add(slot.saturating_mul(thick.saturating_add(inner)));
        let (near, far) = if stack {
            // The ends come from the exact sums, so the parts meet and reach the total.
            let pile = if value.parts() < 0 {
                &mut piles.1
            } else {
                &mut piles.0
            };
            let from = *pile;
            *pile = pile.saturating_add(value.parts());
            (values_at.at(from), values_at.at(*pile))
        } else {
            let mut far = values_at.at(value.parts());
            // A value too small to see still has a sliver on its side of zero.
            if far == zero && value.parts() != 0 {
                let outward = if (value.parts() > 0) == values_at.upward {
                    U.saturating_neg()
                } else {
                    U
                };
                far = zero.saturating_add(outward);
            }
            (zero, far)
        };
        all.push(Bar {
            series: n,
            row,
            value,
            c0,
            c1: c0.saturating_add(thick),
            near,
            far,
        });
    }
    all
}

/// A hairline of paper parts the pieces of a pile. It is taken from the drawing of the piece
/// further out, so that every end stays where its exact sum puts it.
fn part_piles(all: &mut [Bar]) {
    let mut sides: BTreeSet<(usize, bool)> = BTreeSet::new();
    for bar in all {
        let further = !sides.insert((bar.row, bar.value.parts() < 0));
        let long = bar.far.saturating_sub(bar.near).saturating_abs();
        if further && long > 3 * U {
            let way = if bar.far < bar.near { -2 * U } else { 2 * U };
            bar.near = bar.near.saturating_add(way);
        }
    }
}

/// Where the lines across the plot stop, and where the one the bars stand on lies.
pub(super) struct Across {
    /// The plot's ends along the categories, a unit in from each.
    pub(super) ends: (i32, i32),
    pub(super) foot: i32,
}

impl Across {
    pub(super) fn of(job: &Job<'_>, piles: &Piles, layout: &Layout) -> Across {
        let upward = piles.values_at.upward;
        let (positive, zero) = (job.extent.positive, piles.zero);
        let half = U >> 1;
        // Lines stop a unit short of the plot's ends, so that their ink stays in the chart.
        let ends = (
            layout.c_start.saturating_add(U),
            layout.c_end.saturating_sub(U),
        );
        // Centred on the half unit beyond the bars' feet, so that it fills one pixel.
        let foot_line = if (positive && upward) || (!positive && !upward) {
            zero.saturating_add(half)
        } else {
            zero.saturating_sub(half)
        };
        Across {
            ends,
            foot: foot_line,
        }
    }

    /// The two ends of a line across the plot at `v`.
    pub(super) fn line(&self, turn: Turn, v: i32) -> ((i32, i32), (i32, i32)) {
        let ends = self.ends;
        if turn.across {
            ((v, ends.0), (v, ends.1))
        } else {
            ((ends.0, v), (ends.1, v))
        }
    }
}

/// The spans behind everything, with their names.
pub(super) fn spans(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    span_names: Vec<span::Name>,
    layout: &Layout,
    piles: &Piles,
) -> Result<(), Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        kit,
        turn,
        right,
        styles: Styles { ref strong, .. },
        ..
    } = job;
    let &Layout {
        c_start,
        names_edge,
        span_bounds,
        span_top,
        ref span_places,
        ..
    } = layout;
    let pitch = piles.pitch;
    // Bands behind the bars, then the bars, the zero line and the reference lines.
    for (span, fill) in chart.spans.iter().zip(span::tints(figure, chart, kit)?) {
        // Its categories' whole room, less a hair between neighbouring spans.
        let at = |v: i128| {
            let v = i32::try_from(v).unwrap_or(0);
            c_start.saturating_add(v.saturating_mul(pitch))
        };
        let (from, to) = span.x.value;
        let near = at(from).saturating_add(2 * U);
        let far = at(to.saturating_add(1)).saturating_sub(2 * U);
        let shape = if turn.across {
            turn.rect(near, far, names_edge, right)
        } else {
            turn.rect(near, far, span_bounds.0, span_bounds.1)
        };
        sheet.draw(OpKind::Polygon {
            points: corners(shape),
            fill,
        });
    }
    if turn.across {
        for name in span_names {
            let (from, to) = chart.spans.get(name.span).map_or((0, 0), |s| s.x.value);
            let halves = i32::try_from(from.saturating_add(to).saturating_add(1)).unwrap_or(0);
            let middle = c_start.saturating_add(halves.saturating_mul(pitch >> 1));
            let spot = centred(&name.set, At::Right, right.saturating_sub(4 * U), middle);
            let (side, x, y) = (spot.at, spot.x, spot.y);
            let at = chart.bands.len().saturating_add(name.span);
            let what = ItemRef::Chart(chart.name.value.clone(), ChartPart::Band(at));
            sheet.label(name.set, side, x, y, name.color, Some(0), what);
        }
    } else {
        span::label(
            sheet,
            chart,
            span_names,
            span_places,
            span_top,
            strong,
            |set| baseline(set, strong),
        );
    }
    Ok(())
}

/// The bands, the bars, the line they stand on and the reference lines; which op each series'
/// bars are.
pub(super) fn paint(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    piles: &Piles,
    layout: &Layout,
    across: &Across,
) -> Result<Vec<(usize, usize)>, Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        kit,
        turn,
        styles: Styles { base, ref hues, .. },
        ..
    } = job;
    let Piles {
        all,
        shapes,
        values_at,
        ..
    } = piles;
    let one = |d: Diagnostic| vec![d];
    let v_rect = |a: i32, b: i32| turn.rect(layout.c_start, layout.c_end, a, b);
    for band in &chart.bands {
        let color = role(figure, chart, kit, band.color.as_ref()).map_err(one)?;
        let (a, b) = band.y.value;
        sheet.draw(OpKind::Polygon {
            points: corners(v_rect(values_at.at(a.parts()), values_at.at(b.parts()))),
            fill: mix(kit.paper, color.line, 15),
        });
    }
    // Bars and keys are painted in the vivid tone of their lines. A chart that writes a value
    // inside a bar repaints them all in the tone made to hold it.
    let mut painted: Vec<(usize, usize)> = Vec::with_capacity(all.len());
    for (bar, &shape) in all.iter().zip(shapes) {
        let fill = hues.get(bar.series).map_or(kit.ink, |c| c.line);
        painted.push((sheet.ops.len(), bar.series));
        sheet.draw(OpKind::Polygon {
            points: corners(shape),
            fill,
        });
    }
    let (from_end, to_end) = across.line(turn, across.foot);
    sheet.rule(from_end, to_end, base);
    for (n, level) in chart.lines.iter().enumerate() {
        let color = role(figure, chart, kit, level.color.as_ref()).map_err(one)?;
        let ((x0, y0), (x1, y1)) = across.line(turn, values_at.at(level.y.value.parts()));
        sheet.draw(OpKind::Rule {
            from: Point { x: x0, y: y0 },
            to: Point { x: x1, y: y1 },
            width: LEVEL,
            color: color.line,
            group: level_group(chart, n),
            dash: Some(LEVEL_DASH),
        });
    }
    Ok(painted)
}

/// The squares of the line of keys, noted with the bars for their repainting.
pub(super) fn key_squares(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    keys: &[(i32, i32)],
    painted: &mut Vec<(usize, usize)>,
) {
    let line = up(job.styles.note.line_height);
    let hues = &job.styles.hues;
    // Keys.
    for (n, (&(x, y), color)) in keys.iter().zip(hues).enumerate() {
        let middle = y.saturating_add(line >> 1);
        let square = Rect {
            x0: x,
            y0: down(middle.saturating_sub(KEY >> 1)),
            x1: x.saturating_add(KEY),
            y1: down(middle.saturating_sub(KEY >> 1)).saturating_add(KEY),
        };
        painted.push((sheet.ops.len(), n));
        sheet.draw(OpKind::Polygon {
            points: corners(square),
            fill: color.line,
        });
    }
}

/// Repaints every bar and key in the tone made to hold a value written inside it.
pub(super) fn repaint(job: &Job<'_>, sheet: &mut Sheet<'_>, painted: Vec<(usize, usize)>) {
    for (at, series) in painted {
        if let Some(op) = sheet.ops.get_mut(at)
            && let OpKind::Polygon { fill, .. } = &mut op.kind
            && let Some(color) = job.styles.hues.get(series)
        {
            *fill = color.solid;
        }
    }
}
