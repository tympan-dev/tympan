//! One placing of the plan, with the room and the sides it is given.

use super::marks;
use crate::stroke;
use tympan_kernel::{Item, Role, Scene};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::Drawing;
use tympan_model::figure::Figure;
use tympan_model::geom::Rect;
use tympan_model::id::{ChartPart, ItemRef, ItemTable, Name};
use tympan_model::kit::{Kit, Rgb8, TextStyle};
use tympan_model::placed::Placed;
use tympan_model::text::Measure;
use tympan_model::timeline::Timeline;

use super::draw::{arrows_round, bars, gridlines, item_words, lane_names, tick_names};
use super::lanes::{lane_colors, named_lanes, stack_lanes};
use super::measure::{Ruler, measure_items, ruler};
use super::model::{Failed, Looks};
use super::rowing::{choose_rows, lay};
use super::words::units;
use crate::place::frame::{baseline, boxed, line_box, source_line, titles};
use crate::place::geometry::{NOWHERE, U, mix, up};
use crate::place::look::SIZE;
use crate::place::sheet::{At, Set, Sheet};
use crate::place::tinted;
use crate::scale::Tick;

/// What every step of one placing reads.
pub(super) struct Job<'a> {
    pub(super) figure: &'a Figure,
    pub(super) timeline: &'a Timeline,
    pub(super) kit: &'a Kit,
    pub(super) note: TextStyle,
    pub(super) words: TextStyle,
    pub(super) strong: TextStyle,
    /// The colours of the gridlines and of the axis.
    pub(super) grid: Rgb8,
    pub(super) base: Rgb8,
    pub(super) name: Name,
    /// How far each lane's rows and edges are stepped up from the kit's.
    pub(super) room: &'a [u8],
    /// The items whose words try their left side first.
    pub(super) turned: &'a [usize],
    /// Whether words stand off their items where an arrow passes.
    pub(super) apart: bool,
    /// Whether rows are packed to keep the chart low.
    pub(super) compact: bool,
}

impl<'a> Job<'a> {
    pub(super) fn of(
        figure: &'a Figure,
        timeline: &'a Timeline,
        kit: &'a Kit,
        (room, turned, apart, compact): (&'a [u8], &'a [usize], bool, bool),
    ) -> Job<'a> {
        let text = &kit.typography.text;
        let note = text.note.clone();
        let words = text.edge.clone();
        let mut strong = text.edge.clone();
        strong.weight = 700;
        let panel = kit
            .palette
            .colors
            .iter()
            .find(|(n, _)| n.as_str() == "panel");
        let panel = panel.map_or(kit.palette.muted, |(_, role)| role.line);
        let grid = mix(kit.palette.paper, panel, 55);
        let base = mix(kit.palette.paper, kit.palette.muted, 60);
        Job {
            figure,
            timeline,
            kit,
            note,
            words,
            strong,
            grid,
            base,
            name: timeline.name.value.clone(),
            room,
            turned,
            apart,
            compact,
        }
    }
}

/// The plan placed with as much room in each lane as `room` says.
pub(super) fn placed(
    figure: &Figure,
    timeline: &Timeline,
    kit: &Kit,
    measure: &dyn Measure,
    how: (&[u8], &[usize], bool, bool),
    steps: &mut usize,
) -> Result<(Placed, Looks), Failed> {
    let one = |d: Diagnostic| Failed::from(vec![d]);
    let mut sheet = Sheet {
        figure,
        measure,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let job = Job::of(figure, timeline, kit, how);
    let look = kit.timeline;
    let margin = kit.spacing.margin;
    sheet.table.push(ItemRef::Box(job.name.clone()));
    sheet.items.push(Item {
        role: Role::Box,
        rect: NOWHERE,
        slot: NOWHERE,
        parent: None,
        edge: None,
    });
    let (head, title_width) = titles(
        &mut sheet,
        figure,
        (&job.name, timeline.subtitle.as_ref()),
        kit,
        &job.note,
    )?;

    // The names of the lanes, which set where the plot begins.
    let colors = lane_colors(figure, timeline, kit).map_err(one)?;
    let (mut lanes, names_wide) = named_lanes(&job, &sheet)?;

    let left = margin.left;
    let across = timeline.size.as_ref().map_or(SIZE.0, |s| up(s.value.0));
    let right = left.saturating_add(across);
    let ruler = ruler(&job, &sheet, names_wide, right)?;
    let mut marks = marks::Marks::of(
        &sheet,
        (figure, timeline, kit),
        &job.strong,
        |v| Ruler::whole(ruler.x(v)),
        (left, right),
    )?;

    let measured = measure_items(&job, &sheet, (&ruler, right), (&colors, lanes.len()))?;
    let chosen = choose_rows(&job, &measured, lanes.len());
    let mut laid = lay(&job, &mut lanes, measured, chosen);

    // The lanes, one under another.
    let top = up(head.saturating_add(4 * U)).saturating_add(marks.height());
    let bottom = stack_lanes(&job, &mut lanes, top);
    let (title, foot) = foot(&job, &sheet, &ruler.scale.ticks, (head, bottom))?;
    let frame = Rect {
        x0: left,
        y0: head,
        x1: right,
        y1: foot,
    };
    let canvas = Rect {
        x0: 0,
        y0: 0,
        x1: up(right
            .max(left.saturating_add(title_width))
            .saturating_add(margin.right)),
        y1: up(foot.saturating_add(margin.bottom)),
    };
    if let Some(item) = sheet.items.first_mut() {
        item.rect = boxed(frame, canvas, margin);
        item.slot = item.rect;
    }

    // Bars and diamonds, then every word, then the lines under them.
    let bars = bars(&job, &mut sheet, &lanes, &laid);
    item_words(&job, &mut sheet, &mut laid, &bars);
    lane_names(&job, &mut sheet, &mut lanes);

    // The ticks' names, then the gridlines and rules, broken under all that stands on them.
    tick_names(&job, &mut sheet, &ruler, (frame, bottom))?;
    if let Some(set) = title {
        let y = foot
            .saturating_sub(up(line_box(&set, &job.note)))
            .saturating_add(baseline(&set, &job.note));
        let what = ItemRef::Chart(job.name.clone(), ChartPart::XTitle);
        let middle = ruler.start.midpoint(ruler.end);
        sheet.label(set, At::Centre, middle, y, kit.palette.muted, Some(0), what);
    }
    marks.name(&mut sheet, &job.name, &job.strong, top);

    let plot = Rect {
        x0: ruler.start,
        y0: top,
        x1: right,
        y1: bottom,
    };
    let (edges, looks) = arrows_round(&job, &mut sheet, &lanes, &bars, plot, steps)?;
    gridlines(&job, &mut sheet, &marks, &ruler, &lanes, (top, bottom));
    let named = (&timeline.name.value, timeline.source.as_ref());
    let canvas = source_line(&mut sheet, figure, named, kit, canvas)?;
    tinted::gridlines(&mut sheet.ops, kit);

    let drawing = Drawing {
        width: canvas.x1,
        height: canvas.y1,
        background: kit.palette.paper,
        ops: sheet.ops,
    };
    let scene = Scene {
        canvas,
        clearance: look.gap,
        items: sheet.items,
        edges,
        allows: Vec::new(),
        strokes: stroke::of_scene(&drawing),
        groups: Vec::new(),
        curved: tympan_kernel::Curved::default(),
    };
    let axis = ruler.scale.ticks.iter().map(|t| t.label.clone()).collect();
    Placed::new(scene, sheet.table, drawing)
        .map(|placed| (placed.with_axis(axis), looks))
        .map_err(|why| {
            let mut found = Diagnostic::new(
                Code::I001,
                format!("The timeline's scene and drawing do not fit: {why:?}."),
            );
            found
                .subjects
                .push(figure.subject(None, &timeline.name.path, timeline.span));
            vec![found].into()
        })
}

/// The title of the axis and the chart's foot under it, or S013 where a stated height is too
/// little.
pub(super) fn foot(
    job: &Job<'_>,
    sheet: &Sheet<'_>,
    ticks: &[Tick],
    (head, bottom): (i32, i32),
) -> Result<(Option<Set>, i32), Failed> {
    let &Job {
        figure,
        timeline,
        ref note,
        ..
    } = job;
    let one = |d: Diagnostic| Failed::from(vec![d]);
    let periods = ticks.iter().any(|t| t.period.is_some());
    let mut below = if periods { 44 * U } else { 26 * U };
    let title = match &timeline.axis.title {
        Some(title) => Some(
            sheet
                .set(&title.value, note, &title.path, title.span)
                .map_err(one)?,
        ),
        None => None,
    };
    if let Some(set) = &title {
        below = below
            .saturating_add(up(line_box(set, note)))
            .saturating_add(4 * U);
    }
    let foot = up(bottom.saturating_add(below));
    if let Some(size) = &timeline.size
        && foot.saturating_sub(head) > up(size.value.1)
    {
        let needs = units(foot.saturating_sub(head));
        let message = format!(
            "{} gives the chart less height than its lanes need: {needs} units. Make it that \
             or more, or take it out.",
            size.path
        );
        let mut found = Diagnostic::new(Code::S013, message);
        found
            .subjects
            .push(figure.subject(None, &size.path, size.span));
        return Err(Failed {
            why: vec![found],
            lanes: Vec::new(),
            too_tall: true,
        });
    }
    Ok((title, foot))
}
