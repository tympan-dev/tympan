//! The type size of a printed figure: whether the smallest text, as large as it is on the placed
//! page, is at least the size the figure asks for (G011; the theorem is T6 of the kernel RFC).
//!
//! A canvas `canvas` sub-units wide placed `width_mm` millimetres wide prints a text of `em`
//! sub-units at `em * width_mm / canvas` millimetres, and a point is `254 / 720` of a
//! millimetre. So the text is at least `min_pt` points exactly when
//! `em * width_mm * 720 >= min_pt * canvas * 254`, where the two lengths of the target are
//! fixed-point numbers of 1024 to one, as `em` and `canvas` are.
//!
//! The products do not fit `i64`, so they are taken in `i128`, where the product of any two
//! `i32` and a constant below `2^10` does.

/// Whether the text is at least `min_pt` points on the placed page. Exact for every input.
#[must_use]
pub fn print_size_holds(em: i32, width_mm: i32, min_pt: i32, canvas: i32) -> bool {
    let have = times(times(i128::from(em), i128::from(width_mm)), 720);
    let need = times(times(i128::from(min_pt), i128::from(canvas)), 254);
    have >= need
}

/// `a * b`. Both factors are far enough inside `i128` wherever it is called, so the product fits;
/// the other arm is never reached.
fn times(a: i128, b: i128) -> i128 {
    if let Some(product) = a.checked_mul(b) {
        return product;
    }
    0
}
