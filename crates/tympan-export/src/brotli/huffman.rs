//! Length-limited Huffman code lengths and the canonical codes they stand for.

/// Computes length-limited Huffman code lengths (`<= max_bits`) for `freqs`.
pub(super) fn build_code_lengths(freqs: &[u32], max_bits: u8) -> Vec<u8> {
    let mut lengths = vec![0_u8; freqs.len()];
    let mut active: Vec<(u32, usize)> = freqs
        .iter()
        .enumerate()
        .filter(|&(_, &f)| f > 0)
        .map(|(sym, &f)| (f, sym))
        .collect();
    if active.is_empty() {
        return lengths;
    }
    if active.len() == 1 {
        if let Some(&(_, sym)) = active.first()
            && let Some(slot) = lengths.get_mut(sym)
        {
            *slot = 1;
        }
        return lengths;
    }

    // Standard deterministic Huffman tree via sorted merge, followed by Kraft rebalancing if any
    // depth exceeds `max_bits`.
    active.sort_unstable();
    let mut depths = leaf_depths(&active);
    limit_depths(&mut depths, max_bits);

    for (&(_, sym), &d) in active.iter().zip(&depths) {
        if let Some(slot) = lengths.get_mut(sym) {
            *slot = d;
        }
    }
    lengths
}

/// The two queues of the merge, each already in order of weight: the leaves and the internal
/// nodes made so far, as `(weight, node index)`.
struct Queues {
    leaves: Vec<(u64, usize)>,
    internal: Vec<(u64, usize)>,
    li: usize,
    ii: usize,
}

impl Queues {
    /// Takes the lighter head, the leaf on a tie.
    fn pop_min(&mut self) -> (u64, usize) {
        match (self.leaves.get(self.li), self.internal.get(self.ii)) {
            (Some(&l), Some(&int)) if l.0 > int.0 => {
                self.ii = self.ii.saturating_add(1);
                int
            }
            (Some(&l), _) => {
                self.li = self.li.saturating_add(1);
                l
            }
            (None, Some(&int)) => {
                self.ii = self.ii.saturating_add(1);
                int
            }
            (None, None) => (0, 0),
        }
    }
}

/// The depth in the Huffman tree of each of `active`, which is sorted by frequency.
fn leaf_depths(active: &[(u32, usize)]) -> Vec<u8> {
    let n = active.len();
    // Node indices `0..n` are leaves (symbols), `n..` are internal nodes.
    let mut parent = vec![usize::MAX; n.saturating_mul(2)];
    let mut queues = Queues {
        leaves: active
            .iter()
            .enumerate()
            .map(|(leaf_idx, &(f, _))| (u64::from(f), leaf_idx))
            .collect(),
        internal: Vec::with_capacity(n),
        li: 0,
        ii: 0,
    };
    let mut next_node = n;

    for _ in 0..n.saturating_sub(1) {
        let a = queues.pop_min();
        let b = queues.pop_min();
        if let Some(p) = parent.get_mut(a.1) {
            *p = next_node;
        }
        if let Some(p) = parent.get_mut(b.1) {
            *p = next_node;
        }
        queues.internal.push((a.0.saturating_add(b.0), next_node));
        next_node = next_node.saturating_add(1);
    }

    (0..n).map(|leaf| depth_of(&parent, leaf).max(1)).collect()
}

/// The steps from `node` up to the root.
fn depth_of(parent: &[usize], node: usize) -> u8 {
    let mut depth = 0_u8;
    let mut cur = node;
    while let Some(&p) = parent.get(cur) {
        if p == usize::MAX {
            break;
        }
        depth = depth.saturating_add(1);
        cur = p;
    }
    depth
}

/// The share of a code space of `1 << limit` that a code of `depth` bits takes.
fn share(limit: u32, depth: u8) -> u64 {
    1_u64 << limit.saturating_sub(u32::from(depth))
}

/// Clamp to `max_bits` and restore the exact Kraft sum `1 << max_bits`. `depths` runs from the
/// least frequent symbol to the most frequent.
fn limit_depths(depths: &mut [u8], max_bits: u8) {
    let limit = u32::from(max_bits);
    let target = 1_u64 << limit;
    let mut overflow = false;
    for d in depths.iter_mut() {
        if *d > max_bits {
            *d = max_bits;
            overflow = true;
        }
    }
    if !overflow {
        return;
    }
    // Compute current Kraft sum (exceeds `target` because depths were clamped down).
    let mut sum: u64 = depths.iter().map(|&d| share(limit, d)).sum();
    // Increase depth of least-frequent symbols (front of `active`) until Kraft <= target.
    while sum > target {
        if !deepen(depths, max_bits, &mut sum) {
            break;
        }
    }
    // Decrease depth of most-frequent symbols (back of `active`) to fill exact Kraft sum.
    while sum < target {
        if !shorten(depths, max_bits, &mut sum) {
            break;
        }
    }
}

/// One pass from the front that makes codes a bit longer until `sum` fits. Whether any did.
fn deepen(depths: &mut [u8], max_bits: u8, sum: &mut u64) -> bool {
    let limit = u32::from(max_bits);
    let target = 1_u64 << limit;
    let mut changed = false;
    for d in depths.iter_mut().filter(|d| **d < max_bits) {
        let before = share(limit, *d);
        *d = d.saturating_add(1);
        let after = share(limit, *d);
        *sum = sum.saturating_sub(before.saturating_sub(after));
        changed = true;
        if *sum <= target {
            break;
        }
    }
    changed
}

/// One pass from the back that makes codes a bit shorter where `sum` has room. Whether any did.
fn shorten(depths: &mut [u8], max_bits: u8, sum: &mut u64) -> bool {
    let limit = u32::from(max_bits);
    let target = 1_u64 << limit;
    let mut changed = false;
    for d in depths.iter_mut().rev().filter(|d| **d > 1) {
        let before = share(limit, *d);
        let after = share(limit, d.saturating_sub(1));
        let gain = after.saturating_sub(before);
        if sum.saturating_add(gain) > target {
            continue;
        }
        *d = d.saturating_sub(1);
        *sum = sum.saturating_add(gain);
        changed = true;
        if *sum == target {
            break;
        }
    }
    changed
}

/// Reverses the bottom `len` bits of `code` (MSB-first canonical Huffman -> LSB-first Brotli).
fn reverse_bits(mut code: u32, len: u8) -> u32 {
    let mut rev = 0_u32;
    for _ in 0..len {
        rev = (rev << 1) | (code & 1);
        code >>= 1;
    }
    rev
}

/// Builds canonical LSB-first Huffman codes from symbol code lengths.
pub(super) fn canonical_codes(lengths: &[u8]) -> Vec<u32> {
    let mut bl_count = [0_u32; 16];
    for &len in lengths {
        if let Some(slot) = bl_count.get_mut(usize::from(len)) {
            *slot = slot.saturating_add(1);
        }
    }
    bl_count[0] = 0;
    let mut next_code = [0_u32; 16];
    let mut code = 0_u32;
    for bits in 1_usize..16 {
        code = code
            .saturating_add(bl_count.get(bits.saturating_sub(1)).copied().unwrap_or(0))
            .wrapping_shl(1);
        if let Some(slot) = next_code.get_mut(bits) {
            *slot = code;
        }
    }
    let mut codes = vec![0_u32; lengths.len()];
    for (sym, &len) in lengths.iter().enumerate() {
        if len > 0
            && let Some(nc) = next_code.get_mut(usize::from(len))
            && let Some(slot) = codes.get_mut(sym)
        {
            *slot = reverse_bits(*nc, len);
            *nc = nc.saturating_add(1);
        }
    }
    codes
}
