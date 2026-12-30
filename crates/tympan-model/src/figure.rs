//! The parsed figure: what exists and how it is arranged ([source and kit RFC]).
//!
//! `tympan-source` builds [`FigureParts`] and [`Figure::new`] checks its structure, so that a
//! later stage may rely on it: every box is reachable from the figure's grid exactly once,
//! every edge ends on a box that exists, and track lists match their grid.
//!
//! A [`Figure`] is read through its `Deref` to [`FigureParts`]. To change one (trying a fix),
//! take [`Figure::into_parts`], edit, and build it again.
//!
//! [source and kit RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::ops::Deref;

use tympan_kernel::Rule;

use crate::chart::Chart;
use crate::diag::{Code, Diagnostic, Location, Subject};
use crate::geom::{Insets, Point};
use crate::head::HeadKind;
use crate::id::{ChartPart, EdgeId, ItemRef, Name, edge_ids};
use crate::outline::BoxShape;
use crate::pack::{ImportSpec, ShapeTemplate};
use crate::refined::GridDim;
use crate::sequence::Sequence;
use crate::span::{LineIndex, Located, Span};
use crate::table::Table;
use crate::timeline::Timeline;

/// Where one declared name sits in a grid, counted from 0 ([source and kit RFC, "Rules of the
/// format"]).
///
/// [source and kit RFC, "Rules of the format"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#rules-of-the-format
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Area {
    /// The box.
    pub name: Name,
    /// The first column.
    pub column: usize,
    /// The first row.
    pub row: usize,
    /// Columns spanned, at least 1.
    pub columns: usize,
    /// Rows spanned, at least 1.
    pub rows: usize,
}

/// Why rows of cells are not an `areas` block ([source and kit RFC, "Rules of the format"]).
///
/// [source and kit RFC, "Rules of the format"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#rules-of-the-format
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AreasError {
    /// No row, or no cell.
    Empty,
    /// The row (from 0) has another number of cells than the first.
    RowLength(usize),
    /// The cells of this name do not fill one rectangle.
    NotRectangle(Name),
}

/// A picture of one grid: rows of cells, each empty or naming a box ([source and kit RFC,
/// "Rules of the format"]).
///
/// [source and kit RFC, "Rules of the format"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#rules-of-the-format
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Areas {
    columns: usize,
    cells: Vec<Vec<Option<Name>>>,
    areas: Vec<Area>,
}

impl Areas {
    /// Checks that the rows have equal length and that each name fills a rectangle.
    ///
    /// # Errors
    ///
    /// The first [`AreasError`].
    #[tauten::ensures(result.as_ref().is_ok_and(|a| a.columns() >= 1 && a.rows() >= 1) || result.is_err())]
    pub fn new(cells: Vec<Vec<Option<Name>>>) -> Result<Areas, AreasError> {
        let columns = cells.first().map_or(0, Vec::len);
        if columns == 0 {
            return Err(AreasError::Empty);
        }
        if let Some(row) = cells.iter().position(|row| row.len() != columns) {
            return Err(AreasError::RowLength(row));
        }
        // Each name's bounding box and cell count, names in order of first appearance.
        let mut found: Vec<(Name, [usize; 4], usize)> = Vec::new();
        let mut slot_of: BTreeMap<&Name, usize> = BTreeMap::new();
        for (row, line) in cells.iter().enumerate() {
            for (column, cell) in line.iter().enumerate() {
                let Some(name) = cell else { continue };
                let slot = *slot_of.entry(name).or_insert(found.len());
                if slot == found.len() {
                    found.push((name.clone(), [column, row, column, row], 0));
                }
                if let Some((_, [x0, y0, x1, y1], count)) = found.get_mut(slot) {
                    *x0 = (*x0).min(column);
                    *y0 = (*y0).min(row);
                    *x1 = (*x1).max(column);
                    *y1 = (*y1).max(row);
                    *count = count.saturating_add(1);
                }
            }
        }
        let mut areas = Vec::with_capacity(found.len());
        for (name, [column, row, last_column, last_row], count) in found {
            let wide = last_column.saturating_sub(column).saturating_add(1);
            let high = last_row.saturating_sub(row).saturating_add(1);
            // A name fills its bounding box exactly when it has as many cells as the box.
            if wide.saturating_mul(high) != count {
                return Err(AreasError::NotRectangle(name));
            }
            areas.push(Area {
                name,
                column,
                row,
                columns: wide,
                rows: high,
            });
        }
        Ok(Areas {
            columns,
            cells,
            areas,
        })
    }

    /// The number of columns, at least 1.
    #[must_use]
    pub fn columns(&self) -> usize {
        self.columns
    }

    /// The number of columns as a bounded [`GridDim`] refinement.
    #[must_use]
    pub fn columns_refined(&self) -> Option<GridDim> {
        GridDim::try_new(self.columns)
    }

    /// The number of rows, at least 1.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.cells.len()
    }

    /// The number of rows as a bounded [`GridDim`] refinement.
    #[must_use]
    pub fn rows_refined(&self) -> Option<GridDim> {
        GridDim::try_new(self.cells.len())
    }

    /// The named rectangles, in order of first appearance.
    #[must_use]
    pub fn areas(&self) -> &[Area] {
        &self.areas
    }

    /// The name in a cell, or `None` for an empty cell or one outside the grid.
    #[must_use]
    pub fn cell(&self, column: usize, row: usize) -> Option<&Name> {
        self.cells.get(row)?.get(column)?.as_ref()
    }
}

/// The size of one track or gap ([source and kit RFC, "Overrides"]; decision D3).
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrackSpec {
    /// The largest content of a track; for a gap, the kit's gap grown to what passes through.
    Fit,
    /// Exactly this size.
    Fixed(i32),
}

/// The grid of the figure or of one container ([source and kit RFC, "Overrides"]). An absent
/// list means every entry is `fit`. A scalar `gap` in the source is expanded to one entry per
/// gap, each keeping the scalar's span and path.
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Grid {
    /// The picture of the grid.
    pub areas: Located<Areas>,
    /// One entry per column.
    pub columns: Option<Vec<Located<TrackSpec>>>,
    /// One entry per row.
    pub rows: Option<Vec<Located<TrackSpec>>>,
    /// One entry per gap between columns: one fewer than the columns.
    pub column_gaps: Option<Vec<Located<TrackSpec>>>,
    /// One entry per gap between rows.
    pub row_gaps: Option<Vec<Located<TrackSpec>>>,
    /// Room between the border and the grid.
    pub padding: Option<Located<Insets>>,
}

impl Grid {
    /// A grid with no override.
    #[must_use]
    pub fn new(areas: Located<Areas>) -> Grid {
        Grid {
            areas,
            columns: None,
            rows: None,
            column_gaps: None,
            row_gaps: None,
            padding: None,
        }
    }

    fn counts_match(&self) -> bool {
        let fits = |list: &Option<Vec<Located<TrackSpec>>>, count: usize| {
            list.as_ref().is_none_or(|list| list.len() == count)
        };
        let columns = self.areas.value.columns();
        let rows = self.areas.value.rows();
        fits(&self.columns, columns)
            && fits(&self.rows, rows)
            && fits(&self.column_gaps, columns.saturating_sub(1))
            && fits(&self.row_gaps, rows.saturating_sub(1))
    }
}

/// The corner or edge of a container that carries its label ([source and kit RFC,
/// "Overrides"]).
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Heading {
    /// Top left.
    #[default]
    Nw,
    /// Top centre.
    N,
    /// Top right.
    Ne,
    /// Bottom left.
    Sw,
    /// Bottom centre.
    S,
    /// Bottom right.
    Se,
}

/// What makes a box a container: its own grid, and where its label sits ([source and kit RFC,
/// "Rules of the format"]).
///
/// [source and kit RFC, "Rules of the format"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#rules-of-the-format
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Container {
    /// The children.
    pub grid: Grid,
    /// The heading's place; `nw` when absent.
    pub heading: Option<Located<Heading>>,
}

/// Where a box sits along one axis of a larger cell ([source and kit RFC, "Overrides"]).
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Align {
    /// In the middle.
    #[default]
    Center,
    /// Left or top.
    Start,
    /// Right or bottom.
    End,
    /// Filling the cell.
    Stretch,
}

/// The `align` of a box, per axis ([source and kit RFC, "Overrides"]). Absent, a box is
/// placed by layout's default.
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Alignment {
    /// Horizontally.
    pub x: Align,
    /// Vertically.
    pub y: Align,
}

/// Visual fill surface of a box, slot, zone or legend card ([Surface v2 RFC]).
///
/// [Surface v2 RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-29-surface-v2-and-composable-primitives.md
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    /// Crisp elevated box fill (default for leaf cards).
    Card,
    /// Deeper chromatic tint (highlighted slots, emphasized cards).
    Tint,
    /// High-contrast solid chromatic fill with light ink.
    Solid,
    /// Ultra-low-chroma background wash (subsystems and soft `[zone.*]` backdrops).
    Wash,
    /// Transparent and borderless (borderless layout subgrids).
    None,
}

/// Container heading presentation mode ([Surface v2 RFC]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum HeadingMode {
    /// Quiet tracked uppercase inset heading (default).
    #[default]
    Inset,
    /// Prominent mixed-case semibold subsystem banner header.
    Banner,
    /// Compact framed corner badge.
    Badge,
}

/// Special content kind of a box ([Surface v2 RFC]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum BoxContentKind {
    /// Ordinary box, container, table or slots card.
    #[default]
    Normal,
    /// Compact multiplicity ellipsis (`⋯` or `⋮`, auto-oriented along sibling axis).
    Ellipsis,
}

/// Connector geometry routing style ([Editorial Kit v2.1 RFC]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RouteStyle {
    /// Strict orthogonal Manhattan route (default).
    #[default]
    Ortho,
    /// Smooth cubic Bézier curve checked by `tympan-kernel::curve`.
    Curve,
    /// Straight angled connector checked by `tympan-kernel::curve`.
    Direct,
}

/// How multiple edges sharing an endpoint merge ([Editorial Kit v2.1 RFC]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum JoinStyle {
    /// Independent routes (default).
    #[default]
    Separate,
    /// Shared orthogonal trunk stem.
    Trunk,
    /// Tangential quarter-circle whisker fan-in/fan-out sharing one stem and single head.
    Whisker,
}

/// One row inside a unified `slots = '''...'''` card ([Surface v2 RFC], #88).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SlotRow {
    /// A content slot row with optional id (for `box.slot` ports), label, meta tag, and highlight.
    Item {
        /// Optional slot id (`[a-z][a-z0-9_-]*`) addressable by edges as `box.slot`.
        id: Option<String>,
        /// Primary text (supports inline `**bold**`, `*italic*`, `` `code` ``) with inner value span.
        label: Located<String>,
        /// Optional right-aligned secondary metadata / badge text with inner value span.
        meta: Option<Located<String>>,
        /// Optional highlight colour role.
        color: Option<Name>,
        /// Optional highlight surface (`tint`, `solid`, `wash`).
        surface: Option<Surface>,
    },
    /// Horizontal section divider (`---`).
    Divider,
    /// Omission row (`... N more`) with inner line span.
    Ellipsis(Located<String>),
}

/// A parsed `slots = '''...'''` compartment card on a box.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct SlotsCard {
    /// Source span of the `slots` string.
    pub span: Span,
    /// Ordered slot rows.
    pub rows: Vec<Located<SlotRow>>,
}

impl SlotsCard {
    /// Whether any slot item carries the given `id`.
    #[must_use]
    pub fn has_slot(&self, id: &str) -> bool {
        self.rows.iter().any(|r| {
            matches!(
                &r.value,
                SlotRow::Item { id: Some(name), .. } if name == id
            )
        })
    }
}

/// Non-hierarchical backdrop zone (`[zone.<id>]`, Bluefish `Contain` / Bubble-Set overlay).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ZoneDecl {
    /// Zone id (`zone.<id>`).
    pub name: Located<Name>,
    /// Box ids enclosed by this backdrop zone.
    pub over: Vec<Located<Name>>,
    /// Optional shape name (e.g. `"cloud-backdrop"`).
    pub shape: Option<Located<Name>>,
    /// Surface mode (`wash` by default).
    pub surface: Option<Located<Surface>>,
    /// Colour role.
    pub color: Option<Located<Name>>,
    /// Border style (`none` by default on zones).
    pub border: Option<Located<Name>>,
    /// Optional heading label.
    pub label: Option<Located<String>>,
    /// Optional heading note.
    pub note: Option<Located<String>>,
    /// Heading placement.
    pub heading: Option<Located<Heading>>,
    /// Heading mode (`banner` by default on zones).
    pub heading_mode: Option<Located<HeadingMode>>,
    /// Optional bottom footer summary inside the zone.
    pub footer: Option<Located<String>>,
    /// Optional first reveal frame.
    pub reveal: Option<Located<u8>>,
}

/// Exterior box-anchored caption (`[callout.<id>]`, checked via `tympan_kernel::check_anchored_caption`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CalloutDecl {
    /// Callout id (`callout.<id>`).
    pub name: Located<Name>,
    /// Anchor box id.
    pub to: Located<Name>,
    /// Side of the anchor box where the callout sits.
    pub side: Located<Side>,
    /// Caption label.
    pub label: Located<String>,
    /// Optional secondary note.
    pub note: Option<Located<String>>,
    /// Optional accent/text colour role.
    pub color: Option<Located<Name>>,
    /// Optional attachment gap in sub-units (defaults to kit clearance).
    pub gap: Option<Located<i32>>,
    /// Draw a quiet leader tick from the callout to its anchor.
    pub leader: bool,
    /// Optional first reveal frame.
    pub reveal: Option<Located<u8>>,
}

/// Legend card presentation metadata (`[key]` table in Surface v2).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct KeyCard {
    /// Optional legend card title (e.g. `"Ownership boundary"`).
    pub title: Option<Located<String>>,
    /// Surface mode (`card` when placed in `areas`, `none` for bottom strip).
    pub surface: Option<Located<Surface>>,
    /// Optional explicit column count (`1` for vertical card, `2+` for compact grid).
    pub columns: Option<Located<usize>>,
    /// True when `key` is explicitly placed inside the figure's `areas`.
    pub in_grid: bool,
}

/// Visual emphasis of a box ([the look RFC]).
///
/// [the look RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-look.md
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BoxRole {
    /// Focal point: heavier border and stronger tint.
    Primary,
    /// Supporting or background box: fainter border and muted text.
    Quiet,
}

/// Symmetric alignment with another box on one or both axes ([alignment-by-relation RFC]).
///
/// [alignment-by-relation RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-alignment-by-relation.md
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct AlignWith {
    /// Span of the `align_with` value itself.
    pub span: Span,
    /// Box whose horizontal centre equals this box's horizontal centre.
    pub x: Option<Located<Name>>,
    /// Box whose vertical centre equals this box's vertical centre.
    pub y: Option<Located<Name>>,
}

/// Primary reading direction hint for `tympan arrange` ([arrange RFC]).
///
/// [arrange RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-arrange.md
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FlowDir {
    /// Left to right (default).
    #[default]
    Right,
    /// Top to bottom.
    Down,
}

/// Rank hint on a box for `tympan arrange` ([arrange RFC]).
///
/// [arrange RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-arrange.md
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RankHint {
    /// Pin this box to the first layer along `flow`.
    First,
    /// Pin this box to the last layer along `flow`.
    Last,
}

/// One `[box.<id>]` table ([source and kit RFC, "Rules of the format" and "Overrides"]).
///
/// [source and kit RFC, "Rules of the format" and "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#rules-of-the-format
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BoxDecl {
    /// The id; its span is the table's header, its path `box.<id>`.
    pub name: Located<Name>,
    /// The text; lines are separated by `\n`.
    pub label: Located<String>,
    /// A second, quieter text.
    pub note: Option<Located<String>>,
    /// A kit symbol.
    pub symbol: Option<Located<Name>>,
    /// A kit colour role.
    pub color: Option<Located<Name>>,
    /// A kit box style.
    pub style: Option<Located<Name>>,
    /// Whether the style was named by `shape`, and so has to be of that shape.
    pub by_shape: bool,
    /// A border of the kit.
    pub border: Option<Located<Name>>,
    /// Visual emphasis (`primary` or `quiet`), valid on any shape.
    pub role: Option<Located<BoxRole>>,
    /// Orthogonal visual surface (`card`, `tint`, `solid`, `wash`, `none`).
    pub surface: Option<Located<Surface>>,
    /// Optional directional chromatic accent bar (`n`, `e`, `s`, `w`).
    pub accent: Option<Located<Side>>,
    /// Container heading mode (`inset`, `banner`, `badge`).
    pub heading_mode: Option<Located<HeadingMode>>,
    /// Optional bottom footer text inside a container.
    pub footer: Option<Located<String>>,
    /// Stacked card multiplicity echoes (`2..=4`).
    pub copies: Option<Located<u8>>,
    /// Special content kind (`normal` or `ellipsis`).
    pub kind: BoxContentKind,
    /// Unified compartment/slot card (`slots = '''...'''`).
    pub slots: Option<SlotsCard>,
    /// Optional custom parametric shape name from a kit or imported pack.
    pub custom_shape: Option<Located<Name>>,
    /// A kit text role for the label.
    pub text: Option<Located<Name>>,
    /// Present exactly when the box has `areas`.
    pub container: Option<Container>,
    /// The rows of a box with `table`, which is no container.
    pub table: Option<Table>,
    /// Fixed width.
    pub width: Option<Located<i32>>,
    /// Fixed height.
    pub height: Option<Located<i32>>,
    /// Least width.
    pub min_width: Option<Located<i32>>,
    /// Least height.
    pub min_height: Option<Located<i32>>,
    /// Place within a larger cell.
    pub align: Option<Located<Alignment>>,
    /// Symmetric alignment with another box's centre on x and/or y.
    pub align_with: Option<AlignWith>,
    /// Displacement from the aligned position.
    pub offset: Option<Located<Point>>,
    /// The first frame the box is in, as written.
    pub reveal: Option<Located<u8>>,
    /// Whether this box's label and note wrap automatically; overrides `[figure].wrap`.
    pub wrap: Option<Located<bool>>,
    /// Optional rank hint (`first` or `last`) for `tympan arrange` (`#42`).
    pub rank: Option<Located<RankHint>>,
    /// Optional declared children for an unarranged container (`holds = [...]`, `#42`).
    pub holds: Vec<Located<Name>>,
    /// Source span of the `holds = [...]` entry, when present.
    pub holds_span: Option<Span>,
    /// True when this box holds an embedded `[chart.<id>]` rather than `[box.<id>]`.
    pub is_chart: bool,
    /// True when this synthetic box marks the `key` legend card placed in `areas`.
    pub is_key: bool,
}

impl BoxDecl {
    /// A box with a label and nothing else.
    #[must_use]
    pub fn new(name: Located<Name>, label: Located<String>) -> BoxDecl {
        BoxDecl {
            name,
            label,
            note: None,
            symbol: None,
            color: None,
            style: None,
            by_shape: false,
            border: None,
            role: None,
            surface: None,
            accent: None,
            heading_mode: None,
            footer: None,
            copies: None,
            kind: BoxContentKind::Normal,
            slots: None,
            custom_shape: None,
            text: None,
            container: None,
            table: None,
            width: None,
            height: None,
            min_width: None,
            min_height: None,
            align: None,
            align_with: None,
            offset: None,
            reveal: None,
            wrap: None,
            rank: None,
            holds: Vec::new(),
            holds_span: None,
            is_chart: false,
            is_key: false,
        }
    }

    /// Whether this box is an invisible borderless layout subgrid (`surface = "none"` on a
    /// container).
    #[must_use]
    pub fn is_borderless_group(&self) -> bool {
        self.container.is_some()
            && self
                .surface
                .as_ref()
                .is_some_and(|s| s.value == Surface::None)
    }

    /// Whether it says `shape = "text"`: words without a box.
    #[must_use]
    pub fn asks_words(&self) -> bool {
        let name = self.style.as_ref().filter(|_| self.by_shape);
        name.is_some_and(|name| name.value.as_str() == BoxShape::Text.name())
    }
}

/// A side of a box ([source and kit RFC, "Overrides"]).
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    /// Top.
    N,
    /// Right.
    E,
    /// Bottom.
    S,
    /// Left.
    W,
}

/// A share of a side, from its left or top end: `1/3` ([source and kit RFC, "Overrides"]).
/// At most 1, with a denominator of at least 1.
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fraction {
    numerator: u16,
    denominator: u16,
}

impl Fraction {
    /// The fraction, or `None` when the denominator is 0 or the value is above 1.
    #[must_use]
    pub fn new(numerator: u16, denominator: u16) -> Option<Fraction> {
        (denominator > 0 && numerator <= denominator).then_some(Fraction {
            numerator,
            denominator,
        })
    }

    /// The numerator.
    #[must_use]
    pub fn numerator(self) -> u16 {
        self.numerator
    }

    /// The denominator, at least 1.
    #[must_use]
    pub fn denominator(self) -> u16 {
        self.denominator
    }
}

/// Where on its side a port is ([source and kit RFC, "Overrides"]).
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PortAt {
    /// `"e"`: layout chooses.
    Auto,
    /// `"e:1/3"`.
    Fraction(Fraction),
    /// `"n:+12"`: from the middle of the side, positive to the right or downwards.
    Offset(i32),
}

/// `from_port` or `to_port` ([source and kit RFC, "Overrides"]).
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Port {
    /// The side.
    pub side: Side,
    /// The place on it.
    pub at: PortAt,
}

/// The way around or through the grid that holds both ends of an edge ([source and kit RFC,
/// "Overrides"]). For a self-loop, the side the loop is on.
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lane {
    /// Outside, above the grid.
    Above,
    /// Outside, below the grid.
    Below,
    /// Outside, to the left.
    Left,
    /// Outside, to the right.
    Right,
    /// `row:n`: the gap after row `n`, counted from 1.
    Row(NonZeroUsize),
    /// `column:n`: the gap after column `n`, counted from 1.
    Column(NonZeroUsize),
}

/// One `[[edge]]` ([source and kit RFC, "Rules of the format" and "Overrides"]). `from` equal
/// to `to` is a self-loop.
///
/// [source and kit RFC, "Rules of the format" and "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EdgeDecl {
    /// The `[[edge]]` table itself; its path is `edge[n]`.
    pub span: Span,
    /// A name to report the edge by.
    pub id: Option<Located<Name>>,
    /// The box it leaves.
    pub from: Located<Name>,
    /// The box it enters.
    pub to: Located<Name>,
    /// The row of `from` it leaves, where the end names one.
    pub from_row: Option<Located<String>>,
    /// The row of `to` it enters.
    pub to_row: Option<Located<String>>,
    /// Whether a row states the edge, by `->`, and not an `[[edge]]` table: every key it has is
    /// its row's.
    pub by_row: bool,
    /// The text; lines are separated by `\n`.
    pub label: Option<Located<String>>,
    /// A short text beside the line next to its start.
    pub from_label: Option<Located<String>>,
    /// The same next to its end.
    pub to_label: Option<Located<String>>,
    /// A kit colour role. Absent, layout chooses.
    pub color: Option<Located<Name>>,
    /// A kit edge style.
    pub style: Option<Located<Name>>,
    /// A kit text role for the label.
    pub text: Option<Located<Name>>,
    /// Where it leaves.
    pub from_port: Option<Located<Port>>,
    /// Where it arrives.
    pub to_port: Option<Located<Port>>,
    /// The head at `from`: absent or `None`, there is none.
    pub from_head: Option<Located<Option<HeadKind>>>,
    /// The head at `to`: absent, the edge style's; `None`, there is none.
    pub to_head: Option<Located<Option<HeadKind>>>,
    /// The way around.
    pub lane: Option<Located<Lane>>,
    /// Edges of one trunk that share an end may run as one line.
    pub trunk: Option<Located<Name>>,
    /// Waypoints in scene coordinates.
    pub via: Option<Located<Vec<Point>>>,
    /// The leg of the route that carries the label, counted from 1.
    pub label_at: Option<Located<NonZeroUsize>>,
    /// A nudge of the label.
    pub label_offset: Option<Located<Point>>,
    /// The first frame the edge is in, as written.
    pub reveal: Option<Located<u8>>,
    /// Whether this edge's labels wrap automatically; overrides `[figure].wrap`.
    pub wrap: Option<Located<bool>>,
    /// Connector geometry style (`ortho`, `curve`, `direct`).
    pub route: Option<Located<RouteStyle>>,
    /// Multi-edge join style (`separate`, `trunk`, `whisker`).
    pub join: Option<Located<JoinStyle>>,
    /// True for quiet structural ties (`--` in `edges = '''...'''`).
    pub quiet: bool,
}

impl EdgeDecl {
    /// An edge between two boxes and nothing else.
    #[must_use]
    pub fn new(span: Span, from: Located<Name>, to: Located<Name>) -> EdgeDecl {
        EdgeDecl {
            span,
            id: None,
            from,
            to,
            from_row: None,
            to_row: None,
            by_row: false,
            label: None,
            from_label: None,
            to_label: None,
            color: None,
            style: None,
            text: None,
            from_port: None,
            to_port: None,
            from_head: None,
            to_head: None,
            lane: None,
            trunk: None,
            via: None,
            label_at: None,
            label_offset: None,
            reveal: None,
            wrap: None,
            route: None,
            join: None,
            quiet: false,
        }
    }

    /// The row one end names: of `to` when `target`, else of `from`.
    #[must_use]
    pub fn row(&self, target: bool) -> Option<&str> {
        let row = if target { &self.to_row } else { &self.from_row };
        row.as_ref().map(|row| row.value.as_str())
    }

    /// The path of the entry when this edge comes from a list in `from` or `to`
    /// (`edge[0].to[1]` or `edge[0].from[1]`), or `None` for a single-end edge.
    #[must_use]
    pub fn list_entry(&self) -> Option<&str> {
        if self.to.path.ends_with(']') {
            Some(self.to.path.as_str())
        } else if self.from.path.ends_with(']') {
            Some(self.from.path.as_str())
        } else {
            None
        }
    }

    /// The path of the `[[edge]]` table that states this edge (`edge[0]`), or `None` for a
    /// row-stated edge or one built without a source path.
    #[must_use]
    pub fn table_path(&self) -> Option<&str> {
        if self.by_row {
            return None;
        }
        self.from
            .path
            .strip_suffix(".from")
            .or_else(|| self.to.path.strip_suffix(".to"))
            .filter(|p| p.starts_with("edge[") && p.ends_with(']'))
    }
}

/// A geometry rule an author may excuse: the kernel's rules G001 to G009 ([kernel RFC,
/// "Checker semantics"]; [source and kit RFC, "Declared exceptions"]).
///
/// [kernel RFC, "Checker semantics"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#checker-semantics
/// [source and kit RFC, "Declared exceptions"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#declared-exceptions
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AllowedRule(Rule);

impl AllowedRule {
    /// The rule of a code, or `None` for a code that cannot be excused.
    #[must_use]
    pub fn from_code(code: Code) -> Option<AllowedRule> {
        [
            Rule::OutsideCanvas,
            Rule::OutsideParent,
            Rule::BoxOverlap,
            Rule::LabelOverflow,
            Rule::LabelCollision,
            Rule::EdgeThroughBox,
            Rule::EdgeOverlap,
            Rule::EdgeOverLabel,
            Rule::RouteBroken,
            Rule::LabelOnStroke,
        ]
        .into_iter()
        .find(|&rule| Code::of_rule(rule) == code)
        .map(AllowedRule)
    }

    /// The kernel rule; never `UnusedAllow`.
    #[must_use]
    pub fn rule(self) -> Rule {
        self.0
    }
}

/// One `[[allow]]` ([source and kit RFC, "Declared exceptions"]; decision D4). Its items are
/// not checked against the figure: one that matches nothing is A001, found after the check.
///
/// [source and kit RFC, "Declared exceptions"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#declared-exceptions
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AllowDecl {
    /// `n` of `allow[n]`.
    pub index: usize,
    /// The `[[allow]]` table itself; its path is `allow[n]`.
    pub span: Span,
    /// The excused rule.
    pub rule: Located<AllowedRule>,
    /// The item it is about. An edge id is resolved to [`ItemRef::Edge`] and its like.
    pub first: Located<ItemRef>,
    /// The other item, for a rule about a pair.
    pub second: Option<Located<ItemRef>>,
    /// Why.
    pub reason: Located<String>,
}

/// One `[[allow]]` of a warning ([accepted warnings RFC]). It excuses every warning of its code
/// about exactly its items.
///
/// [accepted warnings RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-accepted-warnings.md
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WarningAllow {
    /// `n` of `allow[n]`.
    pub index: usize,
    /// The `[[allow]]` table itself.
    pub span: Span,
    /// The excused warning.
    pub code: Located<Code>,
    /// Its subjects as the report names them: the `id` of each, or its `path` where it has none.
    pub items: Vec<Located<String>>,
    /// Why.
    pub reason: Located<String>,
    /// For a reading rule, the largest measured value accepted (in sub-units).
    pub max: Option<Located<i32>>,
}

impl WarningAllow {
    /// Whether this is an exception for `found`: its code, and all its subjects in any order.
    #[must_use]
    pub fn names(&self, found: &Diagnostic) -> bool {
        if found.code() != self.code.value {
            return false;
        }
        let subjects = found.subjects.iter();
        let mut had: Vec<&str> = subjects
            .filter_map(|s| s.id.as_deref().or(s.path.as_deref()))
            .collect();
        let mut named: Vec<&str> = self.items.iter().map(|i| i.value.as_str()).collect();
        had.sort_unstable();
        named.sort_unstable();
        had == named
    }

    /// Whether this exception accepts `found`: it names `found` and, for a reading rule, states
    /// a `max` at least as large as the finding's primary measured value.
    #[must_use]
    pub fn accepts(&self, found: &Diagnostic) -> bool {
        if !self.names(found) {
            return false;
        }
        if !self.code.value.is_reading_rule() {
            return true;
        }
        let Some(max) = &self.max else {
            return false;
        };
        let Some((_, measured)) = found.measurements.iter().next() else {
            return false;
        };
        measured.0 <= max.value
    }
}

/// `[figure.target]`: where the figure will be shown ([source and kit RFC, "Overrides"]), a
/// printed page, a screen, or both. Lengths are fixed-point numbers of 1024 to one, so the tests
/// of type size hold them unchanged. At least one of the two is there.
///
/// [source and kit RFC, "Overrides"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#overrides
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Target {
    /// `width_mm` and `min_pt`.
    pub print: Option<PrintTarget>,
    /// `width_px` and `min_px`.
    pub screen: Option<ScreenTarget>,
}

/// A printed page (theorem T6): `em * mm * 720 >= min_pt * width * 254`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PrintTarget {
    /// The placed width in millimetres.
    pub width_mm: Located<i32>,
    /// The smallest type allowed there, in points.
    pub min_pt: Located<i32>,
}

/// A page on a screen, a README's column for one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScreenTarget {
    /// The width in pixels that the page gives a figure.
    pub width_px: Located<i32>,
    /// The smallest type allowed there, in pixels; without it the kit's is a matter of taste.
    pub min_px: Option<Located<i32>>,
}

/// What colour an edge takes when it names none of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum EdgeColor {
    /// The kit's neutral colour (`slate` in the built-in kit).
    #[default]
    Neutral,
    /// The colour of the box the edge enters (the 0.4.0 rule).
    Target,
    /// The colour of the box the edge leaves.
    Source,
}

/// One `[[key]]` entry: a swatch of a colour, line style, border or shape, with its label.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KeyDecl {
    /// The `[[key]]` table itself; its path is `key[n]`.
    pub span: Span,
    /// What the entry explains.
    pub label: Located<String>,
    /// A kit colour role or `[colors]` name.
    pub color: Option<Located<Name>>,
    /// An edge style (`"solid"`, `"dashed"`, `"dotted"`, `"thick"`, or another edge style).
    pub style: Option<Located<Name>>,
    /// A box border (`"dashed"`, `"dotted"`, `"thick"`, or another border).
    pub border: Option<Located<Name>>,
    /// A box shape (any [`BoxShape`] except [`BoxShape::Text`]).
    pub shape: Option<Located<BoxShape>>,
    /// Optional box emphasis role matched by this key swatch (`primary` / `quiet`).
    pub role: Option<Located<BoxRole>>,
    /// Optional visual surface matched by this key swatch (`card` / `tint` / `solid` / `wash`).
    pub surface: Option<Located<Surface>>,
}

/// Everything a figure file says, before [`Figure::new`] has checked it ([source and kit RFC,
/// "A figure"]).
///
/// [source and kit RFC, "A figure"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-figure
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FigureParts {
    /// The file name as reported.
    pub file: String,
    /// The source's lines, so that any stage can point into it.
    pub lines: LineIndex,
    /// Drawn at the top and given to the SVG.
    pub title: Option<Located<String>>,
    /// Quiet narrative thesis line drawn directly beneath `title`.
    pub subtitle: Option<Located<String>>,
    /// The description given to the SVG.
    pub alt: Option<Located<String>>,
    /// The kit, by name or directory; the built-in one when absent.
    pub kit: Option<Located<String>>,
    /// The kit theme.
    pub theme: Option<Located<String>>,
    /// What colour an edge takes when it states no `color`.
    pub edge_color: Option<Located<EdgeColor>>,
    /// The figure's grid.
    pub grid: Grid,
    /// Every box, in source order.
    pub boxes: Vec<BoxDecl>,
    /// Every edge, in source order.
    pub edges: Vec<EdgeDecl>,
    /// Non-hierarchical backdrop zones (`[zone.<id>]`), in source order.
    pub zones: Vec<ZoneDecl>,
    /// Exterior box-anchored captions (`[callout.<id>]`), in source order.
    pub callouts: Vec<CalloutDecl>,
    /// The figure key entries, in source order.
    pub key: Vec<KeyDecl>,
    /// Legend card presentation metadata (`[key]`).
    pub key_card: KeyCard,
    /// The declared exceptions of geometry findings, in source order.
    pub allows: Vec<AllowDecl>,
    /// The declared exceptions of warnings, in source order.
    pub warning_allows: Vec<WarningAllow>,
    /// The declared print size.
    pub target: Option<Target>,
    /// Text between dollar signs is math ([math RFC]).
    ///
    /// [math RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-math.md
    pub math: bool,
    /// The figure's own colours, `[colors]`, in source order.
    pub colors: Vec<StatedColor>,
    /// Whether labels wrap automatically at the kit's `wrap_width`; absent, `true`.
    pub wrap: Option<Located<bool>>,
    /// Primary reading direction hint (`right` or `down`) for `tympan arrange` (`#42`).
    pub flow: Option<Located<FlowDir>>,
    /// Hermetic imported pack specs (`[figure].imports`).
    pub imports: Vec<ImportSpec>,
    /// Resolved custom parametric shapes from kits or imported packs.
    pub shapes: BTreeMap<Name, ShapeTemplate>,
    /// Transitive SHA-256 digest of all imported packs (empty when no packs were imported).
    pub imports_digest: String,
}

/// A parsed diagram whose `areas` may be absent or incomplete, ready for `tympan arrange` (`#42`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UnarrangedFigure {
    /// The parsed figure parts (note: `parts.grid` is a placeholder when `!has_figure_areas`).
    pub parts: FigureParts,
    /// Whether `[figure]` explicitly stated `areas`.
    pub has_figure_areas: bool,
    /// Source span of the `[figure]` table header/body, for inserting `areas`.
    pub figure_span: Span,
    /// Embedded `[chart.<id>]` tables, if any.
    pub embedded_charts: Vec<Chart>,
}

/// One entry of `[colors]`: a name and the colour it stands for, as written ([kit format,
/// "[colors]"]).
///
/// [kit format, "[colors]"]: https://github.com/tympan-dev/tympan/blob/main/docs/spec/kit.md#colors
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StatedColor {
    /// The name `color` writes.
    pub name: Located<Name>,
    /// `#RRGGBB` or `oklch(L C H)`; the kit reads it.
    pub value: Located<String>,
}

/// A structural fault of a figure ([source and kit RFC, "Rules of the format"]). Grids are
/// named by their container, `None` for the figure's.
///
/// [source and kit RFC, "Rules of the format"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#rules-of-the-format
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FigureError {
    /// Two boxes have this id.
    DuplicateBox(Name),
    /// Two edges have the id of `edges[n]`, or a box has it.
    DuplicateEdgeId(usize),
    /// An area names a box that is not declared.
    UndeclaredArea {
        /// The grid.
        grid: Option<Name>,
        /// The name in it.
        name: Name,
    },
    /// The box is in no grid that the figure's grid leads to.
    NotPlaced(Name),
    /// The box is named in two grids.
    PlacedTwice(Name),
    /// `edges[n]` ends on a box that is not declared.
    UnknownEndpoint(usize),
    /// An end of `edges[n]` names a row that its box does not have.
    UnknownRow(usize),
    /// A list of tracks or gaps does not have one entry per track or gap.
    TrackCount(Option<Name>),
    /// `align_with` on a box names a box that is not declared.
    UnknownAlignWith(Name),
}

/// The frame each box and edge of a figure is first in ([`Figure::frames`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Frames {
    /// Of every box.
    pub boxes: BTreeMap<Name, u8>,
    /// Of every edge, in the figure's order.
    pub edges: Vec<u8>,
}

impl Frames {
    /// How many frames there are: the last number.
    #[must_use]
    pub fn count(&self) -> u8 {
        let all = self.boxes.values().chain(&self.edges);
        all.copied().max().unwrap_or(1)
    }

    /// The first frame an item is in. The title, and what is not of a diagram, is in every one.
    #[must_use]
    pub fn of(&self, item: &ItemRef) -> u8 {
        match item {
            ItemRef::Box(name)
            | ItemRef::BoxLabel(name)
            | ItemRef::BoxNote(name)
            | ItemRef::Row(name, ..)
            | ItemRef::Chart(name, _) => self.boxes.get(name).copied().unwrap_or(1),
            ItemRef::Edge(n)
            | ItemRef::EdgeLabel(n)
            | ItemRef::EndLabel(n, _)
            | ItemRef::EdgeMark(n) => self.edges.get(*n).copied().unwrap_or(1),
            ItemRef::Figure | ItemRef::Step(_) | ItemRef::Sequence | ItemRef::Key(..) => 1,
        }
    }
}

/// A figure whose structure holds ([source and kit RFC, "Rules of the format"]).
///
/// [source and kit RFC, "Rules of the format"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#rules-of-the-format
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Figure {
    parts: FigureParts,
    /// Box id to its index in `boxes`.
    index: BTreeMap<Name, usize>,
    /// Box id to the container it is in; boxes of the figure's grid are absent.
    parents: BTreeMap<Name, Name>,
    /// Every `[chart.<id>]` of the figure, in source order.
    charts: Vec<Chart>,
    /// True only when the figure is a standalone single chart without `areas`.
    standalone_chart: bool,
    /// The sequence of a figure that is one.
    sequence: Option<Sequence>,
    /// The timeline of a figure that is one: a kind of chart with a place of its own.
    timeline: Option<Timeline>,
    /// What each edge is called.
    edge_ids: Vec<EdgeId>,
}

impl Deref for Figure {
    type Target = FigureParts;

    fn deref(&self) -> &FigureParts {
        &self.parts
    }
}

impl Figure {
    /// Whether automatic wrapping is enabled for this figure (`true` unless `wrap = false`).
    #[must_use]
    pub fn wraps(&self) -> bool {
        self.parts.wrap.as_ref().is_none_or(|w| w.value)
    }

    /// Checks the structure.
    ///
    /// # Errors
    ///
    /// Every [`FigureError`] found.
    pub fn new(parts: FigureParts) -> Result<Figure, Vec<FigureError>> {
        let mut errors = Vec::new();
        let mut index = BTreeMap::new();
        for (i, decl) in parts.boxes.iter().enumerate() {
            if index.insert(decl.name.value.clone(), i).is_some() {
                errors.push(FigureError::DuplicateBox(decl.name.value.clone()));
            }
        }

        // Walk the grids from the figure's: a box is reached once, or something is wrong.
        let mut parents = BTreeMap::new();
        let mut reached = BTreeSet::new();
        let mut grids: Vec<(Option<&Name>, &Grid)> = vec![(None, &parts.grid)];
        while let Some((container, grid)) = grids.pop() {
            if !grid.counts_match() {
                errors.push(FigureError::TrackCount(container.cloned()));
            }
            for area in grid.areas.value.areas() {
                let name = &area.name;
                let Some(decl) = index.get(name).and_then(|&i| parts.boxes.get(i)) else {
                    errors.push(FigureError::UndeclaredArea {
                        grid: container.cloned(),
                        name: name.clone(),
                    });
                    continue;
                };
                if !reached.insert(name.clone()) {
                    errors.push(FigureError::PlacedTwice(name.clone()));
                    continue;
                }
                if let Some(container) = container {
                    parents.insert(name.clone(), container.clone());
                }
                if let Some(inner) = &decl.container {
                    grids.push((Some(&decl.name.value), &inner.grid));
                }
            }
        }
        for decl in &parts.boxes {
            if !reached.contains(&decl.name.value) {
                errors.push(FigureError::NotPlaced(decl.name.value.clone()));
            }
            if let Some(aw) = &decl.align_with {
                for target in [&aw.x, &aw.y].into_iter().flatten() {
                    if !index.contains_key(&target.value) {
                        errors.push(FigureError::UnknownAlignWith(decl.name.value.clone()));
                    }
                }
            }
        }

        let mut ids = BTreeSet::new();
        for (n, edge) in parts.edges.iter().enumerate() {
            if let Some(id) = &edge.id
                && (index.contains_key(&id.value) || !ids.insert(&id.value))
            {
                errors.push(FigureError::DuplicateEdgeId(n));
            }
            if !index.contains_key(&edge.from.value) || !index.contains_key(&edge.to.value) {
                errors.push(FigureError::UnknownEndpoint(n));
            }
            let missing = [(&edge.from, &edge.from_row), (&edge.to, &edge.to_row)]
                .into_iter()
                .filter_map(|(end, row)| Some((end, row.as_ref()?)))
                .any(|(end, row)| {
                    let decl = index.get(&end.value).and_then(|&i| parts.boxes.get(i));
                    decl.is_some_and(|decl| {
                        let in_table = decl
                            .table
                            .as_ref()
                            .and_then(|t| t.row(&row.value))
                            .is_some();
                        let in_slots = decl.slots.as_ref().is_some_and(|s| s.has_slot(&row.value));
                        !in_table && !in_slots
                    })
                });
            if missing {
                errors.push(FigureError::UnknownRow(n));
            }
        }

        if errors.is_empty() {
            Ok(Figure {
                edge_ids: edge_ids(&parts.edges),
                parts,
                index,
                parents,
                charts: Vec::new(),
                standalone_chart: false,
                sequence: None,
                timeline: None,
            })
        } else {
            Err(errors)
        }
    }

    /// The figure with its chart: a figure that is one standalone chart and has no boxes.
    #[must_use]
    pub fn with_chart(mut self, chart: Chart) -> Figure {
        self.charts = vec![chart];
        self.standalone_chart = true;
        self
    }

    /// The figure with embedded charts arranged in its `areas`.
    #[must_use]
    pub fn with_embedded_charts(mut self, charts: Vec<Chart>) -> Figure {
        self.charts = charts;
        self.standalone_chart = false;
        self
    }

    /// The chart, when the figure is one standalone chart.
    #[must_use]
    pub fn chart(&self) -> Option<&Chart> {
        self.standalone_chart.then(|| self.charts.first()).flatten()
    }

    /// Every chart of the figure, whether standalone or embedded in a diagram.
    #[must_use]
    pub fn charts(&self) -> &[Chart] {
        &self.charts
    }

    /// The charts embedded inside a diagram's `areas` (empty for a standalone chart figure).
    #[must_use]
    pub fn embedded_charts(&self) -> &[Chart] {
        if self.standalone_chart {
            &[]
        } else {
            &self.charts
        }
    }

    /// The chart with id `name`, if this figure has one.
    #[must_use]
    pub fn chart_named(&self, name: &Name) -> Option<&Chart> {
        self.charts.iter().find(|c| c.name.value == *name)
    }

    /// First kernel stroke group index assigned to the chart `name`.
    #[must_use]
    pub fn chart_group_base(&self, name: &Name) -> Option<usize> {
        let mut base = 0_usize;
        for chart in &self.charts {
            if chart.name.value == *name {
                return Some(base);
            }
            base = base.saturating_add(chart.stroke_groups());
        }
        None
    }

    /// Resolves a kernel stroke group index to its owning chart and local group index.
    #[must_use]
    pub fn chart_for_group(&self, group: usize) -> Option<(&Chart, usize)> {
        let mut base = 0_usize;
        for chart in &self.charts {
            let count = chart.stroke_groups();
            let end = base.saturating_add(count);
            if group >= base && group < end {
                return Some((chart, group.saturating_sub(base)));
            }
            base = end;
        }
        None
    }

    /// The figure with its sequence: a figure that is one, whose participants are in the
    /// sequence and not among [`FigureParts::boxes`].
    #[must_use]
    pub fn with_sequence(mut self, sequence: Sequence) -> Figure {
        self.sequence = Some(sequence);
        self
    }

    /// The sequence, when the figure is one.
    #[must_use]
    pub fn sequence(&self) -> Option<&Sequence> {
        self.sequence.as_ref()
    }

    /// The figure with its timeline: a figure that is one, which has no boxes.
    #[must_use]
    pub fn with_timeline(mut self, timeline: Timeline) -> Figure {
        self.timeline = Some(timeline);
        self
    }

    /// The timeline, when the figure is one.
    #[must_use]
    pub fn timeline(&self) -> Option<&Timeline> {
        self.timeline.as_ref()
    }

    /// The parts, to change and check again.
    #[must_use]
    pub fn into_parts(self) -> FigureParts {
        self.parts
    }

    /// The first exception that excuses the warning `found`.
    #[must_use]
    pub fn accepting(&self, found: &Diagnostic) -> Option<&WarningAllow> {
        self.parts
            .warning_allows
            .iter()
            .find(|allow| allow.accepts(found))
    }

    /// Cuts a list of warnings to the first `most` that no exception excuses, and keeps each one
    /// that an exception does: a warning past the cap would leave its exception unused.
    pub fn keep_most(&self, found: &mut Vec<Diagnostic>, most: usize) {
        let mut shown = 0_usize;
        found.retain(|d| {
            if self.accepting(d).is_some() {
                return true;
            }
            shown = shown.saturating_add(1);
            shown <= most
        });
    }

    /// The box of this id.
    #[must_use]
    pub fn box_named(&self, name: &Name) -> Option<&BoxDecl> {
        match self.index.get(name) {
            Some(&at) => self.parts.boxes.get(at),
            // A sequence's participants are boxes that are not on a grid.
            None => self
                .sequence
                .as_ref()
                .and_then(|s| s.participants.iter().find(|p| p.name.value == *name)),
        }
    }

    /// The container a box is in; `None` for a box of the figure's grid.
    #[must_use]
    pub fn parent_of(&self, name: &Name) -> Option<&Name> {
        self.parents.get(name)
    }

    /// What edge `n` is called, and whether an edge written above it could rename it.
    #[must_use]
    pub fn edge_id(&self, n: usize) -> Option<&EdgeId> {
        self.edge_ids.get(n)
    }

    /// The id a report gives an item: its `Display` form, with an edge's id ([`edge_ids`]) in
    /// place of `edge[n]`.
    #[must_use]
    pub fn report_id(&self, item: &ItemRef) -> String {
        let named = |n: &usize, suffix: &str| match self.edge_ids.get(*n) {
            Some(id) => format!("{}{suffix}", id.text),
            None => item.to_string(),
        };
        let timed = |name: &Name, n: &usize, suffix: &str| {
            let found = self.timeline.as_ref().and_then(|t| t.items.get(*n));
            found.map_or_else(
                || item.to_string(),
                |found| format!("{name}.{}{suffix}", found.id),
            )
        };
        let arrow = |n: usize, suffix: &str| {
            let timeline = self.timeline.as_ref()?;
            let (from, to) = *timeline.arrows().get(n)?;
            let (from, to) = (timeline.items.get(from)?, timeline.items.get(to)?);
            let name = &timeline.name.value;
            Some(format!("{name}.{}>{name}.{}{suffix}", from.id, to.id))
        };
        match item {
            ItemRef::Edge(n) if self.timeline.is_some() => {
                arrow(*n, "").unwrap_or_else(|| item.to_string())
            }
            ItemRef::EdgeMark(n) if self.timeline.is_some() => {
                arrow(*n, ".mark").unwrap_or_else(|| item.to_string())
            }
            ItemRef::Chart(name, ChartPart::Item(n)) => timed(name, n, ""),
            ItemRef::Chart(name, ChartPart::ItemLabel(n)) => timed(name, n, ".label"),
            ItemRef::Edge(n) => named(n, ""),
            ItemRef::EdgeLabel(n) => named(n, ".label"),
            ItemRef::EndLabel(n, false) => named(n, ".from_label"),
            ItemRef::EndLabel(n, true) => named(n, ".to_label"),
            ItemRef::EdgeMark(n) => named(n, ".mark"),
            ItemRef::Step(n) => self
                .sequence
                .as_ref()
                .and_then(|s| s.steps.get(*n))
                .map_or_else(|| item.to_string(), |step| step.id.clone()),
            ItemRef::Figure
            | ItemRef::Box(_)
            | ItemRef::BoxLabel(_)
            | ItemRef::BoxNote(_)
            | ItemRef::Row(..)
            | ItemRef::Chart(..)
            | ItemRef::Sequence
            | ItemRef::Key(..) => item.to_string(),
        }
    }

    /// The frame each box and edge is first in ([frames RFC]); `None` if the figure states no
    /// `reveal`, and so is one picture. What a box holds is no earlier than the box, and an edge
    /// no earlier than both its ends, whatever they state.
    ///
    /// [frames RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-frames.md
    #[must_use]
    pub fn frames(&self) -> Option<Frames> {
        let stated = self.parts.boxes.iter().any(|b| b.reveal.is_some())
            || self.parts.edges.iter().any(|e| e.reveal.is_some());
        if !stated {
            return None;
        }
        let own = |name: &Name| {
            let decl = self.index.get(name).and_then(|&n| self.parts.boxes.get(n));
            decl.and_then(|b| b.reveal.as_ref()).map_or(1, |r| r.value)
        };
        let boxes: BTreeMap<Name, u8> = self
            .parts
            .boxes
            .iter()
            .map(|decl| {
                let name = &decl.name.value;
                let holders =
                    std::iter::successors(self.parents.get(name), |of| self.parents.get(*of));
                // Containers are never deeper than the boxes there are.
                let most = holders.take(self.parts.boxes.len()).map(own).max();
                (name.clone(), own(name).max(most.unwrap_or(1)))
            })
            .collect();
        let edges = self
            .parts
            .edges
            .iter()
            .map(|edge| {
                let of = |name: &Name| boxes.get(name).copied().unwrap_or(1);
                let own = edge.reveal.as_ref().map_or(1, |r| r.value);
                own.max(of(&edge.from.value)).max(of(&edge.to.value))
            })
            .collect();
        Some(Frames { boxes, edges })
    }

    /// Where the source states edge `n`: its table `edge[k]`, its list entry `edge[k].to[i]` or
    /// `edge[k].from[i]`, or the table of the box whose row refers to another.
    #[must_use]
    pub fn edge_path(&self, n: usize) -> String {
        let Some(edge) = self.parts.edges.get(n) else {
            return format!("edge[{n}]");
        };
        if edge.by_row {
            edge.from.path.clone()
        } else if let Some(entry) = edge.list_entry() {
            entry.to_owned()
        } else if let Some(table) = edge.table_path() {
            table.to_owned()
        } else {
            format!("edge[{n}]")
        }
    }

    /// A diagnostic subject pointing at a place in this figure's source
    /// ([diagnostics RFC, "The report"]).
    ///
    /// [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
    #[must_use]
    pub fn subject(&self, item: Option<&ItemRef>, path: &str, span: Span) -> Subject {
        Subject {
            id: item.map(|item| self.report_id(item)),
            path: Some(path.to_owned()),
            file: self.parts.file.clone(),
            location: Some(Location::new(&self.parts.lines, span)),
        }
    }
}
