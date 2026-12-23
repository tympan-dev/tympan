//! SHA-256 (FIPS 180-4), for font digests and the kit digest ([source and kit RFC, "A kit"]).
//!
//! Written here and tested against the standard's vectors so that the kit needs no hashing
//! dependency. All additions are modulo 2^32, as the standard specifies.
//!
//! [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit

const INITIAL: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

#[rustfmt::skip]
const ROUND: [u32; 64] = [
    0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1, 0x923f_82a4,
    0xab1c_5ed5, 0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3, 0x72be_5d74, 0x80de_b1fe,
    0x9bdc_06a7, 0xc19b_f174, 0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc, 0x2de9_2c6f,
    0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da, 0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7,
    0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967, 0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc,
    0x5338_0d13, 0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85, 0xa2bf_e8a1, 0xa81a_664b,
    0xc24b_8b70, 0xc76c_51a3, 0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070, 0x19a4_c116,
    0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
    0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208, 0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7,
    0xc671_78f2,
];

/// A running SHA-256 over the bytes given to [`Sha256::update`]. It allocates only for the
/// digest it writes: whole blocks are read where they lie ([#211]).
///
/// [#211]: https://github.com/tympan-dev/tympan/issues/211
pub(crate) struct Sha256 {
    state: [u32; 8],
    /// Bytes not yet making a whole block: the first `held` of these.
    pending: [u8; 64],
    held: usize,
    /// Bytes taken so far, modulo 2^64 as the standard's length field is.
    length: u64,
}

impl Sha256 {
    pub(crate) fn new() -> Sha256 {
        Sha256 {
            state: INITIAL,
            pending: [0; 64],
            held: 0,
            length: 0,
        }
    }

    pub(crate) fn update(&mut self, bytes: &[u8]) {
        let count = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        self.length = self.length.wrapping_add(count);
        let mut rest = bytes;
        if self.held > 0 {
            let room = self.pending.iter_mut().skip(self.held);
            let mut taken = 0_usize;
            for (slot, &byte) in room.zip(rest) {
                *slot = byte;
                taken = taken.saturating_add(1);
            }
            self.held = self.held.saturating_add(taken);
            rest = rest.get(taken..).unwrap_or_default();
            if self.held < 64 {
                return;
            }
            compress(&mut self.state, &self.pending);
        }
        let (blocks, tail) = rest.as_chunks::<64>();
        for block in blocks {
            compress(&mut self.state, block);
        }
        for (slot, &byte) in self.pending.iter_mut().zip(tail) {
            *slot = byte;
        }
        self.held = tail.len();
    }

    /// The digest as 64 lowercase hexadecimal digits.
    pub(crate) fn finish(mut self) -> String {
        let bits = self.length.wrapping_mul(8);
        // What is left, a one bit, zeros and the length: one block, or two when the length
        // does not fit behind what is left.
        let mut tail = [0_u8; 128];
        let (blocks, end) = if self.held < 56 { (1, 64) } else { (2, 128) };
        let left = self.pending.iter().take(self.held).copied();
        for (slot, byte) in tail.iter_mut().zip(left.chain([0x80])) {
            *slot = byte;
        }
        let length = tail.iter_mut().take(end).rev().zip(bits.to_le_bytes());
        for (slot, byte) in length {
            *slot = byte;
        }
        for block in tail.as_chunks::<64>().0.iter().take(blocks) {
            compress(&mut self.state, block);
        }
        let mut hex = String::with_capacity(64);
        for word in self.state {
            hex.push_str(&format!("{word:08x}"));
        }
        hex
    }
}

/// The digest of one byte string as 64 lowercase hexadecimal digits.
pub(crate) fn hex_digest(bytes: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(bytes);
    hash.finish()
}

fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut schedule = [0_u32; 64];
    for (slot, &bytes) in schedule.iter_mut().zip(block.as_chunks::<4>().0) {
        *slot = u32::from_be_bytes(bytes);
    }
    for i in 16..64 {
        let (done, rest) = schedule.split_at_mut(i);
        // The sixteen words before this one: the first is 16 back, the last 1 back.
        let (Some(&[w16, w15, _, _, _, _, _, _, _, w7, _, _, _, _, w2, _]), Some(slot)) =
            (done.last_chunk::<16>(), rest.first_mut())
        else {
            continue;
        };
        let s0 = w15.rotate_right(7) ^ w15.rotate_right(18) ^ (w15 >> 3);
        let s1 = w2.rotate_right(17) ^ w2.rotate_right(19) ^ (w2 >> 10);
        *slot = w16.wrapping_add(s0).wrapping_add(w7).wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for (&k, &w) in ROUND.iter().zip(&schedule) {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let choose = (e & f) ^ (!e & g);
        let t1 = h
            .wrapping_add(s1)
            .wrapping_add(choose)
            .wrapping_add(k)
            .wrapping_add(w);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let majority = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(majority);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    let after = [a, b, c, d, e, f, g, h];
    for (slot, add) in state.iter_mut().zip(after) {
        *slot = slot.wrapping_add(add);
    }
}

#[cfg(test)]
mod tests {
    use super::{Sha256, hex_digest};

    #[test]
    fn fips_vectors() {
        assert_eq!(
            hex_digest(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex_digest(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex_digest(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    /// Lengths on both sides of where the padding takes one block more, and of a block; the
    /// digests are those of another implementation.
    #[test]
    fn around_the_edges_of_a_block() {
        for (length, digest) in [
            (
                55,
                "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318",
            ),
            (
                56,
                "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a",
            ),
            (
                63,
                "7d3e74a05d7db15bce4ad9ec0658ea98e3f06eeecf16b4c6fff2da457ddc2f34",
            ),
            (
                64,
                "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb",
            ),
            (
                65,
                "635361c48bb9eab14198e76ea8ab7f1a41685d6ad62aa9146d301d4f17eb0ae0",
            ),
            (
                119,
                "31eba51c313a5c08226adf18d4a359cfdfd8d2e816b13f4af952f7ea6584dcfb",
            ),
            (
                120,
                "2f3d335432c70b580af0e8e1b3674a7c020d683aa5f73aaaedfdc55af904c21c",
            ),
            (
                128,
                "6836cf13bac400e9105071cd6af47084dfacad4e5e302c94bfed24e013afb73e",
            ),
        ] {
            assert_eq!(hex_digest(&vec![b'a'; length]), digest, "{length} bytes");
        }
    }

    /// Two updates cut anywhere, and three around a block's edge, give the digest of one.
    #[test]
    fn pieces_that_meet_anywhere() {
        let bytes: Vec<u8> = (0..=255).cycle().take(200).collect();
        let whole = hex_digest(&bytes);
        for first in 0..=bytes.len() {
            for second in [0, 1, 55, 63, 64, 65] {
                let (a, rest) = bytes.split_at(first);
                let (b, c) = rest.split_at(second.min(rest.len()));
                let mut hash = Sha256::new();
                hash.update(a);
                hash.update(b);
                hash.update(c);
                assert_eq!(hash.finish(), whole, "cut at {first} and {second} on");
            }
        }
    }

    #[test]
    fn a_million_a_in_uneven_pieces() {
        let mut hash = Sha256::new();
        let piece = [b'a'; 1000];
        let mut left = 1_000_000usize;
        let mut take = 1usize;
        while left > 0 {
            let n = take.min(left);
            hash.update(&piece[..n]);
            left -= n;
            take = take % 911 + 61;
        }
        assert_eq!(
            hash.finish(),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }
}
