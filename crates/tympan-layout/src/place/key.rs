//! The `[[key]]` entries, measured.

use tympan_kernel::SUBUNITS_PER_UNIT;
use tympan_model::diag::Diagnostic;
use tympan_model::figure::{BoxRole, Figure, KeyDecl};
use tympan_model::id::{ItemRef, KeyPart};
use tympan_model::kit::{ColorRole, Kit};
use tympan_model::near;
use tympan_model::outline::BoxShape;
use tympan_model::text::Measure;

use super::roles::Lookup;
use super::{KeySwatch, MeasuredKey, text_fault};
use crate::block::{Caption, Flush, add, up_whole};
use crate::draw;

pub(super) fn measured_key(
    figure: &Figure,
    kit: &Kit,
    index: usize,
    decl: &KeyDecl,
    measure: &dyn Measure,
    found: &mut Vec<Diagnostic>,
) -> Option<MeasuredKey> {
    let mut lookup = Lookup {
        figure,
        kit,
        item: ItemRef::Key(index, KeyPart::Swatch),
        found,
    };
    let color = match &decl.color {
        Some(_) => lookup.color(decl.color.as_ref()).flatten(),
        None => Some(kit.palette.neutral),
    };
    let swatch = key_swatch(&mut lookup, decl);
    let resolved_color = worn(kit, decl, color?);
    let label_item = ItemRef::Key(index, KeyPart::Label);
    let caption = match Caption::shape(
        Some((decl.label.value.as_str(), &kit.typography.text.note)),
        None,
        Flush::Left,
        measure,
    ) {
        Ok(caption) => Some(caption),
        Err((_, error)) => {
            lookup
                .found
                .push(text_fault(figure, &label_item, &decl.label, error));
            None
        }
    };
    Some(MeasuredKey {
        swatch: swatch?,
        color: resolved_color,
        caption: caption?,
    })
}

/// The line or box sample beside the label.
fn key_swatch(lookup: &mut Lookup<'_, '_>, decl: &KeyDecl) -> Option<KeySwatch> {
    let kit = lookup.kit;
    let Some(name) = &decl.style else {
        return box_swatch(lookup, decl);
    };
    let edge_style = if name.value.as_str() == "solid" {
        Some(&kit.edges.default)
    } else {
        kit.edge_style(name.value.as_str()).or_else(|| {
            let names = std::iter::once("solid").chain(kit.edge_style_names());
            let ending = near::ending(name.value.as_str(), names);
            lookup.unknown("edge style", name, ending);
            None
        })
    };
    edge_style.map(|s| KeySwatch::Line {
        stroke: s.stroke.max(1),
        dash: s.dash,
    })
}

fn box_swatch(lookup: &mut Lookup<'_, '_>, decl: &KeyDecl) -> Option<KeySwatch> {
    let kit = lookup.kit;
    let shape = decl.shape.as_ref().map_or(BoxShape::Rectangle, |s| s.value);
    let base = if shape == BoxShape::Rectangle {
        &kit.boxes.plain
    } else {
        kit.box_style(shape.name()).unwrap_or(&kit.boxes.plain)
    };
    let border = match &decl.border {
        Some(name) => kit.border(name.value.as_str()).map(Some).or_else(|| {
            let ending = near::ending(name.value.as_str(), kit.border_names());
            lookup.unknown("border", name, ending);
            None
        }),
        None => Some(None),
    };
    border.map(|border| {
        let mut style = border.map_or_else(|| base.clone(), |b| b.on(base));
        style.shape = shape;
        if border.is_none_or(|b| b.stroke.is_none())
            && let Some(role) = decl.role.as_ref().map(|r| r.value)
        {
            let rs = match role {
                BoxRole::Primary => kit.boxes.roles.primary,
                BoxRole::Quiet => kit.boxes.roles.quiet,
            };
            if let Some(stroke) = rs.stroke {
                style.stroke = stroke;
            }
        }
        KeySwatch::Box { style, shape }
    })
}

/// The entry's colour as its `surface` and `role` paint it.
fn worn(kit: &Kit, decl: &KeyDecl, color: ColorRole) -> ColorRole {
    let mut resolved_color = color;
    if let Some(sf) = decl.surface.as_ref().map(|s| s.value) {
        let (c, _) = draw::apply_surface(kit, resolved_color, sf);
        resolved_color = c;
    }
    if let Some(role) = decl.role.as_ref().map(|r| r.value) {
        let rs = match role {
            BoxRole::Primary => kit.boxes.roles.primary,
            BoxRole::Quiet => kit.boxes.roles.quiet,
        };
        if rs.solid {
            resolved_color.fill = resolved_color.solid;
            resolved_color.border = resolved_color.line;
        } else if rs.fill_shift > 0 {
            resolved_color.fill = draw::mix_rgb(
                resolved_color.fill,
                resolved_color.line,
                rs.fill_shift.unsigned_abs(),
            );
        } else if rs.fill_shift < 0 {
            resolved_color.fill = draw::mix_rgb(
                resolved_color.fill,
                kit.palette.paper,
                rs.fill_shift.unsigned_abs(),
            );
        }
    }
    resolved_color
}

/// Computes the inner content `(width, height)` for a grid-placed framed `[key]` card (`#426`).
pub(super) fn key_card_content_size(
    entries: &[MeasuredKey],
    title: Option<&Caption>,
    columns: usize,
) -> (i64, i64) {
    let u = i64::from(SUBUNITS_PER_UNIT);
    let cols = columns.max(1);
    let swatch_w = 24 * u;
    let swatch_gap = 8 * u;
    let col_gap = 16 * u;
    let row_gap = 7 * u;
    let mut col_widths = vec![0_i64; cols];
    let rows_count = entries.len().div_ceil(cols);
    let mut row_heights = vec![0_i64; rows_count];
    for (idx, entry) in entries.iter().enumerate() {
        let r = idx / cols;
        let c = idx % cols;
        let w = add(add(swatch_w, swatch_gap), entry.caption.width);
        let h = entry.caption.height.max(14 * u);
        if let Some(cw) = col_widths.get_mut(c) {
            *cw = (*cw).max(w);
        }
        if let Some(rh) = row_heights.get_mut(r) {
            *rh = (*rh).max(h);
        }
    }
    let grid_w: i64 =
        col_widths.iter().copied().fold(0, add).saturating_add(
            col_gap.saturating_mul(i64::try_from(cols.saturating_sub(1)).unwrap_or(0)),
        );
    let grid_h: i64 = row_heights.iter().copied().fold(0, add).saturating_add(
        row_gap.saturating_mul(i64::try_from(rows_count.saturating_sub(1)).unwrap_or(0)),
    );
    let (title_w, title_h) = match title {
        Some(t) if !t.is_empty() => (t.width, add(up_whole(t.height), 8 * u)),
        _ => (0, 0),
    };
    (
        up_whole(grid_w.max(title_w)),
        up_whole(add(title_h, grid_h)),
    )
}
