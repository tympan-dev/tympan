//! From the figure to where everything is: measure every caption once, then size the grids
//! from the innermost out and place them from the outermost in. Arranging again with a larger
//! [`Demand`] reshapes no text.

use std::collections::BTreeMap;

use tympan_kernel::scene::CANVAS_LIMIT;
use tympan_kernel::tracks::Placed as Track;
use tympan_kernel::{Rect, SUBUNITS_PER_UNIT};
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::figure::{Figure, Grid};
use tympan_model::geom::Insets;
use tympan_model::id::Name;
use tympan_model::kit::Kit;

use crate::block::{Caption, add, to_i32, up_whole};
use crate::grid::{Demand, Tracks};
use crate::labels::Text;
use crate::{of_file, overrides, search};

mod baseline;
mod boxed;
mod captions;
mod fixed;
mod heading;
mod key;
mod level;
mod measure;
mod measured_box;
mod outlined;
mod roles;
mod say;
mod sizing;
mod tracks;

pub(crate) use baseline::{Header, header};

pub(crate) use boxed::{KeySwatch, MeasuredBox, MeasuredCallout, MeasuredKey, MeasuredZone};
pub(crate) use heading::{heading_strip, occupied};
pub(crate) use measure::text_fault;
pub(crate) use say::{needed, there, written};

/// Where one box is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Frame {
    /// Its border, on whole units.
    pub rect: Rect,
    /// For a container with a heading, what the heading and its symbol occupy, out to whole
    /// units. Routes keep clear of it, and may pass beside it.
    pub heading: Option<Rect>,
    /// The full width of the strip the heading has to itself, inside the padding.
    pub(crate) band: Option<Rect>,
}

/// Where everything is, before it is made into a scene.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Arrangement {
    /// The whole drawing, from the origin, on whole units.
    pub canvas: Rect,
    /// Every box.
    pub boxes: BTreeMap<Name, Frame>,
    /// Every grid, by its container; `None` is the figure's.
    pub grids: BTreeMap<Option<Name>, Tracks>,
    /// How far down the title reaches; zero without one.
    pub(crate) title: i64,
    /// The margin and padding kept free round the figure.
    pub(crate) border: Sides,
}

/// Room on four sides, each a whole number of units.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Sides {
    pub top: i64,
    pub right: i64,
    pub bottom: i64,
    pub left: i64,
}

impl Sides {
    pub(crate) fn new(insets: Insets, border: i32) -> Sides {
        let side = |v: i32| up_whole(add(i64::from(v).max(0), i64::from(border).max(0)));
        Sides {
            top: side(insets.top),
            right: side(insets.right),
            bottom: side(insets.bottom),
            left: side(insets.left),
        }
    }

    pub(crate) fn across(self) -> i64 {
        add(self.left, self.right)
    }

    pub(crate) fn down(self) -> i64 {
        add(self.top, self.bottom)
    }
}

pub(crate) struct Measured<'a> {
    pub figure: &'a Figure,
    pub kit: &'a Kit,
    pub title: Option<Caption>,
    /// Optional quiet subtitle set beneath `title` (`#425`).
    pub subtitle: Option<Caption>,
    /// How far the title is raised into the top margin, so that the margin ends at the top of
    /// its capitals rather than of its line.
    pub title_lift: i64,
    pub boxes: BTreeMap<&'a Name, MeasuredBox<'a>>,
    /// The label of each edge that has one, by the edge's number.
    pub labels: BTreeMap<usize, Text>,
    /// The labels next to an end, by edge and whether it is the `to` end.
    pub ends: BTreeMap<(usize, bool), Text>,
    /// The figure key entries, in source order.
    pub key: Vec<MeasuredKey>,
    /// Optional title for a framed `[key]` card (`#426`).
    pub key_card_title: Option<Caption>,
    /// Resolved `[zone.<id>]` non-hierarchical backdrops (`#426`).
    pub zones: Vec<MeasuredZone<'a>>,
    /// Resolved `[callout.<id>]` anchored captions (`#426`).
    pub callouts: Vec<MeasuredCallout<'a>>,
    /// The figure's grid first, and every container's after the grid that holds it.
    pub grids: Vec<(Option<&'a Name>, &'a Grid)>,
    /// What the path searches of this figure have found, over every arrangement tried.
    pub paths: search::Memo,
}

/// The size of a box before it is stretched to its cell.
#[derive(Clone, Copy, Default)]
pub(crate) struct Size {
    pub width: i64,
    pub height: i64,
}

pub(crate) struct SizedGrid {
    pub columns: Vec<Track>,
    pub rows: Vec<Track>,
    pub width: i64,
    pub height: i64,
    /// Between a container's border and its grid and heading; the figure's padding.
    pub inset: Sides,
    pub lanes: Sides,
    /// Hard minimum column gaps (pre-span widening, from kit/clearance/demand).
    pub col_gaps_min: Vec<i64>,
    /// Hard minimum row gaps (pre-span widening, from kit/clearance/demand).
    pub row_gaps_min: Vec<i64>,
    /// Whether each column gap is fixed by the author.
    pub col_gap_fixed: Vec<bool>,
    /// Whether each row gap is fixed by the author.
    pub row_gap_fixed: Vec<bool>,
    /// Fixed column sizes that did not misfit.
    pub col_fixed: Vec<Option<i64>>,
    /// Fixed row sizes that did not misfit.
    pub row_fixed: Vec<Option<i64>>,
}

impl Measured<'_> {
    /// How far below the top of a box the middle of one of its rows is (tables or `slots` cards).
    pub(crate) fn row_of(&self, name: &Name, row: &str) -> Option<i64> {
        let b = self.boxes.get(name)?;
        if let Some(table) = &b.table {
            return table.middle_of(self.kit, row);
        }
        if let Some(slots) = &b.slots {
            return slots.middle_of(row);
        }
        None
    }

    /// Places every box. Without `nudged`, offsets are left out: what the gaps and boxes
    /// must have is taken from that placement, so that a nudge moves its box and nothing else.
    pub(crate) fn arrange(
        &self,
        demand: &Demand,
        nudged: bool,
    ) -> Result<Arrangement, Vec<Diagnostic>> {
        let (arrangement, refused) = self.arrange_grown(demand, nudged)?;
        if refused.is_empty() {
            Ok(arrangement)
        } else {
            Err(refused)
        }
    }

    /// The same, but a fixed size that does not hold its content is grown to hold it, and what
    /// [`arrange`](Self::arrange) would refuse the figure with is handed back beside the
    /// placement.
    pub(crate) fn arrange_grown(
        &self,
        demand: &Demand,
        nudged: bool,
    ) -> Result<(Arrangement, Vec<Diagnostic>), Vec<Diagnostic>> {
        let (_, arrangement, found) = self.arrange_pair(demand, nudged)?;
        Ok((arrangement, found))
    }

    /// What a row keeps above and below a box for the head over its body: none where the
    /// author placed the box in its cell.
    fn headroom(&self, name: &Name) -> i64 {
        self.boxes
            .get(name)
            .filter(|b| !overrides::placed(overrides::alignment(b.decl).1))
            .map_or(0, |b| b.style.shape.headroom())
    }

    /// The height a heading takes from its container, the gap under it included.
    pub(crate) fn band(&self, b: &MeasuredBox<'_>, head_height: i64) -> i64 {
        // A symbol may fill the band to its last unit: a kit with little or no gap under a
        // heading still parts it from what the container holds.
        let least = if b.symbol.is_some() {
            LEAST_SYMBOL_GAP
        } else {
            0
        };
        if head_height == 0 {
            0
        } else {
            add(
                up_whole(head_height),
                up_whole(i64::from(b.style.heading_gap).max(least)),
            )
        }
    }
}

pub(crate) fn too_large(figure: &Figure) -> Diagnostic {
    let limit = i64::from(CANVAS_LIMIT);
    let mut diagnostic = of_file(
        figure,
        Code::G001,
        format!(
            "The figure does not fit the largest canvas, {} units a side.",
            there(limit)
        ),
    );
    diagnostic.measurements.set("limit", Units(to_i32(limit)));
    diagnostic
}

/// The least room between a symbol and its words, in sub-units: four units, so that neither the
/// stroke of a symbol nor a glyph that starts left of its origin reaches across.
const LEAST_SYMBOL_GAP: i64 = 4 * 1024;
const _: () = assert!(SUBUNITS_PER_UNIT == 1024);
