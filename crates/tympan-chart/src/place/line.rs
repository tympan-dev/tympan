//! A line, area or scatter chart in one plot.

use std::collections::BTreeSet;
use tympan_kernel::{Item, Role};
use tympan_model::chart::Chart;
use tympan_model::diag::Diagnostic;
use tympan_model::figure::Figure;
use tympan_model::geom::Rect;
use tympan_model::id::{ItemRef, ItemTable};
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;
use tympan_model::text::Measure;

use self::axes::axes;
use self::data::data;
use self::ends::{Right, Trace, names_at_right};
use self::inside::{Inside, layers_named, levels_named, minor_gridlines, ranges_named};
use self::job::{Job, head};
use self::marks::marks;
use self::plane::plane;
use self::texts::{names, y_labels};
use self::under::under;
use crate::place::frame::source_line;
use crate::place::geometry::{NOWHERE, U};
use crate::place::naming::Plot;
use crate::place::sheet::{Sheet, finished};
use crate::place::span;

mod axes;
mod data;
mod ends;
mod inside;
mod job;
mod marks;
mod plane;
mod texts;
mod under;

/// From the plot to the names, with one name and with several, whose leaders need room to fan.
pub(super) const GAP_ONE: i32 = 13 * U;

pub(super) const GAP_FAN: i32 = 22 * U;

/// A series that ends this far short of the right edge is named beside its last point.
pub(super) const SHORT: i32 = 24 * U;

/// What a drawing is given room for beyond its first.
#[derive(Default)]
pub(super) struct Need {
    /// The lines (`false`) and bands (`true`) whose names stand outside the plot, in the
    /// column of names at the right.
    pub(super) outside: BTreeSet<(bool, usize)>,
    /// The layers of a stack whose names stand there too.
    pub(super) layers: BTreeSet<usize>,
    /// Steps added above the data, where `to` is not stated.
    pub(super) higher: u32,
}

/// What a drawing found no room for.
#[derive(Default)]
pub(super) struct Short {
    pub(super) outside: Vec<(bool, usize)>,
    pub(super) layers: Vec<usize>,
    pub(super) higher: bool,
}

impl Need {
    /// Makes room for what was short; whether that changes anything.
    pub(super) fn take(&mut self, short: &Short) -> bool {
        let mut more = false;
        for &name in &short.outside {
            more |= self.outside.insert(name);
        }
        for &layer in &short.layers {
            more |= self.layers.insert(layer);
        }
        if short.higher && self.higher < 2 {
            self.higher = self.higher.saturating_add(1);
            more = true;
        }
        more
    }
}
/// One drawing of the chart with the room `need` gives, and what it found no room for.
pub(super) fn drawn(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    measure: &dyn Measure,
    need: &Need,
) -> Result<(Placed, Short), Vec<Diagnostic>> {
    let mut short = Short::default();
    let mut sheet = Sheet {
        figure,
        measure,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let job = Job::of(figure, chart, kit);

    // The chart box is item 0; it gets its rectangle once the head is measured.
    sheet.table.push(ItemRef::Box(job.name.clone()));
    sheet.items.push(Item {
        role: Role::Box,
        rect: NOWHERE,
        slot: NOWHERE,
        parent: None,
        edge: None,
    });
    let (head, keys) = head(&job, &mut sheet, need)?;
    let mut labels = y_labels(&job, &sheet, &head.y)?;
    let mut names = names(&job, &sheet, need, head.y.places)?;
    let mut plane = plane(&job, &mut sheet, &head, labels.width, &names)?;

    // Spans lie under everything, then bands.
    let under = under(&job, &mut sheet, &head, &mut plane)?;
    let set = std::mem::take(&mut labels.set);
    axes(&job, &mut sheet, &head, &mut plane, set, &under.layers)?;
    keys.draw(&mut sheet, chart, &head.hues);
    let ends = std::mem::take(&mut names.ends);
    let data = data(&job, &mut sheet, &head, &plane, ends)?;

    // A series that stops short is named beside its last point where there is room; the others,
    // and those with none, in a column at the right, with the lines and bands that stand there.
    let right = Right {
        job: &job,
        head: &head,
        plane: &plane,
        under: &under,
        levels: &data.levels,
        line_ends: data.traces.iter().map(Trace::last).collect(),
    };
    names_at_right(
        &right,
        &mut sheet,
        data.traces,
        names.beside_layers,
        names.outside,
    );

    // Marked points are tied to a place, so they are placed first.
    let area = right.area();
    let at = (&head, &plane);
    short.higher = marks(&job, &mut sheet, at, &under, data.look, area)?;
    let inside = Inside {
        job: &job,
        plane: &plane,
        under: &under,
        plot: Plot {
            x0: plane.x0,
            x1: plane.x1,
            inner: Rect {
                x0: plane.x0.saturating_add(2 * U),
                x1: plane.x1.saturating_sub(2 * U),
                ..area
            },
            bands: &under.bands,
            edges: &under.edges,
            stack: under.layers.last().map_or(&[], |l| l.upper.as_slice()),
            canvas: head.canvas.x1,
            across: job.across_chart,
        },
    };
    layers_named(&inside, &mut sheet, &head.hues, names.in_layers, &mut short);
    let first_range = chart.overlays.bands.len();
    let (between, within): (Vec<_>, Vec<_>) = names
        .inside
        .into_iter()
        .partition(|l| l.key.0 && l.key.1 >= first_range);
    levels_named(&inside, &mut sheet, &data.levels, within, &mut short)?;
    ranges_named(&inside, &mut sheet, between, &mut short)?;
    if head.y.log {
        minor_gridlines(&job, &mut sheet, &plane, head.canvas.x1);
    }

    span::starts(&mut sheet, figure, chart, kit, &[plane.x0])?;
    let named = (&chart.name.value, chart.source.as_ref());
    let canvas = source_line(&mut sheet, figure, named, kit, head.canvas)?;
    let placed = finished(sheet, canvas, kit)?;
    Ok((placed.with_axis(labels.written), short))
}
