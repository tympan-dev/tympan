//! The scene and the drawing, item for item: each box, then its symbol and captions; children
//! after their container, which also paints them on top of it. Routes come after all of them.
//!
//! A leaf box's symbol is part of the box, which nothing else may enter. A container's symbol
//! stands where routes and the container's own contents may be, so it is an item of its own: a
//! label under the container, whose ink is its room, so that the checker keeps it clear as it
//! does a text.

use std::collections::BTreeMap;

use tympan_kernel::geom::contains;
use tympan_kernel::scene::{CANVAS_LIMIT, ITEM_LIMIT};
use tympan_kernel::shape::{CaptionStatus, check_anchored_caption};
use tympan_kernel::tracks::Placed as Track;
use tympan_kernel::{Edge, Item, Rect, Role, Scene};
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::drawing::{CROSSING_GAP, Dash, Drawing, Op, OpKind, apply_crossings};
use tympan_model::figure::{Figure, HeadingMode, Side as FigSide, Surface};
use tympan_model::geom::Point;
use tympan_model::id::{ItemRef, ItemTable, KeyPart, Name};
use tympan_model::kit::{BoxStyle, ColorRole, Rgb8, Stroke};
use tympan_model::outline::BoxShape;
use tympan_model::pack::ShapeSizing;
use tympan_model::placed::{GridSizes, Placed};
use tympan_model::text::whole;

use crate::block::{
    Block, Caption, Flush, Line, add, floor_whole, half, rect, sub, to_i32, up_whole,
};
use crate::draw;
use crate::of_file;
use crate::place::{
    Arrangement, Frame, KeySwatch, Measured, MeasuredBox, Sides, needed, too_large,
};

#[derive(Default, Clone)]
pub(crate) struct Out {
    pub items: Vec<Item>,
    table: ItemTable,
    pub ops: Vec<Op>,
    found: Vec<Diagnostic>,
}

impl Out {
    pub(crate) fn what(&self, item: usize) -> Option<&ItemRef> {
        self.table.get(item)
    }

    pub(crate) fn push(&mut self, item: Item, what: ItemRef) -> usize {
        self.items.push(item);
        self.table.push(what)
    }

    /// One label item for the lines of a block, and their glyphs.
    ///
    /// Every baseline goes to the whole unit nearest where `spot.top` puts it ([type RFC,
    /// "Where a line stands"]). Should the ink then leave its slot above or below, the block
    /// moves back by whole units; and where no whole baseline holds it, because its ink fills
    /// its room, it stands where the room is, as it did before baselines were whole.
    ///
    /// [type RFC, "Where a line stands"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-type-on-the-grid.md#where-a-line-stands
    pub(crate) fn text(
        &mut self,
        block: &Block,
        spot: Spot,
        slot: Rect,
        parent: Option<usize>,
        what: ItemRef,
        color: Rgb8,
    ) {
        let inked = |line: &Line| {
            let run = line.shaped.unfitted;
            run.x0 < run.x1 && run.y0 < run.y1
        };
        let x_of = |line: &Line| match spot.edge {
            Some(Side::Left(edge)) if inked(line) => sub(edge, i64::from(line.shaped.ink.x0)),
            Some(Side::Right(edge)) if inked(line) => sub(edge, i64::from(line.shaped.ink.x1)),
            _ => add(spot.anchor, line.x),
        };
        let nearest = |line: &Line| i64::from(whole(to_i32(add(spot.top, line.baseline))));
        // The ink from top to bottom, with the baselines `y_of` gives.
        let reach = |y_of: &dyn Fn(&Line) -> i64| {
            let lines = block.lines.iter().filter(|line| inked(line));
            lines.fold(None, |reach: Option<(i64, i64)>, line| {
                let (run, y) = (line.shaped.unfitted, y_of(line));
                let (y0, y1) = (add(y, i64::from(run.y0)), add(y, i64::from(run.y1)));
                Some(reach.map_or((y0, y1), |(a, b)| (a.min(y0), b.max(y1))))
            })
        };
        let (low, high) = (i64::from(slot.y0), i64::from(slot.y1));
        let held = |reach: Option<(i64, i64)>| reach.is_none_or(|(y0, y1)| y0 >= low && y1 <= high);
        let back = reach(&nearest).map_or(0, |(y0, y1)| {
            if y0 < low {
                up_whole(sub(low, y0))
            } else if y1 > high {
                sub(0, up_whole(sub(y1, high)))
            } else {
                0
            }
        });
        let moved = |line: &Line| add(nearest(line), back);
        let room = |line: &Line| add(spot.room, line.baseline);
        let y_of: &dyn Fn(&Line) -> i64 = if held(reach(&moved)) { &moved } else { &room };

        let mut ink: Option<(i64, i64, i64, i64)> = None;
        for line in block.lines.iter().filter(|line| inked(line)) {
            let run = line.shaped.unfitted;
            let (x, y) = (x_of(line), y_of(line));
            let (x0, y0) = (add(x, i64::from(run.x0)), add(y, i64::from(run.y0)));
            let (x1, y1) = (add(x, i64::from(run.x1)), add(y, i64::from(run.y1)));
            ink = Some(ink.map_or((x0, y0, x1, y1), |(a, b, c, d)| {
                (a.min(x0), b.min(y0), c.max(x1), d.max(y1))
            }));
        }
        let ink = ink.map_or_else(
            || rect(spot.anchor, spot.room, spot.anchor, spot.room),
            |(x0, y0, x1, y1)| rect(x0, y0, x1, y1),
        );
        let item = Item {
            role: Role::Label,
            rect: ink,
            slot,
            parent,
            edge: None,
        };
        let index = self.push(item, what);
        for line in &block.lines {
            if !line.shaped.is_blank() {
                let (x, y) = (x_of(line), y_of(line));
                self.ops
                    .push(draw::glyphs(index, &line.shaped, x, y, color));
            }
        }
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

/// Nesting depth of a box: `0` at the top level, `1` inside one container, etc.
fn container_depth(figure: &Figure, name: &Name) -> usize {
    let mut depth = 0_usize;
    let mut at = figure.parent_of(name);
    while let Some(parent) = at {
        depth = depth.saturating_add(1);
        at = figure.parent_of(parent);
    }
    depth
}

/// The boxes and their captions, and the index of every box's item.
pub(crate) fn boxes<'a>(
    measured: &Measured<'a>,
    arrangement: &Arrangement,
) -> Result<(Out, BTreeMap<&'a Name, usize>), Vec<Diagnostic>> {
    let mut out = Out::default();
    title(measured, &mut out);
    let mut indexes: BTreeMap<&Name, usize> = BTreeMap::new();
    for &(container, grid) in &measured.grids {
        let parent = container.and_then(|name| indexes.get(name).copied());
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
            indexes.insert(name, index);
            if b.decl.is_key {
                draw_key_card(measured, b, frame.rect, index, &mut out);
                continue;
            }
            if let Some(table) = &b.table {
                table.draw(measured.kit, b, frame.rect, index, &mut out);
                continue;
            }
            let depth =
                (b.decl.container.is_some() && b.decl.color.is_none() && b.decl.style.is_none())
                    .then(|| container_depth(measured.figure, name));
            let (painted_color, muted_text) = draw::box_paint(measured.kit, b.decl, b.color, depth);
            if let Some(slots) = &b.slots {
                slots.draw(measured.kit, b, frame.rect, index, painted_color, &mut out);
                continue;
            }
            // Words alone and borderless layout subgrids (`surface = "none"`) paint no frame.
            let paint_box = b.style.shape != BoxShape::Text && !b.decl.is_borderless_group();
            let filled = !b
                .decl
                .surface
                .as_ref()
                .is_some_and(|s| s.value == Surface::None);
            if paint_box {
                if let Some(sh_name) = &b.decl.custom_shape
                    && let Some(tmpl) = measured.figure.shapes.get(&sh_name.value)
                    && let Some(op) =
                        draw::custom_shape(index, frame.rect, tmpl, &b.style, painted_color, filled)
                {
                    out.ops.push(op);
                } else if let Some(copies) = b.decl.copies.as_ref().map(|c| c.value)
                    && copies >= 2
                {
                    let u = 1024_i32;
                    let step = 4 * u;
                    let layers = i32::from(copies.saturating_sub(1));
                    let main_w = frame
                        .rect
                        .x1
                        .saturating_sub(frame.rect.x0)
                        .saturating_sub(layers.saturating_mul(step))
                        .max(8 * u);
                    let main_h = frame
                        .rect
                        .y1
                        .saturating_sub(frame.rect.y0)
                        .saturating_sub(layers.saturating_mul(step))
                        .max(8 * u);
                    let echo_color = painted_color;
                    for layer in (1..=layers).rev() {
                        let off = layer.saturating_mul(step);
                        let r = Rect {
                            x0: frame.rect.x0.saturating_add(off),
                            y0: frame.rect.y0.saturating_add(off),
                            x1: frame
                                .rect
                                .x0
                                .saturating_add(off)
                                .saturating_add(main_w)
                                .min(frame.rect.x1),
                            y1: frame
                                .rect
                                .y0
                                .saturating_add(off)
                                .saturating_add(main_h)
                                .min(frame.rect.y1),
                        };
                        out.ops.push(draw::frame(index, r, &b.style, echo_color));
                    }
                    let primary = Rect {
                        x0: frame.rect.x0,
                        y0: frame.rect.y0,
                        x1: frame.rect.x0.saturating_add(main_w).min(frame.rect.x1),
                        y1: frame.rect.y0.saturating_add(main_h).min(frame.rect.y1),
                    };
                    out.ops
                        .push(draw::frame(index, primary, &b.style, painted_color));
                } else {
                    out.ops
                        .push(draw::frame(index, frame.rect, &b.style, painted_color));
                }
                if b.decl.custom_shape.is_none()
                    && b.style.shape == BoxShape::Rectangle
                    && let Some(side) = b.decl.accent.as_ref().map(|a| a.value)
                {
                    out.ops.push(draw::accent_bar(
                        index,
                        frame.rect,
                        b.style.stroke,
                        side,
                        painted_color.line,
                    ));
                }
                // Container heading chrome (`Banner` full-width header strip or `Badge` pill).
                if b.decl.container.is_some()
                    && let Some(band) = frame.band
                    && let Some(mode) = b.decl.heading_mode.as_ref().map(|m| m.value)
                {
                    let inner = within_border(frame.rect, b.style.stroke);
                    match mode {
                        HeadingMode::Banner => {
                            let pad_y = 6 * 1024;
                            let bar = Rect {
                                x0: inner.x0,
                                y0: inner.y0,
                                x1: inner.x1,
                                y1: band.y1.saturating_add(pad_y).min(inner.y1),
                            };
                            let bg = draw::mix_rgb(painted_color.fill, painted_color.line, 18);
                            out.ops.push(Op {
                                item: index,
                                parts: false,
                                kind: OpKind::Rect {
                                    rect: bar,
                                    radius: b.style.radius.min(4 * 1024),
                                    fill: Some(bg),
                                    stroke: None,
                                    dash: None,
                                    gaps: Vec::new(),
                                },
                            });
                            out.ops.push(Op {
                                item: index,
                                parts: false,
                                kind: OpKind::Rule {
                                    from: Point {
                                        x: inner.x0,
                                        y: bar.y1,
                                    },
                                    to: Point {
                                        x: inner.x1,
                                        y: bar.y1,
                                    },
                                    width: 1024,
                                    color: draw::mix_rgb(
                                        measured.kit.paper,
                                        painted_color.border,
                                        60,
                                    ),
                                    group: 0,
                                    dash: None,
                                },
                            });
                        }
                        HeadingMode::Badge => {
                            if let Some(hdg) = frame.heading {
                                let pill = Rect {
                                    x0: hdg.x0.saturating_sub(6 * 1024).max(inner.x0),
                                    y0: hdg.y0.saturating_sub(3 * 1024).max(inner.y0),
                                    x1: hdg.x1.saturating_add(6 * 1024).min(inner.x1),
                                    y1: hdg.y1.saturating_add(3 * 1024).min(inner.y1),
                                };
                                out.ops.push(Op {
                                    item: index,
                                    parts: false,
                                    kind: OpKind::Rect {
                                        rect: pill,
                                        radius: 4 * 1024,
                                        fill: Some(draw::mix_rgb(
                                            painted_color.fill,
                                            painted_color.line,
                                            16,
                                        )),
                                        stroke: Some(Stroke {
                                            color: painted_color.border,
                                            width: 1024,
                                        }),
                                        dash: None,
                                        gaps: Vec::new(),
                                    },
                                });
                            }
                        }
                        HeadingMode::Inset => {}
                    }
                }
            }
            contents(
                measured,
                b,
                frame,
                index,
                painted_color,
                muted_text,
                &mut out,
            );
            // Quiet footer inside bottom of container or leaf box (#426).
            if let Some(foot) = &b.footer
                && let Some(block) = &foot.label
            {
                let inner = within_border(frame.rect, b.style.stroke);
                let inset = Sides::new(b.style.padding, b.style.stroke);
                let fx0 = add(i64::from(frame.rect.x0), inset.left).max(i64::from(inner.x0));
                let fx1 = sub(i64::from(frame.rect.x1), inset.right).min(i64::from(inner.x1));
                let fy1 = sub(i64::from(frame.rect.y1), inset.bottom.min(10 * 1024))
                    .min(i64::from(inner.y1));
                let fy0 = sub(fy1, up_whole(foot.height)).max(i64::from(inner.y0));
                let fslot = rect(fx0, fy0, fx1, fy1);
                let anchor = if b.decl.container.is_some() {
                    add(fx0, foot.left)
                } else {
                    add(half(add(fx0, fx1)), sub(foot.left, half(foot.width)))
                };
                let edge = if b.decl.container.is_some() {
                    Some(Side::Left(fx0))
                } else {
                    None
                };
                let spot = Spot {
                    anchor,
                    top: add(foot.on_whole(fy0), foot.label_top),
                    room: add(fy0, foot.label_top),
                    edge,
                };
                out.text(
                    block,
                    spot,
                    fslot,
                    Some(index),
                    ItemRef::BoxNote(name.clone()),
                    measured.kit.muted,
                );
            }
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

/// Places the figure key (`[[key]]`) as a quiet horizontal row below the grid, wrapping into
/// rows within the grid's width so the key never widens the canvas.
pub(crate) fn key(
    measured: &Measured<'_>,
    arrangement: &mut Arrangement,
    out: &mut Out,
) -> Result<(), Vec<Diagnostic>> {
    if measured.key.is_empty() || measured.figure.key_card.in_grid {
        return Ok(());
    }
    const UNIT: i64 = 1024;
    const LINE_WIDTH: i64 = 26 * UNIT;
    const SWATCH_GAP: i64 = 8 * UNIT;

    let spacing = measured.kit.spacing;
    let margin = Sides::new(spacing.margin, 0);
    let clearance = i64::from(spacing.clearance).max(0);
    let top_gap = up_whole(i64::from(spacing.title_gap).max(clearance));
    let entry_gap = (20 * UNIT).max(up_whole(clearance));
    let row_gap = (10 * UNIT).max(up_whole(clearance));
    let x_start = margin.left;
    let avail = sub(sub(i64::from(arrangement.canvas.x1), margin.right), x_start).max(0);

    let lowest = out
        .items
        .iter()
        .map(|item| i64::from(item.rect.y1.max(item.slot.y1)))
        .max()
        .unwrap_or(margin.top);
    let content_bottom = sub(i64::from(arrangement.canvas.y1), margin.bottom).max(lowest);
    let mut row_y = up_whole(add(content_bottom, top_gap));

    let swatch_size = |swatch: &KeySwatch| -> (i64, i64) {
        match swatch {
            KeySwatch::Line { stroke, .. } => {
                let half_h = up_whole(half(i64::from(*stroke)).max(2 * UNIT));
                (LINE_WIDTH, add(half_h, half_h))
            }
            KeySwatch::Box { shape, .. } => match shape {
                BoxShape::Circle => (16 * UNIT, 16 * UNIT),
                BoxShape::Person => (16 * UNIT, 18 * UNIT),
                BoxShape::Cloud => (28 * UNIT, 14 * UNIT),
                BoxShape::Rectangle
                | BoxShape::Cylinder
                | BoxShape::Document
                | BoxShape::Hexagon
                | BoxShape::Queue
                | BoxShape::Diamond
                | BoxShape::Pill
                | BoxShape::Oval
                | BoxShape::Text => (24 * UNIT, 14 * UNIT),
            },
        }
    };

    // Pack entries left to right into rows that stay within `avail`.
    let mut rows: Vec<Vec<(usize, i64, i64, i64)>> = Vec::new();
    let mut row_x = 0_i64;
    for (n, entry) in measured.key.iter().enumerate() {
        let (sw, sh) = swatch_size(&entry.swatch);
        let width = add(sw, add(SWATCH_GAP, entry.caption.width));
        let fits = rows.last().is_some_and(|current| {
            current.is_empty() || add(row_x, add(entry_gap, width)) <= avail
        });
        if !fits {
            rows.push(Vec::new());
            row_x = 0;
        }
        if let Some(current) = rows.last_mut() {
            if !current.is_empty() {
                row_x = add(row_x, entry_gap);
            }
            current.push((n, sw, sh, width));
            row_x = add(row_x, width);
        }
    }

    let mut last_bottom = content_bottom;
    for row in rows {
        let row_height = row
            .iter()
            .filter_map(|&(n, _, sh, _)| Some(sh.max(measured.key.get(n)?.caption.height)))
            .max()
            .unwrap_or(0);
        let row_height = up_whole(row_height);
        let row_mid = floor_whole(add(row_y, half(row_height)));
        let mut x = x_start;
        for (n, sw, sh, width) in row {
            let Some(entry) = measured.key.get(n) else {
                continue;
            };
            match &entry.swatch {
                KeySwatch::Line { stroke, dash } => {
                    let half_h = half(sh);
                    let r = rect(x, sub(row_mid, half_h), add(x, sw), add(row_mid, half_h));
                    let item = Item {
                        role: Role::Box,
                        rect: r,
                        slot: r,
                        parent: None,
                        edge: None,
                    };
                    let idx = out.push(item, ItemRef::Key(n, KeyPart::Swatch));
                    out.ops.push(Op {
                        item: idx,
                        parts: false,
                        kind: OpKind::Rule {
                            from: Point {
                                x: to_i32(x),
                                y: to_i32(row_mid),
                            },
                            to: Point {
                                x: to_i32(add(x, sw)),
                                y: to_i32(row_mid),
                            },
                            width: *stroke,
                            color: entry.color.line,
                            group: 0,
                            dash: dash.map(|(on, off)| Dash { on, off, grid: 1 }),
                        },
                    });
                }
                KeySwatch::Box { style, shape } => {
                    let sy0 = floor_whole(sub(row_mid, half(sh)));
                    let r = rect(x, sy0, add(x, sw), add(sy0, sh));
                    let radius = if matches!(
                        *shape,
                        BoxShape::Rectangle | BoxShape::Document | BoxShape::Person
                    ) {
                        style.radius.min(3 * 1024)
                    } else {
                        0
                    };
                    let swatch_style = BoxStyle {
                        radius,
                        ..style.clone()
                    };
                    let item = Item {
                        role: Role::Box,
                        rect: r,
                        slot: within_border(r, swatch_style.stroke),
                        parent: None,
                        edge: None,
                    };
                    let idx = out.push(item, ItemRef::Key(n, KeyPart::Swatch));
                    out.ops
                        .push(draw::frame(idx, r, &swatch_style, entry.color));
                }
            }
            let lx = add(x, add(sw, SWATCH_GAP));
            let caption = &entry.caption;
            if let Some(block) = &caption.label {
                let room_top = sub(row_mid, half(caption.height));
                let slot = rect(
                    lx,
                    room_top,
                    add(lx, caption.width),
                    add(room_top, caption.height),
                );
                let spot = Spot {
                    anchor: add(lx, caption.left),
                    top: add(caption.centred(row_mid), caption.label_top),
                    room: add(room_top, caption.label_top),
                    edge: Some(Side::Left(lx)),
                };
                out.text(
                    block,
                    spot,
                    slot,
                    None,
                    ItemRef::Key(n, KeyPart::Label),
                    measured.kit.muted,
                );
            }
            x = add(x, add(width, entry_gap));
        }
        last_bottom = add(row_y, row_height);
        row_y = up_whole(add(last_bottom, row_gap));
    }

    if out.items.len() > ITEM_LIMIT {
        return Err(vec![of_file(
            measured.figure,
            Code::S016,
            format!(
                "The figure draws {} items; the most is {ITEM_LIMIT}.",
                out.items.len()
            ),
        )]);
    }
    let height = up_whole(add(last_bottom, margin.bottom));
    if height > i64::from(CANVAS_LIMIT) {
        return Err(vec![too_large(measured.figure)]);
    }
    arrangement.canvas.y1 = arrangement.canvas.y1.max(to_i32(height));
    Ok(())
}

/// The scene the items make on this canvas.
pub(crate) fn scene(
    measured: &Measured<'_>,
    arrangement: &Arrangement,
    items: Vec<Item>,
    edges: Vec<Edge>,
) -> Scene {
    Scene {
        canvas: arrangement.canvas,
        clearance: measured.kit.spacing.clearance.max(0),
        items,
        edges,
        allows: Vec::new(),
        strokes: Vec::new(),
        groups: Vec::new(),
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
    let scene = scene(measured, arrangement, out.items, edges);
    let drawing = Drawing {
        width: canvas.x1,
        height: canvas.y1,
        background: measured.kit.paper,
        ops: out.ops,
    };
    let placed = Placed::new(scene, out.table, drawing).map_err(|error| {
        vec![of_file(
            measured.figure,
            Code::I001,
            format!("The scene and the drawing do not fit one another: {error:?}."),
        )]
    })?;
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
        out.text(block, spot, slot, None, ItemRef::Figure, measured.kit.ink);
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
        out.text(block, spot, slot, None, ItemRef::Figure, measured.kit.muted);
    }
}

/// Draws a grid-placed framed `[key]` legend card inside its cell (`#426`).
fn draw_key_card(
    measured: &Measured<'_>,
    b: &MeasuredBox<'_>,
    outer: Rect,
    index: usize,
    out: &mut Out,
) {
    const U: i64 = 1024;
    const SWATCH_W: i64 = 24 * U;
    const SWATCH_H: i64 = 14 * U;
    const SWATCH_GAP: i64 = 8 * U;
    const COL_GAP: i64 = 16 * U;
    const ROW_GAP: i64 = 7 * U;

    let surface = measured
        .figure
        .key_card
        .surface
        .as_ref()
        .map_or(Surface::Card, |s| s.value);
    let (card_color, filled) = draw::apply_surface(measured.kit, measured.kit.neutral, surface);
    if filled || b.style.stroke > 0 {
        out.ops.push(Op {
            item: index,
            parts: false,
            kind: OpKind::Rect {
                rect: outer,
                radius: b.style.radius.max(0),
                fill: filled.then_some(card_color.fill),
                stroke: (b.style.stroke > 0).then_some(Stroke {
                    color: card_color.border,
                    width: b.style.stroke,
                }),
                dash: None,
                gaps: Vec::new(),
            },
        });
    }

    let inset = Sides::new(b.style.padding, b.style.stroke);
    let left = add(i64::from(outer.x0), inset.left);
    let right = sub(i64::from(outer.x1), inset.right);
    let mut y = add(i64::from(outer.y0), inset.top);

    if let Some(title) = &measured.key_card_title
        && let Some(block) = &title.label
    {
        let h = up_whole(title.height);
        let slot = rect(left, y, right, add(y, h));
        let spot = Spot {
            anchor: add(left, title.left),
            top: add(title.on_whole(y), title.label_top),
            room: add(y, title.label_top),
            edge: Some(Side::Left(left)),
        };
        out.text(
            block,
            spot,
            slot,
            Some(index),
            ItemRef::BoxLabel(b.decl.name.value.clone()),
            measured.kit.muted,
        );
        y = add(add(y, h), 8 * U);
    }

    let cols = measured
        .figure
        .key_card
        .columns
        .as_ref()
        .map_or(1, |c| c.value)
        .max(1);
    let mut col_widths = vec![0_i64; cols];
    for (idx, entry) in measured.key.iter().enumerate() {
        let c = idx % cols;
        let w = add(add(SWATCH_W, SWATCH_GAP), entry.caption.width);
        if let Some(cw) = col_widths.get_mut(c) {
            *cw = (*cw).max(w);
        }
    }

    for (row_idx, chunk) in measured.key.chunks(cols).enumerate() {
        let row_h = up_whole(
            chunk
                .iter()
                .map(|e| e.caption.height.max(SWATCH_H))
                .max()
                .unwrap_or(SWATCH_H),
        );
        let row_mid = floor_whole(add(y, half(row_h)));
        let mut x = left;
        for (c, entry) in chunk.iter().enumerate() {
            let entry_idx = row_idx.saturating_mul(cols).saturating_add(c);
            match &entry.swatch {
                KeySwatch::Line { stroke, dash } => {
                    out.ops.push(Op {
                        item: index,
                        parts: false,
                        kind: OpKind::Rule {
                            from: Point {
                                x: to_i32(x),
                                y: to_i32(row_mid),
                            },
                            to: Point {
                                x: to_i32(add(x, SWATCH_W)),
                                y: to_i32(row_mid),
                            },
                            width: *stroke,
                            color: entry.color.line,
                            group: 0,
                            dash: dash.map(|(on, off)| Dash { on, off, grid: 1 }),
                        },
                    });
                }
                KeySwatch::Box { style, shape } => {
                    let sy0 = floor_whole(sub(row_mid, half(SWATCH_H)));
                    let r = rect(x, sy0, add(x, SWATCH_W), add(sy0, SWATCH_H));
                    let swatch_style = BoxStyle {
                        radius: if matches!(
                            *shape,
                            BoxShape::Rectangle | BoxShape::Document | BoxShape::Person
                        ) {
                            style.radius.min(3 * 1024)
                        } else {
                            0
                        },
                        ..style.clone()
                    };
                    out.ops
                        .push(draw::frame(index, r, &swatch_style, entry.color));
                }
            }
            let lx = add(x, add(SWATCH_W, SWATCH_GAP));
            let caption = &entry.caption;
            if let Some(block) = &caption.label {
                let room_top = sub(row_mid, half(caption.height));
                let slot = rect(
                    lx,
                    room_top,
                    add(lx, caption.width).min(right),
                    add(room_top, caption.height),
                );
                let spot = Spot {
                    anchor: add(lx, caption.left),
                    top: add(caption.centred(row_mid), caption.label_top),
                    room: add(room_top, caption.label_top),
                    edge: Some(Side::Left(lx)),
                };
                out.text(
                    block,
                    spot,
                    slot,
                    Some(index),
                    ItemRef::Key(entry_idx, KeyPart::Label),
                    measured.kit.muted,
                );
            }
            x = add(x, add(col_widths.get(c).copied().unwrap_or(0), COL_GAP));
        }
        y = up_whole(add(add(y, row_h), ROW_GAP));
    }
}

/// Emits non-hierarchical `[zone.<id>]` z-layer `-1` backdrops and `[callout.<id>]` box-anchored
/// exterior captions (checked via proved `tympan_kernel::shape::check_anchored_caption`, `#426`).
pub(crate) fn zones_and_callouts(
    measured: &Measured<'_>,
    arrangement: &mut Arrangement,
    out: &mut Out,
) -> Result<(), Vec<Diagnostic>> {
    const U: i64 = 1024;
    let margin = Sides::new(measured.kit.spacing.margin, 0);

    // 1. Compute and prepend `[zone.<id>]` backdrops at z-layer `-1` behind all boxes & edges.
    let mut backdrop_ops: Vec<Op> = Vec::new();
    let mut zone_labels: Vec<(Rect, usize)> = Vec::new();
    let mut shift_x = 0_i64;
    let mut shift_y = 0_i64;

    let mut zone_rects: Vec<Option<Rect>> = Vec::with_capacity(measured.zones.len());
    for (zi, zone) in measured.zones.iter().enumerate() {
        let mut union: Option<Rect> = None;
        for m in &zone.decl.over {
            if let Some(f) = arrangement.boxes.get(&m.value) {
                union = Some(match union {
                    None => f.rect,
                    Some(u) => Rect {
                        x0: u.x0.min(f.rect.x0),
                        y0: u.y0.min(f.rect.y0),
                        x1: u.x1.max(f.rect.x1),
                        y1: u.y1.max(f.rect.y1),
                    },
                });
            }
        }
        let Some(u) = union else {
            zone_rects.push(None);
            continue;
        };
        let label_h = zone
            .label
            .as_ref()
            .map_or(0, |c| add(up_whole(c.height), 8 * U));
        let foot_h = zone
            .footer
            .as_ref()
            .map_or(0, |c| add(up_whole(c.height), 8 * U));
        let pad_x = 18 * U;
        let pad_top = add(14 * U, label_h);
        let pad_bot = add(14 * U, foot_h);
        let mut zr = rect(
            sub(i64::from(u.x0), pad_x),
            sub(i64::from(u.y0), pad_top),
            add(i64::from(u.x1), pad_x),
            add(i64::from(u.y1), pad_bot),
        );
        // For proportional shapes (e.g. `cloud-backdrop`), expand outer bounds so the member
        // union + labels sit cleanly inside the certified inner `slot_permille`.
        if let Some(sh_name) = &zone.decl.shape
            && let Some(tmpl) = measured.figure.shapes.get(&sh_name.value)
            && let ShapeSizing::Proportional { slot_permille, .. } = tmpl.sizing
        {
            let sw = i64::from(slot_permille[2].saturating_sub(slot_permille[0]).max(200));
            let sh = i64::from(slot_permille[3].saturating_sub(slot_permille[1]).max(200));
            let inner_w = sub(i64::from(zr.x1), i64::from(zr.x0));
            let inner_h = sub(i64::from(zr.y1), i64::from(zr.y0));
            let raw_w = up_whole(inner_w.saturating_mul(1000).div_euclid(sw));
            let full_h = up_whole(inner_h.saturating_mul(1000).div_euclid(sh));
            // Keep proportional backdrops comfortably balanced without encroaching on neighbours.
            let full_w = raw_w.max(up_whole(full_h.saturating_mul(70).div_euclid(100)));
            let cx = half(add(i64::from(zr.x0), i64::from(zr.x1)));
            let ox0 = sub(cx, half(full_w));
            let oy0 = sub(
                i64::from(zr.y0),
                full_h
                    .saturating_mul(i64::from(slot_permille[1]))
                    .div_euclid(1000),
            );
            zr = rect(ox0, oy0, add(ox0, full_w), add(oy0, full_h));
        }
        let min_top = arrangement.title.max(margin.top);
        if i64::from(zr.x0) < margin.left {
            shift_x = shift_x.max(sub(margin.left, i64::from(zr.x0)));
        }
        if i64::from(zr.y0) < min_top {
            shift_y = shift_y.max(sub(min_top, i64::from(zr.y0)));
        }
        zone_rects.push(Some(zr));
        zone_labels.push((zr, zi));
    }

    if shift_x > 0 || shift_y > 0 {
        let dx = to_i32(up_whole(shift_x));
        let dy = to_i32(up_whole(shift_y));
        moved(arrangement, out, (dx, dy));
        for zr in zone_rects.iter_mut().flatten() {
            zr.x0 = zr.x0.saturating_add(dx);
            zr.y0 = zr.y0.saturating_add(dy);
            zr.x1 = zr.x1.saturating_add(dx);
            zr.y1 = zr.y1.saturating_add(dy);
        }
    }

    for (zone, zr) in measured.zones.iter().zip(&zone_rects) {
        let Some(&zr) = zr.as_ref() else { continue };
        arrangement.canvas.x1 = arrangement
            .canvas
            .x1
            .max(to_i32(up_whole(add(i64::from(zr.x1), margin.right))));
        arrangement.canvas.y1 = arrangement
            .canvas
            .y1
            .max(to_i32(up_whole(add(i64::from(zr.y1), margin.bottom))));

        let mut zstyle = measured.kit.container.clone();
        if let Some(border) = zone.border {
            zstyle = border.on(&zstyle);
        } else if zone
            .decl
            .border
            .as_ref()
            .is_some_and(|b| b.value.as_str() == "none")
        {
            zstyle.stroke = 0;
        }
        if let Some(sh_name) = &zone.decl.shape
            && let Some(tmpl) = measured.figure.shapes.get(&sh_name.value)
            && let Some(op) = draw::custom_shape(0, zr, tmpl, &zstyle, zone.color, zone.filled)
        {
            backdrop_ops.push(op);
        } else if zone.filled || zstyle.stroke > 0 {
            backdrop_ops.push(Op {
                item: 0,
                parts: false,
                kind: OpKind::Rect {
                    rect: zr,
                    radius: zstyle.radius.max(8 * 1024),
                    fill: zone.filled.then_some(zone.color.fill),
                    stroke: (zstyle.stroke > 0).then_some(Stroke {
                        color: zone.color.border,
                        width: zstyle.stroke,
                    }),
                    dash: tympan_model::border::Broken::of(zstyle.dash),
                    gaps: Vec::new(),
                },
            });
        }
        // Emit zone header & footer captions as normal top-layer text ops.
        let mut inner_x0 = add(i64::from(zr.x0), 14 * U);
        let mut inner_x1 = sub(i64::from(zr.x1), 14 * U);
        let mut inner_y0 = add(i64::from(zr.y0), 10 * U);
        let mut inner_y1 = sub(i64::from(zr.y1), 10 * U);
        if let Some(sh_name) = &zone.decl.shape
            && let Some(tmpl) = measured.figure.shapes.get(&sh_name.value)
            && let Some(compiled) = tympan_model::shape_pack::compile(tmpl, zr)
        {
            inner_x0 = i64::from(compiled.slot.x0);
            inner_x1 = i64::from(compiled.slot.x1);
            inner_y0 = i64::from(compiled.slot.y0);
            inner_y1 = i64::from(compiled.slot.y1);
        }
        if let Some(lbl) = &zone.label
            && let Some(block) = &lbl.label
        {
            let h = up_whole(lbl.height);
            let slot = rect(
                inner_x0,
                inner_y0,
                add(inner_x0, lbl.width).min(inner_x1),
                add(inner_y0, h),
            );
            let spot = Spot {
                anchor: add(inner_x0, lbl.left),
                top: add(lbl.on_whole(inner_y0), lbl.label_top),
                room: add(inner_y0, lbl.label_top),
                edge: Some(Side::Left(inner_x0)),
            };
            out.text(
                block,
                spot,
                slot,
                None,
                ItemRef::BoxLabel(zone.decl.name.value.clone()),
                measured.kit.muted,
            );
        }
        if let Some(foot) = &zone.footer
            && let Some(block) = &foot.label
        {
            let h = up_whole(foot.height);
            let fy0 = sub(inner_y1, h);
            let slot = rect(
                inner_x0,
                fy0,
                add(inner_x0, foot.width).min(inner_x1),
                inner_y1,
            );
            let spot = Spot {
                anchor: add(inner_x0, foot.left),
                top: add(foot.on_whole(fy0), foot.label_top),
                room: add(fy0, foot.label_top),
                edge: Some(Side::Left(inner_x0)),
            };
            out.text(
                block,
                spot,
                slot,
                None,
                ItemRef::BoxNote(zone.decl.name.value.clone()),
                measured.kit.muted,
            );
        }
    }
    if !backdrop_ops.is_empty() {
        backdrop_ops.append(&mut out.ops);
        out.ops = backdrop_ops;
    }

    // 2. Place `[callout.<id>]` box-anchored exterior captions and verify with proved kernel.
    let mut callout_diags = Vec::new();
    for callout in &measured.callouts {
        let Some(anchor_frame) = arrangement.boxes.get(&callout.decl.to.value).cloned() else {
            continue;
        };
        let anchor = anchor_frame.rect;
        let gap = callout
            .decl
            .gap
            .as_ref()
            .map_or(14 * U, |g| i64::from(g.value).max(4 * U));
        let cw = up_whole(callout.caption.width);
        let ch = up_whole(callout.caption.height);
        let mid_x = half(add(i64::from(anchor.x0), i64::from(anchor.x1)));
        let mid_y = half(add(i64::from(anchor.y0), i64::from(anchor.y1)));
        let mut cr = match callout.decl.side.value {
            FigSide::N => rect(
                sub(mid_x, half(cw)),
                sub(sub(i64::from(anchor.y0), gap), ch),
                add(sub(mid_x, half(cw)), cw),
                sub(i64::from(anchor.y0), gap),
            ),
            FigSide::S => rect(
                sub(mid_x, half(cw)),
                add(i64::from(anchor.y1), gap),
                add(sub(mid_x, half(cw)), cw),
                add(add(i64::from(anchor.y1), gap), ch),
            ),
            FigSide::W => rect(
                sub(sub(i64::from(anchor.x0), gap), cw),
                sub(mid_y, half(ch)),
                sub(i64::from(anchor.x0), gap),
                add(sub(mid_y, half(ch)), ch),
            ),
            FigSide::E => rect(
                add(i64::from(anchor.x1), gap),
                sub(mid_y, half(ch)),
                add(add(i64::from(anchor.x1), gap), cw),
                add(sub(mid_y, half(ch)), ch),
            ),
        };

        // Keep callout clear of any previously placed label (e.g. a `[zone.*]` header or footer)
        // by stepping further along `callout.side` if needed.
        for _ in 0..8 {
            let hits_label = out.items.iter().any(|it| {
                it.role == Role::Label
                    && tympan_kernel::geom::gap_x(cr, it.slot) < 4 * 1024
                    && tympan_kernel::geom::gap_y(cr, it.slot) < 4 * 1024
            });
            if !hits_label {
                break;
            }
            let step = 10 * 1024;
            match callout.decl.side.value {
                FigSide::N => {
                    cr.y0 = cr.y0.saturating_sub(step);
                    cr.y1 = cr.y1.saturating_sub(step);
                }
                FigSide::S => {
                    cr.y0 = cr.y0.saturating_add(step);
                    cr.y1 = cr.y1.saturating_add(step);
                }
                FigSide::W => {
                    cr.x0 = cr.x0.saturating_sub(step);
                    cr.x1 = cr.x1.saturating_sub(step);
                }
                FigSide::E => {
                    cr.x0 = cr.x0.saturating_add(step);
                    cr.x1 = cr.x1.saturating_add(step);
                }
            }
        }

        let min_top = arrangement.title.max(margin.top);
        let dx = if i64::from(cr.x0) < margin.left {
            to_i32(up_whole(sub(margin.left, i64::from(cr.x0))))
        } else {
            0
        };
        let dy = if i64::from(cr.y0) < min_top {
            to_i32(up_whole(sub(min_top, i64::from(cr.y0))))
        } else {
            0
        };
        if dx > 0 || dy > 0 {
            moved(arrangement, out, (dx, dy));
            cr.x0 = cr.x0.saturating_add(dx);
            cr.y0 = cr.y0.saturating_add(dy);
            cr.x1 = cr.x1.saturating_add(dx);
            cr.y1 = cr.y1.saturating_add(dy);
        }
        arrangement.canvas.x1 = arrangement
            .canvas
            .x1
            .max(to_i32(up_whole(add(i64::from(cr.x1), margin.right))));
        arrangement.canvas.y1 = arrangement
            .canvas
            .y1
            .max(to_i32(up_whole(add(i64::from(cr.y1), margin.bottom))));

        let anchor_now = arrangement
            .boxes
            .get(&callout.decl.to.value)
            .map_or(anchor, |f| f.rect);
        let foreign: Vec<Rect> = arrangement
            .boxes
            .iter()
            .filter(|(k, _)| **k != callout.decl.to.value)
            .map(|(_, f)| f.rect)
            .collect();
        let max_gap = to_i32(gap.max(48 * U));
        if matches!(
            check_anchored_caption(cr, anchor_now, max_gap, &foreign),
            CaptionStatus::Detached
        ) {
            let mut d = Diagnostic::new(
                Code::G019,
                format!(
                    "Callout '{}' is farther than its allowed gap from '{}'.",
                    callout.decl.name.value, callout.decl.to.value
                ),
            );
            d.subjects.push(measured.figure.subject(
                Some(&ItemRef::BoxNote(callout.decl.name.value.clone())),
                &callout.decl.name.path,
                callout.decl.name.span,
            ));
            callout_diags.push(d);
        }

        // Draw optional subtle leader rule between anchor edge and callout.
        if callout.decl.leader {
            let (p0, p1) = match callout.decl.side.value {
                FigSide::N => (
                    Point {
                        x: to_i32(half(add(
                            i64::from(anchor_now.x0),
                            i64::from(anchor_now.x1),
                        ))),
                        y: anchor_now.y0,
                    },
                    Point {
                        x: to_i32(half(add(i64::from(cr.x0), i64::from(cr.x1)))),
                        y: cr.y1.saturating_add(2 * 1024),
                    },
                ),
                FigSide::S => (
                    Point {
                        x: to_i32(half(add(
                            i64::from(anchor_now.x0),
                            i64::from(anchor_now.x1),
                        ))),
                        y: anchor_now.y1,
                    },
                    Point {
                        x: to_i32(half(add(i64::from(cr.x0), i64::from(cr.x1)))),
                        y: cr.y0.saturating_sub(2 * 1024),
                    },
                ),
                FigSide::W => (
                    Point {
                        x: anchor_now.x0,
                        y: to_i32(half(add(
                            i64::from(anchor_now.y0),
                            i64::from(anchor_now.y1),
                        ))),
                    },
                    Point {
                        x: cr.x1.saturating_add(2 * 1024),
                        y: to_i32(half(add(i64::from(cr.y0), i64::from(cr.y1)))),
                    },
                ),
                FigSide::E => (
                    Point {
                        x: anchor_now.x1,
                        y: to_i32(half(add(
                            i64::from(anchor_now.y0),
                            i64::from(anchor_now.y1),
                        ))),
                    },
                    Point {
                        x: cr.x0.saturating_sub(2 * 1024),
                        y: to_i32(half(add(i64::from(cr.y0), i64::from(cr.y1)))),
                    },
                ),
            };
            out.ops.push(Op {
                item: 0,
                parts: false,
                kind: OpKind::Rule {
                    from: p0,
                    to: p1,
                    width: 1024,
                    color: draw::mix_rgb(measured.kit.paper, callout.color.line, 60),
                    group: 0,
                    dash: Some(Dash {
                        on: 3 * 1024,
                        off: 3 * 1024,
                        grid: 1,
                    }),
                },
            });
        }

        let text_color = if callout.decl.color.is_some() {
            callout.color.text
        } else {
            measured.kit.muted
        };
        if let Some(block) = &callout.caption.label {
            let lx = i64::from(cr.x0);
            let ly = i64::from(cr.y0);
            let spot = Spot {
                anchor: add(lx, callout.caption.left),
                top: add(callout.caption.on_whole(ly), callout.caption.label_top),
                room: add(ly, callout.caption.label_top),
                edge: Some(Side::Left(lx)),
            };
            out.text(
                block,
                spot,
                cr,
                None,
                ItemRef::BoxNote(callout.decl.name.value.clone()),
                text_color,
            );
        }
    }
    if !callout_diags.is_empty() {
        return Err(callout_diags);
    }
    Ok(())
}

/// The symbol and captions of one box.
fn contents(
    measured: &Measured<'_>,
    b: &MeasuredBox<'_>,
    frame: &Frame,
    index: usize,
    painted_color: ColorRole,
    muted_text: bool,
    out: &mut Out,
) {
    let outer = frame.rect;
    // The room for symbol and caption: a container's heading band, or a box's inside. Its
    // middle is kept apart, so that content too large for it overflows evenly.
    let (x0, y0) = (i64::from(outer.x0), i64::from(outer.y0));
    let (x1, y1) = (i64::from(outer.x1), i64::from(outer.y1));
    let (x0, y0, x1, y1) = match (&b.decl.container, frame.band) {
        (Some(_), Some(band)) => (
            i64::from(band.x0),
            i64::from(band.y0),
            i64::from(band.x1),
            i64::from(band.y1),
        ),
        (Some(_), None) => return,
        (None, _) => {
            let inset = Sides::new(b.style.padding, b.style.stroke);
            (
                add(x0, inset.left),
                add(y0, inset.top),
                sub(x1, inset.right),
                sub(y1, inset.bottom),
            )
        }
    };
    let (centre_x, centre_y) = (half(add(x0, x1)), half(add(y0, y1)));
    let area = rect(x0, y0, x1, y1);
    let (left, top) = (i64::from(area.x0), i64::from(area.y0));
    let (right, bottom) = (i64::from(area.x1), i64::from(area.y1));
    let caption: &Caption = &b.caption;
    let words = b.style.shape == BoxShape::Text;
    let symbol_room = add(b.symbol_width, b.symbol_gap);
    let group = add(symbol_room, caption.width);
    // A box's content is centred on its own middle, which a fixed size may put outside the
    // clamped area.
    let group_left = match caption.flush {
        Flush::Left | Flush::Right if b.decl.container.is_some() || words => {
            caption.flush.start(left, right, group)
        }
        Flush::Left | Flush::Right | Flush::Center => sub(centre_x, half(group)),
    };
    // A heading keeps to the outer side of its band, unless its symbol is the taller.
    let centred = b.decl.container.is_none() || b.symbol_height > caption.height;
    // The room the caption reserves is centred as a whole; its text, by its capitals.
    let room_top = if centred {
        sub(centre_y, half(caption.height))
    } else if b.heading_below() {
        sub(bottom, caption.height)
    } else {
        top
    };
    let caption_top = if centred {
        caption.centred(centre_y)
    } else {
        caption.on_whole(room_top)
    };

    if let Some(symbol) = b.symbol {
        let y = sub(centre_y, half(b.symbol_height));
        let painted = rect(
            group_left,
            y,
            add(group_left, b.symbol_width),
            add(y, b.symbol_height),
        );
        if !contains(outer, painted) {
            out.found.push(symbol_outside(measured, b, outer, painted));
        }
        let origin = (
            sub(group_left, i64::from(symbol.bounds.x0)),
            sub(y, i64::from(symbol.bounds.y0)),
        );
        let item = if b.decl.container.is_some() {
            // The kit promises that the bounds hold the ink. A stroke that ends on them may
            // still be taken to reach half its width past, so the room is that much larger,
            // as far as the caption beside it, the border of the container and the top and
            // bottom of the heading band allow.
            let inside = within_border(outer, b.style.stroke);
            let stroke = symbol.shapes.iter().filter_map(|shape| shape.stroke);
            let widest = stroke.map(|s| i64::from(s.width)).max().unwrap_or(0);
            let by = half(add(widest, 1));
            let grown = |from: i32, to: i32, low: i64, high: i64| {
                (
                    sub(i64::from(from), by).max(low.min(i64::from(from))),
                    add(i64::from(to), by).min(high.max(i64::from(to))),
                )
            };
            let beside = if caption.is_empty() {
                i64::from(inside.x1)
            } else {
                add(group_left, symbol_room).min(i64::from(inside.x1))
            };
            let (x0, x1) = grown(painted.x0, painted.x1, i64::from(inside.x0), beside);
            let (y0, y1) = grown(painted.y0, painted.y1, top, bottom);
            let ink = rect(x0, y0, x1, y1);
            let item = Item {
                role: Role::Label,
                rect: ink,
                slot: ink,
                parent: Some(index),
                edge: None,
            };
            out.push(item, ItemRef::Box(b.decl.name.value.clone()))
        } else {
            index
        };
        out.ops.push(draw::symbol(
            item,
            symbol,
            (to_i32(origin.0), to_i32(origin.1)),
            painted_color,
            measured.kit,
        ));
    }

    let text_left = add(group_left, symbol_room);
    let anchor = add(text_left, caption.left);
    // A heading set flush left, with no symbol before it, starts with its ink on the edge;
    // so do words without a box, and set flush right they end with it there.
    let flush_left = (b.decl.container.is_some() || words) && caption.flush == Flush::Left;
    let edge = if flush_left && b.symbol.is_none() {
        Some(Side::Left(text_left))
    } else if words && caption.flush == Flush::Right {
        Some(Side::Right(right))
    } else {
        None
    };
    let spot = |down: i64| Spot {
        anchor,
        top: add(caption_top, down),
        room: add(room_top, down),
        edge,
    };
    // A box's text has the whole of its inside. A heading takes no more than it needs, so
    // that routes may pass beside it.
    let (slot_left, slot_right) = if b.decl.container.is_some() {
        (
            text_left.clamp(left, right),
            add(text_left, caption.width).clamp(left, right),
        )
    } else if b.symbol.is_some() {
        (text_left.clamp(left, right), right)
    } else {
        (left, right)
    };
    let split = add(room_top, caption.split).clamp(top, bottom);
    let name = &b.decl.name.value;
    let color = if muted_text || (b.decl.container.is_some() && !b.coloured) {
        measured.kit.muted
    } else if words && !b.coloured {
        // The quieter role is as quiet as a note.
        let role = b.decl.text.as_ref().map(|text| text.value.as_str());
        if role == Some("note") {
            measured.kit.muted
        } else {
            measured.kit.ink
        }
    } else {
        painted_color.text
    };
    let quiet = if words && b.coloured {
        b.color.text
    } else {
        measured.kit.muted
    };
    if let Some(block) = &caption.label {
        let end = if caption.note.is_some() {
            split
        } else {
            bottom
        };
        out.text(
            block,
            spot(caption.label_top),
            rect(slot_left, top, slot_right, end),
            Some(index),
            ItemRef::BoxLabel(name.clone()),
            color,
        );
    }
    if let Some(block) = &caption.note {
        let start = if caption.label.is_some() { split } else { top };
        out.text(
            block,
            spot(caption.note_top),
            rect(slot_left, start, slot_right, bottom),
            Some(index),
            ItemRef::BoxNote(name.clone()),
            quiet,
        );
    }
}

/// A symbol too large for a box that was fixed too small for it: layout says so, naming the
/// symbol, since a leaf's has no item of its own for the checker to see.
fn symbol_outside(
    measured: &Measured<'_>,
    b: &MeasuredBox<'_>,
    outer: Rect,
    painted: Rect,
) -> Diagnostic {
    let over = |from: i32, to: i32, low: i32, high: i32| {
        sub(i64::from(from), i64::from(low))
            .max(sub(i64::from(high), i64::from(to)))
            .max(0)
    };
    let dx = over(outer.x0, outer.x1, painted.x0, painted.x1);
    let dy = over(outer.y0, outer.y1, painted.y0, painted.y1);
    let name = &b.decl.name.value;
    let mut diagnostic = Diagnostic::new(
        Code::G002,
        format!(
            "The symbol of '{name}' sticks out of its box by {} by {} units.",
            needed(dx),
            needed(dy)
        ),
    );
    if let Some(symbol) = &b.decl.symbol {
        let item = ItemRef::Box(name.clone());
        diagnostic.subjects.push(
            measured
                .figure
                .subject(Some(&item), &symbol.path, symbol.span),
        );
    }
    diagnostic.measurements.set("overflow_x", Units(to_i32(dx)));
    diagnostic.measurements.set("overflow_y", Units(to_i32(dy)));
    diagnostic
}

/// Moves everything but the figure's title right and down, and the canvas's far corner with it,
/// by whole units. Every distance but those to the title and to the canvas's left and top stays.
pub(crate) fn moved(arrangement: &mut Arrangement, out: &mut Out, (dx, dy): (i32, i32)) {
    let point = |p: &mut Point| {
        p.x = p.x.saturating_add(dx);
        p.y = p.y.saturating_add(dy);
    };
    let rect = |r: &mut Rect| {
        r.x0 = r.x0.saturating_add(dx);
        r.y0 = r.y0.saturating_add(dy);
        r.x1 = r.x1.saturating_add(dx);
        r.y1 = r.y1.saturating_add(dy);
    };
    let title: Vec<bool> = (0..out.items.len())
        .map(|i| matches!(out.table.get(i), Some(ItemRef::Figure)))
        .collect();
    let stays = |i: usize| title.get(i).copied().unwrap_or(false);
    for (i, item) in out.items.iter_mut().enumerate() {
        if !stays(i) {
            rect(&mut item.rect);
            rect(&mut item.slot);
        }
    }
    for frame in arrangement.boxes.values_mut() {
        rect(&mut frame.rect);
        if let Some(h) = &mut frame.heading {
            rect(h);
        }
        if let Some(b) = &mut frame.band {
            rect(b);
        }
    }
    for op in &mut out.ops {
        if stays(op.item) {
            continue;
        }
        match &mut op.kind {
            OpKind::Rect {
                rect: r,
                dash,
                gaps,
                ..
            } => {
                rect(r);
                gaps.iter_mut().for_each(rect);
                if let Some(broken) = dash {
                    broken.ends.iter_mut().for_each(rect);
                    // The head of a table, round which its border is solid, moves too.
                    broken.solid_to = broken.solid_to.map(|y| y.saturating_add(dy));
                }
            }
            OpKind::Outline { rect: r, dash, .. } => {
                rect(r);
                if let Some(broken) = dash {
                    broken.ends.iter_mut().for_each(rect);
                    broken.solid_to = broken.solid_to.map(|y| y.saturating_add(dy));
                }
            }
            OpKind::Route { points, gaps, .. } => {
                points.iter_mut().for_each(point);
                gaps.iter_mut().for_each(rect);
            }
            OpKind::Curve { pieces, .. } => {
                for p in pieces {
                    point(&mut p.p0);
                    point(&mut p.p3);
                    match &mut p.kind {
                        tympan_kernel::CurveKind::Line => {}
                        tympan_kernel::CurveKind::Quad { ctrl } => point(ctrl),
                        tympan_kernel::CurveKind::Cubic { c1, c2 } => {
                            point(c1);
                            point(c2);
                        }
                    }
                }
            }
            OpKind::Polygon { points, .. } | OpKind::Line { points, .. } => {
                points.iter_mut().for_each(point);
            }
            OpKind::Area { upper, lower, .. } => {
                upper.iter_mut().chain(lower).for_each(point);
            }
            OpKind::Head { tip, .. } => point(tip),
            OpKind::Glyphs { origin, .. } | OpKind::Symbol { origin, .. } => point(origin),
            OpKind::Rule { from, to, .. } => {
                point(from);
                point(to);
            }
            OpKind::Dot { centre, .. } => point(centre),
        }
    }
    arrangement.canvas.x1 = arrangement.canvas.x1.saturating_add(dx);
    arrangement.canvas.y1 = arrangement.canvas.y1.saturating_add(dy);
}
