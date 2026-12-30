//! The drawing entries, with kit roles resolved to colours.

use tympan_kernel::Rect;
use tympan_model::border::Broken;
use tympan_model::color_clamp::{
    ensure_border_lc, ensure_pair_lc, ensure_solid_fill_lc, ensure_text_on_fill,
};
use tympan_model::contrast::{APCA_NON_TEXT, apca_threshold, solid_ink};
use tympan_model::drawing::{Op, OpKind};
use tympan_model::figure::{BoxDecl, BoxRole, Side, Surface};
use tympan_model::geom::Point;
use tympan_model::kit::{BoxStyle, ColorRole, Kit, Rgb8, Stroke, Symbol};
use tympan_model::pack::ShapeTemplate;
use tympan_model::shape_pack;
use tympan_model::text::Line;

use crate::block::to_i32;

/// Resolved paint colours for a box (after depth stepping, `surface`, `role`, and APCA clamping).
#[derive(Clone, Copy)]
pub(crate) struct BoxPaint {
    pub(crate) color: ColorRole,
    pub(crate) muted_text: bool,
    pub(crate) note_color: Rgb8,
}

/// Linear integer channel blend: `percent` of `to`, rest `from`.
pub(crate) fn mix_rgb(from: Rgb8, to: Rgb8, percent: u8) -> Rgb8 {
    let p = u32::from(percent.min(100));
    let keep = 100_u32.saturating_sub(p);
    let ch = |a: u8, b: u8| {
        let sum = u32::from(a)
            .saturating_mul(keep)
            .saturating_add(u32::from(b).saturating_mul(p));
        u8::try_from(sum.saturating_add(50).div_euclid(100)).unwrap_or(u8::MAX)
    };
    Rgb8 {
        r: ch(from.r, to.r),
        g: ch(from.g, to.g),
        b: ch(from.b, to.b),
    }
}

/// Tightest APCA `|L^c|` required for text painted directly inside `decl`.
fn required_box_text_lc(kit: &Kit, decl: &BoxDecl) -> u32 {
    let label_style = if decl.inside.container.is_some() {
        &kit.typography.text.group
    } else {
        &kit.typography.text.label
    };
    let mut need = apca_threshold(label_style.size, label_style.weight);
    if decl.note.is_some() || decl.inside.footer.is_some() || decl.inside.slots.is_some() {
        need = need.max(apca_threshold(
            kit.typography.text.note.size,
            kit.typography.text.note.weight,
        ));
    }
    need
}

/// Resolves the painted [`BoxPaint`] for a box, applying container depth stepping, orthogonal
/// `surface` (`#426`), optional `role`, and exact integer APCA clamping against `ground` (`#442`,
/// `#443`). Already-passing colour pairs are returned byte-unchanged.
pub(crate) fn box_paint(
    kit: &Kit,
    decl: &BoxDecl,
    base: ColorRole,
    depth: Option<usize>,
    ground: Rgb8,
    is_panel: bool,
) -> BoxPaint {
    let mut color = match depth {
        Some(0) => kit.palette.panel_depths[0],
        Some(1) => kit.palette.panel_depths[1],
        Some(_) => kit.palette.panel_depths[2],
        None => base,
    };
    let surface = decl.look.surface.as_ref().map(|s| s.value);
    let mut muted_text = false;
    let mut is_solid = false;
    if let Some(sf) = surface {
        match sf {
            Surface::Card => {}
            Surface::Tint => {
                color.fill = mix_rgb(color.fill, color.line, 14);
            }
            Surface::Solid => {
                is_solid = true;
                color.fill = color.solid;
                color.border = color.line;
                color.text = solid_ink(kit.palette.paper, kit.palette.ink, color.solid);
            }
            Surface::Wash => {
                color.fill = mix_rgb(kit.palette.paper, color.fill, 50);
                color.border = mix_rgb(kit.palette.paper, color.border, 68);
            }
            Surface::None => {
                color.fill = kit.palette.paper;
            }
        }
    }
    let role = decl.look.role.as_ref().map(|r| r.value);
    if let Some(role) = role {
        let rs = match role {
            BoxRole::Primary => kit.boxes.roles.primary,
            BoxRole::Quiet => kit.boxes.roles.quiet,
        };
        if rs.solid || is_solid {
            is_solid = true;
            color.fill = color.solid;
            color.border = color.line;
            color.text = solid_ink(kit.palette.paper, kit.palette.ink, color.solid);
        } else {
            // Do not double-apply positive fill deepening on top of `surface = "tint"`.
            if rs.fill_shift > 0 && surface != Some(Surface::Tint) {
                color.fill = mix_rgb(color.fill, color.line, rs.fill_shift.unsigned_abs());
            } else if rs.fill_shift < 0 {
                color.fill = mix_rgb(color.fill, kit.palette.paper, rs.fill_shift.unsigned_abs());
            }
            color.border = if rs.border_strength >= 100 {
                color.line
            } else {
                mix_rgb(kit.palette.paper, color.line, rs.border_strength)
            };
            muted_text |= rs.muted_text;
        }
    }

    clamp_box_paint(
        kit, decl, color, surface, role, ground, is_panel, is_solid, muted_text,
    )
}

#[allow(clippy::too_many_arguments)]
fn clamp_box_paint(
    kit: &Kit,
    decl: &BoxDecl,
    mut color: ColorRole,
    surface: Option<Surface>,
    role: Option<BoxRole>,
    ground: Rgb8,
    is_panel: bool,
    is_solid: bool,
    mut muted_text: bool,
) -> BoxPaint {
    // Clamp only colours derived by `surface`, `role`, or container nesting (`ground != paper`),
    // so an explicitly faint custom kit theme is still caught honestly by W002 and W026.
    let derived_fill = matches!(
        surface,
        Some(Surface::Tint | Surface::Solid | Surface::Wash)
    ) || role.is_some();
    let derived_border = matches!(surface, Some(Surface::Solid | Surface::Wash))
        || role.is_some()
        || ground != kit.palette.paper;

    let req_lc = required_box_text_lc(kit, decl);
    if derived_fill && is_solid {
        color.fill = ensure_solid_fill_lc(
            color.fill,
            color.text,
            kit.palette.paper,
            kit.palette.ink,
            req_lc,
        );
    } else if derived_fill && surface != Some(Surface::None) {
        let label_fg = if muted_text {
            kit.palette.muted
        } else {
            color.text
        };
        let (next_fg, next_fill) = ensure_text_on_fill(
            label_fg,
            color.fill,
            kit.palette.paper,
            kit.palette.ink,
            req_lc,
        );
        color.fill = next_fill;
        color.text = next_fg;
        if muted_text && next_fg != kit.palette.muted {
            muted_text = false;
        }
    }

    if !is_panel && derived_border && surface != Some(Surface::None) {
        let fallback = solid_ink(kit.palette.paper, kit.palette.ink, ground);
        color.border = ensure_border_lc(color.border, ground, color.line, fallback, APCA_NON_TEXT);
    }

    let note_lc = apca_threshold(
        kit.typography.text.note.size,
        kit.typography.text.note.weight,
    );
    let note_bg = if surface == Some(Surface::None) {
        ground
    } else {
        color.fill
    };
    let note_color = if is_solid {
        color.text
    } else if derived_fill {
        ensure_pair_lc(kit.palette.muted, note_bg, kit.palette.ink, note_lc)
    } else {
        kit.palette.muted
    };

    BoxPaint {
        color,
        muted_text,
        note_color,
    }
}

/// Applies an orthogonal [`Surface`] directly to a [`ColorRole`] (used for zones & legend swatches).
pub(crate) fn apply_surface(
    kit: &Kit,
    mut color: ColorRole,
    surface: Surface,
) -> (ColorRole, bool) {
    match surface {
        Surface::Card => (color, true),
        Surface::Tint => {
            color.fill = mix_rgb(color.fill, color.line, 14);
            (color, true)
        }
        Surface::Solid => {
            color.fill = color.solid;
            color.border = color.line;
            color.text = solid_ink(kit.palette.paper, kit.palette.ink, color.solid);
            (color, true)
        }
        Surface::Wash => {
            color.fill = mix_rgb(kit.palette.paper, color.fill, 50);
            color.border = mix_rgb(kit.palette.paper, color.border, 68);
            (color, true)
        }
        Surface::None => (color, false),
    }
}

/// Resolves fill, optional border stroke, label ink, and meta ink for a `slots` row surface,
/// applying APCA clamping so row text and meta always clear `note_lc` (`#442`, `#443`).
pub(crate) fn slot_row_surface(
    kit: &Kit,
    row_role: ColorRole,
    surface: Surface,
    note_lc: u32,
) -> (Option<Rgb8>, Option<Stroke<Rgb8>>, Rgb8, Rgb8) {
    match surface {
        Surface::Solid => {
            let ink = solid_ink(kit.palette.paper, kit.palette.ink, row_role.solid);
            let bg = ensure_solid_fill_lc(
                row_role.solid,
                ink,
                kit.palette.paper,
                kit.palette.ink,
                note_lc,
            );
            (Some(bg), None, ink, ink)
        }
        Surface::Tint => {
            let raw_fill = mix_rgb(row_role.fill, row_role.line, 12);
            let (fg, bg) = ensure_text_on_fill(
                row_role.text,
                raw_fill,
                kit.palette.paper,
                kit.palette.ink,
                note_lc,
            );
            (
                Some(bg),
                Some(Stroke {
                    color: row_role.border,
                    width: 1024,
                }),
                fg,
                fg,
            )
        }
        Surface::Wash => {
            let raw_fill = mix_rgb(kit.palette.paper, row_role.fill, 60);
            let (fg, bg) = ensure_text_on_fill(
                row_role.text,
                raw_fill,
                kit.palette.paper,
                kit.palette.ink,
                note_lc,
            );
            let meta = ensure_pair_lc(kit.palette.muted, bg, kit.palette.ink, note_lc);
            (Some(bg), None, fg, meta)
        }
        Surface::Card => (
            Some(row_role.fill),
            Some(Stroke {
                color: mix_rgb(kit.palette.paper, row_role.border, 55),
                width: 1024,
            }),
            row_role.text,
            ensure_pair_lc(kit.palette.muted, row_role.fill, kit.palette.ink, note_lc),
        ),
        Surface::None => (None, None, row_role.text, kit.palette.muted),
    }
}

/// Directional 4-unit accent bar painted cleanly inside one side of a box (`#426`, `#441`).
pub(crate) fn accent_bar(
    item: usize,
    outer: Rect,
    border: i32,
    outer_radius: i32,
    side: Side,
    color: Rgb8,
) -> Op {
    crate::chrome::clipped_accent_bar(item, outer, border, outer_radius, side, color)
}

/// Paints a compiled declarative [`ShapeTemplate`] from an imported pack (`#427`, `#233`).
/// Uses local coordinates `[0..w] x [0..h]` anchored at `origin = (rect.x0, rect.y0)` so
/// translation (`scene::moved`) and pixel snapping (`snapdraw`) keep the outline locked to `rect`.
pub(crate) fn custom_shape(
    item: usize,
    rect: Rect,
    template: &ShapeTemplate,
    style: &BoxStyle,
    color: ColorRole,
    filled: bool,
) -> Option<Op> {
    let w = rect.x1.saturating_sub(rect.x0);
    let h = rect.y1.saturating_sub(rect.y0);
    // Inset path coordinates by half the stroke width (rounded up) so round-joined strokes stay
    // strictly inside `rect`, upholding Hard Rule 2 (outward rounding).
    let half_stroke = if style.stroke > 0 {
        style.stroke.saturating_add(1) / 2
    } else {
        0
    };
    let ix = half_stroke.min(w / 2);
    let iy = half_stroke.min(h / 2);
    let local = Rect {
        x0: ix,
        y0: iy,
        x1: w.saturating_sub(ix).max(ix),
        y1: h.saturating_sub(iy).max(iy),
    };
    let compiled = shape_pack::compile(template, local)?;
    let fill = filled.then_some(color.fill);
    let stroke = (style.stroke > 0).then_some(Stroke {
        color: color.border,
        width: style.stroke,
    });
    Some(Op {
        item,
        parts: false,
        kind: OpKind::Symbol {
            origin: Point {
                x: rect.x0,
                y: rect.y0,
            },
            shapes: compiled.to_shapes(fill, stroke),
        },
    })
}

pub(crate) fn frame(item: usize, rect: Rect, style: &BoxStyle, color: ColorRole) -> Op {
    Op {
        item,
        parts: false,
        kind: OpKind::Rect {
            rect,
            radius: style.radius.max(0),
            fill: Some(color.fill),
            stroke: (style.stroke > 0).then_some(Stroke {
                color: color.border,
                width: style.stroke,
            }),
            dash: Broken::of(style.dash),
            gaps: Vec::new(),
        },
    }
}

pub(crate) fn glyphs(item: usize, line: &Line, x: i64, baseline: i64, color: Rgb8) -> Op {
    Op {
        item,
        parts: false,
        kind: OpKind::Glyphs {
            line: line.clone(),
            origin: Point {
                x: to_i32(x),
                y: to_i32(baseline),
            },
            color,
        },
    }
}

/// A symbol in the colours of the box it is on.
pub(crate) fn symbol(
    item: usize,
    symbol: &Symbol,
    origin: (i32, i32),
    color: ColorRole,
    kit: &Kit,
) -> Op {
    let shapes = symbol.painted(color, kit.palette.paper, kit.palette.ink);
    Op {
        item,
        parts: false,
        kind: OpKind::Symbol {
            origin: Point {
                x: origin.0,
                y: origin.1,
            },
            shapes,
        },
    }
}
