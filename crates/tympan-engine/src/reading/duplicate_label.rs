//! W023 (`duplicate-label`): "Same words twice" ([reading rules RFC]).
//!
//! Two boxes in a diagram carry the same plain label words, so a reader cannot tell them apart.
//! Pure function of [`Figure`]; measured only (never promoted).
//!
//! [reading rules RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-reading-rules.md

use std::collections::BTreeMap;

use tympan_kernel::SUBUNITS_PER_UNIT;
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::figure::Figure;
use tympan_model::id::ItemRef;

use crate::words::plain_label;

/// Maximum allowed boxes sharing one label (1 box).
const LIMIT: i32 = SUBUNITS_PER_UNIT;

/// Groups duplicate box labels: returns `(dup_index, first_index, total_copies, label)` in source
/// order of `dup_index`.
fn duplicate_groups(entries: &[(usize, String)]) -> Vec<(usize, usize, usize, String)> {
    let mut by_label: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (idx, text) in entries {
        if !text.is_empty() {
            by_label.entry(text.as_str()).or_default().push(*idx);
        }
    }
    let mut out = Vec::new();
    for (label, indices) in by_label {
        let Some(&first) = indices.first() else {
            continue;
        };
        let copies = indices.len();
        if copies < 2 {
            continue;
        }
        for &dup in indices.iter().skip(1) {
            out.push((dup, first, copies, label.to_owned()));
        }
    }
    out.sort_by_key(|&(dup, _, _, _)| dup);
    out
}

/// W023: boxes in a diagram of boxes that share identical plain label text.
pub(crate) fn findings(figure: &Figure) -> Vec<Diagnostic> {
    if figure.charts().standalone().is_some()
        || figure.sequence().is_some()
        || figure.timeline().is_some()
    {
        return Vec::new();
    }
    let entries: Vec<(usize, String)> = figure
        .boxes
        .iter()
        .enumerate()
        .filter(|(_, decl)| !decl.asks_words() && !decl.is_chart)
        .map(|(idx, decl)| (idx, plain_label(&decl.label.value)))
        .collect();
    let duplicates = duplicate_groups(&entries);
    let mut found = Vec::with_capacity(duplicates.len());
    for (dup_idx, first_idx, copies, label) in duplicates {
        let (Some(dup), Some(first)) = (figure.boxes.get(dup_idx), figure.boxes.get(first_idx))
        else {
            continue;
        };
        let dup_id = dup.name.value.as_str();
        let first_id = first.name.value.as_str();
        let mut diagnostic = Diagnostic::new(
            Code::W023,
            format!(
                "'{dup_id}' has the same words as '{first_id}' (\"{label}\"): {copies} boxes \
                 share this label (limit 1). No cure was found."
            ),
        );
        diagnostic.subjects.push(figure.subject(
            Some(&ItemRef::Box(dup.name.value.clone())),
            &dup.label.path,
            dup.label.span,
        ));
        let copies_units = i32::try_from(copies)
            .unwrap_or(i32::MAX)
            .saturating_mul(SUBUNITS_PER_UNIT);
        diagnostic.measurements.set("copies", Units(copies_units));
        diagnostic.measurements.set("limit", Units(LIMIT));
        found.push(diagnostic);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent O(n^2) oracle for duplicate non-empty labels.
    fn oracle(entries: &[(usize, String)]) -> Vec<(usize, usize, usize, String)> {
        let mut out = Vec::new();
        for (i, (idx, label)) in entries.iter().enumerate() {
            if label.is_empty() {
                continue;
            }
            let first = entries
                .iter()
                .take(i)
                .find(|(_, other)| other == label)
                .map(|(f, _)| *f);
            if let Some(first) = first {
                let copies = entries.iter().filter(|(_, other)| other == label).count();
                out.push((*idx, first, copies, label.clone()));
            }
        }
        out
    }

    #[test]
    fn agrees_with_independent_oracle_on_generated_label_sets() {
        let vocab = ["", "Alpha", "Beta", "Gamma", "Delta"];
        let mut seed: u64 = 0x51a7_900d_cafe_beef;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            usize::try_from(seed >> 33).unwrap_or(0)
        };
        for _ in 0..500 {
            let count = next() % 8;
            let entries: Vec<(usize, String)> = (0..count)
                .map(|i| (i, vocab[next() % vocab.len()].to_owned()))
                .collect();
            assert_eq!(duplicate_groups(&entries), oracle(&entries), "{entries:?}");
        }
    }
}
