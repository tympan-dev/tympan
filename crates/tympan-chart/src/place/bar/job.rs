//! One try at a bar chart: what it was asked with and what every step of it reads.

use tympan_model::chart::Chart;
use tympan_model::diag::Diagnostic;
use tympan_model::figure::Figure;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::Name;
use tympan_model::kit::{ColorRole, Kit, Rgb8, TextStyle};

use super::INNER;
use super::data::span;
use crate::place::colors::colors;
use crate::place::frame::{tabular, too_wide};
use crate::place::geometry::{mix, up};
use crate::place::look::SIZE;

/// Which way the axes run.
#[derive(Clone, Copy)]
pub(super) struct Turn {
    /// Categories down the left, values across.
    pub(super) across: bool,
}

impl Turn {
    /// The rectangle from `(c0, v0)` to `(c1, v1)`, where `c` runs along the categories and `v`
    /// is a coordinate along the values.
    pub(super) fn rect(self, c0: i32, c1: i32, v0: i32, v1: i32) -> Rect {
        let (v0, v1) = (v0.min(v1), v0.max(v1));
        if self.across {
            Rect {
                x0: v0,
                y0: c0,
                x1: v1,
                y1: c1,
            }
        } else {
            Rect {
                x0: c0,
                y0: v0,
                x1: c1,
                y1: v1,
            }
        }
    }
}

pub(super) fn corners(r: Rect) -> Vec<Point> {
    [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)]
        .into_iter()
        .map(|(x, y)| Point { x, y })
        .collect()
}

/// How the series are named.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Naming {
    /// On their bars, each name on one line.
    Direct,
    /// Over standing bars, each name on two lines.
    Wrapped,
    /// In a line of keys.
    Key,
}

/// What one try is made with.
#[derive(Clone, Copy)]
pub(super) struct Plan {
    /// The value axis and its gridlines are drawn.
    pub(super) axis: bool,
    pub(super) naming: Naming,
}

/// What one try could not do.
#[derive(Default)]
pub(super) struct Missed {
    /// A value was left out.
    pub(super) value: bool,
    /// A series could not be named on its bars.
    pub(super) name: bool,
}

/// How many there are of what stands along the categories.
pub(super) struct Counts {
    /// How many categories and series there are, and how many bars stand beside each other.
    pub(super) count: i32,
    pub(super) series: i32,
    pub(super) beside: i32,
    /// The room between the bars of one group, and all of it in a group.
    pub(super) inner: i32,
    pub(super) inners: i32,
}

/// The text styles and colours of one drawing.
pub(super) struct Styles {
    pub(super) note: TextStyle,
    pub(super) edge: TextStyle,
    pub(super) strong: TextStyle,
    /// The colours of the gridlines and of the line the bars stand on.
    pub(super) grid: Rgb8,
    pub(super) base: Rgb8,
    pub(super) hues: Vec<ColorRole>,
}

/// What the values span, and which way they run.
pub(super) struct Extent {
    /// The ends of the values, zero included.
    pub(super) low: i128,
    pub(super) high: i128,
    pub(super) negative: bool,
    pub(super) positive: bool,
    /// A value or total hangs under the lowest bar.
    pub(super) hangs: bool,
}

/// What every step of one drawing reads.
pub(super) struct Job<'a> {
    pub(super) figure: &'a Figure,
    pub(super) chart: &'a Chart,
    pub(super) kit: &'a Kit,
    pub(super) plan: Plan,
    pub(super) turn: Turn,
    pub(super) stack: bool,
    pub(super) counts: Counts,
    pub(super) name: Name,
    pub(super) styles: Styles,
    pub(super) left: i32,
    pub(super) width: i32,
    pub(super) right: i32,
    pub(super) extent: Extent,
}

impl<'a> Job<'a> {
    pub(super) fn of(
        figure: &'a Figure,
        chart: &'a Chart,
        kit: &'a Kit,
        plan: Plan,
    ) -> Result<Job<'a>, Vec<Diagnostic>> {
        let one = |d: Diagnostic| vec![d];
        let margin = kit.spacing.margin;
        let note = tabular(&kit.typography.text.note);
        let edge = kit.typography.text.edge.clone();
        let mut strong = edge.clone();
        strong.weight = 700;
        let panel = kit
            .palette
            .colors
            .iter()
            .find(|(n, _)| n.as_str() == "panel");
        let panel = panel.map_or(kit.palette.muted, |(_, role)| role.line);
        let grid = mix(kit.palette.paper, panel, 55);
        let base = mix(kit.palette.paper, kit.palette.muted, 60);
        let turn = Turn {
            across: chart.bars.horizontal,
        };
        let stack = chart.bars.stack;
        let hues = colors(figure, chart, kit).map_err(one)?;
        let count = i32::try_from(chart.x.values.len())
            .unwrap_or(i32::MAX)
            .max(1);
        let series = i32::try_from(chart.series.len()).unwrap_or(1).max(1);
        let beside = if stack { 1 } else { series };
        let inner = if beside > 1 { INNER } else { 0 };
        let inners = beside.saturating_sub(1).saturating_mul(inner);

        let left = margin.left;
        let width = up(chart.layout.size.as_ref().map_or(SIZE.0, |s| s.value.0));
        let right = left.saturating_add(width);
        let (low, high) = span(chart);
        let negative = low < 0;
        let positive = high > 0 || !negative;
        // A value or total hangs under the lowest bar, except inside a stack that also rises.
        let hangs = chart.bars.values
            && negative
            && (!chart.bars.stack
                || (0..chart.x.values.len()).any(|row| {
                    let mut pile = chart
                        .series
                        .iter()
                        .filter_map(|s| s.values.get(row).copied().flatten());
                    pile.clone().all(|v| v.parts() <= 0) && pile.any(|v| v.parts() < 0)
                }));

        Ok(Job {
            figure,
            chart,
            kit,
            plan,
            turn,
            stack,
            counts: Counts {
                count,
                series,
                beside,
                inner,
                inners,
            },
            name: chart.name.value.clone(),
            styles: Styles {
                note,
                edge,
                strong,
                grid,
                base,
                hues,
            },
            left,
            width,
            right,
            extent: Extent {
                low,
                high,
                negative,
                positive,
                hangs,
            },
        })
    }

    /// The G002 for a text too wide for the chart.
    pub(super) fn too_long(&self, text_width: i32) -> Vec<Diagnostic> {
        vec![too_wide(
            self.figure,
            (&self.chart.name.path, self.chart.span),
            text_width,
            self.width,
            false,
        )]
    }

    /// Whether the series need naming.
    pub(super) fn named(&self) -> bool {
        self.counts.series > 1
    }
}
