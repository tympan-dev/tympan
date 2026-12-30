//! Exact integer arithmetic between font units and sub-units, rounding outward.

use tympan_model::geom::Rect;
use tympan_model::text::TextError;

use crate::outline::Bounds;

/// A box in font units as a rectangle at `size`, rounded outward once. Font units have y upwards
/// and the rectangle y downwards, so the sides swap.
pub(crate) fn ink_box(ink: Bounds, size: i128, per_em: i128) -> Result<Rect, TextError> {
    Rect::new(
        to_i32(div_floor(scaled(ink.x_min, size), per_em))?,
        to_i32(div_floor(scaled(ink.y_max, size).saturating_neg(), per_em))?,
        to_i32(div_ceil(scaled(ink.x_max, size), per_em))?,
        to_i32(div_ceil(scaled(ink.y_min, size).saturating_neg(), per_em))?,
    )
    .ok_or(TextError::TooLarge)
}

/// A length in font units times a size, before the division by units per em.
pub(crate) fn scaled(units: i64, size: i128) -> i128 {
    i128::from(units).saturating_mul(size)
}

/// `n / d` rounded towards negative infinity, for `d > 0`.
pub(crate) fn div_floor(n: i128, d: i128) -> i128 {
    // Callers pass a size or an em, both at least 1, so the division is always defined.
    n.checked_div_euclid(d).unwrap_or(i128::MAX)
}

/// `n / d` rounded towards positive infinity, for `d > 0`.
pub(crate) fn div_ceil(n: i128, d: i128) -> i128 {
    div_floor(n.saturating_neg(), d).saturating_neg()
}

/// `n / d` rounded to the nearest integer, ties upwards, for `d > 0`.
pub(crate) fn round_div(n: i128, d: i128) -> i128 {
    div_floor(n.saturating_mul(2).saturating_add(d), d.saturating_mul(2))
}

pub(crate) fn to_i32(value: i128) -> Result<i32, TextError> {
    i32::try_from(value).map_err(|_overflow| TextError::TooLarge)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn division_rounds_the_stated_way() {
        assert_eq!((div_floor(-7, 2), div_ceil(-7, 2)), (-4, -3));
        assert_eq!((div_floor(7, 2), div_ceil(7, 2)), (3, 4));
        assert_eq!((div_floor(-8, 2), div_ceil(-8, 2)), (-4, -4));
        assert_eq!(
            (round_div(5, 2), round_div(-5, 2), round_div(-7, 3)),
            (3, -2, -2)
        );
    }
}
