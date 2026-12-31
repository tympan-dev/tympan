//! What layout produces: the scene the kernel judges and the drawing export paints, built from
//! the same placed items ([architecture RFC, "Pipeline", step 4]).
//!
//! [architecture RFC, "Pipeline", step 4]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#pipeline

use std::collections::BTreeMap;

use tympan_kernel::geom::contains;
use tympan_kernel::{Allow, Item, Rect, Role, Scene};

use crate::drawing::{Drawing, Op, OpKind};
use crate::geom::union;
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
    /// The entry of the drawing at this index paints a curve that the scene does not state, or
    /// states otherwise.
    Curve(usize),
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
    axes: BTreeMap<Name, Vec<String>>,
    /// How many of the first entries of the drawing are backdrops of zones, which are not items
    /// of the scene (`#503`). Every other entry paints inside what is checked for it.
    pub backdrops: usize,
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
    if let Some(i) = drawing.ops.iter().position(|op| !stated(scene, op)) {
        return Err(PlacedError::Curve(i));
    }
    let canvas = scene.canvas;
    if (canvas.x0, canvas.y0, canvas.x1, canvas.y1) != (0, 0, drawing.width, drawing.height) {
        return Err(PlacedError::Canvas);
    }
    Ok(())
}

/// Whether a curve that is painted is one the kernel judges, piece for piece. An entry of
/// another kind may only name a curve's item as its head or as its straight stroke.
fn stated(scene: &Scene, op: &Op) -> bool {
    let line = scene.curved.curves.iter().find(|c| c.item == op.item);
    let OpKind::Curve { pieces, .. } = &op.kind else {
        return true;
    };
    line.is_some_and(|line| {
        let end = line.first.saturating_add(line.count);
        scene.curved.pieces.get(line.first..end) == Some(pieces.as_slice())
    })
}

/// Gives every label the ink its text is painted with.
///
/// Layout measures and places text by its letters as the font has them, so that nothing it
/// decides depends on the grid their heights are fitted to ([type RFC, "Fitted heights"]). The
/// kernel must judge what is painted. A slot that held the letters holds the fitted ones: they
/// are up to half a unit higher or lower, which is no fault of the figure, and the room of the
/// label, which the kernel keeps clear of everything else, grows with it.
///
/// [type RFC, "Fitted heights"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-type-on-the-grid.md#fitted-heights
fn paint(items: &mut [Item], ops: &[Op]) {
    // By item: the ink of its lines as they were measured, and as they are painted.
    let mut inks: BTreeMap<usize, (Rect, Rect)> = BTreeMap::new();
    for op in ops {
        let OpKind::Glyphs { line, origin, .. } = &op.kind else {
            continue;
        };
        let from = |r: Rect| Rect {
            x0: origin.x.saturating_add(r.x0),
            y0: origin.y.saturating_add(r.y0),
            x1: origin.x.saturating_add(r.x1),
            y1: origin.y.saturating_add(r.y1),
        };
        let blank = |r: Rect| r.x0 >= r.x1 || r.y0 >= r.y1;
        if blank(line.unfitted) && blank(line.ink) {
            continue;
        }
        let (unfitted, ink) = (from(line.unfitted), from(line.ink));
        inks.entry(op.item)
            .and_modify(|all| *all = (union(all.0, unfitted), union(all.1, ink)))
            .or_insert((unfitted, ink));
    }
    for (n, (unfitted, ink)) in inks {
        let Some(item) = items.get_mut(n).filter(|i| i.role == Role::Label) else {
            continue;
        };
        // A rectangle that is not the text's own holds something else too.
        let painted = if item.rect == unfitted {
            ink
        } else {
            union(item.rect, ink)
        };
        if item.slot == item.rect {
            item.slot = painted;
        } else if contains(item.slot, item.rect) {
            item.slot = union(item.slot, painted);
        }
        item.rect = painted;
    }
}

impl Placed {
    /// Checks that the table, the scene and the drawing fit one another, and gives every label
    /// the rectangle of its text as it is painted.
    ///
    /// # Errors
    ///
    /// The first [`PlacedError`].
    pub fn new(
        mut scene: Scene,
        items: ItemTable,
        drawing: Drawing,
    ) -> Result<Placed, PlacedError> {
        fit(&scene, &items, &drawing)?;
        paint(&mut scene.items, &drawing.ops);
        Ok(Placed {
            scene,
            items,
            drawing,
            grids: Vec::new(),
            axis: Vec::new(),
            axes: BTreeMap::new(),
            backdrops: 0,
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

    /// The labels of a named chart's value axis from its low end; falls back to [`Self::axis`].
    #[must_use]
    pub fn axis_of(&self, name: &Name) -> &[String] {
        self.axes
            .get(name)
            .map_or(self.axis.as_slice(), Vec::as_slice)
    }

    /// The same figure with what each embedded chart's value axis says.
    #[must_use]
    pub fn with_axes(mut self, axes: BTreeMap<Name, Vec<String>>) -> Placed {
        self.axes = axes;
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
