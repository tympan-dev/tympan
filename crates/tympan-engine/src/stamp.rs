//! The digest an embedded image carries, so that staleness is decided by content
//! ([export RFC, "Staleness"]).
//!
//! An SVG holds it in a `<metadata>` element. A file without one was not written for embedding,
//! and is never overwritten.
//!
//! [export RFC, "Staleness"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#staleness

use crate::pipeline::VERSION;

/// What precedes the digest.
const OPEN: &str = "\n<metadata>tympan-digest: ";
/// What the digest's element follows: the writer escapes the description, so this is its end.
const AFTER: &str = "</desc>\n";

/// The digest of what an image is drawn from: Tympan's version, the theme, the kit's digest and
/// the figure's source, each with its length. It detects change and is not a defence.
#[must_use]
pub fn digest(source: &[u8], kit_digest: &str, theme: &str) -> String {
    let parts = [
        VERSION.as_bytes(),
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

/// The SVG with its digest, or `None` for bytes that are not an SVG of this writer.
#[must_use]
pub fn stamp(svg: &[u8], digest: &str) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(svg).ok()?;
    let at = text.find(AFTER)?.saturating_add(AFTER.len());
    let (head, tail) = (text.get(..at)?, text.get(at..)?);
    let head = head.strip_suffix('\n')?;
    Some(format!("{head}{OPEN}{digest}</metadata>\n{tail}").into_bytes())
}

/// The digest an image carries; `None` when Tympan did not write it for embedding. Line endings
/// may have been changed by a checkout.
#[must_use]
pub fn read(image: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(image).ok()?;
    let rest = text.strip_prefix("<svg ")?;
    let (_, rest) = rest.split_once(OPEN.trim_start_matches('\n'))?;
    rest.split_once("</metadata>").map(|(digest, _)| digest)
}

/// Whether two images are the same but for CR before LF.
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
    a == b || bare(a) == bare(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stamped_image_gives_its_digest_back() {
        let svg = b"<svg x>\n<title>t</title>\n<desc>d</desc>\n<rect/>\n</svg>\n";
        let digest = digest(b"source", "sha256:0", "light");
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
    fn every_part_changes_the_digest() {
        let base = digest(b"a", "k", "light");
        for other in [
            digest(b"b", "k", "light"),
            digest(b"a", "j", "light"),
            digest(b"a", "k", "dark"),
            digest(b"", "ka", "light"),
        ] {
            assert_ne!(base, other);
        }
    }
}
