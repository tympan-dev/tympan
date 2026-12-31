//! Embedding one or more charts into a diagram's grid (`#232`).
//!
//! Only `tympan-engine` knows both `tympan-chart` and `tympan-layout` (hard rule 4). This
//! module pre-places each embedded `[chart.<id>]` via `tympan-chart`, hands its content size
//! `(width, height)` to `tympan-layout`, and translates each chart's placed scene items, strokes
//! and drawing ops into the chart box's placed content rectangle.

use std::collections::BTreeMap;

use tympan_kernel::scene::{GROUP_LIMIT, ITEM_LIMIT, STROKE_LIMIT};
use tympan_kernel::{Item, Rect, Role, Scene, Stroke, admit, check};
use tympan_model::chart::{Chart, Kind as ChartKind};
use tympan_model::diag::{Code, Diagnostic, Subject};
use tympan_model::drawing::{Drawing, Op, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::Point;
use tympan_model::id::{ItemRef, Name};
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;
use tympan_text::Fonts;

use crate::allows;
use crate::findings::from_findings;

/// Sub-units per scene unit.
const UNIT: i32 = 1024;

/// A placed diagram together with its pre-placed embedded charts (empty for a plain diagram).
pub(crate) struct EmbeddedPlaced {
    pub placed: Placed,
    /// Each embedded chart's own standalone-frame placement, in `figure.charts().embedded()` order.
    pub charts: Vec<(Name, Placed)>,
    pub work: u64,
    /// Findings gathered from embedded charts (chart-stage findings and cell-grid kernel checks).
    pub extra_findings: Vec<Diagnostic>,
}

/// Places a diagram figure, including any embedded charts, returning the merged [`Placed`].
///
/// # Errors
///
/// Any diagnostic raised while placing the charts or laying out the diagram.
pub fn place_diagram(figure: &Figure, kit: &Kit, fonts: &Fonts) -> Result<Placed, Vec<Diagnostic>> {
    place_and_merge(figure, kit, fonts)
        .map(|ep| ep.placed)
        .map_err(|(found, _)| found)
}

/// Pre-places embedded charts, runs diagram layout with their content rectangles, and merges
/// their items, strokes and drawing ops into one combined [`Placed`].
pub(crate) fn place_and_merge(
    figure: &Figure,
    kit: &Kit,
    fonts: &Fonts,
) -> Result<EmbeddedPlaced, (Vec<Diagnostic>, u64)> {
    let embedded = figure.charts().embedded();
    if embedded.is_empty() {
        let (result, work) = tympan_layout::layout_counted(figure, kit, fonts);
        return match result {
            Ok(placed) => Ok(EmbeddedPlaced {
                placed,
                charts: Vec::new(),
                work,
                extra_findings: Vec::new(),
            }),
            Err(found) => Err((found, work)),
        };
    }

    let mut chart_placed: Vec<(&Chart, Placed)> = Vec::with_capacity(embedded.len());
    let mut sizes: BTreeMap<Name, (i32, i32)> = BTreeMap::new();
    let mut extra_findings: Vec<Diagnostic> = Vec::new();

    for chart in embedded {
        let cp = tympan_chart::place(figure, chart, kit, fonts).map_err(|e| (e, 0))?;
        // Heat maps and waffle charts use `CELL_CLEARANCE` (1 unit) between cells rather than the
        // diagram's box clearance (12 units), so run the kernel check on their own scene first.
        if matches!(chart.kind, ChartKind::Heatmap | ChartKind::Waffle) {
            extra_findings.extend(check_cells(figure, chart, &cp));
        }
        let r = cp.scene().items.first().map_or(
            Rect {
                x0: 0,
                y0: 0,
                x1: 0,
                y1: 0,
            },
            |i| i.rect,
        );
        sizes.insert(
            chart.name.value.clone(),
            (r.x1.saturating_sub(r.x0), r.y1.saturating_sub(r.y0)),
        );
        chart_placed.push((chart, cp));
    }

    let (diagram_result, work) = tympan_layout::layout_with_charts(figure, kit, fonts, &sizes);
    let diagram = diagram_result.map_err(|found| (found, work))?;

    let merged = merge(figure, kit, diagram, &chart_placed).map_err(|found| (found, work))?;

    for (chart, cp) in &chart_placed {
        extra_findings.extend(tympan_chart::findings(
            figure,
            chart,
            cp.scene(),
            cp.items(),
            cp.drawing(),
        ));
    }

    let charts = chart_placed
        .into_iter()
        .map(|(chart, cp)| (chart.name.value.clone(), cp))
        .collect();

    Ok(EmbeddedPlaced {
        placed: merged,
        charts,
        work,
        extra_findings,
    })
}

/// Runs `tympan-kernel::check` on a heat map or waffle chart's own cell-clearance scene.
fn check_cells(figure: &Figure, chart: &Chart, cp: &Placed) -> Vec<Diagnostic> {
    let mut scene = cp.scene().clone();
    scene.allows.clear();
    let admitted = match admit(scene) {
        Ok(admitted) => admitted,
        Err(refusal) => {
            return vec![of_file(
                &figure.source.name,
                Code::I001,
                format!(
                    "The scene of chart '{}' was not admitted by the checker: {refusal:?}.",
                    chart.name.value
                ),
            )];
        }
    };
    let violations = check(&admitted);
    let resolved = allows::resolve(figure, cp.items(), &violations);
    let mut checked_scene = admitted.scene().clone();
    checked_scene.allows = resolved.allows;
    let findings = (!checked_scene.allows.is_empty())
        .then(|| admit(checked_scene.clone()).ok().map(|a| check(&a)))
        .flatten()
        .unwrap_or(violations);
    from_findings(&findings, &checked_scene, cp.items(), figure)
}

/// Rounds a non-negative length up to a whole number of scene units, matching `tympan-layout`.
fn up_whole(v: i32) -> i32 {
    let v = v.max(0);
    v.saturating_add(UNIT.saturating_sub(1))
        .div_euclid(UNIT)
        .saturating_mul(UNIT)
}

/// Rounds down to a whole number of scene units.
fn floor_whole(v: i32) -> i32 {
    v.div_euclid(UNIT).saturating_mul(UNIT)
}

/// Translates `r` by `(dx, dy)`.
fn shift_rect(r: Rect, dx: i32, dy: i32) -> Rect {
    Rect {
        x0: r.x0.saturating_add(dx),
        y0: r.y0.saturating_add(dy),
        x1: r.x1.saturating_add(dx),
        y1: r.y1.saturating_add(dy),
    }
}

/// Translates `p` by `(dx, dy)`.
fn shift_point(p: Point, dx: i32, dy: i32) -> Point {
    Point {
        x: p.x.saturating_add(dx),
        y: p.y.saturating_add(dy),
    }
}

/// Translates a drawing op by `(dx, dy)`, remaps its `item`, and offsets its stroke `group`.
fn translate_op(mut op: Op, item: usize, dx: i32, dy: i32, group_base: usize) -> Op {
    op.item = item;
    match &mut op.kind {
        OpKind::Rect { rect, dash, .. } | OpKind::Outline { rect, dash, .. } => {
            *rect = shift_rect(*rect, dx, dy);
            if let Some(broken) = dash {
                for end in &mut broken.ends {
                    *end = shift_rect(*end, dx, dy);
                }
                broken.solid_to = broken.solid_to.map(|y| y.saturating_add(dy));
            }
        }
        OpKind::Route { points, stem, .. } => {
            for p in points {
                *p = shift_point(*p, dx, dy);
            }
            if let Some(stem) = stem {
                stem.until = shift_point(stem.until, dx, dy);
            }
        }
        OpKind::Polygon { points, .. } => {
            for p in points {
                *p = shift_point(*p, dx, dy);
            }
        }
        OpKind::Line { points, group, .. } => {
            for p in points {
                *p = shift_point(*p, dx, dy);
            }
            *group = group.saturating_add(group_base);
        }
        OpKind::Area {
            upper,
            lower,
            group,
            ..
        } => {
            for p in upper.iter_mut().chain(lower.iter_mut()) {
                *p = shift_point(*p, dx, dy);
            }
            *group = group.saturating_add(group_base);
        }
        OpKind::Rule {
            from, to, group, ..
        } => {
            *from = shift_point(*from, dx, dy);
            *to = shift_point(*to, dx, dy);
            *group = group.saturating_add(group_base);
        }
        OpKind::Dot { centre, group, .. } => {
            *centre = shift_point(*centre, dx, dy);
            *group = group.saturating_add(group_base);
        }
        OpKind::Curve { pieces, .. } => {
            for p in pieces {
                p.p0 = shift_point(p.p0, dx, dy);
                p.p3 = shift_point(p.p3, dx, dy);
                match &mut p.kind {
                    tympan_kernel::CurveKind::Line => {}
                    tympan_kernel::CurveKind::Quad { ctrl } => *ctrl = shift_point(*ctrl, dx, dy),
                    tympan_kernel::CurveKind::Cubic { c1, c2 } => {
                        *c1 = shift_point(*c1, dx, dy);
                        *c2 = shift_point(*c2, dx, dy);
                    }
                }
            }
        }
        OpKind::Head { tip, .. } => {
            *tip = shift_point(*tip, dx, dy);
        }
        OpKind::Glyphs { origin, .. } | OpKind::Symbol { origin, .. } => {
            *origin = shift_point(*origin, dx, dy);
        }
    }
    op
}

/// Merges every pre-placed embedded chart into `diagram`'s scene, item table and drawing.
fn merge(
    figure: &Figure,
    kit: &Kit,
    diagram: Placed,
    chart_placed: &[(&Chart, Placed)],
) -> Result<Placed, Vec<Diagnostic>> {
    let mut items = diagram.scene().items.clone();
    let mut table = diagram.items().clone();
    let mut strokes: Vec<Stroke> = diagram.scene().strokes.clone();
    let mut axes: BTreeMap<Name, Vec<String>> = BTreeMap::new();
    let mut ops_by_box: BTreeMap<usize, Vec<Op>> = BTreeMap::new();

    // Locate each chart's placed box in the diagram scene.
    let mut box_index: BTreeMap<Name, usize> = BTreeMap::new();
    for (idx, (item, what)) in items.iter().zip(table.iter()).enumerate() {
        if item.role == Role::Box
            && let ItemRef::Box(name) = what
        {
            box_index.insert(name.clone(), idx);
        }
    }

    let pad = kit.boxes.plain.padding;
    let border = kit.boxes.plain.stroke.max(0);
    let pad_left = up_whole(pad.left.max(0).saturating_add(border));
    let pad_right = up_whole(pad.right.max(0).saturating_add(border));
    let pad_top = up_whole(pad.top.max(0).saturating_add(border));
    let pad_bottom = up_whole(pad.bottom.max(0).saturating_add(border));

    for (chart, cp) in chart_placed {
        let name = &chart.name.value;
        let Some(&chart_box_idx) = box_index.get(name) else {
            return Err(vec![of_file(
                &figure.source.name,
                Code::I001,
                format!("Embedded chart '{name}' was not found in the placed diagram."),
            )]);
        };
        let Some(box_item) = items.get(chart_box_idx).copied() else {
            return Err(vec![of_file(
                &figure.source.name,
                Code::I001,
                format!("Embedded chart '{name}' box item is missing."),
            )]);
        };
        let box_rect = box_item.rect;
        let src_rect = cp.scene().items.first().map_or(
            Rect {
                x0: 0,
                y0: 0,
                x1: 0,
                y1: 0,
            },
            |i| i.rect,
        );
        let src_w = src_rect.x1.saturating_sub(src_rect.x0);
        let src_h = src_rect.y1.saturating_sub(src_rect.y0);
        let avail_w = box_rect
            .x1
            .saturating_sub(box_rect.x0)
            .saturating_sub(pad_left)
            .saturating_sub(pad_right);
        let avail_h = box_rect
            .y1
            .saturating_sub(box_rect.y0)
            .saturating_sub(pad_top)
            .saturating_sub(pad_bottom);
        let shift_x = floor_whole(avail_w.saturating_sub(src_w).max(0) >> 1);
        let shift_y = floor_whole(avail_h.saturating_sub(src_h).max(0) >> 1);
        let dx = box_rect
            .x0
            .saturating_add(pad_left)
            .saturating_add(shift_x)
            .saturating_sub(src_rect.x0);
        let dy = box_rect
            .y0
            .saturating_add(pad_top)
            .saturating_add(shift_y)
            .saturating_sub(src_rect.y0);

        let group_base = figure.charts().group_base(name).unwrap_or(0);
        let group_end = group_base.saturating_add(chart.stroke_groups());
        if group_end > GROUP_LIMIT {
            return Err(vec![of_file(
                &figure.source.name,
                Code::S016,
                format!(
                    "The figure's charts use {group_end} stroke groups; at most {GROUP_LIMIT} are \
                     checked."
                ),
            )]);
        }

        // Map chart-local item indices to combined-scene item indices.
        let mut item_map: Vec<usize> = Vec::with_capacity(cp.scene().items.len());
        for (k, (item, what)) in cp.scene().items.iter().zip(cp.items().iter()).enumerate() {
            if k == 0 {
                item_map.push(chart_box_idx);
                continue;
            }
            // Cell-grid charts (heat maps, waffle charts) emit `Role::Box` cells spaced at 1u
            // clearance; those cells were already kernel-checked at `CELL_CLEARANCE`, so in the
            // diagram scene (where clearance is larger) their painted rects attach to the chart
            // box item while all labels stay full `Role::Label` items.
            if item.role == Role::Box {
                item_map.push(chart_box_idx);
                continue;
            }
            let new_idx = table.push(what.clone());
            items.push(Item {
                role: item.role,
                rect: shift_rect(item.rect, dx, dy),
                slot: shift_rect(item.slot, dx, dy),
                parent: Some(chart_box_idx),
                edge: None,
            });
            item_map.push(new_idx);
        }

        // Translate strokes into the chart box with this chart's disjoint group range.
        for stroke in &cp.scene().strokes {
            strokes.push(Stroke {
                a: shift_point(stroke.a, dx, dy),
                b: shift_point(stroke.b, dx, dy),
                half: stroke.half,
                parent: Some(chart_box_idx),
                group: stroke.group.saturating_add(group_base),
            });
        }

        // Translate drawing ops, keeping them contiguous right after the chart box frame op.
        let mut chart_ops = Vec::with_capacity(cp.drawing().ops.len());
        for op in &cp.drawing().ops {
            let mapped = item_map.get(op.item).copied().unwrap_or(chart_box_idx);
            let mut op = translate_op(op.clone(), mapped, dx, dy, group_base);
            // The chart stands on a panel filled with paper: a cut would go through it (#529).
            op.parts = false;
            chart_ops.push(op);
        }
        ops_by_box.insert(chart_box_idx, chart_ops);
        axes.insert(name.clone(), cp.axis().to_vec());
    }

    if items.len() > ITEM_LIMIT {
        return Err(vec![of_file(
            &figure.source.name,
            Code::S016,
            format!(
                "The figure draws {} items across its diagram and charts; at most {ITEM_LIMIT} \
                 are accepted.",
                items.len()
            ),
        )]);
    }
    if strokes.len() > STROKE_LIMIT {
        return Err(vec![of_file(
            &figure.source.name,
            Code::S016,
            format!(
                "The figure's charts have {} straight pieces of line; at most {STROKE_LIMIT} are \
                 checked.",
                strokes.len()
            ),
        )]);
    }

    // Splice each chart's ops right after its chart box frame op so paint order stays exact
    // (inside containers, behind edges) and all ops of one chart remain contiguous for --plan.
    let mut ops = Vec::with_capacity(
        diagram
            .drawing()
            .ops
            .len()
            .saturating_add(ops_by_box.values().map(Vec::len).sum()),
    );
    for (number, op) in diagram.drawing().ops.iter().enumerate() {
        let idx = op.item;
        ops.push(op.clone());
        // A zone's backdrop names the first item, and is not the frame of a chart there.
        if number >= diagram.backdrops
            && let Some(chart_ops) = ops_by_box.remove(&idx)
        {
            ops.extend(chart_ops);
        }
    }
    for (_, remaining) in ops_by_box {
        ops.extend(remaining);
    }

    let scene = Scene {
        canvas: diagram.scene().canvas,
        clearance: diagram.scene().clearance,
        items,
        edges: diagram.scene().edges.clone(),
        allows: Vec::new(),
        strokes,
        groups: Vec::new(),
        curved: diagram.scene().curved.clone(),
    };
    let drawing = Drawing {
        width: diagram.drawing().width,
        height: diagram.drawing().height,
        background: diagram.drawing().background,
        ops,
    };
    let mut placed = Placed::new(scene, table, drawing).map_err(|error| {
        vec![of_file(
            &figure.source.name,
            Code::I001,
            format!("The merged scene and drawing do not fit one another: {error:?}."),
        )]
    })?;
    placed.backdrops = diagram.backdrops;
    Ok(placed.with_grids(diagram.grids().to_vec()).with_axes(axes))
}

fn of_file(file: &str, code: Code, message: String) -> Diagnostic {
    let mut diagnostic = Diagnostic::new(code, message);
    diagnostic.subjects.push(Subject {
        id: None,
        path: None,
        file: file.to_owned(),
        location: None,
    });
    diagnostic
}
