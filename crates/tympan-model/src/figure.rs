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

use std::collections::BTreeMap;
use std::ops::Deref;

use crate::chart::Chart;
use crate::diag::{Diagnostic, Location, Subject};
use crate::id::{ChartPart, EdgeId, ItemRef, Name, edge_ids};
use crate::pack::{ImportSpec, ShapeTemplate};
use crate::sequence::Sequence;
use crate::span::{LineIndex, Located, Span};
use crate::timeline::Timeline;

mod allows;
mod boxes;
mod decor;
mod edges;
mod frames;
mod grid;
mod structure;

pub use allows::{AllowDecl, AllowedRule, WarningAllow};
pub use boxes::{
    Align, AlignWith, Alignment, BoxContentKind, BoxDecl, BoxRole, Container, Heading, HeadingMode,
    RankHint, SlotRow, SlotsCard, Surface,
};
pub use decor::{CalloutDecl, KeyCard, KeyDecl, ZoneDecl};
pub use edges::{EdgeDecl, Fraction, JoinStyle, Lane, Port, PortAt, RouteStyle, Side};
pub use frames::Frames;
pub use grid::{Area, Areas, AreasError, Grid, TrackSpec};
pub use structure::FigureError;

use structure::Checked;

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

impl FigureParts {
    /// Whether automatic wrapping is enabled for this figure (`true` unless `wrap = false`).
    #[must_use]
    pub fn wraps(&self) -> bool {
        self.wrap.as_ref().is_none_or(|w| w.value)
    }

    /// The first exception that excuses the warning `found`.
    #[must_use]
    pub fn accepting(&self, found: &Diagnostic) -> Option<&WarningAllow> {
        self.warning_allows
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

    /// Where the source states edge `n`: its table `edge[k]`, its list entry `edge[k].to[i]` or
    /// `edge[k].from[i]`, or the table of the box whose row refers to another.
    #[must_use]
    pub fn edge_path(&self, n: usize) -> String {
        let Some(edge) = self.edges.get(n) else {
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
    /// Checks the structure.
    ///
    /// # Errors
    ///
    /// Every [`FigureError`] found.
    pub fn new(parts: FigureParts) -> Result<Figure, Vec<FigureError>> {
        let Checked { index, parents } = structure::check(&parts)?;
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
