//! W040 (`many-hues`): "Hues over 4, or a hue that no `[[key]]` explains" ([reading rules RFC]).
//!
//! Counts distinct chromatic hues used by drawn boxes and edges (excluding the kit's neutral role,
//! the container panel tint, and achromatic greys). Warns when over 4 distinct chromatic hues are
//! used, OR when a `[[key]]` is present and at least one used chromatic hue has no `[[key]]`
//! entry naming it. Never blocks.
//!
//! Pure integer function of [`Figure`] and [`Kit`], without float or clock.
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::SUBUNITS_PER_UNIT;
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::figure::Figure;
use tympan_model::kit::{ColorRole, Kit, Rgb8};
use tympan_model::outline::BoxShape;
use tympan_model::span::Span;

use crate::keys;

/// Maximum distinct chromatic hues allowed before warning.
const MAX_HUES: usize = 4;

/// Minimum sRGB channel spread (`max(r, g, b) - min(r, g, b)`) for a colour to be chromatic.
const MIN_CHROMA: u8 = 16;

/// Canonical integer key for a [`ColorRole`].
type RoleKey = (u8, u8, u8, u8, u8, u8);

fn role_key(role: ColorRole) -> RoleKey {
    (
        role.line.r,
        role.line.g,
        role.line.b,
        role.fill.r,
        role.fill.g,
        role.fill.b,
    )
}

fn is_chromatic_rgb(c: Rgb8) -> bool {
    let hi = c.r.max(c.g).max(c.b);
    let lo = c.r.min(c.g).min(c.b);
    hi.saturating_sub(lo) >= MIN_CHROMA
}

fn is_chromatic(kit: &Kit, role: ColorRole) -> bool {
    if role == kit.palette.neutral || kit.boxes.container.color == Some(role) {
        return false;
    }
    is_chromatic_rgb(role.line) || is_chromatic_rgb(role.fill)
}

/// Measured hue counts: `(faults, total_hues, excess_hues, unexplained)`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct HueEval {
    faults: usize,
    total_hues: usize,
    excess_hues: usize,
    unexplained: usize,
}

/// Pure integer evaluation of used chromatic hue ids against explained hue ids.
fn evaluate_hues(used: &[usize], explained: &[usize], has_key: bool) -> HueEval {
    let used_set: BTreeSet<usize> = used.iter().copied().collect();
    let total_hues = used_set.len();
    let excess_hues = total_hues.saturating_sub(MAX_HUES);
    let unexplained = if has_key {
        let explained_set: BTreeSet<usize> = explained.iter().copied().collect();
        used_set.difference(&explained_set).count()
    } else {
        0
    };
    HueEval {
        faults: excess_hues.saturating_add(unexplained),
        total_hues,
        excess_hues,
        unexplained,
    }
}

fn to_units(count: usize) -> Units {
    Units(
        i32::try_from(count)
            .unwrap_or(i32::MAX)
            .saturating_mul(SUBUNITS_PER_UNIT),
    )
}

/// W040: too many distinct chromatic hues or an unexplained chromatic hue beside `[[key]]`.
pub(crate) fn findings(figure: &Figure, kit: &Kit) -> Vec<Diagnostic> {
    if figure.charts().standalone().is_some()
        || figure.sequence().is_some()
        || figure.timeline().is_some()
    {
        return Vec::new();
    }

    // Map each ColorRole key back to its first kit colour name for clear reporting.
    let mut role_names: BTreeMap<RoleKey, String> = BTreeMap::new();
    for (name, &role) in &kit.palette.colors {
        role_names
            .entry(role_key(role))
            .or_insert_with(|| name.to_string());
    }

    let mut id_of_key: BTreeMap<RoleKey, usize> = BTreeMap::new();
    let mut key_of_id: Vec<RoleKey> = Vec::new();
    let mut intern = |role: ColorRole| -> usize {
        let key = role_key(role);
        if let Some(&id) = id_of_key.get(&key) {
            id
        } else {
            let id = key_of_id.len();
            key_of_id.push(key);
            id_of_key.insert(key, id);
            id
        }
    };

    let mut used = Vec::new();
    for decl in &figure.boxes {
        if decl.is_chart || keys::box_shape(kit, decl) == BoxShape::Text {
            continue;
        }
        let (role, own) = keys::box_color(kit, decl);
        if own && is_chromatic(kit, role) {
            used.push(intern(role));
        }
    }
    for edge in &figure.edges {
        let role = keys::edge_color(figure, kit, edge);
        if is_chromatic(kit, role) {
            used.push(intern(role));
        }
    }

    let mut explained = Vec::new();
    for entry in &figure.decor.key {
        if let Some(color) = &entry.color
            && let Some(&role) = kit.palette.colors.get(&color.value)
            && is_chromatic(kit, role)
        {
            explained.push(intern(role));
        }
    }
    // Enforce chromatic completeness against `[[key]]` only when the key documents at least one
    // chromatic colour role; a style-only/border-only legend does not fail unexplained hues (#424).
    let has_color_key = !explained.is_empty();

    let eval = evaluate_hues(&used, &explained, has_color_key);
    if eval.faults == 0 {
        return Vec::new();
    }

    let mut parts = Vec::new();
    if eval.excess_hues > 0 {
        parts.push(format!(
            "{} chromatic hues used (limit {MAX_HUES})",
            eval.total_hues
        ));
    }
    if eval.unexplained > 0 {
        let explained_set: BTreeSet<usize> = explained.iter().copied().collect();
        let used_set: BTreeSet<usize> = used.iter().copied().collect();
        let missing_names: Vec<String> = used_set
            .difference(&explained_set)
            .filter_map(|&id| {
                let key = key_of_id.get(id)?;
                let name = role_names.get(key).map_or("custom", String::as_str);
                Some(format!("'{name}'"))
            })
            .collect();
        let noun = if eval.unexplained == 1 { "hue" } else { "hues" };
        parts.push(format!(
            "{} chromatic {noun} not explained by [[key]] ({})",
            eval.unexplained,
            missing_names.join(", "),
        ));
    }
    let fault_word = if eval.faults == 1 { "fault" } else { "faults" };
    let mut diagnostic = Diagnostic::new(
        Code::W040,
        format!(
            "Palette warning ({} {fault_word}, limit 0): {}. No cure was found.",
            eval.faults,
            parts.join("; "),
        ),
    );
    diagnostic
        .subjects
        .push(figure.subject(None, "figure", Span::default()));
    diagnostic.measurements.set("faults", to_units(eval.faults));
    diagnostic.measurements.set("limit", Units(0));
    diagnostic
        .measurements
        .set("hues", to_units(eval.total_hues));
    diagnostic
        .measurements
        .set("unexplained", to_units(eval.unexplained));
    vec![diagnostic]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent deduplication oracle using sorted vectors.
    fn oracle(used: &[usize], explained: &[usize], has_key: bool) -> HueEval {
        let mut u = used.to_vec();
        u.sort_unstable();
        u.dedup();
        let total = u.len();
        let excess = total.saturating_sub(4);
        let unexp = if has_key {
            u.iter().filter(|h| !explained.contains(h)).count()
        } else {
            0
        };
        HueEval {
            faults: excess + unexp,
            total_hues: total,
            excess_hues: excess,
            unexplained: unexp,
        }
    }

    #[test]
    fn agrees_with_independent_oracle_on_2000_generated_palettes() {
        let mut seed: u64 = 0x40ee_0040_cafe_1234;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            usize::try_from(seed >> 33).unwrap_or(0)
        };
        for _ in 0..2000 {
            let nu = next() % 10;
            let ne = next() % 6;
            let has_key = next() % 2 == 0;
            let used: Vec<usize> = (0..nu).map(|_| next() % 8).collect();
            let explained: Vec<usize> = (0..ne).map(|_| next() % 8).collect();
            assert_eq!(
                evaluate_hues(&used, &explained, has_key),
                oracle(&used, &explained, has_key)
            );
        }
    }
}
