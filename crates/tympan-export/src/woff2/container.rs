//! The containers: the SFNT checksum and the WOFF2 packing.

use crate::brotli;

/// Big-endian 32-bit word sum used by OpenType table checksums.
fn table_checksum(data: &[u8]) -> u32 {
    let mut sum = 0_u32;
    let (chunks, rem) = data.as_chunks::<4>();
    for &chunk in chunks {
        sum = sum.wrapping_add(u32::from_be_bytes(chunk));
    }
    if !rem.is_empty() {
        let word = u32::from_be_bytes([
            rem.first().copied().unwrap_or(0),
            rem.get(1).copied().unwrap_or(0),
            rem.get(2).copied().unwrap_or(0),
            0,
        ]);
        sum = sum.wrapping_add(word);
    }
    sum
}

fn pad4(len: usize) -> usize {
    len.saturating_add(3) & !3
}

/// Computes the checksum over the reconstructed SFNT (offset table + records + padded tables).
pub(super) fn compute_sfnt_checksum(tables: &[([u8; 4], Vec<u8>)]) -> u32 {
    let num_tables = u16::try_from(tables.len()).unwrap_or(0);
    let entry_selector = u16::try_from(
        15_u32.saturating_sub(
            u32::from(num_tables.max(1))
                .leading_zeros()
                .saturating_sub(16),
        ),
    )
    .unwrap_or(0);
    let search_range = 16_u16.saturating_mul(1_u16.wrapping_shl(u32::from(entry_selector)));
    let range_shift = num_tables.saturating_mul(16).saturating_sub(search_range);

    let mut header =
        Vec::with_capacity(12_usize.saturating_add(usize::from(num_tables).saturating_mul(16)));
    header.extend_from_slice(&0x0001_0000_u32.to_be_bytes());
    header.extend_from_slice(&num_tables.to_be_bytes());
    header.extend_from_slice(&search_range.to_be_bytes());
    header.extend_from_slice(&entry_selector.to_be_bytes());
    header.extend_from_slice(&range_shift.to_be_bytes());

    let mut offset = header.capacity();
    let mut sum = 0_u32;
    for (tag, data) in tables {
        let check = table_checksum(data);
        header.extend_from_slice(tag);
        header.extend_from_slice(&check.to_be_bytes());
        header.extend_from_slice(&u32::try_from(offset).unwrap_or(0).to_be_bytes());
        header.extend_from_slice(&u32::try_from(data.len()).unwrap_or(0).to_be_bytes());
        sum = sum.wrapping_add(check);
        offset = offset.saturating_add(pad4(data.len()));
    }
    sum.wrapping_add(table_checksum(&header))
}

/// WOFF2 known table tag index (W3C WOFF2 §5 Table 1).
fn woff2_known_tag(tag: &[u8; 4]) -> Option<u8> {
    match tag {
        b"cmap" => Some(0),
        b"head" => Some(1),
        b"hhea" => Some(2),
        b"hmtx" => Some(3),
        b"maxp" => Some(4),
        b"name" => Some(5),
        b"OS/2" => Some(6),
        b"post" => Some(7),
        b"glyf" => Some(10),
        b"loca" => Some(11),
        b"GSUB" => Some(28),
        _ => None,
    }
}

/// Encodes `value` as WOFF2 `UIntBase128` (W3C WOFF2 §4).
fn write_uint_base128(mut value: u32, out: &mut Vec<u8>) {
    if value == 0 {
        out.push(0);
        return;
    }
    let mut bytes = [0_u8; 5];
    let mut len = 0_usize;
    while value > 0 && len < 5 {
        if let Some(slot) = bytes.get_mut(len) {
            *slot = u8::try_from(value & 0x7f).unwrap_or(0);
        }
        value >>= 7;
        len = len.saturating_add(1);
    }
    let mut i = len;
    while i > 0 {
        i = i.saturating_sub(1);
        let b = bytes.get(i).copied().unwrap_or(0);
        if i > 0 {
            out.push(b | 0x80);
        } else {
            out.push(b);
        }
    }
}

/// Packages sorted SFNT tables into a WOFF2 (`wOF2`) file with null transforms and Brotli
/// compression.
pub(super) fn pack_woff2(tables: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let num_tables = u16::try_from(tables.len()).unwrap_or(0);
    let mut total_sfnt_size = 12_usize.saturating_add(usize::from(num_tables).saturating_mul(16));
    let mut stream_len = 0_usize;
    for (_, data) in tables {
        total_sfnt_size = total_sfnt_size.saturating_add(pad4(data.len()));
        stream_len = stream_len.saturating_add(data.len());
    }

    // WOFF2 Table Directory (null transform for every table: transformVersion = 3 for `glyf`
    // and `loca`, 0 for all others; no `transformLength` field when untransformed).
    let mut directory = Vec::with_capacity(tables.len().saturating_mul(8));
    let mut concatenated = Vec::with_capacity(stream_len);
    for (tag, data) in tables {
        let is_glyf_loca = tag == b"glyf" || tag == b"loca";
        let transform_bits: u8 = if is_glyf_loca { 3 << 6 } else { 0 };
        match woff2_known_tag(tag) {
            Some(index) => directory.push(transform_bits | index),
            None => {
                directory.push(transform_bits | 63);
                directory.extend_from_slice(tag);
            }
        }
        write_uint_base128(u32::try_from(data.len()).unwrap_or(0), &mut directory);
        concatenated.extend_from_slice(data);
    }

    let compressed = brotli::compress(&concatenated);
    let unpadded_len = 48_usize
        .saturating_add(directory.len())
        .saturating_add(compressed.len());
    let total_length = pad4(unpadded_len);

    let mut out = Vec::with_capacity(total_length);
    out.extend_from_slice(b"wOF2"); // signature
    out.extend_from_slice(&0x0001_0000_u32.to_be_bytes()); // flavor (TrueType)
    out.extend_from_slice(&u32::try_from(total_length).unwrap_or(0).to_be_bytes()); // length
    out.extend_from_slice(&num_tables.to_be_bytes());
    out.extend_from_slice(&0_u16.to_be_bytes()); // reserved
    out.extend_from_slice(&u32::try_from(total_sfnt_size).unwrap_or(0).to_be_bytes());
    out.extend_from_slice(&u32::try_from(compressed.len()).unwrap_or(0).to_be_bytes());
    out.extend_from_slice(&1_u16.to_be_bytes()); // majorVersion
    out.extend_from_slice(&0_u16.to_be_bytes()); // minorVersion
    // metaOffset, metaLength, metaOrigLength, privOffset, privLength = 0.
    for _ in 0..5 {
        out.extend_from_slice(&0_u32.to_be_bytes());
    }
    out.extend_from_slice(&directory);
    out.extend_from_slice(&compressed);
    while out.len() < total_length {
        out.push(0);
    }
    out
}
