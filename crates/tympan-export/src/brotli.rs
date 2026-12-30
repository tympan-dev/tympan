//! Deterministic pure-Rust Brotli encoder (RFC 7932) for WOFF2 font streams.
//!
//! Encodes a byte slice into a valid RFC 7932 Brotli stream using LZ77 matching and canonical
//! prefix codes, falling back to uncompressed meta-blocks whenever compression does not save
//! bytes. No floating point, randomness, or `HashMap` is used, so identical inputs always
//! produce identical bytes.

mod block;
mod huffman;
mod lz77;
mod prefix;

use block::encode_compressed;

/// Maximum uncompressed length of one meta-block when using 4-nibble `MLEN` (`65536` bytes).
const UNCOMPRESSED_CHUNK: usize = 65_536;

/// Maximum uncompressed length of one compressed meta-block (`16 MiB`).
const MAX_COMPRESSED_BLOCK: usize = 1 << 24;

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
