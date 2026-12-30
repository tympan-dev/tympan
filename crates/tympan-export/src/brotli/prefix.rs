//! Prefix codes as a meta-block states them (RFC 7932 §3.4 and §3.5).

use super::BitWriter;
use super::huffman::{build_code_lengths, canonical_codes};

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

/// The code and length of every symbol of an alphabet.
pub(super) struct PrefixCode {
    codes: Vec<u32>,
    lengths: Vec<u8>,
}

impl PrefixCode {
    /// Writes the symbol `sym`.
    pub(super) fn put(&self, out: &mut BitWriter, sym: usize) {
        out.write(
            self.codes.get(sym).copied().unwrap_or(0),
            self.lengths.get(sym).copied().unwrap_or(0),
        );
    }
}

/// Writes an RFC 7932 §3.5 prefix code and returns what encodes its symbols.
pub(super) fn write_prefix_code(
    out: &mut BitWriter,
    freqs: &[u32],
    alphabet_bits: u8,
) -> PrefixCode {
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
        write_simple(out, freqs, used, alphabet_bits)
    } else {
        write_complex(out, freqs)
    }
}

/// Writes a simple prefix code: the one to four symbols `used`, by name.
fn write_simple(
    out: &mut BitWriter,
    freqs: &[u32],
    mut used: Vec<usize>,
    alphabet_bits: u8,
) -> PrefixCode {
    // Sort by descending frequency for 3 symbols so the most frequent gets length 1.
    if used.len() == 3 {
        most_frequent_first(&mut used, freqs);
    }
    // HSKIP = 1 (simple prefix code).
    out.write(1, 2);
    let nsym_minus_1 = u32::try_from(used.len().saturating_sub(1)).unwrap_or(0);
    out.write(nsym_minus_1, 2);
    for &sym in &used {
        out.write(u32::try_from(sym).unwrap_or(0), alphabet_bits);
    }
    // The code and length of each symbol in the order named; a lone symbol takes no bits.
    let words: &[(u32, u8)] = match used.len() {
        2 => &[(0, 1), (1, 1)],
        3 => &[(0, 1), (0b01, 2), (0b11, 2)],
        4 => {
            // tree-select = 0 -> all four symbols have code length 2.
            out.write(0, 1);
            &[(0b00, 2), (0b10, 2), (0b01, 2), (0b11, 2)]
        }
        _ => &[],
    };
    let mut codes = vec![0_u32; freqs.len()];
    let mut lengths = vec![0_u8; freqs.len()];
    for (&sym, &(code, len)) in used.iter().zip(words) {
        if let (Some(c), Some(l)) = (codes.get_mut(sym), lengths.get_mut(sym)) {
            (*c, *l) = (code, len);
        }
    }
    PrefixCode { codes, lengths }
}

/// Puts the most frequent of three symbols first and keeps the last two sorted ascending.
fn most_frequent_first(used: &mut [usize], freqs: &[u32]) {
    used.sort_by(|&a, &b| {
        let fa = freqs.get(a).copied().unwrap_or(0);
        let fb = freqs.get(b).copied().unwrap_or(0);
        fb.cmp(&fa).then(a.cmp(&b))
    });
    if let (Some(&s1), Some(&s2)) = (used.get(1), used.get(2))
        && s1 > s2
    {
        used.swap(1, 2);
    }
}

/// Writes a complex prefix code (RFC 7932 §3.5): the code lengths, themselves coded.
fn write_complex(out: &mut BitWriter, freqs: &[u32]) -> PrefixCode {
    let lengths = build_code_lengths(freqs, 15);
    let codes = canonical_codes(&lengths);

    // Trim trailing zero lengths.
    let mut trimmed_len = lengths.len();
    while trimmed_len > 0 && lengths.get(trimmed_len.saturating_sub(1)) == Some(&0) {
        trimmed_len = trimmed_len.saturating_sub(1);
    }
    let runs = Runs::of(lengths.get(..trimmed_len).unwrap_or_default());
    write_runs(out, &runs);

    PrefixCode { codes, lengths }
}

/// Code lengths run-length encoded into `(symbol, extra_val, extra_bits)` tokens, with the
/// frequency of each token symbol.
struct Runs {
    tokens: Vec<(usize, u32, u8)>,
    freqs: [u32; 18],
}

impl Runs {
    fn of(lengths: &[u8]) -> Self {
        let mut runs = Self {
            tokens: Vec::with_capacity(lengths.len()),
            freqs: [0; 18],
        };
        for same in lengths.chunk_by(|a, b| a == b) {
            match same.first() {
                Some(0) => runs.zeros(same.len()),
                Some(&len) => runs.repeats(usize::from(len), same.len()),
                None => {}
            }
        }
        runs
    }

    fn push(&mut self, sym: usize, extra: u32, extra_bits: u8) {
        self.tokens.push((sym, extra, extra_bits));
        if let Some(f) = self.freqs.get_mut(sym) {
            *f = f.saturating_add(1);
        }
    }

    /// A run of `run` zero lengths.
    fn zeros(&mut self, run: usize) {
        // Symbol 17 repeats zero `3..=10` times per token (3 extra bits). In RFC 7932
        // §3.5 consecutive 17s accumulate a multi-digit repeat count, so emit a literal
        // `0` between 17s to keep each 17 independent.
        let mut left = run;
        while left >= 3 {
            let take = left.min(10);
            self.push(17, u32::try_from(take.saturating_sub(3)).unwrap_or(0), 3);
            left = left.saturating_sub(take);
            if left >= 3 {
                self.push(0, 0, 0);
                left = left.saturating_sub(1);
            }
        }
        for _ in 0..left {
            self.push(0, 0, 0);
        }
    }

    /// A run of `run` symbols of the non-zero length `sym`.
    fn repeats(&mut self, sym: usize, run: usize) {
        self.push(sym, 0, 0);
        // Symbol 16 repeats the previous non-zero length `3..=6` times per token (2 extra
        // bits); emit a literal `sym` between 16s so consecutive 16s never accumulate.
        let mut extra_reps = run.saturating_sub(1);
        while extra_reps >= 3 {
            let take = extra_reps.min(6);
            self.push(16, u32::try_from(take.saturating_sub(3)).unwrap_or(0), 2);
            extra_reps = extra_reps.saturating_sub(take);
            if extra_reps >= 3 {
                self.push(sym, 0, 0);
                extra_reps = extra_reps.saturating_sub(1);
            }
        }
        for _ in 0..extra_reps {
            self.push(sym, 0, 0);
        }
    }
}

/// Writes the code-length code and then the tokens in it.
fn write_runs(out: &mut BitWriter, runs: &Runs) {
    // Build code-length prefix code (max length 5 per RFC 7932 §3.5).
    let cl_lengths = build_code_lengths(&runs.freqs, 5);
    let code_length_code = PrefixCode {
        codes: canonical_codes(&cl_lengths),
        lengths: cl_lengths,
    };

    // HSKIP = 0 (complex prefix code, starting from index 0 of CODE_LENGTH_ORDER).
    out.write(0, 2);
    let non_zero_count = write_code_length_code(out, &code_length_code.lengths);

    // Write the RLE-encoded symbol code lengths (if only 1 code-length symbol was used, its
    // code length is 0 bits per RFC 7932 §3.5 when writing tokens? Wait: RFC 7932 §3.5 says
    // if only 1 non-zero code-length code exists, it has 0 bits in the token stream!).
    for &(tok, extra, extra_bits) in &runs.tokens {
        if non_zero_count > 1 {
            code_length_code.put(out, tok);
        }
        if extra_bits > 0 {
            out.write(extra, extra_bits);
        }
    }
}

/// Write code-length code lengths in `CODE_LENGTH_ORDER` until Kraft sum reaches 32 or all 18
/// done. Returns how many of those written are not zero.
fn write_code_length_code(out: &mut BitWriter, cl_lengths: &[u8]) -> u32 {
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
    non_zero_count
}
