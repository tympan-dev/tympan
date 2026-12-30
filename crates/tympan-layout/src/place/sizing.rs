//! The size of every box and grid, innermost first: a container is measured after its grid.

use std::collections::BTreeMap;

use tympan_model::diag::Diagnostic;
use tympan_model::figure::{Area, BoxContentKind, BoxDecl};
use tympan_model::id::Name;
use tympan_model::span::Located;

use super::level::level_columns;
use super::{Arrangement, Measured, MeasuredBox, Sides, Size, SizedGrid};
use crate::block::{add, even_up, floor_whole};
use crate::grid::{Demand, GridDemand};
use crate::reflow::stretches_x;

/// The measured figure and what is asked of it, and every refusal of a size found so far.
pub(super) struct Sizer<'m, 'a> {
    pub(super) measured: &'m Measured<'a>,
    pub(super) demand: &'m Demand,
    pub(super) found: Vec<Diagnostic>,
}

impl<'a> Measured<'a> {
    /// Computes both the baseline (pre-global-alignment) and globally-aligned placements.
    pub(crate) fn arrange_pair(
        &self,
        demand: &Demand,
        nudged: bool,
    ) -> Result<(Arrangement, Arrangement, Vec<Diagnostic>), Vec<Diagnostic>> {
        let mut sizer = Sizer {
            measured: self,
            demand,
            found: Vec::new(),
        };
        let none = GridDemand::default();
        let mut sizes: BTreeMap<&Name, Size> = BTreeMap::new();
        let mut sized: BTreeMap<Option<&Name>, SizedGrid> = BTreeMap::new();
        // Innermost first: a container is measured after its grid.
        for &(container, grid) in self.grids.iter().rev() {
            for area in grid.areas.value.areas() {
                // A container was sized when its own grid was.
                if let Some(b) = self.boxes.get(&area.name)
                    && b.decl.inside.container.is_none()
                {
                    sizes.insert(&area.name, sizer.leaf(b, area));
                }
            }
            level_columns(self, grid, &mut sizes);
            let key = container.cloned();
            let of_grid = demand.grids.get(&key).unwrap_or(&none);
            let Some(done) = self.size_grid(container, grid, of_grid, &sizes, &mut sizer.found)
            else {
                return Err(sizer.found);
            };
            if let Some(name) = container
                && let Some(b) = self.boxes.get(name)
            {
                sizes.insert(name, sizer.container(b, &done));
            }
            sized.insert(container, done);
        }
        let baseline = self.place_baseline(&sizes, &sized)?;
        let arrangement = crate::global::place(self, demand, &sizes, &sized, &baseline, nudged)?;
        Ok((baseline, arrangement, sizer.found))
    }
}

impl<'a> Sizer<'_, 'a> {
    /// The size of a box that holds no grid, in its `area`.
    fn leaf(&mut self, b: &MeasuredBox<'a>, area: &Area) -> Size {
        let (width, height) = b.head();
        if b.table.is_some() || b.slots.is_some() {
            return self.tabled(b, Size { width, height });
        }
        // The least box whose outline holds the words and what is kept clear.
        let content = content(b);
        let least = b.style.shape.size(content);
        let width = if b.decl.geometry.width.is_none()
            && !(area.columns > 1 && stretches_x(b))
            && !b.decl.is_chart
            && !b.decl.is_key
            && b.decl.inside.kind != BoxContentKind::Ellipsis
        {
            scaled_width(least.0, &b.style.widths)
        } else {
            least.0
        };
        let natural = Size {
            width,
            height: least.1,
        };
        let size = asked(self.demand, b.decl, natural);
        self.shaped(b, content, size)
    }

    /// The size of a container round the grid `done`.
    fn container(&mut self, b: &MeasuredBox<'a>, done: &SizedGrid) -> Size {
        let inset = done.inset;
        let (head_width, head_height) = b.head();
        let band = self.measured.band(b, head_height);
        let foot_band = b.footer_band();
        let foot_w = b.footer.as_ref().map_or(0, |f| f.width);
        let inner = add(done.width, done.lanes.across());
        let natural = Size {
            width: add(inner.max(head_width).max(foot_w), inset.across()),
            height: add(
                add(add(band, foot_band), done.height),
                add(done.lanes.down(), inset.down()),
            ),
        };
        let size = asked(self.demand, b.decl, natural);
        self.padded(b, natural);
        size
    }
}

/// The words of a box and what is kept clear round them.
pub(super) fn content(b: &MeasuredBox<'_>) -> (i64, i64) {
    let (width, height) = b.head();
    let inset = Sides::new(b.style.padding, b.style.stroke);
    (add(width, inset.across()), add(height, inset.down()))
}

/// Snaps a box's own width up to the least entry of the style's width scale, or `even_up`
/// above the last entry (or when the scale is empty).
fn scaled_width(own: i64, widths: &[i32]) -> i64 {
    if let Some(&step) = widths.iter().find(|&&w| i64::from(w) >= own) {
        i64::from(step)
    } else {
        even_up(own)
    }
}

/// The size of a box: its natural one raised to what the routes ask, then constrained.
pub(super) fn asked(demand: &Demand, decl: &BoxDecl, natural: Size) -> Size {
    let least = demand
        .boxes
        .get(&decl.name.value)
        .copied()
        .unwrap_or((0, 0));
    let natural = Size {
        width: natural.width.max(i64::from(least.0)),
        height: natural.height.max(i64::from(least.1)),
    };
    constrained(decl, natural)
}

/// The natural size made even, raised to the least size and replaced by a fixed one.
fn constrained(decl: &BoxDecl, natural: Size) -> Size {
    let one = |natural: i64, least: &Option<Located<i32>>, fixed: &Option<Located<i32>>| {
        let least = least.as_ref().map_or(0, |l| i64::from(l.value));
        match fixed {
            Some(size) => floor_whole(i64::from(size.value).max(0)),
            None => even_up(natural.max(least)),
        }
    };
    Size {
        width: one(
            natural.width,
            &decl.geometry.min_width,
            &decl.geometry.width,
        ),
        height: one(
            natural.height,
            &decl.geometry.min_height,
            &decl.geometry.height,
        ),
    }
}
