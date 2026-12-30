//! What one drawing of a chart is made with, and the head of it: the titles, the keys, the box
//! and the value axis's range.

use tympan_model::chart::Chart;
use tympan_model::diag::Diagnostic;
use tympan_model::figure::Figure;
use tympan_model::geom::Rect;
use tympan_model::id::Name;
use tympan_model::kit::{ColorRole, Kit, Rgb8, TextStyle};

use super::Need;
use crate::place::colors::colors;
use crate::place::frame::{box_rect, tabular, titles};
use crate::place::geometry::{mix, up};
use crate::place::look::SIZE;
use crate::place::scatter;
use crate::place::sheet::Sheet;
use crate::place::stack;
use crate::place::yaxis::{Range, range, steps_that_fit};
use crate::scale;

/// What every step of one drawing reads.
pub(super) struct Job<'a> {
    pub(super) figure: &'a Figure,
    pub(super) chart: &'a Chart,
    pub(super) kit: &'a Kit,
    pub(super) note: TextStyle,
    pub(super) edge: TextStyle,
    pub(super) strong: TextStyle,
    /// The `panel` colour, which gridlines are mixed from.
    pub(super) panel: Rgb8,
    /// The colours of the gridlines and of the line under them all.
    pub(super) grid: Rgb8,
    pub(super) base: Rgb8,
    pub(super) name: Name,
    pub(super) stacked: bool,
    /// The chart's width as its texts are judged against it.
    pub(super) across_chart: i32,
}

impl<'a> Job<'a> {
    pub(super) fn of(figure: &'a Figure, chart: &'a Chart, kit: &'a Kit) -> Job<'a> {
        let text = &kit.typography.text;
        let note = tabular(&text.note);
        let edge = tabular(&text.edge);
        // The approved look: gridlines faint, the line under them all darker, end names bold.
        let panel = kit
            .palette
            .colors
            .iter()
            .find(|(n, _)| n.as_str() == "panel");
        let panel = panel.map_or(kit.palette.muted, |(_, role)| role.line);
        let grid = mix(kit.palette.paper, panel, 55);
        let base = mix(kit.palette.paper, kit.palette.muted, 60);
        let mut strong = edge.clone();
        strong.weight = 700;
        Job {
            figure,
            chart,
            kit,
            note,
            edge,
            strong,
            panel,
            grid,
            base,
            name: chart.name.value.clone(),
            stacked: stack::is(chart),
            across_chart: up(chart.layout.size.as_ref().map_or(SIZE, |s| s.value).0),
        }
    }
}

/// What is settled before any other text: the colours, the keys, the box and the range.
pub(super) struct Head {
    pub(super) hues: Vec<ColorRole>,
    pub(super) frame: Rect,
    pub(super) canvas: Rect,
    /// Where the chart starts below its title, subtitle and keys.
    pub(super) foot: i32,
    pub(super) y: Range,
    pub(super) points: Vec<i128>,
}

/// Sets the titles and keys and measures the chart's box, item 0.
pub(super) fn head(
    job: &Job<'_>,
    sheet: &mut Sheet<'_>,
    need: &Need,
) -> Result<(Head, scatter::Keys), Vec<Diagnostic>> {
    let &Job {
        figure,
        chart,
        kit,
        ref note,
        ref strong,
        ..
    } = job;
    let one = |d: Diagnostic| vec![d];
    let margin = kit.spacing.margin;
    let (width, height) = chart.layout.size.as_ref().map_or(SIZE, |s| s.value);
    let (width, height) = (up(width), up(height));
    let left = margin.left;
    let (top, title_width) = titles(
        sheet,
        figure,
        (&chart.name.value, chart.subtitle.as_ref()),
        kit,
        note,
    )?;
    let hues = colors(figure, chart, kit).map_err(one)?;
    // Points are named in a line of keys right under the subtitle.
    let within = (left, left.saturating_add(width));
    let keys = scatter::keys(sheet, (figure, chart, kit), (strong, note), top, within)?;
    let (box_top, head) = keys.span(top);
    let frame = Rect {
        x0: left,
        y0: box_top,
        x1: left.saturating_add(width),
        // The keys take no height from a plot whose size nobody stated.
        y1: if chart.layout.size.is_none() {
            head
        } else {
            top
        }
        .saturating_add(height),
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

    let y = range(figure, chart, need, 6, steps_that_fit(chart))?;
    let points = scale::points(&chart.x.values);
    let head_of_chart = Head {
        hues,
        frame,
        canvas,
        foot: head,
        y,
        points,
    };
    Ok((head_of_chart, keys))
}
