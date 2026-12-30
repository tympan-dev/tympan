//! The compressed meta-block: its header, its three prefix codes and its commands.

use super::BitWriter;
use super::lz77::{Command, tokenize};
use super::prefix::{PrefixCode, write_prefix_code};

/// Alphabet sizes for our single-block-type compressed meta-block (`NPOSTFIX = 0, NDIRECT = 0`).
const LITERAL_ALPHABET: usize = 256;
const CMD_ALPHABET: usize = 704;
const DIST_ALPHABET: usize = 64;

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

/// The insert-and-copy symbol of a command, with the extra bits of its two lengths.
struct Lengths {
    symbol: usize,
    insert: (u32, u8),
    copy: (u32, u8),
}

impl Lengths {
    fn of(cmd: Command) -> Self {
        let (ins_code, ins_extra, ins_bits) = length_code(cmd.insert_len, &INSERT_TABLE);
        let (copy_code, copy_extra, copy_bits) = length_code(cmd.copy_len, &COPY_TABLE);
        Self {
            symbol: insert_and_copy_symbol(ins_code, copy_code),
            insert: (ins_extra, ins_bits),
            copy: (copy_extra, copy_bits),
        }
    }
}

/// How often each symbol of the three alphabets is used.
struct Frequencies {
    literals: [u32; LITERAL_ALPHABET],
    commands: [u32; CMD_ALPHABET],
    distances: [u32; DIST_ALPHABET],
}

/// Counts one use of `sym`.
fn count(freqs: &mut [u32], sym: usize) {
    if let Some(f) = freqs.get_mut(sym) {
        *f = f.saturating_add(1);
    }
}

impl Frequencies {
    fn of(input: &[u8], commands: &[Command]) -> Self {
        let mut freqs = Self {
            literals: [0; LITERAL_ALPHABET],
            commands: [0; CMD_ALPHABET],
            distances: [0; DIST_ALPHABET],
        };
        for &cmd in commands {
            for &b in cmd.literals(input) {
                count(&mut freqs.literals, usize::from(b));
            }
            count(&mut freqs.commands, Lengths::of(cmd).symbol);
            if cmd.distance > 0 {
                let (dcode, _, _) = distance_code(cmd.distance);
                count(&mut freqs.distances, dcode);
            }
        }
        freqs
    }
}

/// The prefix codes of a block.
struct Codes {
    literals: PrefixCode,
    commands: PrefixCode,
    distances: PrefixCode,
}

impl Codes {
    /// Writes the three codes the frequencies give.
    fn write(out: &mut BitWriter, freqs: &Frequencies) -> Self {
        Self {
            literals: write_prefix_code(out, &freqs.literals, 8),
            commands: write_prefix_code(out, &freqs.commands, 10),
            distances: write_prefix_code(out, &freqs.distances, 6),
        }
    }

    /// Writes one command: its symbol, extra bits, literals and distance.
    fn command(&self, out: &mut BitWriter, input: &[u8], cmd: Command) {
        let lengths = Lengths::of(cmd);
        self.commands.put(out, lengths.symbol);
        out.write(lengths.insert.0, lengths.insert.1);
        out.write(lengths.copy.0, lengths.copy.1);

        for &b in cmd.literals(input) {
            self.literals.put(out, usize::from(b));
        }
        if cmd.distance > 0 {
            let (dcode, dextra, dbits) = distance_code(cmd.distance);
            self.distances.put(out, dcode);
            out.write(dextra, dbits);
        }
    }
}

/// The header of the one, last meta-block of `len` bytes, up to its prefix codes.
fn write_header(out: &mut BitWriter, len: usize) {
    // WBITS = 16 -> single bit `0`.
    out.write(0, 1);
    // ISLAST = 1, ISLASTEMPTY = 0.
    out.write(1, 1);
    out.write(0, 1);
    let mlen_minus_1 = u32::try_from(len.saturating_sub(1)).unwrap_or(0);
    if len <= 65_536 {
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
}

/// Encodes `input` as one compressed Brotli meta-block (`WBITS = 16`).
pub(super) fn encode_compressed(input: &[u8]) -> Vec<u8> {
    let commands = tokenize(input);
    let freqs = Frequencies::of(input, &commands);

    let mut out = BitWriter::new(input.len());
    write_header(&mut out, input.len());
    let codes = Codes::write(&mut out, &freqs);
    for &cmd in &commands {
        codes.command(&mut out, input, cmd);
    }
    out.finish()
}
