//! The scene and the drawing, item for item: each box, then its symbol and captions; children
//! after their container, which also paints them on top of it. Routes come after all of them.
//!
//! A leaf box's symbol is part of the box, which nothing else may enter. A container's symbol
//! stands where routes and the container's own contents may be, so it is an item of its own: a
//! label under the container, whose ink is its room, so that the checker keeps it clear as it
//! does a text.

use std::collections::BTreeMap;

use tympan_kernel::tracks::Placed as Track;
use tympan_kernel::{Curve, CurvePiece, Curved, Edge, Head, Item, Rect, Role, Scene};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{CROSSING_GAP, Drawing, Op, apply_crossings};
use tympan_model::figure::Side as BoxSide;
use tympan_model::geom::Point;
use tympan_model::id::{FigurePart, ItemRef, ItemTable, Name};
use tympan_model::kit::Rgb8;
use tympan_model::placed::{GridSizes, Placed};

use crate::block::{add, rect, sub, up_whole};
use crate::of_file;
use crate::place::{Arrangement, Measured, Sides};
use crate::shaped::Outline;

mod callouts;
mod contents;
mod key_card;
mod key_row;
mod moved;
mod panel;
mod text;
mod zones;

pub(crate) use key_row::key;
pub(crate) use moved::{moved, shift_piece, shift_point};
pub(crate) use zones::zones_and_callouts;

#[derive(Default, Clone)]
pub(crate) struct Out {
    pub items: Vec<Item>,
    table: ItemTable,
    pub ops: Vec<Op>,
    /// The lines that are not runs of segments, in the order of their items.
    curves: Vec<Inked>,
    /// The outlines of the shaped boxes, in the order of their items.
    pub outlines: Vec<Outline>,
    found: Vec<Diagnostic>,
    /// How many of the first entries of `ops` are backdrops of zones.
    backdrops: usize,
}

/// A line that is not a run of segments, as it is painted.
#[derive(Clone)]
pub(crate) struct Inked {
    /// What it leaves and enters.
    pub from: usize,
    pub to: usize,
    pub pieces: Vec<CurvePiece>,
    pub head: Option<Head>,
    pub tail: Option<Head>,
}

impl Inked {
    /// The rectangle of all its ink.
    fn ink(&self) -> Option<Rect> {
        let heads = [self.head, self.tail].into_iter().flatten().map(|h| h.ink);
        self.pieces
            .iter()
            .map(|piece| tympan_kernel::control_hull_ink(*piece))
            .chain(heads)
            .reduce(tympan_model::geom::union)
    }
}

impl Out {
    pub(crate) fn what(&self, item: usize) -> Option<&ItemRef> {
        self.table.get(item)
    }

    pub(crate) fn push(&mut self, item: Item, what: ItemRef) -> usize {
        self.items.push(item);
        self.table.push(what)
    }

    /// Where a line that comes in at `border` on a side of box `item` ends: on the outline that
    /// is drawn. Without one, on the border; and there too where the outline has nothing on the
    /// line's way, for the checker to refuse.
    pub(crate) fn contact(&mut self, item: usize, side: BoxSide, border: Point) -> Point {
        let along = match side {
            BoxSide::E | BoxSide::W => border.y,
            BoxSide::N | BoxSide::S => border.x,
        };
        self.outlines
            .iter_mut()
            .find(|outline| outline.item() == item)
            .and_then(|outline| outline.meet(side, along))
            .unwrap_or(border)
    }

    /// Adds a line that is not a run of segments, and returns its item.
    pub(crate) fn push_curve(&mut self, line: Inked, what: ItemRef) -> Option<usize> {
        let ink = line.ink()?;
        let item = Item {
            role: Role::Curve,
            rect: ink,
            slot: ink,
            parent: None,
            edge: None,
        };
        let index = self.push(item, what);
        self.curves.push(line);
        Some(index)
    }

    /// The curves and outlines as the scene states them.
    pub(crate) fn curved(&self) -> Curved {
        let mut curved = Curved::default();
        let of_role = |item: &(usize, &Item)| item.1.role == Role::Curve;
        let items = self.items.iter().enumerate().filter(of_role);
        for ((item, _), line) in items.zip(&self.curves) {
            curved.curves.push(Curve {
                item,
                from: line.from,
                to: line.to,
                first: curved.pieces.len(),
                count: line.pieces.len(),
                head: line.head,
                tail: line.tail,
            });
            curved.pieces.extend_from_slice(&line.pieces);
        }
        for outline in &self.outlines {
            outline.state(&mut curved);
        }
        curved
    }
}

/// Where a block of text stands.
#[derive(Clone, Copy)]
pub(crate) struct Spot {
    /// What its lines are flush with or centred on.
    pub anchor: i64,
    /// The top of its line boxes, where its text is to stand.
    pub top: i64,
    /// The same, where its reserved room puts it.
    pub room: i64,
    /// Where the ink of each line starts or ends, for text set flush: its ink, and not its side
    /// bearing, is on the edge.
    pub edge: Option<Side>,
}

/// The edge that the ink of every line of a text is on.
#[derive(Clone, Copy)]
pub(crate) enum Side {
    /// Its left end is here.
    Left(i64),
    /// Its right end is here.
    Right(i64),
}

/// The boxes and their captions, and the index of every box's item.
pub(crate) fn boxes<'a>(
    measured: &Measured<'a>,
    arrangement: &Arrangement,
) -> Result<(Out, BTreeMap<&'a Name, usize>), Vec<Diagnostic>> {
    let mut out = Out::default();
    title(measured, &mut out);
    let mut indexes: BTreeMap<&Name, usize> = BTreeMap::new();
    let mut painted_fills: BTreeMap<&Name, Rgb8> = BTreeMap::new();
    for &(container, grid) in &measured.grids {
        let parent = container.and_then(|name| indexes.get(name).copied());
        let ground = container
            .and_then(|name| painted_fills.get(name).copied())
            .unwrap_or(measured.kit.palette.paper);
        for area in grid.areas.value.areas() {
            let (Some(b), Some(frame)) = (
                measured.boxes.get(&area.name),
                arrangement.boxes.get(&area.name),
            ) else {
                continue;
            };
            let item = Item {
                role: Role::Box,
                rect: frame.rect,
                slot: within_border(frame.rect, b.style.stroke),
                parent,
                edge: None,
            };
            let name = &b.decl.name.value;
            let index = out.push(item, ItemRef::Box(name.clone()));
            if let Some(shape) = &b.decl.look.custom_shape
                && let Some(template) = measured.figure.imports.shapes.get(&shape.value)
                && let Some((outline, room)) =
                    Outline::new(index, frame.rect, template, b.style.stroke)
            {
                if let Some(item) = out.items.get_mut(index) {
                    item.slot = room;
                }
                out.outlines.push(outline);
            }
            indexes.insert(name, index);
            if b.decl.is_key {
                key_card::draw(measured, b, frame.rect, index, &mut out);
                continue;
            }
            if let Some(table) = &b.table {
                table.draw(measured.kit, b, frame.rect, index, &mut out);
                continue;
            }
            let fill = panel::draw(measured, (b, frame, index), ground, &mut out);
            painted_fills.insert(name, fill);
        }
    }
    if !out.found.is_empty() {
        return Err(out.found);
    }
    Ok((out, indexes))
}

/// Where a box's contents may lie: inside its border, which is painted within its rectangle. A
/// border wider than half the box leaves no inside.
pub(crate) fn within_border(outer: Rect, border: i32) -> Rect {
    let axis = |from: i32, to: i32| {
        let low = from.saturating_add(border.max(0)).min(from.midpoint(to));
        (low, to.saturating_sub(border.max(0)).max(low))
    };
    let ((x0, x1), (y0, y1)) = (axis(outer.x0, outer.x1), axis(outer.y0, outer.y1));
    Rect { x0, y0, x1, y1 }
}

/// The scene the items make on this canvas.
pub(crate) fn scene(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    out: &Out,
    edges: Vec<Edge>,
) -> Scene {
    Scene {
        canvas: arrangement.canvas,
        clearance: measured.kit.spacing.clearance.max(0),
        items: out.items.clone(),
        edges,
        allows: Vec::new(),
        strokes: Vec::new(),
        groups: Vec::new(),
        curved: out.curved(),
    }
}

pub(crate) fn finish(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    mut out: Out,
    edges: Vec<Edge>,
) -> Result<Placed, Vec<Diagnostic>> {
    let canvas = arrangement.canvas;
    apply_crossings(&mut out.ops, CROSSING_GAP);
    let scene = scene(measured, arrangement, &out, edges);
    let drawing = Drawing {
        width: canvas.x1,
        height: canvas.y1,
        background: measured.kit.palette.paper,
        ops: out.ops,
    };
    let mut placed = Placed::new(scene, out.table, drawing).map_err(|error| {
        vec![of_file(
            measured.figure,
            Code::I001,
            format!("The scene and the drawing do not fit one another: {error:?}."),
        )]
    })?;
    placed.backdrops = out.backdrops;
    Ok(placed.with_grids(grid_sizes(arrangement)))
}

/// The tracks of every grid and the gaps between them.
fn grid_sizes(arrangement: &Arrangement) -> Vec<GridSizes> {
    let sizes = |tracks: &[Track]| {
        let each = tracks.iter().map(|t| t.end.saturating_sub(t.start));
        let between = tracks.windows(2).filter_map(|pair| match pair {
            [before, after] => Some(after.start.saturating_sub(before.end)),
            _ => None,
        });
        (each.collect(), between.collect())
    };
    arrangement
        .grids
        .iter()
        .map(|(container, grid)| {
            let (columns, column_gaps) = sizes(&grid.columns);
            let (rows, row_gaps) = sizes(&grid.rows);
            GridSizes {
                container: container.clone(),
                columns,
                column_gaps,
                rows,
                row_gaps,
            }
        })
        .collect()
}

/// The title and optional subtitle, top left inside the margin.
fn title(measured: &Measured<'_>, out: &mut Out) {
    let margin = Sides::new(measured.kit.spacing.margin, 0);
    let mut y = sub(margin.top, measured.title_lift);
    if let Some(caption) = &measured.title
        && let Some(block) = &caption.label
    {
        let x = margin.left;
        let slot = rect(x, y, add(x, caption.width), add(y, caption.height));
        let spot = Spot {
            anchor: add(x, caption.left),
            top: add(caption.on_whole(y), caption.label_top),
            room: add(y, caption.label_top),
            edge: Some(Side::Left(x)),
        };
        out.text(
            block,
            spot,
            slot,
            None,
            ItemRef::Figure(FigurePart::Title),
            measured.kit.palette.ink,
        );
        y = add(add(y, up_whole(caption.height)), 4 * 1024);
    }
    if let Some(caption) = &measured.subtitle
        && let Some(block) = &caption.label
    {
        let x = margin.left;
        let slot = rect(x, y, add(x, caption.width), add(y, caption.height));
        let spot = Spot {
            anchor: add(x, caption.left),
            top: add(caption.on_whole(y), caption.label_top),
            room: add(y, caption.label_top),
            edge: Some(Side::Left(x)),
        };
        out.text(
            block,
            spot,
            slot,
            None,
            ItemRef::Figure(FigurePart::Subtitle),
            measured.kit.palette.muted,
        );
    }
}
