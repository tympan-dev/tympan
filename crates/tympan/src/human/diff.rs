//! A unified diff of a figure's source.

/// A unified diff between `before` and `after`, for `tympan fix --dry-run --format text`.
pub fn unified_diff(file_name: &str, before: &str, after: &str) -> String {
    let old: Vec<&str> = before.lines().collect();
    let new: Vec<&str> = after.lines().collect();
    if old == new {
        return String::new();
    }
    let ops = diff_lines(&old, &new);
    const CONTEXT: usize = 3;
    let changed: Vec<usize> = ops
        .iter()
        .enumerate()
        .filter_map(|(i, op)| (!matches!(op, DiffOp::Equal(_))).then_some(i))
        .collect();
    if changed.is_empty() {
        return String::new();
    }

    // Group changed indices into hunks with CONTEXT surrounding lines, merging touching hunks.
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for idx in changed {
        let start = idx.saturating_sub(CONTEXT);
        let end = idx.saturating_add(CONTEXT).saturating_add(1).min(ops.len());
        if let Some(last) = ranges.last_mut()
            && start <= last.1
        {
            last.1 = last.1.max(end);
        } else {
            ranges.push((start, end));
        }
    }

    // Track 0-based line indices into old and new before each op.
    let mut positions: Vec<(usize, usize)> = Vec::with_capacity(ops.len());
    let (mut oi, mut ni) = (0usize, 0usize);
    for op in &ops {
        positions.push((oi, ni));
        match op {
            DiffOp::Equal(_) => {
                oi = oi.saturating_add(1);
                ni = ni.saturating_add(1);
            }
            DiffOp::Delete(_) => oi = oi.saturating_add(1),
            DiffOp::Insert(_) => ni = ni.saturating_add(1),
        }
    }

    let mut out = format!("\n--- {file_name}\n+++ {file_name}\n");
    for (start, end) in ranges {
        let (old_idx, new_idx) = positions.get(start).copied().unwrap_or((0, 0));
        let slice = ops.get(start..end).unwrap_or_default();
        let old_count = slice
            .iter()
            .filter(|op| matches!(op, DiffOp::Equal(_) | DiffOp::Delete(_)))
            .count();
        let new_count = slice
            .iter()
            .filter(|op| matches!(op, DiffOp::Equal(_) | DiffOp::Insert(_)))
            .count();
        let old_start = if old_count == 0 {
            old_idx
        } else {
            old_idx.saturating_add(1)
        };
        let new_start = if new_count == 0 {
            new_idx
        } else {
            new_idx.saturating_add(1)
        };
        out.push_str(&format!(
            "@@ -{old_start},{old_count} +{new_start},{new_count} @@\n"
        ));
        for op in slice {
            match op {
                DiffOp::Equal(line) => {
                    out.push(' ');
                    out.push_str(line);
                    out.push('\n');
                }
                DiffOp::Delete(line) => {
                    out.push('-');
                    out.push_str(line);
                    out.push('\n');
                }
                DiffOp::Insert(line) => {
                    out.push('+');
                    out.push_str(line);
                    out.push('\n');
                }
            }
        }
    }
    out
}

#[derive(Clone, Copy)]
pub(super) enum DiffOp<'a> {
    Equal(&'a str),
    Delete(&'a str),
    Insert(&'a str),
}

pub(super) fn diff_lines<'a>(old: &[&'a str], new: &[&'a str]) -> Vec<DiffOp<'a>> {
    let prefix = old
        .iter()
        .zip(new.iter())
        .take_while(|(a, b)| a == b)
        .count();
    let old_rest = old.get(prefix..).unwrap_or_default();
    let new_rest = new.get(prefix..).unwrap_or_default();
    let suffix = old_rest
        .iter()
        .rev()
        .zip(new_rest.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let old_mid = old_rest
        .get(..old_rest.len().saturating_sub(suffix))
        .unwrap_or_default();
    let new_mid = new_rest
        .get(..new_rest.len().saturating_sub(suffix))
        .unwrap_or_default();

    let (m, n) = (old_mid.len(), new_mid.len());
    let mut dp = vec![vec![0usize; n.saturating_add(1)]; m.saturating_add(1)];
    for i in (0..m).rev() {
        for j in (0..n).rev() {
            let next_i = i.saturating_add(1);
            let next_j = j.saturating_add(1);
            let val = if old_mid.get(i) == new_mid.get(j) {
                dp.get(next_i)
                    .and_then(|row| row.get(next_j))
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(1)
            } else {
                let down = dp
                    .get(next_i)
                    .and_then(|row| row.get(j))
                    .copied()
                    .unwrap_or(0);
                let right = dp
                    .get(i)
                    .and_then(|row| row.get(next_j))
                    .copied()
                    .unwrap_or(0);
                down.max(right)
            };
            if let Some(cell) = dp.get_mut(i).and_then(|row| row.get_mut(j)) {
                *cell = val;
            }
        }
    }

    let mut ops = Vec::with_capacity(old.len().saturating_add(new.len()));
    for line in old.get(..prefix).unwrap_or_default() {
        ops.push(DiffOp::Equal(line));
    }
    let (mut i, mut j) = (0usize, 0usize);
    while i < m && j < n {
        if old_mid.get(i) == new_mid.get(j) {
            if let Some(&line) = old_mid.get(i) {
                ops.push(DiffOp::Equal(line));
            }
            i = i.saturating_add(1);
            j = j.saturating_add(1);
        } else {
            let next_i = i.saturating_add(1);
            let next_j = j.saturating_add(1);
            let down = dp
                .get(next_i)
                .and_then(|row| row.get(j))
                .copied()
                .unwrap_or(0);
            let right = dp
                .get(i)
                .and_then(|row| row.get(next_j))
                .copied()
                .unwrap_or(0);
            if down >= right {
                if let Some(&line) = old_mid.get(i) {
                    ops.push(DiffOp::Delete(line));
                }
                i = next_i;
            } else {
                if let Some(&line) = new_mid.get(j) {
                    ops.push(DiffOp::Insert(line));
                }
                j = next_j;
            }
        }
    }
    for &line in old_mid.get(i..).unwrap_or_default() {
        ops.push(DiffOp::Delete(line));
    }
    for &line in new_mid.get(j..).unwrap_or_default() {
        ops.push(DiffOp::Insert(line));
    }
    for line in old_rest
        .get(old_rest.len().saturating_sub(suffix)..)
        .unwrap_or_default()
    {
        ops.push(DiffOp::Equal(line));
    }
    ops
}
