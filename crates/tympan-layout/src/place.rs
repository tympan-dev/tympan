//! From the figure to where everything is: measure every caption once, then size the grids
//! from the innermost out and place them from the outermost in. Arranging again with a larger
//! [`Demand`] reshapes no text.

use std::borrow::Cow;
use std::collections::BTreeMap;

use tympan_kernel::scene::{CANVAS_LIMIT, ITEM_LIMIT};
use tympan_kernel::tracks::Placed as Track;
use tympan_kernel::{Rect, SUBUNITS_PER_UNIT};
use tympan_model::breaks;
use tympan_model::cloud;
use tympan_model::diag::{Code, Diagnostic, Measurements, Units};
use tympan_model::figure::{
    Align, Area, BoxContentKind, BoxDecl, BoxRole, CalloutDecl, Figure, Grid, Heading, KeyDecl,
    Side, Surface, TrackSpec, ZoneDecl,
};
use tympan_model::geom::Insets;
use tympan_model::id::{ItemRef, KeyPart, Name};
use tympan_model::kit::{BoxStyle, ColorRole, FontId, Kit, Symbol, TextStyle};
use tympan_model::near;
use tympan_model::outline::BoxShape;
use tympan_model::shape_pack;
use tympan_model::span::Located;
use tympan_model::text::{Measure, TextError};

use crate::block::{Caption, Flush, add, even_up, floor_whole, half, rect, sub, to_i32, up_whole};
use crate::draw;
use crate::grid::{AxisError, Demand, Extent, GridDemand, Tracks, axis, gaps, open_gaps};
use crate::labels::Text;
use crate::search;
use crate::slots::SetSlots;
use crate::table::SetTable;
use crate::{of_file, overrides};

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

/// One box with its roles looked up and its text shaped.
pub(crate) struct MeasuredBox<'a> {
    pub decl: &'a BoxDecl,
    /// The style, with the box's own `border`.
    pub style: BoxStyle,
    pub color: ColorRole,
    /// Whether the box or its style names a colour.
    pub coloured: bool,
    pub caption: Caption,
    pub symbol: Option<&'a Symbol>,
    pub symbol_width: i64,
    pub symbol_height: i64,
    /// Between the symbol and the caption.
    pub symbol_gap: i64,
    /// The rows of a table, whose head is the caption.
    pub table: Option<SetTable>,
    /// The rows of a unified `slots` compartment card (`#88`).
    pub slots: Option<SetSlots>,
    /// Optional quiet footer caption inside the bottom of a box/container (`#426`).
    pub footer: Option<Caption>,
    /// Pre-measured content rectangle `(width, height)` for an embedded chart box or grid-placed
    /// `[key]` legend card.
    pub chart_content: Option<(i64, i64)>,
}

impl MeasuredBox<'_> {
    /// How far words without a box hang out of their cell at the side they are flush with, left
    /// and right: their side padding, so that the words and not the air round them line up with
    /// the boxes of the column. That air is still theirs: the checker judges the whole frame.
    pub(crate) fn hang(&self) -> (i64, i64) {
        if self.style.shape == BoxShape::Text {
            let padding = self.style.padding;
            (i64::from(padding.left), i64::from(padding.right))
        } else {
            (0, 0)
        }
    }

    /// The symbol and caption side by side, a whole table/slots card, or an embedded chart's
    /// content rect.
    pub(crate) fn head(&self) -> (i64, i64) {
        if let Some(content) = self.chart_content {
            return content;
        }
        if let Some(table) = &self.table {
            return (table.width, table.height);
        }
        if let Some(slots) = &self.slots {
            return (slots.width, slots.height);
        }
        let mut w = add(add(self.symbol_width, self.symbol_gap), self.caption.width);
        let mut h = self.caption.height.max(self.symbol_height);
        if self.decl.container.is_none()
            && let Some(foot) = &self.footer
            && !foot.is_empty()
        {
            w = w.max(foot.width);
            h = add(add(h, 6 * i64::from(SUBUNITS_PER_UNIT)), foot.height);
        }
        (w, h)
    }

    /// Bottom footer band height reserved inside a container (`0` when no footer).
    pub(crate) fn footer_band(&self) -> i64 {
        match &self.footer {
            Some(f) if !f.is_empty() => add(up_whole(f.height), 8 * i64::from(SUBUNITS_PER_UNIT)),
            _ => 0,
        }
    }

    /// Whether a container's heading is at its bottom edge.
    pub(crate) fn heading_below(&self) -> bool {
        let container = self.decl.container.as_ref();
        let heading = container.and_then(|c| c.heading.as_ref());
        matches!(
            heading.map(|h| h.value),
            Some(Heading::Sw | Heading::S | Heading::Se)
        )
    }
}

/// What a `[[key]]` entry draws beside its label.
pub(crate) enum KeySwatch {
    /// A short horizontal line sample (`style` set).
    Line {
        stroke: i32,
        dash: Option<(i32, i32)>,
    },
    /// A small box swatch (`color`, `border`, or `shape` without `style`).
    Box { style: BoxStyle, shape: BoxShape },
}

/// One `[[key]]` entry with its roles looked up and its label shaped.
pub(crate) struct MeasuredKey {
    pub swatch: KeySwatch,
    pub color: ColorRole,
    pub caption: Caption,
}

/// One `[zone.<id>]` backdrop with its colours and captions resolved (`#426`).
pub(crate) struct MeasuredZone<'a> {
    pub decl: &'a ZoneDecl,
    pub color: ColorRole,
    pub filled: bool,
    pub border: Option<tympan_model::kit::BorderStyle>,
    pub label: Option<Caption>,
    pub footer: Option<Caption>,
}

/// One `[callout.<id>]` anchored caption with its text shaped (`#426`).
pub(crate) struct MeasuredCallout<'a> {
    pub decl: &'a CalloutDecl,
    pub color: ColorRole,
    pub caption: Caption,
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

impl<'a> Measured<'a> {
    pub(crate) fn new(
        figure: &'a Figure,
        kit: &'a Kit,
        measure: &dyn Measure,
    ) -> Result<Measured<'a>, Vec<Diagnostic>> {
        Self::new_with_charts(figure, kit, measure, &BTreeMap::new())
    }

    pub(crate) fn new_with_charts(
        figure: &'a Figure,
        kit: &'a Kit,
        measure: &dyn Measure,
        charts: &BTreeMap<Name, (i32, i32)>,
    ) -> Result<Measured<'a>, Vec<Diagnostic>> {
        let mut found = Vec::new();

        let mut grids = vec![(None, &figure.grid)];
        let mut next = 0;
        while let Some(&(_, grid)) = grids.get(next) {
            for area in grid.areas.value.areas() {
                if let Some(decl) = figure.box_named(&area.name)
                    && let Some(inner) = &decl.container
                {
                    grids.push((Some(&decl.name.value), &inner.grid));
                }
            }
            next = next.saturating_add(1);
        }

        // The title, then an item for each box, label, note and word of a table, and for each edge's label.
        let items = figure.boxes.iter().fold(1_usize, |n, b| {
            n.saturating_add(2)
                .saturating_add(usize::from(b.note.is_some()))
                .saturating_add(
                    b.table
                        .as_ref()
                        .map_or(0, |t| t.lines.len().saturating_mul(3)),
                )
        });
        let items = items
            .saturating_add(figure.edges.len())
            .saturating_add(figure.key.len().saturating_mul(2));
        if items > ITEM_LIMIT {
            found.push(of_file(
                figure,
                Code::S016,
                format!("The figure draws {items} items; the most is {ITEM_LIMIT}."),
            ));
            return Err(found);
        }

        let mut wraps = WrapCache::default();
        let title = figure.title.as_ref().and_then(|title| {
            let limit = figure
                .wraps()
                .then_some(kit.text.title.wrap_width)
                .flatten();
            let text = wrapped(
                &title.value,
                figure.math,
                limit,
                &kit.text.title,
                measure,
                &mut wraps,
            );
            Caption::shape(
                Some((text.as_ref(), &kit.text.title)),
                None,
                Flush::Left,
                measure,
            )
            .map_err(|(_, error)| {
                found.push(text_fault(figure, &ItemRef::Figure, title, error));
            })
            .ok()
        });

        let subtitle = figure.subtitle.as_ref().and_then(|sub_t| {
            let limit = figure
                .wraps()
                .then_some(kit.text.title.wrap_width)
                .flatten();
            let text = wrapped(
                &sub_t.value,
                figure.math,
                limit,
                &kit.text.note,
                measure,
                &mut wraps,
            );
            Caption::shape(
                Some((text.as_ref(), &kit.text.note)),
                None,
                Flush::Left,
                measure,
            )
            .map_err(|(_, error)| {
                found.push(text_fault(figure, &ItemRef::Figure, sub_t, error));
            })
            .ok()
        });

        let key: Vec<MeasuredKey> = figure
            .key
            .iter()
            .enumerate()
            .filter_map(|(n, decl)| measured_key(figure, kit, n, decl, measure, &mut found))
            .collect();
        let key_card_title = figure.key_card.title.as_ref().and_then(|t| {
            Caption::shape(
                Some((t.value.as_str(), &kit.text.group)),
                None,
                Flush::Left,
                measure,
            )
            .map_err(|(_, error)| {
                found.push(text_fault(figure, &ItemRef::Figure, t, error));
            })
            .ok()
        });
        let key_card_dims = figure.key_card.in_grid.then(|| {
            key_card_content_size(
                &key,
                key_card_title.as_ref(),
                figure.key_card.columns.as_ref().map_or(1, |c| c.value),
            )
        });

        let mut boxes = BTreeMap::new();
        for decl in &figure.boxes {
            if let Some(measured) = measured_box(
                figure,
                kit,
                decl,
                measure,
                charts,
                key_card_dims,
                &mut wraps,
                &mut found,
            ) {
                boxes.insert(&decl.name.value, measured);
            }
        }

        let (labels, ends) = edge_labels(figure, kit, measure, &mut wraps, &mut found);

        let zones: Vec<MeasuredZone<'a>> = figure
            .zones
            .iter()
            .filter_map(|z| measured_zone(figure, kit, z, measure, &mut found))
            .collect();
        let callouts: Vec<MeasuredCallout<'a>> = figure
            .callouts
            .iter()
            .filter_map(|c| measured_callout(figure, kit, c, measure, &mut found))
            .collect();

        let title_lift = title.as_ref().map_or(0, above_capitals);
        let top = Sides::new(kit.spacing.margin, 0).top;

        if found.is_empty() {
            Ok(Measured {
                figure,
                kit,
                title,
                subtitle,
                title_lift: floor_whole(title_lift).clamp(0, top),
                boxes,
                labels,
                ends,
                key,
                key_card_title,
                zones,
                callouts,
                grids,
                paths: search::Memo::default(),
            })
        } else {
            Err(found)
        }
    }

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

    /// Computes both the baseline (pre-global-alignment) and globally-aligned placements.
    pub(crate) fn arrange_pair(
        &self,
        demand: &Demand,
        nudged: bool,
    ) -> Result<(Arrangement, Arrangement, Vec<Diagnostic>), Vec<Diagnostic>> {
        let mut found = Vec::new();
        let none = GridDemand::default();
        let mut sizes: BTreeMap<&Name, Size> = BTreeMap::new();
        let mut sized: BTreeMap<Option<&Name>, SizedGrid> = BTreeMap::new();
        // Innermost first: a container is measured after its grid.
        for &(container, grid) in self.grids.iter().rev() {
            for area in grid.areas.value.areas() {
                // A container was sized when its own grid was.
                if let Some(b) = self.boxes.get(&area.name)
                    && b.decl.container.is_none()
                {
                    let (width, height) = b.head();
                    if b.table.is_some() || b.slots.is_some() {
                        let natural = Size { width, height };
                        sizes.insert(&area.name, self.tabled(b, demand, natural, &mut found));
                        continue;
                    }
                    // The least box whose outline holds the words and what is kept clear.
                    let content = content(b);
                    let least = b.style.shape.size(content);
                    let width = if b.decl.width.is_none()
                        && !b.decl.is_chart
                        && !b.decl.is_key
                        && b.decl.kind != BoxContentKind::Ellipsis
                    {
                        scaled_width(least.0, &b.style.widths)
                    } else {
                        least.0
                    };
                    let natural = Size {
                        width,
                        height: least.1,
                    };
                    let size = asked(demand, b.decl, natural);
                    let size = self.shaped(b, content, size, &mut found);
                    sizes.insert(&area.name, size);
                }
            }
            self.level_columns(grid, &mut sizes);
            let key = container.cloned();
            let of_grid = demand.grids.get(&key).unwrap_or(&none);
            let Some(done) = self.size_grid(container, grid, of_grid, &sizes, &mut found) else {
                return Err(found);
            };
            if let Some(name) = container
                && let Some(b) = self.boxes.get(name)
            {
                let inset = done.inset;
                let (head_width, head_height) = b.head();
                let band = self.band(b, head_height);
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
                sizes.insert(name, asked(demand, b.decl, natural));
                self.padded(b, natural, &mut found);
            }
            sized.insert(container, done);
        }
        let baseline = self.place_baseline(&sizes, &sized, false)?;
        let arrangement = crate::global::place(self, demand, &sizes, &sized, &baseline, nudged)?;
        Ok((baseline, arrangement, found))
    }

    /// A cloud keeps its proportion: what the author fixes or raises of one side takes the other
    /// with it, and words too long for the widest cloud are refused.
    fn clouded(
        &self,
        b: &MeasuredBox<'_>,
        content: (i64, i64),
        size: Size,
        found: &mut Vec<Diagnostic>,
    ) -> Size {
        let fixed = (&b.decl.width, &b.decl.height);
        let (width, tall) = match fixed {
            (None, None) => {
                // The least height that is not wider than a cloud gets.
                let flat = up_whole(size.height.max(cloud::size(content).1).max(
                    if b.decl.min_width.is_some() {
                        cloud::tall_for_widest(size.width)
                    } else {
                        0
                    },
                ));
                (size.width.max(cloud::width(flat, content.0)), flat)
            }
            (Some(_), None) => (size.width, floor_whole(cloud::tall_for_usual(size.width))),
            (None, Some(_)) => (
                size.width.max(cloud::width(size.height, content.0)),
                size.height,
            ),
            (Some(_), Some(_)) => (size.width, size.height),
        };
        let fits =
            cloud::holds((width, tall), content) && width <= add(cloud::widest(tall), even_up(1));
        if fits {
            return Size {
                width: up_whole(width),
                height: tall,
            };
        }
        let name = &b.decl.name.value;
        let (message, path, span) = match fixed.0.as_ref().or(fixed.1.as_ref()) {
            Some(at) => {
                let least = holding(BoxShape::Cloud, content);
                (
                    format!(
                        "'{name}' is a cloud, 1.7 to 2.6 times as wide as high, and its words do \
                         not fit one of the size it is fixed at: it needs {} by {} (set here: {} \
                         = {}).",
                        needed(least.0),
                        needed(least.1),
                        at.path,
                        written(floor_whole(i64::from(at.value).max(0))),
                    ),
                    at.path.clone(),
                    at.span,
                )
            }
            None => (
                format!(
                    "The words of '{name}' are too long for a cloud, which grows no wider than 2.6 \
                     times its height: break them into more lines."
                ),
                b.decl.label.path.clone(),
                b.decl.label.span,
            ),
        };
        let mut diagnostic = Diagnostic::new(Code::G010, message);
        let item = ItemRef::Box(name.clone());
        diagnostic
            .subjects
            .push(self.figure.subject(Some(&item), &path, span));
        let measurements = &mut diagnostic.measurements;
        measurements.set("content", Units(to_i32(content.0)));
        measurements.set("fixed", Units(to_i32(width)));
        measurements.set(
            "shortfall",
            Units(to_i32(sub(width, cloud::widest(tall)).max(0))),
        );
        if fixed.0.is_some() && fixed.1.is_some() {
            needs(measurements, holding(BoxShape::Cloud, content));
        }
        found.push(diagnostic);
        size
    }

    /// The size of a box of a shape that asks more than its words' rectangle: a circle is as
    /// wide as high, a side the author left free grows until the outline holds the words, and
    /// a box whose fixed sides cannot hold them is refused.
    fn shaped(
        &self,
        b: &MeasuredBox<'_>,
        content: (i64, i64),
        size: Size,
        found: &mut Vec<Diagnostic>,
    ) -> Size {
        let shape = b.style.shape;
        if shape == BoxShape::Cloud {
            return self.clouded(b, content, size, found);
        }
        let fixed = (&b.decl.width, &b.decl.height);
        let mut size = size;
        if shape == BoxShape::Circle {
            let across = size.width.max(size.height);
            if fixed.0.is_none() {
                size.width = across;
            }
            if fixed.1.is_none() {
                size.height = across;
            }
        }
        let holds = |size: Size| shape.holds((size.width, size.height), content);
        // Outlines that are their own rectangle are left to the checker, as ever.
        if shape.size(content) == content || holds(size) {
            return size;
        }
        let grown = |size: Size, by: i64| match fixed {
            (Some(_), None) => Size {
                height: add(size.height, by),
                ..size
            },
            (None, Some(_)) => Size {
                width: add(size.width, by),
                ..size
            },
            _ => size,
        };
        // Larger holds whatever smaller does, so the least growth is found by halving.
        let (mut short, mut enough) = (0, floor_whole(i64::from(CANVAS_LIMIT)));
        if holds(grown(size, enough)) {
            while sub(enough, short) > even_up(1) {
                let middle = even_up(half(add(short, enough)));
                if holds(grown(size, middle)) {
                    enough = middle;
                } else {
                    short = middle;
                }
            }
            return grown(size, enough);
        }
        let Some(side) = fixed.0.as_ref().or(fixed.1.as_ref()) else {
            return size;
        };
        let (key, at) = if fixed.0.is_some() {
            ("width", side)
        } else {
            ("height", side)
        };
        let least = holding(shape, content);
        let name = &b.decl.name.value;
        let message = format!(
            "The words of '{name}' do not fit inside its {} at the size it is fixed at: it \
             needs {} by {} (set here: {} = {}).",
            shape.name(),
            needed(least.0),
            needed(least.1),
            at.path,
            written(floor_whole(i64::from(at.value).max(0))),
        );
        let mut diagnostic = Diagnostic::new(Code::G010, message);
        let item = ItemRef::Box(name.clone());
        diagnostic
            .subjects
            .push(self.figure.subject(Some(&item), &at.path, at.span));
        let measurements = &mut diagnostic.measurements;
        let of = |(w, h): (i64, i64)| if key == "width" { w } else { h };
        measurements.set("content", Units(to_i32(of(least))));
        measurements.set("fixed", Units(to_i32(of((size.width, size.height)))));
        if fixed.0.is_some() && fixed.1.is_some() {
            needs(measurements, least);
        }
        found.push(diagnostic);
        size
    }

    /// The size of a table: a side fixed too short for its rows is refused, and grown to them.
    fn tabled(
        &self,
        b: &MeasuredBox<'_>,
        demand: &Demand,
        natural: Size,
        found: &mut Vec<Diagnostic>,
    ) -> Size {
        let size = asked(demand, b.decl, natural);
        let name = &b.decl.name.value;
        for (key, fixed, has, needs) in [
            ("width", &b.decl.width, size.width, natural.width),
            ("height", &b.decl.height, size.height, natural.height),
        ] {
            let Some(fixed) = fixed.as_ref().filter(|_| has < needs) else {
                continue;
            };
            let short = sub(needs, has);
            let message = format!(
                "The {key} of '{name}' is fixed {} units short of its rows, which need {} (set \
                 here: {} = {}).",
                needed(short),
                needed(needs),
                fixed.path,
                written(has),
            );
            let mut diagnostic = Diagnostic::new(Code::G010, message);
            let item = ItemRef::Box(name.clone());
            diagnostic
                .subjects
                .push(self.figure.subject(Some(&item), &fixed.path, fixed.span));
            let measurements = &mut diagnostic.measurements;
            measurements.set("content", Units(to_i32(needs)));
            measurements.set("fixed", Units(to_i32(has)));
            measurements.set("shortfall", Units(to_i32(short)));
            found.push(diagnostic);
        }
        Size {
            width: size.width.max(natural.width),
            height: size.height.max(natural.height),
        }
    }

    /// Padding the author gave a container is room its fixed size may not eat into.
    fn padded(&self, b: &MeasuredBox<'_>, natural: Size, found: &mut Vec<Diagnostic>) {
        let grid = b.decl.container.as_ref().map(|c| &c.grid);
        let Some(padding) = grid.and_then(|g| g.padding.as_ref()) else {
            return;
        };
        let name = &b.decl.name.value;
        let sizes = [
            ("width", &b.decl.width, natural.width),
            ("height", &b.decl.height, natural.height),
        ];
        for (key, fixed, needs) in sizes {
            let Some(fixed) = fixed else { continue };
            let size = floor_whole(i64::from(fixed.value).max(0));
            let short = sub(needs, size);
            if short <= 0 {
                continue;
            }
            let message = format!(
                "The {key} of '{name}' is fixed {} units short of its grid and padding, which \
                 need {} (set here: {} = {}, {}).",
                needed(short),
                needed(needs),
                fixed.path,
                written(size),
                padding.path,
            );
            let mut diagnostic = Diagnostic::new(Code::G010, message);
            let item = ItemRef::Box(name.clone());
            diagnostic
                .subjects
                .push(self.figure.subject(Some(&item), &fixed.path, fixed.span));
            diagnostic.subjects.push(
                self.figure
                    .subject(Some(&item), &padding.path, padding.span),
            );
            let measurements = &mut diagnostic.measurements;
            measurements.set("content", Units(to_i32(needs)));
            measurements.set("fixed", Units(to_i32(size)));
            measurements.set("shortfall", Units(to_i32(short)));
            found.push(diagnostic);
        }
    }

    /// Diamonds, and ovals, that stand alone in cells of one column take one height, each as wide
    /// as its words then ask. It is the lowest of theirs, unless one of them would then be more
    /// than a quarter wider than the widest was: the height goes up until none is. For diamonds,
    /// equal column heights are not applied where they would make any diamond wider than 2.2 to 1.
    /// A height the author chose is kept, and the others take it where all of them can within that
    /// width and no two chosen ones differ.
    fn level_columns<'n>(&self, grid: &'n Grid, sizes: &mut BTreeMap<&'n Name, Size>)
    where
        'a: 'n,
    {
        let mut columns: BTreeMap<(usize, &str), Vec<&Name>> = BTreeMap::new();
        for area in grid.areas.value.areas() {
            let Some(b) = self.boxes.get(&area.name) else {
                continue;
            };
            let shape = b.style.shape;
            if matches!(shape, BoxShape::Diamond | BoxShape::Oval)
                && (area.columns, area.rows) == (1, 1)
                && b.decl.container.is_none()
            {
                let column = columns.entry((area.column, shape.name())).or_default();
                column.push(&area.name);
            }
        }
        for names in columns.values().filter(|names| names.len() > 1) {
            let (chosen, members): (Vec<_>, Vec<_>) = names
                .iter()
                .filter_map(|&name| Some((name, self.boxes.get(name)?, *sizes.get(name)?)))
                .partition(|m: &(&Name, &MeasuredBox<'_>, Size)| m.1.decl.height.is_some());
            let widest = members.iter().map(|m| m.2.width).max().unwrap_or(0);
            let cap = add(widest, widest >> 2);
            let across = |b: &MeasuredBox<'_>, size: Size, tall: i64| match b.decl.width {
                Some(_) => size.width,
                None if b.style.shape == BoxShape::Diamond => {
                    // Equal column heights never make a diamond wider than 2.2 to 1 (11/5).
                    let limit = tall.saturating_mul(11).checked_div(5).unwrap_or(i64::MAX);
                    cap.min(limit).max(size.width)
                }
                None => cap,
            };
            let diamond_fits = |b: &MeasuredBox<'_>, wide: i64, tall: i64| {
                b.style.shape != BoxShape::Diamond
                    || b.decl.width.is_some()
                    || wide.saturating_mul(5) <= tall.saturating_mul(11)
            };
            let asked = |b: &MeasuredBox<'_>| {
                even_up(b.decl.min_height.as_ref().map_or(0, |l| i64::from(l.value)))
            };
            // The one height chosen among them, if it does for all the others.
            let stated = chosen
                .first()
                .map(|m| m.2.height)
                .filter(|&tall| chosen.iter().all(|m| m.2.height == tall))
                .filter(|&tall| {
                    members.iter().all(|&(_, b, size)| {
                        let room = (across(b, size, tall), tall);
                        asked(b) <= tall
                            && diamond_fits(b, size.width, tall)
                            && b.style.shape.holds(room, content(b))
                    })
                });
            let lowest = members.iter().map(|m| m.2.height).min().unwrap_or(0);
            let mut height = stated.unwrap_or(lowest);
            for &(_, b, size) in members.iter().filter(|_| stated.is_none()) {
                let words = content(b);
                let holds = |tall| {
                    let width = across(b, size, tall);
                    diamond_fits(b, size.width, tall) && b.style.shape.holds((width, tall), words)
                };
                // Its own height holds its words at its own width, and so at any wider.
                let least = least_from(height, size.height, holds);
                height = height.max(least).max(asked(b));
            }
            for (name, b, size) in members {
                let words = content(b);
                let holds = |wide| b.style.shape.holds((wide, height), words);
                let limit = across(b, size, height);
                let width = match b.decl.width {
                    Some(_) => size.width,
                    None => least_from(size.width, limit.max(size.width), holds),
                };
                sizes.insert(name, Size { width, height });
            }
        }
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

    fn size_grid(
        &self,
        container: Option<&Name>,
        grid: &Grid,
        demand: &GridDemand,
        sizes: &BTreeMap<&Name, Size>,
        found: &mut Vec<Diagnostic>,
    ) -> Option<SizedGrid> {
        let areas = &grid.areas.value;
        let spacing = self.kit.spacing;
        let clearance = i64::from(spacing.clearance).max(0);
        let mut column_gaps = gaps(
            areas.columns(),
            grid.column_gaps.as_deref(),
            i64::from(spacing.column_gap).max(clearance),
            Some(&demand.column_gaps),
        );
        let mut row_gaps = gaps(
            areas.rows(),
            grid.row_gaps.as_deref(),
            i64::from(spacing.row_gap).max(clearance),
            Some(&demand.row_gaps),
        );
        let col_gaps_min = column_gaps.clone();
        let row_gaps_min = row_gaps.clone();
        let extents = |across: bool| -> Vec<Extent> {
            let extent = |area: &Area| {
                let size = sizes.get(&area.name)?;
                Some(if across {
                    Extent {
                        first: area.column,
                        span: area.columns,
                        size: size.width,
                    }
                } else {
                    Extent {
                        first: area.row,
                        span: area.rows,
                        size: add(size.height, self.headroom(&area.name)),
                    }
                })
            };
            let mut all: Vec<Extent> = areas.areas().iter().filter_map(extent).collect();
            if !across {
                all.extend(demand.rows.iter().map(|(&first, &size)| Extent {
                    first,
                    span: 1,
                    size: size.into(),
                }));
            }
            all
        };
        let (columns, col_misfit) = self.tracks(
            (container, "Column"),
            areas.columns(),
            grid.columns.as_deref(),
            &extents(true),
            &mut column_gaps,
            // Boxes fill their columns, so a span widens the columns themselves.
            &[],
            found,
        );
        let open_cols = open_gaps(areas.columns(), grid.column_gaps.as_deref());
        let open = open_gaps(areas.rows(), grid.row_gaps.as_deref());
        let (rows, row_misfit) = self.tracks(
            (container, "Row"),
            areas.rows(),
            grid.rows.as_deref(),
            &extents(false),
            &mut row_gaps,
            &open,
            found,
        );
        let (columns, rows) = (columns?, rows?);
        let active_fixed = |count: usize, specs: Option<&[Located<TrackSpec>]>, misfit: bool| {
            (0..count)
                .map(|i| {
                    if misfit {
                        return None;
                    }
                    match specs.and_then(|list| list.get(i))?.value {
                        TrackSpec::Fixed(size) => Some(floor_whole(i64::from(size).max(0))),
                        TrackSpec::Fit => None,
                    }
                })
                .collect()
        };
        let col_fixed = active_fixed(areas.columns(), grid.columns.as_deref(), col_misfit);
        let row_fixed = active_fixed(areas.rows(), grid.rows.as_deref(), row_misfit);

        let style = container
            .and_then(|name| self.boxes.get(name))
            .map(|b| &b.style);
        let padding = grid
            .padding
            .as_ref()
            .map(|p| p.value)
            .or(style.map(|s| s.padding));
        let end = |tracks: &[Track]| tracks.last().map_or(0, |t| i64::from(t.end));
        Some(SizedGrid {
            width: end(&columns),
            height: end(&rows),
            columns,
            rows,
            inset: Sides::new(padding.unwrap_or_default(), style.map_or(0, |s| s.stroke)),
            lanes: Sides::new(demand.lanes, 0),
            col_gaps_min,
            row_gaps_min,
            col_gap_fixed: open_cols.into_iter().map(|is_open| !is_open).collect(),
            row_gap_fixed: open.into_iter().map(|is_open| !is_open).collect(),
            col_fixed,
            row_fixed,
        })
    }

    /// The tracks of an axis. Where a fixed size does not hold its content, that is reported
    /// and the axis is sized as if all of it were `fit`: what the figure is then laid out to is
    /// what it would be without those sizes, not a track that took the whole shortfall.
    #[expect(
        clippy::too_many_arguments,
        reason = "one axis of a grid: its names, its count, specs, boxes and gaps"
    )]
    fn tracks(
        &self,
        (container, axis_name): (Option<&Name>, &str),
        count: usize,
        specs: Option<&[Located<TrackSpec>]>,
        extents: &[Extent],
        gaps: &mut [i64],
        open: &[bool],
        found: &mut Vec<Diagnostic>,
    ) -> (Option<Vec<Track>>, bool) {
        let before = gaps.to_vec();
        let result = axis(count, specs, extents, gaps, open);
        let misfit = matches!(result, Err(AxisError::Misfit(..)));
        let tracks = self.fitted(container, axis_name, specs, result, found);
        if !misfit {
            return (tracks, false);
        }
        gaps.copy_from_slice(&before);
        let result = axis(count, None, extents, gaps, open);
        (self.fitted(container, axis_name, None, result, found), true)
    }

    /// What [`axis`] made of an axis, or `None` when the figure is too large. A misfit is
    /// reported and sizing goes on, to find the rest.
    fn fitted(
        &self,
        container: Option<&Name>,
        axis_name: &str,
        specs: Option<&[Located<TrackSpec>]>,
        result: Result<Vec<Track>, AxisError>,
        found: &mut Vec<Diagnostic>,
    ) -> Option<Vec<Track>> {
        match result {
            Ok(tracks) => Some(tracks),
            Err(AxisError::TooLarge) => {
                found.push(too_large(self.figure));
                None
            }
            Err(AxisError::Misfit(misfits, tracks)) => {
                for misfit in misfits {
                    let number = misfit.track.saturating_add(1);
                    let grid = container
                        .map_or_else(|| "the figure".to_owned(), |name| format!("'{name}'"));
                    let short = sub(misfit.content, misfit.fixed);
                    let mut diagnostic = Diagnostic::new(
                        Code::G010,
                        format!(
                            "{axis_name} {number} of {grid} is fixed {} units short of its \
                             content, which needs {}.",
                            needed(short),
                            needed(misfit.content),
                        ),
                    );
                    let spec = specs.and_then(|list| {
                        list.iter()
                            .skip(misfit.track)
                            .find(|s| matches!(s.value, TrackSpec::Fixed(_)))
                    });
                    if let Some(spec) = spec {
                        if let TrackSpec::Fixed(size) = spec.value {
                            let set =
                                format!(" (set here: {} = {})", spec.path, written(size.into()));
                            diagnostic.message = overrides::set_here(&diagnostic.message, &set);
                        }
                        let item = container.map(|name| ItemRef::Box(name.clone()));
                        diagnostic.subjects.push(self.figure.subject(
                            item.as_ref(),
                            &spec.path,
                            spec.span,
                        ));
                    }
                    let measurements = &mut diagnostic.measurements;
                    measurements.set("content", Units(to_i32(misfit.content)));
                    measurements.set("fixed", Units(to_i32(misfit.fixed)));
                    measurements.set("shortfall", Units(to_i32(short)));
                    found.push(diagnostic);
                }
                Some(tracks)
            }
        }
    }

    fn place_baseline(
        &self,
        sizes: &BTreeMap<&Name, Size>,
        sized: &BTreeMap<Option<&Name>, SizedGrid>,
        nudged: bool,
    ) -> Result<Arrangement, Vec<Diagnostic>> {
        let refuse = || vec![too_large(self.figure)];
        let limit = i64::from(CANVAS_LIMIT);
        let over = |w: i64, h: i64| w > limit || h > limit;
        if sizes.values().any(|s| over(s.width, s.height))
            || sized.values().any(|g| over(g.width, g.height))
            || self.boxes.values().any(|b| over(b.head().0, b.head().1))
        {
            return Err(refuse());
        }
        let Some(root) = sized.get(&None) else {
            return Err(refuse());
        };

        let spacing = self.kit.spacing;
        let margin = Sides::new(spacing.margin, 0);
        let (title_width, title_height) = self
            .title
            .as_ref()
            .filter(|t| !t.is_empty())
            .map_or((0, 0), |t| (t.width, up_whole(t.height)));
        let (sub_width, sub_height) = self
            .subtitle
            .as_ref()
            .filter(|t| !t.is_empty())
            .map_or((0, 0), |t| (t.width, up_whole(t.height)));
        let header_width = title_width.max(sub_width);
        let header_height = if title_height > 0 && sub_height > 0 {
            add(
                add(title_height, 4 * i64::from(SUBUNITS_PER_UNIT)),
                sub_height,
            )
        } else {
            add(title_height, sub_height)
        };
        let title_band = if header_height == 0 {
            0
        } else {
            add(
                sub(header_height, self.title_lift),
                up_whole(i64::from(spacing.title_gap).max(0)),
            )
        };
        let (pad, lanes) = (root.inset, root.lanes);
        let across = add(add(root.width, lanes.across()), pad.across());
        let down = add(add(root.height, lanes.down()), pad.down());
        let width = up_whole(add(across.max(header_width), margin.across()));
        let height = add(add(title_band, down), margin.down());
        if over(width, height) {
            return Err(refuse());
        }

        let mut arrangement = Arrangement {
            border: Sides {
                top: add(margin.top, pad.top),
                right: add(margin.right, pad.right),
                bottom: add(margin.bottom, pad.bottom),
                left: add(margin.left, pad.left),
            },
            canvas: rect(0, 0, width, height),
            boxes: BTreeMap::new(),
            grids: BTreeMap::new(),
            title: if header_height == 0 {
                0
            } else {
                add(margin.top, sub(header_height, self.title_lift))
            },
        };
        // The top left corner of each grid.
        let mut origins: BTreeMap<Option<&Name>, (i64, i64)> = BTreeMap::new();
        origins.insert(
            None,
            (
                add(margin.left, add(pad.left, lanes.left)),
                add(add(margin.top, title_band), add(pad.top, lanes.top)),
            ),
        );
        for &(container, grid) in &self.grids {
            let (Some(tracks), Some(&(x, y))) = (sized.get(&container), origins.get(&container))
            else {
                continue;
            };
            let shift = |list: &[Track], by: i64| -> Vec<Track> {
                list.iter()
                    .map(|t| Track {
                        start: to_i32(add(i64::from(t.start), by)),
                        end: to_i32(add(i64::from(t.end), by)),
                    })
                    .collect()
            };
            let placed = Tracks {
                columns: shift(&tracks.columns, x),
                rows: shift(&tracks.rows, y),
            };
            for area in grid.areas.value.areas() {
                let (Some(b), Some(size)) = (self.boxes.get(&area.name), sizes.get(&area.name))
                else {
                    continue;
                };
                let (left, right) = cell(&placed.columns, area.column, area.columns);
                let (top, bottom) = cell(&placed.rows, area.row, area.rows);
                let container = b.decl.container.is_some();
                let (across, down) = overrides::alignment(b.decl);
                // Leaf boxes keep their own width (centring in their cell) unless `align =
                // "stretch"` asks; containers stretch across their column and row span by default.
                let own = !b.style.shape.stretches();
                let stretch_x = !own
                    && b.decl.width.is_none()
                    && match across {
                        Some(Align::Stretch) => true,
                        None => container,
                        Some(Align::Start | Align::Center | Align::End) => false,
                    };
                let stretch_y = !own
                    && b.decl.height.is_none()
                    && match down {
                        Some(Align::Stretch) => true,
                        None => container,
                        Some(Align::Start | Align::Center | Align::End) => false,
                    };
                let w = if stretch_x {
                    sub(right, left)
                } else {
                    size.width
                };
                let h = if stretch_y {
                    sub(bottom, top)
                } else {
                    size.height
                };
                let (before, after) = b.hang();
                let x = match across {
                    Some(Align::Start) => sub(left, before),
                    Some(Align::End) => add(sub(right, w), after),
                    Some(Align::Center | Align::Stretch) | None => {
                        add(left, floor_whole(half(sub(sub(right, left), w))))
                    }
                };
                let y = if stretch_y {
                    top
                } else {
                    match down {
                        Some(Align::Start | Align::Stretch) => top,
                        Some(Align::End) => sub(bottom, h),
                        // A person's body, not its whole box, stands on the middle of the row.
                        Some(Align::Center) | None => {
                            let above = floor_whole(half(self.headroom(&area.name)));
                            sub(centred(&placed.rows, area, h), above).max(top)
                        }
                    }
                };
                let (dx, dy) = if nudged {
                    overrides::offset(b.decl)
                } else {
                    (0, 0)
                };
                let (x, y) = (add(x, dx), add(y, dy));
                let frame = rect(x, y, add(x, w), add(y, h));
                let band = sized.get(&Some(&area.name)).and_then(|inner| {
                    let (origin, band) = self.within(b, inner, frame);
                    origins.insert(Some(&b.decl.name.value), origin);
                    band
                });
                let heading = band.map(|band| occupied(b, band));
                arrangement.boxes.insert(
                    area.name.clone(),
                    Frame {
                        rect: frame,
                        heading,
                        band,
                    },
                );
            }
            arrangement.grids.insert(container.cloned(), placed);
        }
        Ok(arrangement)
    }

    /// Inside a container's border: where its grid starts, and the band of its heading.
    fn within(
        &self,
        b: &MeasuredBox<'_>,
        grid: &SizedGrid,
        frame: Rect,
    ) -> ((i64, i64), Option<Rect>) {
        let band = self.band(b, b.head().1);
        let below = b.heading_below();
        let left = add(i64::from(frame.x0), grid.inset.left);
        let right = sub(i64::from(frame.x1), grid.inset.right);
        let top = add(i64::from(frame.y0), grid.inset.top);
        let bottom = sub(i64::from(frame.y1), grid.inset.bottom);
        // What is left for the grid once the heading has its band. Spare height goes below the
        // inner grid so its first row stays directly under the heading.
        let free_top = if below { top } else { add(top, band) };
        let spare_x = sub(sub(right, left), add(grid.width, grid.lanes.across()));
        let origin = (
            add(left, add(floor_whole(half(spare_x)), grid.lanes.left)),
            add(free_top, grid.lanes.top),
        );
        let strip = (band > 0).then(|| {
            let head = up_whole(b.head().1);
            let from = if below { sub(bottom, head) } else { top };
            rect(left, from, right, add(from, head))
        });
        (origin, strip)
    }
}

/// The part of its band a heading occupies.
fn occupied(b: &MeasuredBox<'_>, band: Rect) -> Rect {
    let (left, right) = (i64::from(band.x0), i64::from(band.x1));
    let width = b.head().0;
    let from = b.caption.flush.start(left, right, width);
    rect(
        floor_whole(from).max(left),
        i64::from(band.y0),
        up_whole(add(from, width)).min(right),
        i64::from(band.y1),
    )
}

/// Where the top of a box `height` tall goes: the middle of its cell, or of the middle row
/// when it covers an odd number of rows, so that lines from that row meet it in the middle. It
/// never leaves its cell.
fn centred(rows: &[Track], area: &Area, height: i64) -> i64 {
    let (top, bottom) = cell(rows, area.row, area.rows);
    let (from, to) = if area.rows.checked_rem(2) == Some(1) {
        let half_way = area.rows.checked_div(2).unwrap_or(0);
        cell(rows, area.row.saturating_add(half_way), 1)
    } else {
        (top, bottom)
    };
    let y = add(from, floor_whole(half(sub(sub(to, from), height))));
    y.min(sub(bottom, height)).max(top)
}

/// From the start of the first track of a cell to the end of its last.
fn cell(tracks: &[Track], first: usize, span: usize) -> (i64, i64) {
    let last = first.saturating_add(span).saturating_sub(1);
    let start = tracks.get(first).map_or(0, |t| i64::from(t.start));
    let end = tracks.get(last).map_or(start, |t| i64::from(t.end));
    (start, end)
}

/// Shapes every edge label that says something.
fn edge_labels(
    figure: &Figure,
    kit: &Kit,
    measure: &dyn Measure,
    wraps: &mut WrapCache,
    found: &mut Vec<Diagnostic>,
) -> (BTreeMap<usize, Text>, BTreeMap<(usize, bool), Text>) {
    let mut labels = BTreeMap::new();
    let mut ends = BTreeMap::new();
    for (number, edge) in figure.edges.iter().enumerate() {
        let said = |text: &&Located<String>| !text.value.trim().is_empty();
        let texts: Vec<(Option<bool>, &Located<String>)> = [
            (None, &edge.label),
            (Some(false), &edge.from_label),
            (Some(true), &edge.to_label),
        ]
        .into_iter()
        .filter_map(|(end, text)| Some((end, text.as_ref().filter(said)?)))
        .collect();
        let item_of = |end: Option<bool>| {
            end.map_or(ItemRef::EdgeLabel(number), |to| {
                ItemRef::EndLabel(number, to)
            })
        };
        let Some(&(first, _)) = texts.first() else {
            continue;
        };
        let item = item_of(first);
        let style = match &edge.text {
            Some(name) => {
                let style = kit.text_style(name.value.as_str());
                if style.is_none() {
                    let mut diagnostic = Diagnostic::new(
                        Code::K003,
                        format!(
                            "The kit '{}' has no text role '{}'{}",
                            kit.name,
                            name.value,
                            near::ending(name.value.as_str(), kit.text_style_names())
                        ),
                    );
                    diagnostic
                        .subjects
                        .push(figure.subject(Some(&item), &name.path, name.span));
                    found.push(diagnostic);
                }
                style
            }
            None => Some(&kit.text.edge),
        };
        let Some(style) = style else { continue };
        let edge_wraps = edge
            .wrap
            .as_ref()
            .map_or_else(|| figure.wraps(), |w| w.value);
        let limit = edge_wraps.then_some(style.wrap_width).flatten();
        for (end, label) in texts {
            let text = wrapped(&label.value, figure.math, limit, style, measure, wraps);
            match Text::shape(text.as_ref(), style, measure) {
                Ok(text) => {
                    match end {
                        None => labels.insert(number, text),
                        Some(to) => ends.insert((number, to), text),
                    };
                }
                Err(error) => found.push(text_fault(figure, &item_of(end), label, error)),
            }
        }
    }
    (labels, ends)
}

/// The room between the top of a caption and the top of a capital on its first line. The
/// height of a capital is that of its style, so that every title sits alike whatever it says.
fn above_capitals(caption: &Caption) -> i64 {
    // A font without an `H` has no such height, and its title is not lifted.
    let block = caption.label.as_ref().filter(|block| block.capitals > 0);
    let first = block.and_then(|block| Some((block, block.lines.first()?)));
    first.map_or(0, |(block, line)| {
        sub(add(caption.label_top, line.baseline), block.capitals)
    })
}

/// The words of a box and what is kept clear round them.
fn content(b: &MeasuredBox<'_>) -> (i64, i64) {
    let (width, height) = b.head();
    let inset = Sides::new(b.style.padding, b.style.stroke);
    (add(width, inset.across()), add(height, inset.down()))
}

/// The least even length from `low` that `holds`, given that `high` does and that whatever is
/// longer than one that does holds too.
fn least_from(low: i64, high: i64, holds: impl Fn(i64) -> bool) -> i64 {
    if holds(low) {
        return low;
    }
    let (mut short, mut enough) = (low, high.max(low));
    while sub(enough, short) > even_up(1) {
        let middle = even_up(half(add(short, enough)));
        if holds(middle) {
            enough = middle;
        } else {
            short = middle;
        }
    }
    enough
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
fn asked(demand: &Demand, decl: &BoxDecl, natural: Size) -> Size {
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
        width: one(natural.width, &decl.min_width, &decl.width),
        height: one(natural.height, &decl.min_height, &decl.height),
    }
}

#[expect(clippy::too_many_arguments, reason = "box measurement inputs")]
fn measured_box<'a>(
    figure: &Figure,
    kit: &'a Kit,
    decl: &'a BoxDecl,
    measure: &dyn Measure,
    charts: &BTreeMap<Name, (i32, i32)>,
    key_card_dims: Option<(i64, i64)>,
    wraps: &mut WrapCache,
    found: &mut Vec<Diagnostic>,
) -> Option<MeasuredBox<'a>> {
    if decl.is_key {
        let caption = Caption::shape(None, None, Flush::Left, measure).ok()?;
        let mut style = kit.plain.clone();
        style.widths = Vec::new();
        style.padding = Insets {
            top: 10 * SUBUNITS_PER_UNIT,
            right: 12 * SUBUNITS_PER_UNIT,
            bottom: 10 * SUBUNITS_PER_UNIT,
            left: 12 * SUBUNITS_PER_UNIT,
        };
        if figure
            .key_card
            .surface
            .as_ref()
            .is_some_and(|s| s.value == Surface::None)
        {
            style.stroke = 0;
        }
        return Some(MeasuredBox {
            decl,
            style,
            color: kit.panel_depths[0],
            coloured: false,
            caption,
            symbol: None,
            symbol_width: 0,
            symbol_height: 0,
            symbol_gap: 0,
            table: None,
            slots: None,
            footer: None,
            chart_content: key_card_dims.or(Some((
                80 * i64::from(SUBUNITS_PER_UNIT),
                32 * i64::from(SUBUNITS_PER_UNIT),
            ))),
        });
    }
    if decl.is_chart {
        let border_line = kit
            .colors
            .iter()
            .find(|(n, _)| n.as_str() == "panel")
            .map_or(kit.neutral.line, |(_, r)| r.line);
        let color = ColorRole {
            fill: kit.paper,
            line: border_line,
            border: border_line,
            text: kit.ink,
            solid: kit.neutral.solid,
        };
        let caption = Caption::shape(None, None, Flush::Left, measure).ok()?;
        let chart_content = charts
            .get(&decl.name.value)
            .map(|&(w, h)| (i64::from(w), i64::from(h)));
        return Some(MeasuredBox {
            decl,
            style: BoxStyle {
                widths: Vec::new(),
                ..kit.plain.clone()
            },
            color,
            coloured: false,
            caption,
            symbol: None,
            symbol_width: 0,
            symbol_height: 0,
            symbol_gap: 0,
            table: None,
            slots: None,
            footer: None,
            chart_content,
        });
    }
    let item = ItemRef::Box(decl.name.value.clone());
    let mut unknown = |kind: &str, name: &Located<Name>, ending: String| {
        let mut diagnostic = Diagnostic::new(
            Code::K003,
            format!(
                "The kit '{}' has no {kind} '{}'{ending}",
                kit.name, name.value
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(Some(&item), &name.path, name.span));
        found.push(diagnostic);
    };
    let container = decl.container.is_some();
    let default_style = if container {
        &kit.container
    } else if decl.table.is_some() {
        kit.table_box()
    } else {
        &kit.plain
    };
    let style = match &decl.style {
        Some(name) => kit.box_style(name.value.as_str()).or_else(|| {
            let ending = kit.box_style_ending(name.value.as_str());
            unknown("box style", name, ending);
            None
        }),
        None => Some(default_style),
    };
    let border = match &decl.border {
        Some(name) => kit.border(name.value.as_str()).map(Some).or_else(|| {
            let ending = near::ending(name.value.as_str(), kit.border_names());
            unknown("border", name, ending);
            None
        }),
        None => Some(None),
    };
    let color = match &decl.color {
        Some(name) => match kit.colors.get(&name.value) {
            Some(color) => Some(Some(*color)),
            None => {
                unknown("colour", name, kit.color_ending(name.value.as_str()));
                None
            }
        },
        None => Some(style.and_then(|s| s.color)),
    };
    let default_text: &TextStyle = if container {
        &kit.text.group
    } else if decl.table.is_some() {
        &kit.table.head_text
    } else {
        &kit.text.label
    };
    let text = match &decl.text {
        Some(name) => kit.text_style(name.value.as_str()).or_else(|| {
            let ending = near::ending(name.value.as_str(), kit.text_style_names());
            unknown("text role", name, ending);
            None
        }),
        None => Some(default_text),
    };
    let symbol = match &decl.symbol {
        Some(name) => match kit.symbols.get(&name.value) {
            Some(symbol) => Some(Some(symbol)),
            None => {
                let symbols = kit.symbols.keys().map(Name::as_str);
                unknown("symbol", name, near::ending(name.value.as_str(), symbols));
                None
            }
        },
        None => Some(None),
    };
    let (style, border, color, text, symbol) = (style?, border?, color?, text?, symbol?);
    let words = style.shape == BoxShape::Text;
    if let Some(name) = &decl.style
        && decl.asks_words()
        && !words
    {
        unknown(
            "text shape",
            name,
            format!(
                ": its box style '{}' is a {}.",
                name.value,
                style.shape.name()
            ),
        );
        return None;
    }
    // A style may be named by `style` too, where the source cannot tell what it is.
    let taken = [
        ("border", decl.border.as_ref().map(|b| (&b.path, b.span))),
        (
            "areas",
            decl.container
                .as_ref()
                .map(|c| (&c.grid.areas.path, c.grid.areas.span)),
        ),
    ];
    if words && let Some((key, (path, span))) = taken.into_iter().find_map(|(k, at)| Some((k, at?)))
    {
        let mut diagnostic = Diagnostic::new(
            Code::S013,
            format!("`{key}` does not go with a box style that is only words."),
        );
        diagnostic
            .subjects
            .push(figure.subject(Some(&item), path, span));
        found.push(diagnostic);
        return None;
    }
    let mut style = border.map_or_else(|| style.clone(), |border| border.on(style));
    // Compose `role = "primary"` stroke weight with patterned borders (`dashed`/`dotted`) that do
    // not explicitly override stroke thickness (#424).
    if border.is_none_or(|b| b.stroke.is_none())
        && style.shape != BoxShape::Text
        && let Some(role) = decl.role.as_ref().map(|r| r.value)
    {
        let rs = match role {
            BoxRole::Primary => kit.role_styles.primary,
            BoxRole::Quiet => kit.role_styles.quiet,
        };
        if let Some(stroke) = rs.stroke {
            style.stroke = stroke;
        }
    }
    // Borderless subgrid (`surface = "none"` without explicit border) and `kind = "ellipsis"` (#426).
    if decl.is_borderless_group() {
        style.stroke = 0;
        if decl.label.value.trim().is_empty() && decl.note.is_none() {
            style.padding = Insets::default();
        }
    } else if decl.kind == BoxContentKind::Ellipsis {
        style.stroke = 0;
        style.shape = BoxShape::Text;
        style.padding = Insets {
            top: 4 * SUBUNITS_PER_UNIT,
            right: 6 * SUBUNITS_PER_UNIT,
            bottom: 4 * SUBUNITS_PER_UNIT,
            left: 6 * SUBUNITS_PER_UNIT,
        };
    }
    // Custom parametric shape padding from imported pack (#427, #233).
    if let Some(sh_name) = &decl.custom_shape
        && let Some(tmpl) = figure.shapes.get(&sh_name.value)
    {
        let pad = shape_pack::base_padding(tmpl);
        style.padding = Insets {
            top: style.padding.top.max(pad.top),
            right: style.padding.right.max(pad.right),
            bottom: style.padding.bottom.max(pad.bottom),
            left: style.padding.left.max(pad.left),
        };
    }
    // Directional accent stripe reserves 6u on its side so text stays cleanly clear (#426).
    if let Some(side) = decl.accent.as_ref().map(|a| a.value) {
        let extra = 6 * SUBUNITS_PER_UNIT;
        match side {
            Side::W => style.padding.left = style.padding.left.saturating_add(extra),
            Side::E => style.padding.right = style.padding.right.saturating_add(extra),
            Side::N => style.padding.top = style.padding.top.saturating_add(extra),
            Side::S => style.padding.bottom = style.padding.bottom.saturating_add(extra),
        }
    }
    // Multi-copy stepped stack (`copies = 2..4`) reserves room inside bottom-right so all echo
    // frames remain strictly inside `frame.rect` (#426).
    if let Some(c) = decl.copies.as_ref().map(|c| c.value)
        && c >= 2
    {
        let step = i32::from(c.saturating_sub(1)).saturating_mul(4 * SUBUNITS_PER_UNIT);
        style.padding.right = style.padding.right.saturating_add(step);
        style.padding.bottom = style.padding.bottom.saturating_add(step);
    }

    let flush = match decl.container.as_ref().and_then(|c| c.heading.as_ref()) {
        // Beside a symbol, two texts centred on each other would leave it a ragged edge.
        _ if !container
            && decl.symbol.is_some()
            && !(words && overrides::alignment(decl).0 == Some(Align::End))
            && !decl.label.value.is_empty()
            && decl.note.as_ref().is_some_and(|n| !n.value.is_empty()) =>
        {
            Flush::Left
        }
        _ if decl.table.is_some() => Flush::Left,
        // Words alone are flush with the side they are placed at.
        _ if words => match overrides::alignment(decl).0 {
            Some(Align::Start) => Flush::Left,
            Some(Align::End) => Flush::Right,
            Some(Align::Center | Align::Stretch) | None => Flush::Center,
        },
        _ if !container => Flush::Center,
        Some(Located {
            value: Heading::N | Heading::S,
            ..
        }) => Flush::Center,
        Some(Located {
            value: Heading::Ne | Heading::Se,
            ..
        }) => Flush::Right,
        _ => Flush::Left,
    };
    let size = |from: i32, to: i32| sub(i64::from(to), i64::from(from)).max(0);
    let symbol_width = symbol.map_or(0, |s| size(s.bounds.x0, s.bounds.x1));
    let symbol_height = symbol.map_or(0, |s| size(s.bounds.y0, s.bounds.y1));
    let has_words =
        !decl.label.value.is_empty() || decl.note.as_ref().is_some_and(|n| !n.value.is_empty());
    // The model gives no symbol spacing: half the side padding reads as one group. A kit with
    // little or none still parts a symbol from its words.
    let symbol_gap = if symbol.is_some() && has_words {
        half(i64::from(style.padding.left).max(0)).max(LEAST_SYMBOL_GAP)
    } else {
        0
    };
    let box_wraps = decl.table.is_none()
        && decl
            .wrap
            .as_ref()
            .map_or_else(|| figure.wraps(), |w| w.value);
    let fixed_room = decl.width.as_ref().map(|w| {
        let box_width = floor_whole(i64::from(w.value).max(0));
        let inset = Sides::new(style.padding, style.stroke).across();
        to_i32(sub(box_width, add(inset, add(symbol_width, symbol_gap))).max(0))
    });
    let footnote = words
        && decl
            .text
            .as_ref()
            .is_some_and(|t| t.value.as_str() == "note")
        && decl.width.is_none()
        && kit.text.note.wrap_width.is_some();
    let measure_for = |role: Option<i32>| -> Option<i32> {
        if !box_wraps {
            return None;
        }
        let base = if footnote {
            Some(TEXT_NOTE_WRAP_WIDTH)
        } else {
            role
        }?;
        Some(match fixed_room {
            Some(room) if room < base => room,
            _ => base,
        })
    };
    let label_text = wrapped(
        &decl.label.value,
        figure.math,
        measure_for(text.wrap_width),
        text,
        measure,
        wraps,
    );
    let note_text = decl.note.as_ref().map(|n| {
        wrapped(
            &n.value,
            figure.math,
            measure_for(kit.text.note.wrap_width),
            &kit.text.note,
            measure,
            wraps,
        )
    });
    let label = Some((label_text.as_ref(), text));
    let note = note_text.as_deref().map(|n| (n, &kit.text.note));
    let caption = match Caption::shape(label, note, flush, measure) {
        Ok(caption) => caption,
        Err((in_note, error)) => {
            let (part, source) = match (&decl.note, in_note) {
                (Some(note), true) => (ItemRef::BoxNote(decl.name.value.clone()), note),
                _ => (ItemRef::BoxLabel(decl.name.value.clone()), &decl.label),
            };
            found.push(text_fault(figure, &part, source, error));
            return None;
        }
    };

    let footer = match &decl.footer {
        Some(f) if !f.value.trim().is_empty() => {
            match Caption::shape(
                Some((f.value.as_str(), &kit.text.note)),
                None,
                if container {
                    Flush::Left
                } else {
                    Flush::Center
                },
                measure,
            ) {
                Ok(cap) => Some(cap),
                Err((_, error)) => {
                    found.push(text_fault(
                        figure,
                        &ItemRef::BoxNote(decl.name.value.clone()),
                        f,
                        error,
                    ));
                    return None;
                }
            }
        }
        _ => None,
    };

    let table = match &decl.table {
        Some(table) => {
            let of = (decl, table);
            Some(SetTable::new(figure, kit, of, &caption, measure, found)?)
        }
        None => None,
    };
    let slots = match &decl.slots {
        Some(s) => Some(SetSlots::new(
            figure,
            kit,
            decl,
            s,
            &caption,
            footer.as_ref(),
            measure,
            found,
        )?),
        None => None,
    };

    Some(MeasuredBox {
        decl,
        style,
        color: color.unwrap_or(kit.neutral),
        coloured: color.is_some(),
        caption,
        symbol,
        symbol_width,
        symbol_height,
        symbol_gap,
        table,
        slots,
        footer,
        chart_content: None,
    })
}

/// Wrap measure for a `shape = "text"` box with `text = "note"` and no stated `width`, in
/// sub-units (560 scene units).
const TEXT_NOTE_WRAP_WIDTH: i32 = 560 * SUBUNITS_PER_UNIT;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct WrapStyle {
    font: FontId,
    size: i32,
    weight: u16,
    optical_size: Option<i32>,
    tracking: i32,
    uppercase: bool,
    mono: Option<FontId>,
    italic: Option<FontId>,
    fallbacks: Vec<FontId>,
    features: Vec<([u8; 4], u32)>,
}

impl WrapStyle {
    fn of(style: &TextStyle) -> Self {
        Self {
            font: style.font,
            size: style.size,
            weight: style.weight,
            optical_size: style.optical_size,
            tracking: style.tracking,
            uppercase: style.uppercase,
            mono: style.mono,
            italic: style.italic,
            fallbacks: style.fallbacks.clone(),
            features: style
                .features
                .iter()
                .map(|f| (f.tag(), f.value()))
                .collect(),
        }
    }
}

#[derive(Default)]
struct WrapCache {
    wrapped: BTreeMap<(String, bool, i32, WrapStyle), String>,
    widths: BTreeMap<(String, WrapStyle), Option<i32>>,
}

fn wrapped<'a>(
    text: &'a str,
    math: bool,
    limit: Option<i32>,
    style: &TextStyle,
    measure: &dyn Measure,
    wraps: &mut WrapCache,
) -> Cow<'a, str> {
    let Some(limit) = limit else {
        return Cow::Borrowed(text);
    };
    if text.is_empty() || text.contains('\n') {
        return Cow::Borrowed(text);
    }
    let style_key = WrapStyle::of(style);
    let key = (text.to_owned(), math, limit, style_key.clone());
    if let Some(cached) = wraps.wrapped.get(&key) {
        return Cow::Owned(cached.clone());
    }
    let mut line_width = |line: &str| {
        let wkey = (line.to_owned(), style_key.clone());
        if let Some(&width) = wraps.widths.get(&wkey) {
            return width;
        }
        let width = measure.shape(line, style).ok().map(|l| l.advance);
        wraps.widths.insert(wkey, width);
        width
    };
    let out = breaks::wrap_to(text, math, limit, &mut line_width);
    wraps.wrapped.insert(key, out.clone());
    Cow::Owned(out)
}

pub(crate) fn text_fault(
    figure: &Figure,
    item: &ItemRef,
    text: &Located<String>,
    error: TextError,
) -> Diagnostic {
    error.diagnostic(figure, Some(item), &text.path, text.span, &text.value)
}

fn measured_key(
    figure: &Figure,
    kit: &Kit,
    index: usize,
    decl: &KeyDecl,
    measure: &dyn Measure,
    found: &mut Vec<Diagnostic>,
) -> Option<MeasuredKey> {
    let swatch_item = ItemRef::Key(index, KeyPart::Swatch);
    let mut unknown = |kind: &str, name: &Located<Name>, ending: String| {
        let mut diagnostic = Diagnostic::new(
            Code::K003,
            format!(
                "The kit '{}' has no {kind} '{}'{ending}",
                kit.name, name.value
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(Some(&swatch_item), &name.path, name.span));
        found.push(diagnostic);
    };
    let color = match &decl.color {
        Some(name) => match kit.colors.get(&name.value) {
            Some(&color) => Some(color),
            None => {
                unknown("colour", name, kit.color_ending(name.value.as_str()));
                None
            }
        },
        None => Some(kit.neutral),
    };
    let swatch = if let Some(name) = &decl.style {
        let edge_style = if name.value.as_str() == "solid" {
            Some(&kit.edge)
        } else {
            kit.edge_style(name.value.as_str()).or_else(|| {
                let names = std::iter::once("solid").chain(kit.edge_style_names());
                let ending = near::ending(name.value.as_str(), names);
                unknown("edge style", name, ending);
                None
            })
        };
        edge_style.map(|s| KeySwatch::Line {
            stroke: s.stroke.max(1),
            dash: s.dash,
        })
    } else {
        let shape = decl.shape.as_ref().map_or(BoxShape::Rectangle, |s| s.value);
        let base = if shape == BoxShape::Rectangle {
            &kit.plain
        } else {
            kit.box_style(shape.name()).unwrap_or(&kit.plain)
        };
        let border = match &decl.border {
            Some(name) => kit.border(name.value.as_str()).map(Some).or_else(|| {
                let ending = near::ending(name.value.as_str(), kit.border_names());
                unknown("border", name, ending);
                None
            }),
            None => Some(None),
        };
        border.map(|border| {
            let mut style = border.map_or_else(|| base.clone(), |b| b.on(base));
            style.shape = shape;
            if border.is_none_or(|b| b.stroke.is_none())
                && let Some(role) = decl.role.as_ref().map(|r| r.value)
            {
                let rs = match role {
                    BoxRole::Primary => kit.role_styles.primary,
                    BoxRole::Quiet => kit.role_styles.quiet,
                };
                if let Some(stroke) = rs.stroke {
                    style.stroke = stroke;
                }
            }
            KeySwatch::Box { style, shape }
        })
    };
    let mut resolved_color = color?;
    if let Some(sf) = decl.surface.as_ref().map(|s| s.value) {
        let (c, _) = draw::apply_surface(kit, resolved_color, sf);
        resolved_color = c;
    }
    if let Some(role) = decl.role.as_ref().map(|r| r.value) {
        let rs = match role {
            BoxRole::Primary => kit.role_styles.primary,
            BoxRole::Quiet => kit.role_styles.quiet,
        };
        if rs.solid {
            resolved_color.fill = resolved_color.solid;
            resolved_color.border = resolved_color.line;
        } else if rs.fill_shift > 0 {
            resolved_color.fill = draw::mix_rgb(
                resolved_color.fill,
                resolved_color.line,
                rs.fill_shift.unsigned_abs(),
            );
        } else if rs.fill_shift < 0 {
            resolved_color.fill =
                draw::mix_rgb(resolved_color.fill, kit.paper, rs.fill_shift.unsigned_abs());
        }
    }
    let label_item = ItemRef::Key(index, KeyPart::Label);
    let caption = match Caption::shape(
        Some((decl.label.value.as_str(), &kit.text.note)),
        None,
        Flush::Left,
        measure,
    ) {
        Ok(caption) => Some(caption),
        Err((_, error)) => {
            found.push(text_fault(figure, &label_item, &decl.label, error));
            None
        }
    };
    Some(MeasuredKey {
        swatch: swatch?,
        color: resolved_color,
        caption: caption?,
    })
}

/// Computes the inner content `(width, height)` for a grid-placed framed `[key]` card (`#426`).
fn key_card_content_size(
    entries: &[MeasuredKey],
    title: Option<&Caption>,
    columns: usize,
) -> (i64, i64) {
    let u = i64::from(SUBUNITS_PER_UNIT);
    let cols = columns.max(1);
    let swatch_w = 24 * u;
    let swatch_gap = 8 * u;
    let col_gap = 16 * u;
    let row_gap = 7 * u;
    let mut col_widths = vec![0_i64; cols];
    let rows_count = entries.len().div_ceil(cols);
    let mut row_heights = vec![0_i64; rows_count];
    for (idx, entry) in entries.iter().enumerate() {
        let r = idx / cols;
        let c = idx % cols;
        let w = add(add(swatch_w, swatch_gap), entry.caption.width);
        let h = entry.caption.height.max(14 * u);
        if let Some(cw) = col_widths.get_mut(c) {
            *cw = (*cw).max(w);
        }
        if let Some(rh) = row_heights.get_mut(r) {
            *rh = (*rh).max(h);
        }
    }
    let grid_w: i64 =
        col_widths.iter().copied().fold(0, add).saturating_add(
            col_gap.saturating_mul(i64::try_from(cols.saturating_sub(1)).unwrap_or(0)),
        );
    let grid_h: i64 = row_heights.iter().copied().fold(0, add).saturating_add(
        row_gap.saturating_mul(i64::try_from(rows_count.saturating_sub(1)).unwrap_or(0)),
    );
    let (title_w, title_h) = match title {
        Some(t) if !t.is_empty() => (t.width, add(up_whole(t.height), 8 * u)),
        _ => (0, 0),
    };
    (
        up_whole(grid_w.max(title_w)),
        up_whole(add(title_h, grid_h)),
    )
}

fn measured_zone<'a>(
    figure: &Figure,
    kit: &'a Kit,
    decl: &'a ZoneDecl,
    measure: &dyn Measure,
    found: &mut Vec<Diagnostic>,
) -> Option<MeasuredZone<'a>> {
    let base = decl
        .color
        .as_ref()
        .and_then(|c| kit.colors.get(&c.value).copied())
        .unwrap_or(kit.panel_depths[0]);
    let surface = decl.surface.as_ref().map_or(Surface::Wash, |s| s.value);
    let (color, filled) = draw::apply_surface(kit, base, surface);
    let border = decl
        .border
        .as_ref()
        .and_then(|b| kit.border(b.value.as_str()));
    let label = match &decl.label {
        Some(l) if !l.value.trim().is_empty() => {
            let note = decl
                .note
                .as_ref()
                .map(|n| (n.value.as_str(), &kit.text.note));
            match Caption::shape(
                Some((l.value.as_str(), &kit.text.group)),
                note,
                Flush::Left,
                measure,
            ) {
                Ok(cap) => Some(cap),
                Err((_, error)) => {
                    found.push(text_fault(
                        figure,
                        &ItemRef::BoxLabel(decl.name.value.clone()),
                        l,
                        error,
                    ));
                    return None;
                }
            }
        }
        _ => None,
    };
    let footer = match &decl.footer {
        Some(f) if !f.value.trim().is_empty() => {
            match Caption::shape(
                Some((f.value.as_str(), &kit.text.note)),
                None,
                Flush::Left,
                measure,
            ) {
                Ok(cap) => Some(cap),
                Err((_, error)) => {
                    found.push(text_fault(
                        figure,
                        &ItemRef::BoxNote(decl.name.value.clone()),
                        f,
                        error,
                    ));
                    return None;
                }
            }
        }
        _ => None,
    };
    Some(MeasuredZone {
        decl,
        color,
        filled,
        border,
        label,
        footer,
    })
}

fn measured_callout<'a>(
    figure: &Figure,
    kit: &'a Kit,
    decl: &'a CalloutDecl,
    measure: &dyn Measure,
    found: &mut Vec<Diagnostic>,
) -> Option<MeasuredCallout<'a>> {
    let color = decl
        .color
        .as_ref()
        .and_then(|c| kit.colors.get(&c.value).copied())
        .unwrap_or(kit.neutral);
    let note = decl
        .note
        .as_ref()
        .map(|n| (n.value.as_str(), &kit.text.note));
    let caption = match Caption::shape(
        Some((decl.label.value.as_str(), &kit.text.note)),
        note,
        Flush::Left,
        measure,
    ) {
        Ok(cap) => cap,
        Err((_, error)) => {
            found.push(text_fault(
                figure,
                &ItemRef::BoxNote(decl.name.value.clone()),
                &decl.label,
                error,
            ));
            return None;
        }
    };
    Some(MeasuredCallout {
        decl,
        color,
        caption,
    })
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

/// A length the figure states, in scene units, as it was written.
pub(crate) fn written(subunits: i64) -> String {
    let exact = f64::from(to_i32(subunits)) / f64::from(SUBUNITS_PER_UNIT);
    format!("{exact}")
}

/// A size in whole units that does hold `content`. The least size of an outline need not, once
/// both sides are whole numbers: a taller pill loses of its width, and a cloud for long words
/// must be higher than the words ask, or it would be wider than a cloud gets.
fn holding(shape: BoxShape, content: (i64, i64)) -> (i64, i64) {
    let (width, height) = shape.size(content);
    let (mut width, mut height) = (up_whole(width), up_whole(height));
    for _ in 0..4096 {
        if shape == BoxShape::Cloud {
            width = up_whole(cloud::width(height, content.0));
            if width <= cloud::widest(height) {
                break;
            }
            height = add(height, up_whole(1));
        } else {
            if shape.holds((width, height), content) {
                break;
            }
            width = add(width, up_whole(1));
        }
    }
    (width, height)
}

/// What a box fixed at both sizes would have to be: both, for the fix that sets both at once.
fn needs(measurements: &mut Measurements, (width, height): (i64, i64)) {
    measurements.set("width_needed", Units(to_i32(up_whole(width))));
    measurements.set("height_needed", Units(to_i32(up_whole(height))));
}

/// A length that is needed, painted or to be moved, for a sentence: two places at most, away
/// from zero, so that doing what the message says is enough.
pub(crate) fn needed(subunits: i64) -> String {
    places(subunits, |hundredths| hundredths.div_ceil(PER_UNIT))
}

/// A length there is, for a sentence: two places at most, towards zero, so that no more is
/// promised than there is.
pub(crate) fn there(subunits: i64) -> String {
    places(subunits, |hundredths| {
        hundredths.checked_div(PER_UNIT).unwrap_or_default()
    })
}

const PER_UNIT: u64 = 1024;

/// The least room between a symbol and its words, in sub-units: four units, so that neither the
/// stroke of a symbol nor a glyph that starts left of its origin reaches across.
const LEAST_SYMBOL_GAP: i64 = 4 * 1024;
const _: () = assert!(SUBUNITS_PER_UNIT == 1024);

/// `subunits` in units, its hundredths rounded by `round` from hundredths of sub-units.
fn places(subunits: i64, round: impl Fn(u64) -> u64) -> String {
    let amount = round(subunits.unsigned_abs().saturating_mul(100));
    let sign = if subunits < 0 && amount > 0 { "-" } else { "" };
    let whole = amount.checked_div(100).unwrap_or_default();
    let rest = amount.checked_rem(100).unwrap_or_default();
    if rest == 0 {
        return format!("{sign}{whole}");
    }
    let digits = format!("{rest:02}");
    format!("{sign}{whole}.{}", digits.trim_end_matches('0'))
}

#[cfg(test)]
mod tests {
    use super::{needed, there, written};

    #[test]
    fn a_sentence_rounds_needs_up_and_room_down() {
        // 72 units and one sub-unit, and 3.125 units.
        assert_eq!(
            (needed(73_729), there(73_729)),
            ("72.01".into(), "72".into())
        );
        assert_eq!((needed(3200), there(3200)), ("3.13".into(), "3.12".into()));
        assert_eq!((needed(-1), there(-1)), ("-0.01".into(), "0".into()));
        assert_eq!(written(3200), "3.125");
    }
}
