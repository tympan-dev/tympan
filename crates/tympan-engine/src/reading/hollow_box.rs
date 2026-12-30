//! W034 (`hollow-box`): "Hollow box" ([reading rules RFC]).
//!
//! A leaf non-`table`, non-`person`, non-`text` box wider than the kit's first quantized width
//! has words (caption plus note plus symbol) filling under a fifth of its area (empty share over
//! 80%); OR a `diamond` box is wider than 2.2 to 1 (`10 * w > 22 * h`).
//!
//! Pure integer function of [`Figure`], [`Kit`] and [`Placed`], without float or clock.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::BTreeMap;

use tympan_kernel::{Rect, Role, SUBUNITS_PER_UNIT};
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::drawing::OpKind;
use tympan_model::figure::Figure;
use tympan_model::id::{ItemRef, Name};
use tympan_model::kit::Kit;
use tympan_model::outline::BoxShape;
use tympan_model::placed::Placed;

use crate::findings::number;
use crate::keys;

/// Fallback first quantized width (96 scene units) when a kit states no quantized `widths`.
const FALLBACK_FIRST_WIDTH: i32 = 96 * SUBUNITS_PER_UNIT;

/// Maximum allowed empty percentage (80%, corresponding to at least 1/5 filled).
const MAX_EMPTY_PERCENT: i64 = 80;

/// Maximum allowed diamond width-to-height percentage (220%, i.e. 2.2 to 1).
const MAX_DIAMOND_ASPECT_PERCENT: i64 = 220;

/// Kind of hollow-box finding.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum HollowKind {
    /// A leaf box wider than `first_width` with under 20% content fill (`empty_percent > 80`).
    Empty { empty_percent: i64 },
    /// A diamond wider than 2.2 to 1 (`aspect_percent > 220`).
    WideDiamond { aspect_percent: i64 },
}

/// Ceiling integer division `num / den` for non-negative `num` and positive `den` (rounds against
/// the figure).
fn ceil_div(num: i128, den: i128) -> i64 {
    if den <= 0 || num <= 0 {
        return 0;
    }
    let q = num
        .saturating_add(den.saturating_sub(1))
        .checked_div(den)
        .unwrap_or_default();
    i64::try_from(q).unwrap_or(i64::MAX)
}

/// Pure integer evaluation of one leaf box.
fn evaluate_box(
    width: i64,
    height: i64,
    content_area: i128,
    is_diamond: bool,
    first_width: i64,
) -> Option<HollowKind> {
    if width <= 0 || height <= 0 {
        return None;
    }
    if is_diamond {
        if width.saturating_mul(10) > height.saturating_mul(22) {
            let aspect_percent =
                ceil_div(i128::from(width).saturating_mul(100), i128::from(height));
            return Some(HollowKind::WideDiamond { aspect_percent });
        }
        return None;
    }
    if width <= first_width {
        return None;
    }
    let box_area = i128::from(width).saturating_mul(i128::from(height));
    let clamped_content = content_area.max(0).min(box_area);
    if clamped_content.saturating_mul(5) < box_area {
        let empty_area = box_area.saturating_sub(clamped_content);
        let empty_percent = ceil_div(empty_area.saturating_mul(100), box_area);
        return Some(HollowKind::Empty { empty_percent });
    }
    None
}

fn pct_units(pct: i64) -> Units {
    Units(
        i32::try_from(pct)
            .unwrap_or(i32::MAX)
            .saturating_mul(SUBUNITS_PER_UNIT),
    )
}

/// W034: hollow leaf boxes and overly wide diamonds.
pub(crate) fn findings(figure: &Figure, kit: &Kit, placed: &Placed) -> Vec<Diagnostic> {
    if figure.charts().standalone().is_some()
        || figure.sequence().is_some()
        || figure.timeline().is_some()
    {
        return Vec::new();
    }

    let mut box_info: BTreeMap<&Name, (usize, Rect)> = BTreeMap::new();
    for (idx, (item, what)) in placed
        .scene()
        .items
        .iter()
        .zip(placed.items().iter())
        .enumerate()
    {
        if item.role == Role::Box
            && let ItemRef::Box(name) = what
        {
            box_info.insert(name, (idx, item.rect));
        }
    }

    // Sum nominal em-box area of each text line (label + note) per box.
    let mut content_area: BTreeMap<&Name, i128> = BTreeMap::new();
    for op in &placed.drawing().ops {
        let OpKind::Glyphs { line, .. } = &op.kind else {
            continue;
        };
        let Some(ItemRef::BoxLabel(name) | ItemRef::BoxNote(name)) = placed.items().get(op.item)
        else {
            continue;
        };
        let ink_w = i64::from(line.ink.x1).saturating_sub(i64::from(line.ink.x0));
        let ink_h = i64::from(line.ink.y1).saturating_sub(i64::from(line.ink.y0));
        let line_w = ink_w.max(i64::from(line.advance)).max(0);
        let line_h = ink_h.max(i64::from(line.em)).max(0);
        let area = i128::from(line_w).saturating_mul(i128::from(line_h));
        let entry = content_area.entry(name).or_default();
        *entry = entry.saturating_add(area);
    }

    // Add leaf symbol area from the kit's declared symbol bounds (a leaf box's symbol is drawn
    // directly on the box without a separate `Role::Label` scene item).
    for decl in &figure.boxes {
        if decl.inside.container.is_some() {
            continue;
        }
        let Some(sym) = &decl.look.symbol else {
            continue;
        };
        let Some(def) = kit.symbols.get(&sym.value) else {
            continue;
        };
        let sw = i64::from(def.bounds.x1)
            .saturating_sub(i64::from(def.bounds.x0))
            .max(0);
        let sh = i64::from(def.bounds.y1)
            .saturating_sub(i64::from(def.bounds.y0))
            .max(0);
        let entry = content_area.entry(&decl.name.value).or_default();
        *entry = entry.saturating_add(i128::from(sw).saturating_mul(i128::from(sh)));
    }

    let mut found = Vec::new();
    for decl in &figure.boxes {
        if decl.inside.container.is_some()
            || decl.inside.table.is_some()
            || decl.inside.slots.is_some()
            || decl.is_chart
            || decl.is_key
            || decl.asks_words()
        {
            continue;
        }
        let shape = keys::box_shape(kit, decl);
        if matches!(shape, BoxShape::Person | BoxShape::Text) {
            continue;
        }
        let Some(&(_, rect)) = box_info.get(&decl.name.value) else {
            continue;
        };
        let w = i64::from(rect.x1).saturating_sub(i64::from(rect.x0));
        let h = i64::from(rect.y1).saturating_sub(i64::from(rect.y0));
        let first_width = decl
            .look
            .style
            .as_ref()
            .and_then(|s| kit.box_style(s.value.as_str()))
            .and_then(|st| st.widths.first().copied())
            .or_else(|| kit.boxes.plain.widths.first().copied())
            .unwrap_or(FALLBACK_FIRST_WIDTH)
            .max(FALLBACK_FIRST_WIDTH);
        let filled = content_area.get(&decl.name.value).copied().unwrap_or(0);
        let Some(kind) = evaluate_box(
            w,
            h,
            filled,
            shape == BoxShape::Diamond,
            i64::from(first_width),
        ) else {
            continue;
        };

        let id = decl.name.value.as_str();
        let item = ItemRef::Box(decl.name.value.clone());
        let w_str = number(i32::try_from(w).unwrap_or(i32::MAX));
        let h_str = number(i32::try_from(h).unwrap_or(i32::MAX));
        let mut diagnostic = match kind {
            HollowKind::WideDiamond { aspect_percent } => {
                let mut d = Diagnostic::new(
                    Code::W034,
                    format!(
                        "Diamond '{id}' is {w_str} by {h_str} units ({aspect_percent}% aspect, \
                         over 2.2 to 1 limit {MAX_DIAMOND_ASPECT_PERCENT}%). No cure was found."
                    ),
                );
                d.measurements
                    .set("aspect_percent", pct_units(aspect_percent));
                d.measurements
                    .set("limit", pct_units(MAX_DIAMOND_ASPECT_PERCENT));
                d
            }
            HollowKind::Empty { empty_percent } => {
                let fill_pct = 100_i64.saturating_sub(empty_percent);
                let mut d = Diagnostic::new(
                    Code::W034,
                    format!(
                        "Box '{id}' ({w_str} by {h_str} units) is {empty_percent}% empty ({fill_pct}% \
                         filled, limit {MAX_EMPTY_PERCENT}% empty). No cure was found."
                    ),
                );
                d.measurements
                    .set("empty_percent", pct_units(empty_percent));
                d.measurements.set("limit", pct_units(MAX_EMPTY_PERCENT));
                d
            }
        };
        diagnostic
            .subjects
            .push(figure.subject(Some(&item), &decl.name.path, decl.name.span));
        diagnostic
            .measurements
            .set("width", Units(i32::try_from(w).unwrap_or(i32::MAX)));
        diagnostic
            .measurements
            .set("height", Units(i32::try_from(h).unwrap_or(i32::MAX)));
        found.push(diagnostic);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent exact rational oracle for `W034`.
    fn oracle(
        w: i64,
        h: i64,
        content: i128,
        is_diamond: bool,
        first_width: i64,
    ) -> Option<HollowKind> {
        if w <= 0 || h <= 0 {
            return None;
        }
        if is_diamond {
            if i128::from(w) * 5 > i128::from(h) * 11 {
                let num = i128::from(w) * 100;
                let den = i128::from(h);
                let q = (num + den - 1) / den;
                return Some(HollowKind::WideDiamond {
                    aspect_percent: i64::try_from(q).unwrap_or(i64::MAX),
                });
            }
            return None;
        }
        if w <= first_width {
            return None;
        }
        let area = i128::from(w) * i128::from(h);
        let fill = content.clamp(0, area);
        if fill * 5 < area {
            let empty = area - fill;
            let q = (empty * 100 + area - 1) / area;
            return Some(HollowKind::Empty {
                empty_percent: i64::try_from(q).unwrap_or(i64::MAX),
            });
        }
        None
    }

    #[test]
    fn agrees_with_independent_oracle_on_2000_generated_boxes() {
        let mut seed: u64 = 0x4011_0034_5566_7788;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            i64::try_from((seed >> 33) % 300).unwrap_or(0)
        };
        let first_width = 68 * 1024;
        for _ in 0..2000 {
            let w = (20 + next()) * 1024;
            let h = (20 + (next() % 120)) * 1024;
            let max_area = i128::from(w) * i128::from(h);
            let frac = i128::from(next() % 110);
            let content = (max_area * frac) / 100;
            let is_diamond = next() % 4 == 0;
            assert_eq!(
                evaluate_box(w, h, content, is_diamond, first_width),
                oracle(w, h, content, is_diamond, first_width),
                "w={w}, h={h}, content={content}, diamond={is_diamond}"
            );
        }
    }

    #[test]
    fn boundaries_round_against_the_figure() {
        let first = 68 * 1024;
        let w = 100 * 1024;
        let h = 50 * 1024;
        let area = i128::from(w) * i128::from(h);
        // Exactly 20% filled (80% empty): clean.
        assert_eq!(evaluate_box(w, h, area / 5, false, first), None);
        // 1 sub-unit^2 under 20% filled: fires with empty_percent = 81 > 80.
        assert_eq!(
            evaluate_box(w, h, area / 5 - 1, false, first),
            Some(HollowKind::Empty { empty_percent: 81 })
        );
        // Diamond at exact 2.2:1 (220 by 100): clean.
        assert_eq!(
            evaluate_box(220 * 1024, 100 * 1024, area, true, first),
            None
        );
        // Diamond 1 sub-unit wider than 2.2:1: fires with aspect_percent = 221 > 220.
        assert_eq!(
            evaluate_box(220 * 1024 + 1, 100 * 1024, area, true, first),
            Some(HollowKind::WideDiamond {
                aspect_percent: 221
            })
        );
    }
}
