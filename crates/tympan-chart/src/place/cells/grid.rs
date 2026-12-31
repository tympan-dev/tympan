//! What every cell grid shares: the sheet it is drawn on, its boxes and values, and its frame.

use tympan_kernel::{Item, Role, Scene};
use tympan_model::chart::Chart;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Drawing, Op, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::Rect;
use tympan_model::id::{ChartPart, ItemRef, ItemTable, Name};
use tympan_model::kit::{Kit, Rgb8, Stroke, TextStyle};
use tympan_model::placed::Placed;
use tympan_model::text::Measure;

use super::ramp::pick_text_color;
use crate::place::frame::{box_rect, source_line, titles};
use crate::place::geometry::{NOWHERE, U, down, mix, up};
use crate::place::sheet::{At, Set, Sheet, Spot};

/// Kernel box clearance for cell grids: 1 scene unit (cells are spaced by >= 2 units).
pub(super) const CELL_CLEARANCE: i32 = U;

/// A cell grid's sheet with its titles set, and where the grid may begin.
pub(super) struct Opened<'a> {
    pub(super) sheet: Sheet<'a>,
    pub(super) note: TextStyle,
    pub(super) name: Name,
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) title_width: i32,
}

/// Opens the sheet: the chart's box as item 0, then its titles.
pub(super) fn open<'a>(
    figure: &'a Figure,
    chart: &Chart,
    kit: &Kit,
    measure: &'a dyn Measure,
) -> Result<Opened<'a>, Vec<Diagnostic>> {
    let mut sheet = Sheet {
        figure,
        measure,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let note = kit.typography.text.note.clone();
    let name = chart.name.value.clone();

    // Item 0: chart container box.
    sheet.table.push(ItemRef::Box(name.clone()));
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
        &note,
    )?;
    Ok(Opened {
        sheet,
        note,
        name,
        left: kit.spacing.margin.left,
        top,
        title_width,
    })
}

impl Opened<'_> {
    /// Frames what was drawn, reaching `right` and `bottom`, and finishes the chart.
    pub(super) fn close(
        mut self,
        (figure, chart): (&Figure, &Chart),
        kit: &Kit,
        (right, bottom): (i32, i32),
    ) -> Result<Placed, Vec<Diagnostic>> {
        let margin = kit.spacing.margin;
        let frame = Rect {
            x0: self.left,
            y0: self.top,
            x1: up(right),
            y1: up(bottom),
        };
        let canvas = Rect {
            x0: 0,
            y0: 0,
            x1: up(frame
                .x1
                .max(self.left.saturating_add(self.title_width))
                .saturating_add(margin.right)),
            y1: up(frame.y1.saturating_add(margin.bottom)),
        };
        let title_width = self.title_width;
        if let Some(item) = self.sheet.items.first_mut() {
            item.rect = box_rect(figure, frame, canvas, margin, title_width);
            item.slot = item.rect;
        }

        let named = (&chart.name.value, chart.source.as_ref());
        let canvas = source_line(&mut self.sheet, figure, named, kit, canvas)?;
        finish_cells(self.sheet, canvas, kit)
    }
}

/// Adds a box item (`Role::Box`, `parent: Some(0)`) and its `OpKind::Rect` to `sheet`.
pub(super) fn push_box(
    sheet: &mut Sheet<'_>,
    rect: Rect,
    radius: i32,
    fill: Option<Rgb8>,
    stroke: Option<Stroke<Rgb8>>,
    what: ItemRef,
) -> usize {
    let slot = match stroke {
        Some(s) if s.width > 0 => Rect {
            x0: rect.x0.saturating_add(s.width),
            y0: rect.y0.saturating_add(s.width),
            x1: rect.x1.saturating_sub(s.width),
            y1: rect.y1.saturating_sub(s.width),
        },
        _ => rect,
    };
    let item = sheet.table.push(what);
    sheet.items.push(Item {
        role: Role::Box,
        rect,
        slot,
        parent: Some(0),
        edge: None,
    });
    sheet.ops.push(Op {
        item,
        parts: false,
        kind: OpKind::Rect {
            rect,
            radius,
            fill,
            stroke,
            dash: None,
            gaps: Vec::new(),
        },
    });
    item
}

/// Places a cell's formatted value centred inside `cell_rect` when it fits cleanly with padding;
/// otherwise leaves it out (so `W015` is raised without overflowing).
pub(super) fn try_cell_value(
    sheet: &mut Sheet<'_>,
    kit: &Kit,
    name: &Name,
    (cell_item, cell_idx): (usize, usize),
    cell_rect: Rect,
    fill: Rgb8,
    set: Set,
) {
    let pad_x = 4 * U;
    let pad_y = 3 * U;
    let ink = set.line.unfitted;
    let cell_mid_x = cell_rect.x0.saturating_add(cell_rect.x1) >> 1;
    let cell_mid_y = cell_rect.y0.saturating_add(cell_rect.y1) >> 1;
    let ink_mid_x = ink.x0.saturating_add(ink.x1) >> 1;
    let ink_mid_y = ink.y0.saturating_add(ink.y1) >> 1;
    let origin_x = down(cell_mid_x.saturating_sub(ink_mid_x).saturating_add(U >> 1));
    let origin_y = cell_mid_y.saturating_sub(ink_mid_y);
    let spot = Spot {
        set: &set,
        at: At::Left,
        x: origin_x,
        y: origin_y,
    };
    let placed = spot.ink();
    let fits = placed.x0 >= cell_rect.x0.saturating_add(pad_x)
        && placed.x1 <= cell_rect.x1.saturating_sub(pad_x)
        && placed.y0 >= cell_rect.y0.saturating_add(pad_y)
        && placed.y1 <= cell_rect.y1.saturating_sub(pad_y);
    if !fits {
        return;
    }
    let color = pick_text_color(kit, fill);
    sheet.label(
        set,
        At::Left,
        origin_x,
        origin_y,
        color,
        Some(cell_item),
        ItemRef::Chart(name.clone(), ChartPart::CellValue(cell_idx)),
    );
}

/// Neutral border colour for empty outline-only cells.
pub(super) fn empty_cell_border(kit: &Kit) -> Rgb8 {
    let panel = kit
        .palette
        .colors
        .iter()
        .find(|(n, _)| n.as_str() == "panel");
    let line = panel.map_or(kit.palette.muted, |(_, role)| role.line);
    mix(kit.palette.paper, line, 85)
}

/// Neutral fill and border for empty remainder waffle cells.
pub(super) fn waffle_empty_style(kit: &Kit) -> (Rgb8, Rgb8) {
    let panel = kit
        .palette
        .colors
        .iter()
        .find(|(n, _)| n.as_str() == "panel");
    match panel {
        Some((_, role)) => (role.fill, role.line),
        None => (
            mix(kit.palette.paper, kit.palette.muted, 12),
            mix(kit.palette.paper, kit.palette.muted, 40),
        ),
    }
}

/// Finishes a cell-grid chart into a `Placed` with `CELL_CLEARANCE`.
pub(super) fn finish_cells(
    sheet: Sheet<'_>,
    canvas: Rect,
    kit: &Kit,
) -> Result<Placed, Vec<Diagnostic>> {
    let drawing = Drawing {
        width: canvas.x1,
        height: canvas.y1,
        background: kit.palette.paper,
        ops: sheet.ops,
    };
    let scene = Scene {
        canvas,
        clearance: CELL_CLEARANCE,
        items: sheet.items,
        edges: Vec::new(),
        allows: Vec::new(),
        strokes: Vec::new(),
        groups: Vec::new(),
        curved: tympan_kernel::Curved::default(),
    };
    Placed::new(scene, sheet.table, drawing).map_err(|error| {
        vec![Diagnostic::new(
            Code::I001,
            format!("The scene and the drawing of the chart do not fit one another: {error:?}."),
        )]
    })
}
