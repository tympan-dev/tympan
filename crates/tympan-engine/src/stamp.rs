//! The digest an embedded image carries, so that staleness is decided by content
//! ([export RFC, "Staleness"]).
//!
//! An SVG holds it in a `<metadata>` element, a PNG in a `tEXt` chunk. A file without one was
//! not written for embedding, and is never overwritten.
//!
//! [export RFC, "Staleness"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#staleness

use crate::pipeline::VERSION;

/// What precedes the digest.
const OPEN: &str = "\n<metadata>tympan-digest: ";
/// What the digest's element follows: the writer escapes the description, so this is its end.
const AFTER: &str = "</desc>\n";

/// The start of every PNG, up to the end of its first chunk, the header.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const PNG_HEAD: usize = 33;
/// The keyword of the chunk and the zero that ends it.
const KEYWORD: &[u8] = b"tympan-digest\0";

/// The digest of what an image is drawn from: Tympan's version, the kind of image with its size,
/// the theme, the kit's digest and the figure's source, each with its length. It detects change
/// and is not a defence.
#[must_use]
pub fn digest(source: &[u8], kit_digest: &str, theme: &str, kind: &str) -> String {
    let parts = [
        VERSION.as_bytes(),
        kind.as_bytes(),
        theme.as_bytes(),
        kit_digest.as_bytes(),
        source,
    ];
    let hash = parts.iter().fold(
        0x6c62_272e_07bb_0142_62b8_2175_6295_c58d_u128,
        |hash, part| {
            let length = u64::try_from(part.len()).unwrap_or(u64::MAX).to_le_bytes();
            length.iter().chain(part.iter()).fold(hash, |hash, &byte| {
                (hash ^ u128::from(byte)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b)
            })
        },
    );
    format!("fnv1a128:{hash:032x}")
}

/// The image with its digest, or `None` for bytes that are neither an SVG nor a PNG of these
/// writers.
#[must_use]
pub fn stamp(image: &[u8], digest: &str) -> Option<Vec<u8>> {
    if image.starts_with(PNG_SIGNATURE) {
        stamp_png(image, digest)
    } else {
        stamp_svg(image, digest)
    }
}

fn stamp_svg(svg: &[u8], digest: &str) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(svg).ok()?;
    let at = text.find(AFTER)?.saturating_add(AFTER.len());
    let (head, tail) = (text.get(..at)?, text.get(at..)?);
    let head = head.strip_suffix('\n')?;
    Some(format!("{head}{OPEN}{digest}</metadata>\n{tail}").into_bytes())
}

/// A `tEXt` chunk after the header.
fn stamp_png(png: &[u8], digest: &str) -> Option<Vec<u8>> {
    let (head, tail) = (png.get(..PNG_HEAD)?, png.get(PNG_HEAD..)?);
    let data: Vec<u8> = KEYWORD.iter().chain(digest.as_bytes()).copied().collect();
    let length = u32::try_from(data.len()).ok()?.to_be_bytes();
    let typed: Vec<u8> = b"tEXt".iter().chain(&data).copied().collect();
    let check = crc(&typed).to_be_bytes();
    Some([head, &length, &typed, &check, tail].concat())
}

/// The CRC of a PNG chunk (ISO 3309).
fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |crc, _| {
            let mask = (crc & 1).wrapping_neg();
            crc.wrapping_shr(1) ^ (0xedb8_8320 & mask)
        })
    })
}

/// The digest in the chunk that follows a PNG's header.
fn read_png(png: &[u8]) -> Option<&str> {
    let chunk = png.get(PNG_HEAD..)?;
    let length = u32::from_be_bytes(chunk.get(..4)?.try_into().ok()?);
    let data = chunk.get(8..)?.get(..usize::try_from(length).ok()?)?;
    let digest = data
        .strip_prefix(KEYWORD)
        .filter(|_| chunk.get(4..8) == Some(b"tEXt".as_slice()))?;
    std::str::from_utf8(digest).ok()
}

/// The digest an image carries; `None` when Tympan did not write it for embedding. Line endings
/// may have been changed by a checkout.
#[must_use]
pub fn read(image: &[u8]) -> Option<&str> {
    if image.starts_with(PNG_SIGNATURE) {
        return read_png(image);
    }
    let text = std::str::from_utf8(image).ok()?;
    let rest = text.strip_prefix("<svg ")?;
    let (_, rest) = rest.split_once(OPEN.trim_start_matches('\n'))?;
    rest.split_once("</metadata>").map(|(digest, _)| digest)
}

/// Whether two images are the same; in text, but for CR before LF.
#[must_use]
pub fn same_image(a: &[u8], b: &[u8]) -> bool {
    let bare = |bytes: &[u8]| -> Vec<u8> {
        let mut out = Vec::with_capacity(bytes.len());
        let mut rest = bytes.iter().peekable();
        while let Some(&byte) = rest.next() {
            if !(byte == b'\r' && rest.peek() == Some(&&b'\n')) {
                out.push(byte);
            }
        }
        out
    };
    a == b || (!a.starts_with(PNG_SIGNATURE) && bare(a) == bare(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stamped_image_gives_its_digest_back() {
        let svg = b"<svg x>\n<title>t</title>\n<desc>d</desc>\n<rect/>\n</svg>\n";
        let digest = digest(b"source", "sha256:0", "light", "svg");
        let stamped = stamp(svg, &digest).unwrap();
        assert_eq!(read(&stamped), Some(digest.as_str()));
        assert_eq!(read(svg), None);
        let crlf = String::from_utf8(stamped.clone())
            .unwrap()
            .replace('\n', "\r\n");
        assert_eq!(read(crlf.as_bytes()), Some(digest.as_str()));
        assert!(same_image(crlf.as_bytes(), &stamped));
        assert!(!same_image(svg, &stamped));
    }

    #[test]
    fn a_png_holds_its_digest_in_a_chunk_after_the_header() {
        // The check value of CRC-32 for "123456789".
        assert_eq!(crc(b"123456789"), 0xcbf4_3926);
        let mut png = PNG_SIGNATURE.to_vec();
        png.resize(PNG_HEAD, 0);
        png.extend(b"rest\r\n");
        assert_eq!(read(&png), None);
        let stamped = stamp(&png, "d").unwrap();
        assert_eq!(read(&stamped), Some("d"));
        assert!(stamped.ends_with(b"rest\r\n"));
        let mut bare = stamped.clone();
        bare.retain(|&b| b != b'\r');
        assert!(!same_image(&stamped, &bare));
    }

    #[test]
    fn every_part_changes_the_digest() {
        let base = digest(b"a", "k", "light", "svg");
        for other in [
            digest(b"b", "k", "light", "svg"),
            digest(b"a", "j", "light", "svg"),
            digest(b"a", "k", "dark", "svg"),
            digest(b"a", "k", "light", "png 830 1"),
            digest(b"", "ka", "light", "svg"),
        ] {
            assert_ne!(base, other);
        }
    }
}
