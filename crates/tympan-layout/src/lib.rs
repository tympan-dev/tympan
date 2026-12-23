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
//! - **Text.** A line sits in a box `line_height` high with the font's ascent and descent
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

mod block;
mod channel;
mod draw;
mod grid;
mod place;
mod ports;
mod route;
mod scene;

use tympan_model::diag::{Code, Diagnostic, Subject};
use tympan_model::figure::Figure;
use tympan_model::id::ItemRef;
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;
use tympan_model::text::Measure;

pub use grid::{Demand, GridDemand, Tracks};
pub use place::{Arrangement, Frame};

/// Sizes and places every box, with the gaps and lanes at least as large as `demand` asks.
/// Edges are not looked at.
///
/// # Errors
///
/// Every diagnostic found: a missing role or glyph, a fixed track smaller than its content, an
/// override layout does not apply yet, or a figure too large to place.
pub fn arrange(
    figure: &Figure,
    kit: &Kit,
    measure: &dyn Measure,
    demand: &Demand,
) -> Result<Arrangement, Vec<Diagnostic>> {
    place::Measured::new(figure, kit, measure)?.arrange(demand)
}

/// Places a figure: the scene the kernel judges and the drawing, item for item.
///
/// Edges go straight, round one elbow or in a Z through a gap. This version draws no edge
/// label, lane, waypoint or self-loop, and refuses a figure that asks for one rather than
/// leave it out.
///
/// # Errors
///
/// Every diagnostic found; see [`arrange`]. G012 for an edge with no route, G010 for a fixed
/// gap smaller than the edges that turn in it.
pub fn layout(
    figure: &Figure,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    let mut found = Vec::new();
    refuse_unrouted(figure, &mut found);
    match place::Measured::new(figure, kit, measure) {
        Ok(measured) if found.is_empty() => route::place(&measured),
        Ok(_) => Err(found),
        Err(more) => {
            found.extend(more);
            Err(found)
        }
    }
}

/// What of an edge is not drawn yet.
fn refuse_unrouted(figure: &Figure, found: &mut Vec<Diagnostic>) {
    for (number, edge) in figure.edges.iter().enumerate() {
        let parts = [
            edge.label.as_ref().map(|v| (&v.path, v.span)),
            edge.label_at.as_ref().map(|v| (&v.path, v.span)),
            edge.label_offset.as_ref().map(|v| (&v.path, v.span)),
            edge.lane.as_ref().map(|v| (&v.path, v.span)),
            edge.via.as_ref().map(|v| (&v.path, v.span)),
        ];
        for (path, span) in parts.into_iter().flatten() {
            let mut diagnostic = Diagnostic::new(
                Code::I001,
                format!("This version of Tympan does not draw {path} yet."),
            );
            let item = ItemRef::Edge(number);
            diagnostic
                .subjects
                .push(figure.subject(Some(&item), path, span));
            found.push(diagnostic);
        }
    }
}

/// A diagnostic about the whole figure file.
fn of_file(figure: &Figure, code: Code, message: String) -> Diagnostic {
    let mut diagnostic = Diagnostic::new(code, message);
    diagnostic.subjects.push(Subject {
        id: None,
        path: None,
        file: figure.file.clone(),
        location: None,
    });
    diagnostic
}
