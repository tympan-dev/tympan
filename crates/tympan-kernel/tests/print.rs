//! The declared type size (theorem T6), at the edge of what passes and at the ends of `i32`.

use tympan_kernel::print_size_holds;

#[test]
fn equality_passes_and_a_sub_unit_less_does_not() {
    // 254 * 720 on both sides: em 254 on a canvas 720 wide, at one unit of each length.
    assert!(print_size_holds(254, 1, 1, 720));
    assert!(!print_size_holds(253, 1, 1, 720));
    assert!(!print_size_holds(254, 1, 1, 721));
}

#[test]
fn the_ends_of_i32_neither_wrap_nor_saturate() {
    let most = i32::MAX;
    // most * most * 720 against most * most * 254.
    assert!(print_size_holds(most, most, most, most));
    assert!(!print_size_holds(1, 1, most, most));
    assert!(print_size_holds(most, most, 1, 1));
}
