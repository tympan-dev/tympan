//! Saturating and exact integer arithmetic, with 256-bit products where 128 are not enough.

pub(super) fn add_i128(a: i128, b: i128) -> i128 {
    a.saturating_add(b)
}

pub(super) fn sub_i128(a: i128, b: i128) -> i128 {
    a.saturating_sub(b)
}

pub(super) fn neg_i128(a: i128) -> i128 {
    a.saturating_neg()
}

pub(super) fn mul_i128(a: i128, b: i128) -> i128 {
    a.saturating_mul(b)
}

pub(super) fn clamp_i128_to_i64(v: i128) -> i64 {
    let clamped = v.clamp(i128::from(i64::MIN), i128::from(i64::MAX));
    i64::try_from(clamped).unwrap_or(0)
}

/// Ceiling division `ceil(a / b)` for positive `b`.
pub(super) fn ceil_div_i64(a: i64, b: i64) -> i64 {
    let q = a.checked_div_euclid(b).unwrap_or(0);
    let r = a.rem_euclid(b);
    if r > 0 { q.saturating_add(1) } else { q }
}

/// Exact round-half-up division `floor((a + d/2) / d)` for positive `d`.
/// Notice that for any integer `g`, `round_div(x + g * d, d) == round_div(x, d) + g`, so
/// rounding all variables simultaneously preserves every integer difference constraint!
pub(super) fn round_div_i128(a: i128, d: i128) -> i128 {
    if d <= 0 {
        return 0;
    }
    let half = d >> 1;
    let shifted = a.saturating_add(half);
    shifted.checked_div_euclid(d).unwrap_or(0)
}

/// Computes `round((a * b) / d)` for positive `d`, using an exact 256-bit intermediate product
/// whenever `a * b` would overflow `i128`.
pub(super) fn mul_div_i128(a: i128, b: i128, d: i128) -> i128 {
    if a == 0 || b == 0 || d <= 0 {
        return 0;
    }
    if let Some(prod) = a.checked_mul(b) {
        let half = d >> 1;
        if prod >= 0 {
            return prod
                .checked_add(half)
                .map_or_else(|| mul_div_wide(a, b, d), |n| n.checked_div(d).unwrap_or(0));
        }
        return prod
            .checked_sub(half)
            .map_or_else(|| mul_div_wide(a, b, d), |n| n.checked_div(d).unwrap_or(0));
    }
    mul_div_wide(a, b, d)
}

fn mul_div_wide(a: i128, b: i128, d: i128) -> i128 {
    let negative = (a < 0) != (b < 0);
    let ua = a.unsigned_abs();
    let ub = b.unsigned_abs();
    let ud = d.unsigned_abs();
    let (mut hi, mut lo) = mul_u128_wide(ua, ub);

    // Round to nearest by adding `ud / 2`.
    let (lo2, carry) = lo.overflowing_add(ud >> 1);
    lo = lo2;
    if carry {
        hi = hi.saturating_add(1);
    }

    let q = div_u256_by_u128(hi, lo, ud);
    let clamped = q.min(i128::MAX.unsigned_abs());
    let val = i128::try_from(clamped).unwrap_or(i128::MAX);
    if negative { neg_i128(val) } else { val }
}

/// Exact 128x128 -> 256-bit unsigned multiplication `(hi, lo)`.
fn mul_u128_wide(a: u128, b: u128) -> (u128, u128) {
    let mask = u128::from(u64::MAX);
    let a_lo = a & mask;
    let a_hi = a >> 64;
    let b_lo = b & mask;
    let b_hi = b >> 64;

    let p0 = a_lo.saturating_mul(b_lo);
    let p1 = a_lo.saturating_mul(b_hi);
    let p2 = a_hi.saturating_mul(b_lo);
    let p3 = a_hi.saturating_mul(b_hi);

    let (mid, carry_mid) = p1.overflowing_add(p2);
    let mid_lo = mid << 64;
    let mid_hi = (mid >> 64).saturating_add(if carry_mid { 1u128 << 64 } else { 0 });

    let (lo, carry_lo) = p0.overflowing_add(mid_lo);
    let hi = p3
        .saturating_add(mid_hi)
        .saturating_add(u128::from(carry_lo));
    (hi, lo)
}

/// Exact unsigned division of 256-bit `(hi, lo)` by positive `d`, saturated to `u128::MAX`.
fn div_u256_by_u128(hi: u128, lo: u128, d: u128) -> u128 {
    if d == 0 {
        return 0;
    }
    if hi >= d {
        return u128::MAX;
    }
    if hi == 0 {
        return lo.checked_div(d).unwrap_or(0);
    }
    // Binary long division over the 128 bits of `lo` starting with remainder `rem = hi < d`.
    let mut rem = hi;
    let mut q = 0u128;
    for bit in (0..128u32).rev() {
        let next_bit = (lo >> bit) & 1;
        let overflow = (rem >> 127) != 0;
        rem = (rem << 1) | next_bit;
        if overflow || rem >= d {
            rem = rem.wrapping_sub(d);
            q |= 1u128 << bit;
        }
    }
    q
}

/// Compares two non-negative rational ratios `n1 / d1` and `n2 / d2` (`d1 > 0, d2 > 0`) exactly
/// using 256-bit cross-multiplication.
pub(super) fn cmp_ratio_nonneg(n1: i128, d1: i128, n2: i128, d2: i128) -> std::cmp::Ordering {
    let lhs = mul_u128_wide(n1.unsigned_abs(), d2.unsigned_abs());
    let rhs = mul_u128_wide(n2.unsigned_abs(), d1.unsigned_abs());
    lhs.cmp(&rhs)
}
