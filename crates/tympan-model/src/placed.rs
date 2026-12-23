//! What layout produces: the scene the kernel judges and the drawing export paints, built from
//! the same placed items ([architecture RFC, "Pipeline", step 4]).
//!
//! [architecture RFC, "Pipeline", step 4]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#pipeline

use tympan_kernel::{Allow, Scene};

use crate::drawing::Drawing;
use crate::id::{ItemTable, Name};

/// The sizes one grid came to, in sub-units: what `columns`, `rows`, `column_gap` and
/// `row_gap` fix when an author writes them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GridSizes {
    /// The container whose grid it is; `None` is the figure's.
    pub container: Option<Name>,
    /// The width of each column, left to right.
    pub columns: Vec<i32>,
    /// The width of each gap between two columns.
    pub column_gaps: Vec<i32>,
    /// The height of each row, top to bottom.
    pub rows: Vec<i32>,
    /// The height of each gap between two rows.
    pub row_gaps: Vec<i32>,
}

/// Why the three parts do not belong together: a fault in layout, not in the figure
/// ([architecture RFC, "Pipeline"]).
///
/// [architecture RFC, "Pipeline"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#pipeline
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlacedError {
    /// The table does not have one entry per scene item.
    ItemCount,
    /// The entry of the drawing at this index names an item that does not exist.
    Op(usize),
    /// The drawing's size is not the canvas's, or the canvas does not start at the origin.
    Canvas,
}

/// A placed figure ([architecture RFC, "Pipeline", step 4]). The scene is not yet admitted or
/// checked; `check` is the only judge of it.
///
/// [architecture RFC, "Pipeline", step 4]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#pipeline
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Placed {
    scene: Scene,
    items: ItemTable,
    drawing: Drawing,
    grids: Vec<GridSizes>,
    axis: Vec<String>,
}

/// Whether the table, the scene and the drawing fit one another.
fn fit(scene: &Scene, items: &ItemTable, drawing: &Drawing) -> Result<(), PlacedError> {
    if items.len() != scene.items.len() {
        return Err(PlacedError::ItemCount);
    }
    if let Some(i) = drawing
        .ops
        .iter()
        .position(|op| op.items().end > items.len())
    {
        return Err(PlacedError::Op(i));
    }
    let canvas = scene.canvas;
    if (canvas.x0, canvas.y0, canvas.x1, canvas.y1) != (0, 0, drawing.width, drawing.height) {
        return Err(PlacedError::Canvas);
    }
    Ok(())
}

impl Placed {
    /// Checks that the table, the scene and the drawing fit one another.
    ///
    /// # Errors
    ///
    /// The first [`PlacedError`].
    pub fn new(scene: Scene, items: ItemTable, drawing: Drawing) -> Result<Placed, PlacedError> {
        fit(&scene, &items, &drawing)?;
        Ok(Placed {
            scene,
            items,
            drawing,
            grids: Vec::new(),
            axis: Vec::new(),
        })
    }

    /// The same figure painted another way, with everything else it holds.
    ///
    /// # Errors
    ///
    /// The first [`PlacedError`], as of [`Placed::new`].
    pub fn with_drawing(&self, drawing: Drawing) -> Result<Placed, PlacedError> {
        fit(&self.scene, &self.items, &drawing)?;
        let mut placed = self.clone();
        placed.drawing = drawing;
        Ok(placed)
    }

    /// The rectangles the kernel judges.
    #[must_use]
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// What each item stands for.
    #[must_use]
    pub fn items(&self) -> &ItemTable {
        &self.items
    }

    /// What to paint.
    #[must_use]
    pub fn drawing(&self) -> &Drawing {
        &self.drawing
    }

    /// The sizes of every grid; empty until [`Placed::with_grids`].
    #[must_use]
    pub fn grids(&self) -> &[GridSizes] {
        &self.grids
    }

    /// The same figure with the sizes its grids came to.
    #[must_use]
    pub fn with_grids(mut self, grids: Vec<GridSizes>) -> Placed {
        self.grids = grids;
        self
    }

    /// The labels of a chart's value axis from its low end; empty where none is drawn.
    #[must_use]
    pub fn axis(&self) -> &[String] {
        &self.axis
    }

    /// The same figure with what its value axis says.
    #[must_use]
    pub fn with_axis(mut self, axis: Vec<String>) -> Placed {
        self.axis = axis;
        self
    }

    /// The same figure with the author's exceptions in its scene. Layout leaves them empty;
    /// the engine resolves `[[allow]]` against the items.
    #[must_use]
    pub fn with_allows(mut self, allows: Vec<Allow>) -> Placed {
        self.scene.allows = allows;
        self
    }
}
