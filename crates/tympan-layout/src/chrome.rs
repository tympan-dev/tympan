//! Clipped rounded-corner card chrome (`accent_bar`, `HeadingMode::Banner`, `HeadingMode::Badge`,
//! and `slots` header bands, `#441`).

use tympan_kernel::Rect;
use tympan_model::chrome::{ACCENT_THICK, clipped_accent_op, inner_radius};
use tympan_model::color_clamp::ensure_text_on_fill;
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::{HeadingMode, Side};
use tympan_model::geom::Point;
use tympan_model::kit::{ColorRole, Rgb8, Stroke};

use crate::draw::mix_rgb;
use crate::scene::within_border;

/// Sub-units per scene unit.
const U: i32 = 1024;

/// Clipped directional 4-unit accent stripe painted cleanly inside `within_border(outer, border)`
/// without protruding past rounded corners (`#441`).
pub(crate) fn clipped_accent_bar(
    item: usize,
    outer: Rect,
    border: i32,
    outer_radius: i32,
    side: Side,
    color: Rgb8,
) -> Op {
    clipped_accent_op(item, outer, border, outer_radius, ACCENT_THICK, side, color)
}

/// Emits a full-width header band (rounded top matching `inner_radius`, square bottom above the
/// `1u` divider rule — matching `table.rs:332-343`) for container `HeadingMode::Banner` and
/// `slots` cards (`#441`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn header_band_ops(
    item: usize,
    outer: Rect,
    outer_radius: i32,
    border: i32,
    head_y1: i32,
    fill: Rgb8,
    rule_color: Rgb8,
    ops: &mut Vec<Op>,
) {
    let inner = within_border(outer, border);
    let y1 = head_y1.min(inner.y1).max(inner.y0);
    let bar = Rect {
        x0: inner.x0,
        y0: inner.y0,
        x1: inner.x1,
        y1,
    };
    let bar_h = bar.y1.saturating_sub(bar.y0).max(0);
    let r = inner_radius(outer, outer_radius, border);
    let round = r.min(bar_h >> 1);
    ops.push(Op {
        item,
        parts: false,
        kind: OpKind::Rect {
            rect: bar,
            radius: round,
            fill: Some(fill),
            stroke: None,
            dash: None,
            gaps: Vec::new(),
        },
    });
    // Square off the bottom corners cleanly above the divider rule whenever the band stops clear
    // of the box's bottom rounded corners.
    if round > 0 && bar.y1 <= inner.y1.saturating_sub(r) {
        let square = Rect {
            y0: bar.y1.saturating_sub(round).max(bar.y0),
            ..bar
        };
        ops.push(Op {
            item,
            parts: false,
            kind: OpKind::Rect {
                rect: square,
                radius: 0,
                fill: Some(fill),
                stroke: None,
                dash: None,
                gaps: Vec::new(),
            },
        });
    }
    ops.push(Op {
        item,
        parts: false,
        kind: OpKind::Rule {
            from: Point { x: inner.x0, y: y1 },
            to: Point { x: inner.x1, y: y1 },
            width: U,
            color: rule_color,
            group: 0,
            dash: None,
        },
    });
}

/// Emits container heading chrome (`HeadingMode::Banner` or `HeadingMode::Badge`) into `ops`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn container_heading_chrome(
    item: usize,
    outer: Rect,
    outer_radius: i32,
    border: i32,
    band: Rect,
    heading: Option<Rect>,
    mode: HeadingMode,
    paper: Rgb8,
    painted_color: ColorRole,
    ops: &mut Vec<Op>,
) {
    let inner = within_border(outer, border);
    match mode {
        HeadingMode::Banner => {
            let head_y1 = band.y1.saturating_add(6 * U).min(inner.y1);
            let raw_bg = mix_rgb(painted_color.fill, painted_color.line, 18);
            let (_, bg) = ensure_text_on_fill(
                painted_color.text,
                raw_bg,
                painted_color.fill,
                painted_color.text,
                80,
            );
            let rule_color = mix_rgb(paper, painted_color.border, 60);
            header_band_ops(
                item,
                outer,
                outer_radius,
                border,
                head_y1,
                bg,
                rule_color,
                ops,
            );
        }
        HeadingMode::Badge => {
            if let Some(hdg) = heading {
                let pill = Rect {
                    x0: hdg.x0.saturating_sub(6 * U).max(inner.x0),
                    y0: hdg.y0.saturating_sub(3 * U).max(inner.y0),
                    x1: hdg.x1.saturating_add(6 * U).min(inner.x1),
                    y1: hdg.y1.saturating_add(3 * U).min(inner.y1),
                };
                ops.push(Op {
                    item,
                    parts: false,
                    kind: OpKind::Rect {
                        rect: pill,
                        radius: 4 * U,
                        fill: Some(mix_rgb(painted_color.fill, painted_color.line, 16)),
                        stroke: Some(Stroke {
                            color: painted_color.border,
                            width: U,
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
