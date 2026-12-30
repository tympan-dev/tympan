//! What a chart looks like where its figure says nothing: sizes, hues, widths and dashes.

use tympan_model::drawing::Dash;

use crate::place::geometry::U;

/// The chart box of a figure that states no size: with the kit's margins, 830 wide.
pub(super) const SIZE: (i32, i32) = (774 * U, 360 * U);

/// Kit colour roles in the order series take them.
pub(super) const HUES: [&str; 8] = [
    "blue", "red", "cyan", "orange", "jade", "iris", "pink", "green",
];

/// The least radius of an end dot; series whose ends are closer than two of these have none.
pub(super) const LEAST_DOT: i32 = 2560;

/// A line, and a line of a series with many points.
pub(super) const LINE: i32 = 2560;

pub(super) const FINE_LINE: i32 = 1792;

/// Past this many rows a series is drawn fine.
pub(super) const DENSE: usize = 200;

pub(super) const END_DOT: i32 = 4608;

pub(super) const GAP_DOT: i32 = 3584;

/// A reference line: its width, its dash and its gap.
pub(super) const LEVEL: i32 = 2 * U;

pub(super) const LEVEL_DASH: Dash = Dash {
    on: 6 * U,
    off: 4 * U,
    grid: 1,
};

/// The colour role of a reference line or band that names none.
pub(super) const QUIET: &str = "slate";
