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
//!   among the tracks they span.
//! - **Cells.** A box fills the width of its cell and keeps its own height, centred. Borders
//!   are on whole units.
//! - **Text.** A line sits in a box `line_height` high with the font's ascent and descent
//!   centred in it, and a caption is centred by those line boxes, never by its ink: boxes with
//!   the same number of lines share baselines whatever their letters are.
//! - **Containers.** The heading has its own band at the top or bottom, aligned left, centre
//!   or right; the grid is centred in what is left.
//! - **Title.** At the top left; the canvas widens to hold it.
//!
//! # For edges
//!
//! [`arrange`] takes a [`Demand`]: the least size of each gap and the room of the outer lanes
//! of each grid. The [`Arrangement`] it returns says where the tracks, boxes and headings are.
//! Which gaps an edge uses follows from the areas alone, so a router states its demand and
//! the figure is sized once more, with no change to sizing itself.
//!
//! [architecture RFC, "Pipeline", step 4]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#pipeline

mod block;
mod draw;
mod grid;
mod place;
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
/// This version draws no edges, and refuses a figure that has one (I001) rather than leave its
/// arrows out.
///
/// # Errors
///
/// Every diagnostic found; see [`arrange`].
pub fn layout(
    figure: &Figure,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    let mut found = Vec::new();
    if let Some(edge) = figure.edges.first() {
        let count = figure.edges.len();
        let mut diagnostic = Diagnostic::new(
            Code::I001,
            format!(
                "This version of Tympan does not draw edges yet, and the figure has {count}: \
                 nothing is drawn rather than a figure without its arrows."
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(Some(&ItemRef::Edge(0)), "edge[0]", edge.span));
        found.push(diagnostic);
    }
    let measured = match place::Measured::new(figure, kit, measure) {
        Ok(measured) => measured,
        Err(more) => {
            found.extend(more);
            return Err(found);
        }
    };
    let arrangement = match measured.arrange(&Demand::default()) {
        Ok(arrangement) => arrangement,
        Err(more) => {
            found.extend(more);
            return Err(found);
        }
    };
    if !found.is_empty() {
        return Err(found);
    }
    scene::build(&measured, &arrangement)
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
