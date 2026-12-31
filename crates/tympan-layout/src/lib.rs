//! Placement: a [`Figure`], a [`Kit`] and measured text to a [`Placed`], the kernel scene and
//! the drawing built from the same placed items ([architecture RFC, "Pipeline", step 4]).
//!
//! Layout positions; it does not judge. The scene it returns is checked by the kernel, so an
//! override that leaves no room is drawn as asked and found there. Layout returns diagnostics
//! only when there is no scene to give, or when it would leave something out of it.
//!
//! # Placement rules
//!
//! - **Sizes.** A box is its caption (label, quieter note, symbol beside them) plus the
//!   border and the style's padding, rounded up to an **even** number of scene units, so that
//!   its centre is a whole unit. A fixed size is rounded down to a whole unit.
//! - **Tracks.** A column is as wide as its widest box, a row as high as its highest. Boxes
//!   that span tracks come after, the narrowest spans first; what they lack is shared evenly
//!   among the columns they span. For rows it is shared among the gaps inside the span, so
//!   that the boxes beside a tall one line up with its top and bottom; only when the figure
//!   fixes all of those do the rows take it.
//! - **Cells.** A box fills the width of its cell and keeps its own height, centred. Borders
//!   are on whole units.
//! - **Text.** A line whose ink would meet the line above, under marks stacked high, stands
//!   lower; no other line moves.
//! - **Lines.** A line sits in a box `line_height` high with the font's ascent and descent
//!   centred in it, and a caption is centred by those line boxes, never by its ink: boxes with
//!   the same number of lines share baselines whatever their letters are.
//! - **Containers.** The heading has its own band at the top or bottom, aligned left, centre
//!   or right; the grid is centred in what is left.
//! - **Title.** At the top left, raised so that the top margin ends at the top of its
//!   capitals; the canvas widens to hold it.
//!
//! # Edges
//!
//! Each edge takes the first way between its boxes that is clear: straight, one elbow, or a Z
//! through the gap between two neighbouring tracks, in the grid of the nearest container that
//! holds both ends. Ports on one side are spread along it in the order their routes head, and
//! moved where that makes a line straight. Routes that turn in one gap take tracks in it, and
//! gaps and boxes grow to hold them.
//!
//! # The seam
//!
//! [`arrange`] takes a [`Demand`]: the least size of each gap and the room of the outer lanes
//! of each grid. The [`Arrangement`] it returns says where the tracks, boxes and headings are.
//! Which gaps an edge uses follows from the areas alone, so a router states its demand and
//! the figure is sized once more, with no change to sizing itself.
//!
//! [architecture RFC, "Pipeline", step 4]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#pipeline

pub mod align_search;
mod block;
mod channel;
mod chrome;
mod draw;
mod fork;
mod global;
mod grid;
pub mod harmonize;
mod key_dock;
mod labels;
mod lanes;
pub mod near;
mod outline;
mod overrides;
mod place;
mod ports;
mod reflow;
mod route;
mod scallop;
mod scene;
mod search;
mod shaped;
mod slots;
pub(crate) mod solve;
mod table;

use std::collections::BTreeMap;

use tympan_model::diag::{Code, Diagnostic, Subject};
use tympan_model::figure::Figure;
use tympan_model::id::Name;
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;
use tympan_model::text::Measure;

pub use grid::{Demand, GridDemand, Tracks};
pub use place::{Arrangement, Frame};
pub use route::ROUTING_LIMIT;

/// Sizes and places every box, with the gaps and lanes at least as large as `demand` asks.
/// Edges are not looked at.
///
/// # Errors
///
/// Every diagnostic found: a missing role or glyph, a fixed track smaller than its content, or
/// a figure too large to place.
#[tauten::pure]
pub fn arrange(
    figure: &Figure,
    kit: &Kit,
    measure: &dyn Measure,
    demand: &Demand,
) -> Result<Arrangement, Vec<Diagnostic>> {
    place::Measured::new(figure, kit, measure)?.arrange(demand, true)
}

/// Places a figure: the scene the kernel judges and the drawing, item for item.
///
/// Edges go straight, round one elbow or in a Z through a gap, round what stands between when
/// none of those serves, by the lane they name or through their waypoints; an edge from a box
/// to itself loops on a corner. Labels stand beside their own lines. Every override of the
/// figure is applied as written, and changes only what it names.
///
/// # Errors
///
/// Every diagnostic found; see [`arrange`]. G012 for an edge with no route, G010 for a fixed
/// gap smaller than the edges that turn in it, S017 for waypoints that would make a route
/// slant, G009 for a port off its side, and S016 for a figure whose routes take more than
/// [`ROUTING_LIMIT`] to find.
#[tauten::pure]
pub fn layout(
    figure: &Figure,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    layout_counted(figure, kit, measure).0
}

/// [`layout`], with the routing work it took, in the units of [`ROUTING_LIMIT`]. The same
/// figure always takes the same work.
#[tauten::pure]
pub fn layout_counted(
    figure: &Figure,
    kit: &Kit,
    measure: &dyn Measure,
) -> (Result<Placed, Vec<Diagnostic>>, u64) {
    layout_with_charts(figure, kit, measure, &BTreeMap::new())
}

/// [`layout_counted`], given pre-measured content rectangles `(width, height)` in sub-units for
/// boxes holding embedded charts (`decl.is_chart`). Layout treats each chart box like a plain box
/// holding that content rectangle; the engine translates the chart's drawing and scene into it.
#[tauten::pure]
pub fn layout_with_charts(
    figure: &Figure,
    kit: &Kit,
    measure: &dyn Measure,
    charts: &BTreeMap<Name, (i32, i32)>,
) -> (Result<Placed, Vec<Diagnostic>>, u64) {
    let mut work = 0;
    let placed = place::Measured::new_with_charts(figure, kit, measure, charts)
        .and_then(|measured| route::place(&measured, &mut work));
    (placed, work)
}

/// A diagnostic about the whole figure file.
fn of_file(figure: &Figure, code: Code, message: String) -> Diagnostic {
    let mut diagnostic = Diagnostic::new(code, message);
    diagnostic.subjects.push(Subject {
        id: None,
        path: None,
        file: figure.source.name.clone(),
        location: None,
    });
    diagnostic
}
