//! What the steps of placing a timeline share.

use tympan_model::diag::Diagnostic;
use tympan_model::kit::ColorRole;

use crate::place::geometry::U;
use crate::place::sheet::Set;

/// The paper left between a gridline and the words or the bar it stops at.
pub(super) const AIR: i32 = 4 * U;
/// Between the names of the lanes and the plot.
pub(super) const NAMES: i32 = 20 * U;
/// Words on two lines stand in a bar this much taller than they are.
pub(super) const ABOUT: i32 = 6 * U;
/// The least width of a bar, so that a span too short for the axis is still seen.
pub(super) const LEAST_BAR: i32 = 8 * U;
/// Between an item and words beside it that an arrow passes between.
pub(super) const ARROW_ROOM: i32 = 10 * U;
/// The colours of lanes that state none, in order. Red says late or wrong in a plan, so it is the
/// last.
pub(super) const HUES: [&str; 8] = [
    "blue", "orange", "jade", "iris", "cyan", "pink", "green", "red",
];

/// Where an item's words stand.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Inside,
    Right,
    Left,
}

/// One item as measured and placed.
pub(super) struct Laid {
    /// The bar, or the square round the diamond: its sides.
    pub(super) x0: i32,
    pub(super) x1: i32,
    pub(super) point: bool,
    pub(super) words: Vec<Set>,
    pub(super) side: Side,
    /// How far its words stand from it, where they are beside it.
    pub(super) off: i32,
    pub(super) row: usize,
    /// How high its bar or diamond is.
    pub(super) tall: i32,
    pub(super) color: ColorRole,
}

/// One item's horizontal reach on a row, and the clearance it keeps on each side.
#[derive(Clone, Copy)]
pub(super) struct Taken {
    pub(super) x0: i32,
    pub(super) x1: i32,
    pub(super) left: i32,
    pub(super) right: i32,
}

pub(super) struct Lane {
    pub(super) name: Vec<Set>,
    pub(super) rows: Vec<i32>,
    pub(super) taken: Vec<Vec<Taken>>,
    pub(super) top: i32,
    pub(super) bottom: i32,
    /// Between its rows, and above the first and below the last.
    pub(super) gap: i32,
    pub(super) inset: i32,
}
/// What is looked at again in a plan that is placed.
pub(super) struct Looks {
    /// How many arrows have more than four corners.
    pub(super) over4: usize,
    /// The corners of all its arrows.
    pub(super) corners: usize,
    /// The items whose words stand where an arrow of many corners would have gone.
    pub(super) in_the_way: Vec<usize>,
    /// The lane spans `(min_lane, max_lane)` of arrows with more than four corners.
    pub(super) long_lanes: Vec<(usize, usize)>,
    /// Whether an arrow has too many corners.
    pub(super) long: bool,
    /// The room of each lane, and whether words stood off their items.
    pub(super) room: Vec<u8>,
    pub(super) apart: bool,
}

/// Why a plan was not placed, and the lanes between which its arrows found no way.
pub(super) struct Failed {
    pub(super) why: Vec<Diagnostic>,
    pub(super) lanes: Vec<(usize, usize)>,
    pub(super) too_tall: bool,
}

impl From<Vec<Diagnostic>> for Failed {
    fn from(why: Vec<Diagnostic>) -> Failed {
        Failed {
            why,
            lanes: Vec::new(),
            too_tall: false,
        }
    }
}
