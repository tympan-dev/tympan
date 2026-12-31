//! How many device pixels stand for one pixel of a page.

use std::fmt;
use std::num::NonZeroU32;

use serde::{Serialize, Serializer};

/// A device scale of at least 1, in quarters: 1, 1.25, 1.5, 1.75, 2 and so on. These are the
/// steps screens are set to, and each is exact.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Scale(NonZeroU32);

/// The quarters in one.
const QUARTERS: u32 = 4;

impl Scale {
    /// One device pixel to a pixel.
    pub const ONE: Scale = Scale(NonZeroU32::MIN.saturating_add(3));
    /// Two device pixels to a pixel.
    pub const TWO: Scale = Scale(NonZeroU32::MIN.saturating_add(7));

    /// Reads `2`, `1.5` or `1.25`; `None` for a number below 1 or between the quarters.
    #[must_use]
    pub fn parse(text: &str) -> Option<Scale> {
        let (whole, part) = text.split_once('.').unwrap_or((text, "0"));
        let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
        if !digits(whole) || !digits(part) {
            return None;
        }
        let quarters = match part.trim_end_matches('0') {
            "" => 0,
            "25" => 1,
            "5" => 2,
            "75" => 3,
            _ => return None,
        };
        let all = whole
            .parse::<u32>()
            .ok()?
            .checked_mul(QUARTERS)?
            .checked_add(quarters)?;
        NonZeroU32::new(all).filter(|_| all >= QUARTERS).map(Scale)
    }

    /// The device pixels that stand for `width` pixels, to the nearest, ties up.
    #[must_use]
    pub fn pixels(self, width: u32) -> u64 {
        u64::from(width)
            .saturating_mul(u64::from(self.0.get()))
            .saturating_add(u64::from(QUARTERS >> 1))
            >> 2
    }

    /// The widest width whose pixels are at most `pixels`.
    #[must_use]
    pub fn width_within(self, pixels: u64) -> u32 {
        let width = pixels
            .saturating_mul(u64::from(QUARTERS))
            .checked_div(u64::from(self.0.get()))
            .unwrap_or(0);
        u32::try_from(width).unwrap_or(u32::MAX)
    }
}

impl fmt::Display for Scale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let quarters = self.0.get();
        let part = match quarters % QUARTERS {
            1 => ".25",
            2 => ".5",
            3 => ".75",
            _ => "",
        };
        write!(f, "{}{part}", quarters / QUARTERS)
    }
}

impl Serialize for Scale {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let quarters = self.0.get();
        if quarters.is_multiple_of(QUARTERS) {
            serializer.serialize_u32(quarters / QUARTERS)
        } else {
            serializer.serialize_f64(f64::from(quarters) / f64::from(QUARTERS))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Scale;

    #[test]
    fn a_scale_is_read_in_quarters_and_written_as_it_was() {
        for text in ["1", "1.25", "1.5", "1.75", "2", "3"] {
            let scale = Scale::parse(text).expect(text);
            assert_eq!(scale.to_string(), text);
        }
        assert_eq!(Scale::parse("1.50"), Scale::parse("1.5"));
        assert_eq!(Scale::parse("1"), Some(Scale::ONE));
        assert_eq!(Scale::parse("2.0"), Some(Scale::TWO));
        for text in ["0", "0.5", "1.1", "1.333", "-1", "+1", "", ".5", "1.", "x"] {
            assert_eq!(Scale::parse(text), None, "{text}");
        }
    }

    #[test]
    fn its_pixels_are_the_nearest_whole_number() {
        let half_more = Scale::parse("1.5").expect("a scale");
        assert_eq!(half_more.pixels(830), 1245);
        assert_eq!(half_more.pixels(825), 1238);
        assert_eq!(half_more.width_within(1245), 830);
        assert_eq!(Scale::ONE.pixels(7), 7);
        assert_eq!(Scale::TWO.pixels(7), 14);
    }
}
