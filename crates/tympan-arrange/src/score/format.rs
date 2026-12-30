//! An [`Areas`] grid written back as TOML.

use tympan_model::figure::Areas;
use tympan_model::id::Name;

/// Formats an [`Areas`] grid as a neat, column-aligned TOML string value (`"..."` for one row,
/// `"""\n...\n"""` for multiple rows).
#[must_use]
pub fn format_areas(areas: &Areas) -> String {
    let cols = areas.columns();
    let rows = areas.rows();
    if rows == 0 || cols == 0 {
        return "\"\"".to_owned();
    }
    let mut col_widths = vec![1usize; cols];
    for r in 0..rows {
        for c in 0..cols {
            let label = areas.cell(c, r).map_or(".", Name::as_str);
            if let Some(w) = col_widths.get_mut(c) {
                *w = (*w).max(label.len());
            }
        }
    }
    let mut lines = Vec::with_capacity(rows);
    for r in 0..rows {
        let mut line = String::new();
        for c in 0..cols {
            if c > 0 {
                line.push_str("  ");
            }
            let label = areas.cell(c, r).map_or(".", Name::as_str);
            line.push_str(label);
            if c.saturating_add(1) < cols {
                let target = col_widths.get(c).copied().unwrap_or(1);
                for _ in label.len()..target {
                    line.push(' ');
                }
            }
        }
        lines.push(line);
    }
    if lines.len() == 1 {
        let only = lines.first().map_or("", String::as_str);
        format!("\"{only}\"")
    } else {
        let mut out = String::from("\"\"\"\n");
        for line in lines {
            out.push_str("  ");
            out.push_str(&line);
            out.push('\n');
        }
        out.push_str("\"\"\"");
        out
    }
}
