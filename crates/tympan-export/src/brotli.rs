//! Deterministic pure-Rust Brotli encoder (RFC 7932) for WOFF2 font streams.
//!
//! Encodes a byte slice into a valid RFC 7932 Brotli stream using LZ77 matching and canonical
//! prefix codes, falling back to uncompressed meta-blocks whenever compression does not save
//! bytes. No floating point, randomness, or `HashMap` is used, so identical inputs always
//! produce identical bytes.

/// Maximum uncompressed length of one meta-block when using 4-nibble `MLEN` (`65536` bytes).
const UNCOMPRESSED_CHUNK: usize = 65_536;

/// Maximum uncompressed length of one compressed meta-block (`16 MiB`).
const MAX_COMPRESSED_BLOCK: usize = 1 << 24;

/// Maximum LZ77 lookback distance (fits well within `WBITS = 16`, window `65520`).
const MAX_DISTANCE: usize = 32_768;

/// Minimum LZ77 match length.
const MIN_MATCH: usize = 4;

/// Maximum LZ77 match length (kept modest so copy extra bits stay tiny).
const MAX_MATCH: usize = 258;

/// Hash table size (power of two).
const HASH_BITS: usize = 13;
const HASH_SIZE: usize = 1 << HASH_BITS;

/// Alphabet sizes for our single-block-type compressed meta-block (`NPOSTFIX = 0, NDIRECT = 0`).
const LITERAL_ALPHABET: usize = 256;
const CMD_ALPHABET: usize = 704;
const DIST_ALPHABET: usize = 64;

/// RFC 7932 §3.5 order of code-length code symbols.
const CODE_LENGTH_ORDER: [usize; 18] =
    [1, 2, 3, 4, 0, 5, 17, 6, 16, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// Fixed prefix codes (LSB-first bits, bit length) for code-length code lengths `0..=5`
/// (RFC 7932 §3.5).
const CODE_LEN_FIXED: [(u32, u8); 6] = [
    (0b00, 2),   // 0
    (0b0111, 4), // 1
    (0b011, 3),  // 2
    (0b10, 2),   // 3
    (0b01, 2),   // 4
    (0b1111, 4), // 5
];

/// Insert-length code table `(base, extra_bits)` for codes `0..24` (RFC 7932 §5).
const INSERT_TABLE: [(u32, u8); 24] = [
    (0, 0),
    (1, 0),
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 1),
    (8, 1),
    (10, 2),
    (14, 2),
    (18, 3),
    (26, 3),
    (34, 4),
    (50, 4),
    (66, 5),
    (98, 5),
    (130, 6),
    (194, 7),
    (322, 8),
    (578, 9),
    (1090, 10),
    (2114, 12),
    (6210, 14),
    (22594, 24),
];

/// Copy-length code table `(base, extra_bits)` for codes `0..24` (RFC 7932 §5).
const COPY_TABLE: [(u32, u8); 24] = [
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 1),
    (12, 1),
    (14, 2),
    (18, 2),
    (22, 3),
    (30, 3),
    (38, 4),
    (54, 4),
    (70, 5),
    (102, 5),
    (134, 6),
    (198, 7),
    (326, 8),
    (582, 9),
    (1094, 10),
    (2118, 24),
];

/// Compresses `input` into a deterministic RFC 7932 Brotli byte stream.
#[must_use]
pub(crate) fn compress(input: &[u8]) -> Vec<u8> {
    let uncompressed = encode_uncompressed(input);
    if input.is_empty() || input.len() > MAX_COMPRESSED_BLOCK {
        return uncompressed;
    }
    let compressed = encode_compressed(input);
    if compressed.len() < uncompressed.len() {
        compressed
    } else {
        uncompressed
    }
}

/// An LSB-first bitstream writer.
struct BitWriter {
    bytes: Vec<u8>,
    buf: u64,
    bits: u8,
}

impl BitWriter {
    fn new(capacity: usize) -> Self {
        Self {
            bytes: Vec::with_capacity(capacity),
            buf: 0,
            bits: 0,
        }
    }

    fn write(&mut self, value: u32, count: u8) {
        if count == 0 {
            return;
        }
        let mask = if count >= 32 {
            u64::from(u32::MAX)
        } else {
            (1_u64.wrapping_shl(u32::from(count))).wrapping_sub(1)
        };
        self.buf |= (u64::from(value) & mask).wrapping_shl(u32::from(self.bits));
        self.bits = self.bits.saturating_add(count);
        while self.bits >= 8 {
            self.bytes.push(u8::try_from(self.buf & 0xff).unwrap_or(0));
            self.buf >>= 8;
            self.bits = self.bits.saturating_sub(8);
        }
    }

    fn align_byte(&mut self) {
        if self.bits > 0 {
            self.bytes.push(u8::try_from(self.buf & 0xff).unwrap_or(0));
            self.buf = 0;
            self.bits = 0;
        }
    }

    fn finish(mut self) -> Vec<u8> {
        self.align_byte();
        self.bytes
    }
}

/// Encodes `input` as uncompressed Brotli meta-blocks (`WBITS = 16`).
fn encode_uncompressed(input: &[u8]) -> Vec<u8> {
    let mut out = BitWriter::new(input.len().saturating_add(16));
    // WBITS = 16 -> single bit `0`.
    out.write(0, 1);
    let mut offset = 0_usize;
    while offset < input.len() {
        let end = offset.saturating_add(UNCOMPRESSED_CHUNK).min(input.len());
        let chunk = input.get(offset..end).unwrap_or_default();
        let len_minus_one = u32::try_from(chunk.len().saturating_sub(1)).unwrap_or(0);
        // ISLAST = 0, MNIBBLES = 0 (4 nibbles = 16 bits), MLEN - 1, ISUNCOMPRESSED = 1.
        out.write(0, 1);
        out.write(0, 2);
        out.write(len_minus_one, 16);
        out.write(1, 1);
        out.align_byte();
        out.bytes.extend_from_slice(chunk);
        offset = end;
    }
    // Empty final meta-block: ISLAST = 1, ISLASTEMPTY = 1.
    out.write(1, 1);
    out.write(1, 1);
    out.finish()
}

/// One LZ77 command: `insert_len` literal bytes starting at `lit_start`, optionally followed
/// by a copy of `copy_len` bytes from `distance` bytes earlier (`distance == 0` marks the
/// trailing literal-only command at end of block).
#[derive(Clone, Copy)]
struct Command {
    lit_start: usize,
    insert_len: usize,
    copy_len: usize,
    distance: usize,
}

fn hash3(a: u8, b: u8, c: u8) -> usize {
    let v = (u32::from(a) << 16) | (u32::from(b) << 8) | u32::from(c);
    let h = v.wrapping_mul(0x1e35_a7bd) >> (32 - HASH_BITS);
    usize::try_from(h).unwrap_or(0) & (HASH_SIZE - 1)
}

/// Greedy LZ77 tokenizer with 2-way deterministic hash table.
fn tokenize(input: &[u8]) -> Vec<Command> {
    let mut table = vec![[usize::MAX; 2]; HASH_SIZE];
    let mut commands = Vec::new();
    let mut lit_start = 0_usize;
    let mut pos = 0_usize;

    while pos.saturating_add(MIN_MATCH) <= input.len() {
        let (Some(&b0), Some(&b1), Some(&b2)) = (
            input.get(pos),
            input.get(pos.saturating_add(1)),
            input.get(pos.saturating_add(2)),
        ) else {
            break;
        };
        let h = hash3(b0, b1, b2);
        let mut best_len = 0_usize;
        let mut best_dist = 0_usize;
        if let Some(bucket) = table.get(h) {
            for &cand in bucket {
                if cand == usize::MAX || cand >= pos {
                    continue;
                }
                let dist = pos.saturating_sub(cand);
                if dist == 0 || dist > MAX_DISTANCE {
                    continue;
                }
                let max_len = input.len().saturating_sub(pos).min(MAX_MATCH);
                let mut mlen = 0_usize;
                while mlen < max_len
                    && input.get(cand.saturating_add(mlen)) == input.get(pos.saturating_add(mlen))
                {
                    mlen = mlen.saturating_add(1);
                }
                if mlen >= MIN_MATCH && mlen > best_len {
                    best_len = mlen;
                    best_dist = dist;
                }
            }
        }
        if let Some(bucket) = table.get_mut(h) {
            bucket[1] = bucket[0];
            bucket[0] = pos;
        }
        if best_len >= MIN_MATCH {
            commands.push(Command {
                lit_start,
                insert_len: pos.saturating_sub(lit_start),
                copy_len: best_len,
                distance: best_dist,
            });
            // Insert intermediate positions into the hash table for better match coverage.
            let end = pos.saturating_add(best_len);
            let mut p = pos.saturating_add(1);
            while p < end && p.saturating_add(2) < input.len() {
                if let (Some(&x0), Some(&x1), Some(&x2)) = (
                    input.get(p),
                    input.get(p.saturating_add(1)),
                    input.get(p.saturating_add(2)),
                ) {
                    let ph = hash3(x0, x1, x2);
                    if let Some(bucket) = table.get_mut(ph) {
                        bucket[1] = bucket[0];
                        bucket[0] = p;
                    }
                }
                p = p.saturating_add(1);
            }
            pos = end;
            lit_start = end;
        } else {
            pos = pos.saturating_add(1);
        }
    }

    if lit_start < input.len() {
        commands.push(Command {
            lit_start,
            insert_len: input.len().saturating_sub(lit_start),
            copy_len: 2,
            distance: 0,
        });
    }
    commands
}

/// Maps a length to `(code, extra_val, extra_bits)` using `table`.
fn length_code(len: usize, table: &[(u32, u8); 24]) -> (usize, u32, u8) {
    let len = u32::try_from(len).unwrap_or(u32::MAX);
    let mut chosen = 0_usize;
    for (idx, &(base, _)) in table.iter().enumerate() {
        if len >= base {
            chosen = idx;
        } else {
            break;
        }
    }
    let (base, extra_bits) = table.get(chosen).copied().unwrap_or((0, 0));
    (chosen, len.saturating_sub(base), extra_bits)
}

/// Combines `(insert_code, copy_code)` into an RFC 7932 §5 insert-and-copy symbol (`128..704`,
/// always carrying an explicit distance code when not at end of block).
fn insert_and_copy_symbol(ins_code: usize, copy_code: usize) -> usize {
    // RFC 7932 §5 range table for explicit-distance symbols (indices 2..11 of the 11-entry table):
    //   ins_block = ins_code / 8 (0, 1, 2)
    //   copy_block = copy_code / 8 (0, 1, 2)
    let ins_block = ins_code.checked_div(8).unwrap_or(0);
    let copy_block = copy_code.checked_div(8).unwrap_or(0);
    let range_base: usize = match (ins_block, copy_block) {
        (0, 0) => 128,
        (0, 1) => 192,
        (1, 0) => 256,
        (1, 1) => 320,
        (0, 2) => 384,
        (2, 0) => 448,
        (1, 2) => 512,
        (2, 1) => 576,
        _ => 640,
    };
    range_base
        .saturating_add((ins_code & 7).saturating_mul(8))
        .saturating_add(copy_code & 7)
}

/// Encodes a positive distance `d` for `NPOSTFIX = 0, NDIRECT = 0` into `(dcode, extra, nbits)`.
fn distance_code(distance: usize) -> (usize, u32, u8) {
    let d = u32::try_from(distance.max(1)).unwrap_or(1);
    let v = d.saturating_add(3);
    let msb = 31_u32.saturating_sub(v.leading_zeros());
    let nbits = msb.saturating_sub(1);
    let lcode = (v >> nbits) & 1;
    let extra = v & ((1_u32.wrapping_shl(nbits)).wrapping_sub(1));
    let dcode = 16_u32
        .saturating_add(2_u32.saturating_mul(nbits.saturating_sub(1)))
        .saturating_add(lcode);
    (
        usize::try_from(dcode).unwrap_or(16),
        extra,
        u8::try_from(nbits).unwrap_or(1),
    )
}

/// Computes length-limited Huffman code lengths (`<= max_bits`) for `freqs`.
fn build_code_lengths(freqs: &[u32], max_bits: u8) -> Vec<u8> {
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
    let n = active.len();
    // Node indices `0..n` are leaves (symbols), `n..` are internal nodes.
    let mut parent = vec![usize::MAX; n.saturating_mul(2)];
    active.sort_unstable();
    let leaves: Vec<(u64, usize)> = active
        .iter()
        .enumerate()
        .map(|(leaf_idx, &(f, _))| (u64::from(f), leaf_idx))
        .collect();
    let mut internal: Vec<(u64, usize)> = Vec::with_capacity(n);
    let mut li = 0_usize;
    let mut ii = 0_usize;
    let mut next_node = n;

    let pop_min = |li: &mut usize, ii: &mut usize, internal: &[(u64, usize)]| -> (u64, usize) {
        match (leaves.get(*li), internal.get(*ii)) {
            (Some(&l), Some(&int)) => {
                if l.0 <= int.0 {
                    *li = li.saturating_add(1);
                    l
                } else {
                    *ii = ii.saturating_add(1);
                    int
                }
            }
            (Some(&l), None) => {
                *li = li.saturating_add(1);
                l
            }
            (None, Some(&int)) => {
                *ii = ii.saturating_add(1);
                int
            }
            (None, None) => (0, 0),
        }
    };

    for _ in 0..n.saturating_sub(1) {
        let a = pop_min(&mut li, &mut ii, &internal);
        let b = pop_min(&mut li, &mut ii, &internal);
        if let Some(p) = parent.get_mut(a.1) {
            *p = next_node;
        }
        if let Some(p) = parent.get_mut(b.1) {
            *p = next_node;
        }
        internal.push((a.0.saturating_add(b.0), next_node));
        next_node = next_node.saturating_add(1);
    }

    let mut leaf_depths = vec![0_u8; n];
    for (leaf_idx, depth_slot) in leaf_depths.iter_mut().enumerate() {
        let mut depth = 0_u8;
        let mut cur = leaf_idx;
        while let Some(&p) = parent.get(cur) {
            if p == usize::MAX {
                break;
            }
            depth = depth.saturating_add(1);
            cur = p;
        }
        *depth_slot = depth.max(1);
    }

    // Clamp to `max_bits` and restore the exact Kraft sum `1 << max_bits`.
    let limit = u32::from(max_bits);
    let target = 1_u64 << limit;
    let mut overflow = false;
    for d in &mut leaf_depths {
        if *d > max_bits {
            *d = max_bits;
            overflow = true;
        }
    }
    if overflow {
        // Compute current Kraft sum (exceeds `target` because depths were clamped down).
        let kraft = |depths: &[u8]| -> u64 {
            depths
                .iter()
                .map(|&d| 1_u64 << limit.saturating_sub(u32::from(d)))
                .sum()
        };
        // Increase depth of least-frequent symbols (front of `active`) until Kraft <= target.
        let mut sum = kraft(&leaf_depths);
        while sum > target {
            let mut changed = false;
            for d in &mut leaf_depths {
                if *d < max_bits {
                    let before = 1_u64 << limit.saturating_sub(u32::from(*d));
                    *d = d.saturating_add(1);
                    let after = 1_u64 << limit.saturating_sub(u32::from(*d));
                    sum = sum.saturating_sub(before.saturating_sub(after));
                    changed = true;
                    if sum <= target {
                        break;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        // Decrease depth of most-frequent symbols (back of `active`) to fill exact Kraft sum.
        while sum < target {
            let mut changed = false;
            for d in leaf_depths.iter_mut().rev() {
                if *d > 1 {
                    let before = 1_u64 << limit.saturating_sub(u32::from(*d));
                    let after = 1_u64 << limit.saturating_sub(u32::from(d.saturating_sub(1)));
                    let gain = after.saturating_sub(before);
                    if sum.saturating_add(gain) <= target {
                        *d = d.saturating_sub(1);
                        sum = sum.saturating_add(gain);
                        changed = true;
                        if sum == target {
                            break;
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }

    for (&(_, sym), &d) in active.iter().zip(&leaf_depths) {
        if let Some(slot) = lengths.get_mut(sym) {
            *slot = d;
        }
    }
    lengths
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
fn canonical_codes(lengths: &[u8]) -> Vec<u32> {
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

/// Writes an RFC 7932 §3.5 prefix code and returns `(codes, lengths)` used for symbol encoding.
fn write_prefix_code(out: &mut BitWriter, freqs: &[u32], alphabet_bits: u8) -> (Vec<u32>, Vec<u8>) {
    let mut used: Vec<usize> = freqs
        .iter()
        .enumerate()
        .filter(|&(_, &f)| f > 0)
        .map(|(sym, _)| sym)
        .collect();
    if used.is_empty() {
        used.push(0);
    }

    // Simple prefix code for 1..=4 symbols (RFC 7932 §3.5).
    if used.len() <= 4 {
        // Sort by descending frequency for 3 symbols so the most frequent gets length 1.
        if used.len() == 3 {
            used.sort_by(|&a, &b| {
                let fa = freqs.get(a).copied().unwrap_or(0);
                let fb = freqs.get(b).copied().unwrap_or(0);
                fb.cmp(&fa).then(a.cmp(&b))
            });
            // Keep the last two sorted ascending.
            if let (Some(&s1), Some(&s2)) = (used.get(1), used.get(2))
                && s1 > s2
            {
                used.swap(1, 2);
            }
        }
        // HSKIP = 1 (simple prefix code).
        out.write(1, 2);
        let nsym_minus_1 = u32::try_from(used.len().saturating_sub(1)).unwrap_or(0);
        out.write(nsym_minus_1, 2);
        for &sym in &used {
            out.write(u32::try_from(sym).unwrap_or(0), alphabet_bits);
        }
        let mut codes = vec![0_u32; freqs.len()];
        let mut lengths = vec![0_u8; freqs.len()];
        match used.as_slice() {
            [s0] => {
                if let Some(l) = lengths.get_mut(*s0) {
                    *l = 0;
                }
            }
            [s0, s1] => {
                if let (Some(c0), Some(l0)) = (codes.get_mut(*s0), lengths.get_mut(*s0)) {
                    (*c0, *l0) = (0, 1);
                }
                if let (Some(c1), Some(l1)) = (codes.get_mut(*s1), lengths.get_mut(*s1)) {
                    (*c1, *l1) = (1, 1);
                }
            }
            [s0, s1, s2] => {
                if let (Some(c0), Some(l0)) = (codes.get_mut(*s0), lengths.get_mut(*s0)) {
                    (*c0, *l0) = (0, 1);
                }
                if let (Some(c1), Some(l1)) = (codes.get_mut(*s1), lengths.get_mut(*s1)) {
                    (*c1, *l1) = (0b01, 2);
                }
                if let (Some(c2), Some(l2)) = (codes.get_mut(*s2), lengths.get_mut(*s2)) {
                    (*c2, *l2) = (0b11, 2);
                }
            }
            [s0, s1, s2, s3] => {
                // tree-select = 0 -> all four symbols have code length 2.
                out.write(0, 1);
                for (i, &s) in [s0, s1, s2, s3].into_iter().enumerate() {
                    if let (Some(c), Some(l)) = (codes.get_mut(s), lengths.get_mut(s)) {
                        *c = reverse_bits(u32::try_from(i).unwrap_or(0), 2);
                        *l = 2;
                    }
                }
            }
            _ => {}
        }
        return (codes, lengths);
    }

    // Complex prefix code (RFC 7932 §3.5).
    let lengths = build_code_lengths(freqs, 15);
    let codes = canonical_codes(&lengths);

    // Trim trailing zero lengths.
    let mut trimmed_len = lengths.len();
    while trimmed_len > 0 && lengths.get(trimmed_len.saturating_sub(1)) == Some(&0) {
        trimmed_len = trimmed_len.saturating_sub(1);
    }

    // RLE-encode `lengths[..trimmed_len]` into `(symbol, extra_val, extra_bits)` tokens.
    let mut tokens: Vec<(usize, u32, u8)> = Vec::with_capacity(trimmed_len);
    let mut cl_freqs = [0_u32; 18];
    let mut i = 0_usize;
    while i < trimmed_len {
        let len = lengths.get(i).copied().unwrap_or(0);
        if len == 0 {
            let mut run = 0_usize;
            while i.saturating_add(run) < trimmed_len
                && lengths.get(i.saturating_add(run)) == Some(&0)
            {
                run = run.saturating_add(1);
            }
            if run >= 3 {
                // Symbol 17 repeats zero `3..=10` times per token (3 extra bits). In RFC 7932
                // §3.5 consecutive 17s accumulate a multi-digit repeat count, so emit a literal
                // `0` between 17s to keep each 17 independent.
                let mut left = run;
                while left >= 3 {
                    let take = left.min(10);
                    tokens.push((17, u32::try_from(take.saturating_sub(3)).unwrap_or(0), 3));
                    cl_freqs[17] = cl_freqs[17].saturating_add(1);
                    left = left.saturating_sub(take);
                    if left >= 3 {
                        tokens.push((0, 0, 0));
                        cl_freqs[0] = cl_freqs[0].saturating_add(1);
                        left = left.saturating_sub(1);
                    }
                }
                while left > 0 {
                    tokens.push((0, 0, 0));
                    cl_freqs[0] = cl_freqs[0].saturating_add(1);
                    left = left.saturating_sub(1);
                }
            } else {
                for _ in 0..run {
                    tokens.push((0, 0, 0));
                    cl_freqs[0] = cl_freqs[0].saturating_add(1);
                }
            }
            i = i.saturating_add(run);
        } else {
            let mut run = 0_usize;
            while i.saturating_add(run) < trimmed_len
                && lengths.get(i.saturating_add(run)) == Some(&len)
            {
                run = run.saturating_add(1);
            }
            let sym = usize::from(len);
            tokens.push((sym, 0, 0));
            if let Some(f) = cl_freqs.get_mut(sym) {
                *f = f.saturating_add(1);
            }
            let mut extra_reps = run.saturating_sub(1);
            if extra_reps >= 3 {
                // Symbol 16 repeats the previous non-zero length `3..=6` times per token (2 extra
                // bits); emit a literal `sym` between 16s so consecutive 16s never accumulate.
                while extra_reps >= 3 {
                    let take = extra_reps.min(6);
                    tokens.push((16, u32::try_from(take.saturating_sub(3)).unwrap_or(0), 2));
                    cl_freqs[16] = cl_freqs[16].saturating_add(1);
                    extra_reps = extra_reps.saturating_sub(take);
                    if extra_reps >= 3 {
                        tokens.push((sym, 0, 0));
                        if let Some(f) = cl_freqs.get_mut(sym) {
                            *f = f.saturating_add(1);
                        }
                        extra_reps = extra_reps.saturating_sub(1);
                    }
                }
            }
            while extra_reps > 0 {
                tokens.push((sym, 0, 0));
                if let Some(f) = cl_freqs.get_mut(sym) {
                    *f = f.saturating_add(1);
                }
                extra_reps = extra_reps.saturating_sub(1);
            }
            i = i.saturating_add(run);
        }
    }

    // Build code-length prefix code (max length 5 per RFC 7932 §3.5).
    let cl_lengths = build_code_lengths(&cl_freqs, 5);
    let cl_codes = canonical_codes(&cl_lengths);

    // HSKIP = 0 (complex prefix code, starting from index 0 of CODE_LENGTH_ORDER).
    out.write(0, 2);

    // Write code-length code lengths in CODE_LENGTH_ORDER until Kraft sum reaches 32 or all 18 done.
    let mut space = 32_u32;
    let mut non_zero_count = 0_u32;
    for &cl_sym in &CODE_LENGTH_ORDER {
        let len = cl_lengths.get(cl_sym).copied().unwrap_or(0);
        let (bits, count) = CODE_LEN_FIXED
            .get(usize::from(len))
            .copied()
            .unwrap_or((0, 2));
        out.write(bits, count);
        if len != 0 {
            non_zero_count = non_zero_count.saturating_add(1);
            space = space.saturating_sub(32_u32 >> u32::from(len));
            if space == 0 {
                break;
            }
        }
    }

    // Write the RLE-encoded symbol code lengths (if only 1 code-length symbol was used, its
    // code length is 0 bits per RFC 7932 §3.5 when writing tokens? Wait: RFC 7932 §3.5 says
    // if only 1 non-zero code-length code exists, it has 0 bits in the token stream!).
    for &(tok, extra, extra_bits) in &tokens {
        if non_zero_count > 1 {
            let c = cl_codes.get(tok).copied().unwrap_or(0);
            let l = cl_lengths.get(tok).copied().unwrap_or(0);
            out.write(c, l);
        }
        if extra_bits > 0 {
            out.write(extra, extra_bits);
        }
    }

    (codes, lengths)
}

/// Encodes `input` as one compressed Brotli meta-block (`WBITS = 16`).
fn encode_compressed(input: &[u8]) -> Vec<u8> {
    let commands = tokenize(input);

    let mut lit_freqs = [0_u32; LITERAL_ALPHABET];
    let mut cmd_freqs = [0_u32; CMD_ALPHABET];
    let mut dist_freqs = [0_u32; DIST_ALPHABET];

    for cmd in &commands {
        let lit_end = cmd.lit_start.saturating_add(cmd.insert_len);
        if let Some(slice) = input.get(cmd.lit_start..lit_end) {
            for &b in slice {
                if let Some(f) = lit_freqs.get_mut(usize::from(b)) {
                    *f = f.saturating_add(1);
                }
            }
        }
        let (ins_code, _, _) = length_code(cmd.insert_len, &INSERT_TABLE);
        let (copy_code, _, _) = length_code(cmd.copy_len, &COPY_TABLE);
        let sym = insert_and_copy_symbol(ins_code, copy_code);
        if let Some(f) = cmd_freqs.get_mut(sym) {
            *f = f.saturating_add(1);
        }
        if cmd.distance > 0 {
            let (dcode, _, _) = distance_code(cmd.distance);
            if let Some(f) = dist_freqs.get_mut(dcode) {
                *f = f.saturating_add(1);
            }
        }
    }

    let mut out = BitWriter::new(input.len());
    // WBITS = 16 -> single bit `0`.
    out.write(0, 1);
    // ISLAST = 1, ISLASTEMPTY = 0.
    out.write(1, 1);
    out.write(0, 1);
    let mlen_minus_1 = u32::try_from(input.len().saturating_sub(1)).unwrap_or(0);
    if input.len() <= 65_536 {
        // MNIBBLES = 0 (4 nibbles = 16 bits).
        out.write(0, 2);
        out.write(mlen_minus_1, 16);
    } else {
        // MNIBBLES = 2 (6 nibbles = 24 bits).
        out.write(2, 2);
        out.write(mlen_minus_1, 24);
    }
    // NBLTYPESL = 1, NBLTYPESI = 1, NBLTYPESD = 1 (each varint `0`).
    out.write(0, 1);
    out.write(0, 1);
    out.write(0, 1);
    // NPOSTFIX = 0 (2 bits), NDIRECT = 0 (4 bits).
    out.write(0, 2);
    out.write(0, 4);
    // Context mode for literal block type 0 (2 bits = LSB6).
    out.write(0, 2);
    // NTREESL = 1, NTREESD = 1 (each varint `0`).
    out.write(0, 1);
    out.write(0, 1);

    let (lit_codes, lit_lens) = write_prefix_code(&mut out, &lit_freqs, 8);
    let (cmd_codes, cmd_lens) = write_prefix_code(&mut out, &cmd_freqs, 10);
    let (dist_codes, dist_lens) = write_prefix_code(&mut out, &dist_freqs, 6);

    for cmd in &commands {
        let (ins_code, ins_extra, ins_bits) = length_code(cmd.insert_len, &INSERT_TABLE);
        let (copy_code, copy_extra, copy_bits) = length_code(cmd.copy_len, &COPY_TABLE);
        let sym = insert_and_copy_symbol(ins_code, copy_code);
        out.write(
            cmd_codes.get(sym).copied().unwrap_or(0),
            cmd_lens.get(sym).copied().unwrap_or(0),
        );
        out.write(ins_extra, ins_bits);
        out.write(copy_extra, copy_bits);

        let lit_end = cmd.lit_start.saturating_add(cmd.insert_len);
        if let Some(slice) = input.get(cmd.lit_start..lit_end) {
            for &b in slice {
                let idx = usize::from(b);
                out.write(
                    lit_codes.get(idx).copied().unwrap_or(0),
                    lit_lens.get(idx).copied().unwrap_or(0),
                );
            }
        }
        if cmd.distance > 0 {
            let (dcode, dextra, dbits) = distance_code(cmd.distance);
            out.write(
                dist_codes.get(dcode).copied().unwrap_or(0),
                dist_lens.get(dcode).copied().unwrap_or(0),
            );
            out.write(dextra, dbits);
        }
    }

    out.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compresses_repetitive_data_deterministically() {
        let data = b"The quick brown fox jumps over the lazy dog. ".repeat(20);
        let a = compress(&data);
        let b = compress(&data);
        assert_eq!(a, b);
        assert!(a.len() < data.len() / 4, "compressed len: {}", a.len());
    }

    #[test]
    fn empty_and_small_inputs_are_deterministic() {
        for sample in [
            Vec::new(),
            vec![0],
            vec![1, 2],
            vec![1, 2, 3],
            vec![1, 2, 3, 4],
            (0..=255).collect::<Vec<u8>>(),
        ] {
            let a = compress(&sample);
            let b = compress(&sample);
            assert_eq!(a, b);
            assert!(!a.is_empty());
        }
    }
}
