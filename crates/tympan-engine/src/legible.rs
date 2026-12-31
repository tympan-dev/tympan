//! How large the type is where a figure is shown: said of every file of a size in pixels, and
//! judged against a floor on the figure's page (830 pixels by default) and at a requested width.

use std::collections::BTreeMap;

use tympan_model::chart::Chart;
use tympan_model::diag::{Code, Diagnostic, Fix, Shown, TypeKind, Units};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::figure::Figure;
use tympan_model::id::{FigurePart, ItemRef, KeyPart, Name, RowPart};
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;

use crate::fixes::{apply, assign};
use crate::pipeline::canvas_of;

/// Sub-units to a unit, and to a pixel of a snapped drawing.
const ONE: i128 = 1024;

/// The smallest type of each kind in `drawing`, whose entries are those of `placed`, in the
/// drawing's own lengths. A line counts at the size it is set in: its scripts are not counted.
fn smallest(figure: &Figure, placed: &Placed, drawing: &Drawing) -> BTreeMap<TypeKind, i32> {
    let container = |name: &Name| {
        figure
            .box_named(name)
            .is_some_and(|b| b.inside.container.is_some())
    };
    let mut found: BTreeMap<TypeKind, i32> = BTreeMap::new();
    for op in &drawing.ops {
        let OpKind::Glyphs { line, .. } = &op.kind else {
            continue;
        };
        let kind = match placed.items().get(op.item) {
            Some(ItemRef::Chart(..)) => TypeKind::Chart,
            _ if figure.charts().standalone().is_some() => TypeKind::Chart,
            Some(ItemRef::Figure(FigurePart::Title | FigurePart::KeyCard)) => TypeKind::Title,
            Some(ItemRef::Figure(FigurePart::Subtitle)) => TypeKind::Note,
            Some(ItemRef::Figure(FigurePart::KeyTitle)) => TypeKind::Heading,
            Some(ItemRef::BoxLabel(name)) if container(name) => TypeKind::Heading,
            Some(
                ItemRef::BoxNote(_)
                | ItemRef::Row(_, _, RowPart::Kind)
                | ItemRef::Key(_, KeyPart::Label),
            ) => TypeKind::Note,
            // Small capitals, as those of a container's heading.
            Some(ItemRef::Row(_, _, RowPart::Keys)) => TypeKind::Heading,
            Some(ItemRef::EdgeLabel(_) | ItemRef::EndLabel(..) | ItemRef::Step(_)) => {
                TypeKind::Edge
            }
            Some(
                ItemRef::Box(_)
                | ItemRef::BoxLabel(_)
                | ItemRef::Row(_, _, RowPart::Name)
                | ItemRef::Edge(_)
                | ItemRef::EdgeMark(_)
                | ItemRef::Sequence
                | ItemRef::Key(_, KeyPart::Swatch),
            )
            | None => TypeKind::Label,
        };
        let least = found.entry(kind).or_insert(line.em);
        *least = (*least).min(line.em);
    }
    found
}

/// What a reader of a file gets whose drawing, snapped to pixels, is `snapped`.
pub(crate) fn shown(figure: &Figure, placed: &Placed, snapped: &Drawing) -> Shown {
    let type_px = smallest(figure, placed, snapped)
        .into_iter()
        .map(|(kind, size)| (kind, Units(size)))
        .collect();
    let thinnest = |route: bool| {
        snapped
            .ops
            .iter()
            .filter_map(|op| match &op.kind {
                OpKind::Rect { stroke, .. } | OpKind::Outline { stroke, .. } => {
                    stroke.filter(|_| !route).map(|s| s.width)
                }
                OpKind::Route { width, .. } | OpKind::Curve { width, .. } => {
                    route.then_some(*width)
                }
                OpKind::Head { .. }
                | OpKind::Polygon { .. }
                | OpKind::Area { .. }
                | OpKind::Glyphs { .. }
                | OpKind::Rule { .. }
                | OpKind::Line { .. }
                | OpKind::Dot { .. }
                | OpKind::Symbol { .. } => None,
            })
            .filter(|&w| w > 0)
            .min()
            .map(Units)
    };
    Shown {
        type_px,
        border_px: thinnest(false),
        route_px: thinnest(true),
    }
}

/// Whether `diagnostic` is the screen page's own, including the default page.
pub(crate) fn of_page(diagnostic: &Diagnostic) -> bool {
    matches!(diagnostic.code(), Code::G011 | Code::W014)
        && diagnostic.subjects.first().is_some_and(|s| {
            matches!(
                s.path.as_deref(),
                Some("figure" | "figure.target.width_px" | "figure.target.min_px")
            )
        })
}

/// Only the implicit screen page gives a W014 on `figure` itself.
pub(crate) fn default_page(diagnostic: &Diagnostic) -> bool {
    diagnostic.code() == Code::W014
        && diagnostic.subjects.first().and_then(|s| s.path.as_deref()) == Some("figure")
}

/// A candidate source laid out, and whether its type then holds with no error.
pub(crate) type Tried<'a> = dyn Fn(&[u8]) -> Option<(Placed, bool)> + 'a;

/// The most gaps tried for a fix.
const TRIED: usize = 8;

/// A tried fix for type too small on the figure's page: one gap between columns narrower, where
/// the figure states no gaps. Offered only if the edited figure lays out with no error and its
/// type then holds; the gentlest such edit.
pub(crate) fn offer(
    figure: &Figure,
    kit: &Kit,
    source: &str,
    tried: &Tried<'_>,
    found: &mut [Diagnostic],
) {
    let Some(diagnostic) = found.iter_mut().find(|d| of_page(d)) else {
        return;
    };
    if let Some(chart) = figure.charts().standalone() {
        return narrower(chart, source, tried, diagnostic);
    }
    if figure.grid.column_gaps.is_some() {
        return;
    }
    let gaps = figure.grid.areas.value.columns().saturating_sub(1);
    // What the canvas has too many, up to the next four units.
    let over = diagnostic
        .measurements
        .get("canvas_width")
        .zip(diagnostic.measurements.get("widest_canvas"));
    let Some(over) =
        over.map(|(has, may)| (has.0.saturating_sub(may.0).saturating_add(4095) >> 12) << 2)
    else {
        return;
    };
    let gap = kit.spacing.column_gap >> 10;
    let narrow = gap.saturating_sub(over);
    if narrow <= 0 {
        return;
    }
    // One gap at a time takes all of it: the others keep what runs through them.
    for n in 0..gaps.min(TRIED) {
        let sizes: Vec<String> = (0..gaps)
            .map(|i| match i == n {
                true => narrow.to_string(),
                false => "\"fit\"".to_owned(),
            })
            .collect();
        let value = format!("[{}]", sizes.join(", "));
        let path = "figure.column_gap";
        let after = figure.grid.areas.span.end();
        let Some(edit) = assign(source, path, None, after, value.clone()) else {
            continue;
        };
        let edits = vec![edit];
        let Some(text) = apply(source, &edits) else {
            continue;
        };
        if let Some((placed, true)) = tried(text.as_bytes()) {
            diagnostic.fixes.push(Fix::tried(
                format!("Set {path} = {value}"),
                edits,
                0,
                Some(canvas_of(&placed)),
            ));
            return;
        }
    }
}

/// Said where a chart's type is too small: the chart is made larger or smaller by one key.
pub(crate) const CHART_SIZE: &str = " A chart's width is the first number of its `size`.";

/// A chart's tried fix for type too small on its page: `size` narrower by what the canvas has
/// too many, its height kept.
fn narrower(chart: &Chart, source: &str, tried: &Tried<'_>, diagnostic: &mut Diagnostic) {
    let measured = |name| diagnostic.measurements.get(name);
    let Some((canvas, widest)) = measured("canvas_width").zip(measured("widest_canvas")) else {
        return;
    };
    let (width, height) = match &chart.layout.size {
        Some(stated) => stated.value,
        None => tympan_chart::default_size(chart),
    };
    // In whole units, the width down to a multiple of four.
    let over = canvas.0.saturating_sub(widest.0);
    let narrow = (width.saturating_sub(over) >> 12) << 2;
    if over <= 0 || narrow <= 0 {
        return;
    }
    let path = format!("chart.{}.size", chart.name.value);
    let value = format!("[{narrow}, {}]", height >> 10);
    let stated = chart.layout.size.as_ref().map(|s| s.span);
    let after = chart.name.span.end();
    let Some(edit) = assign(source, &path, stated, after, value.clone()) else {
        return;
    };
    let edits = vec![edit];
    let Some(text) = apply(source, &edits) else {
        return;
    };
    if let Some((placed, true)) = tried(text.as_bytes()) {
        diagnostic.fixes.push(Fix::tried(
            format!("Set {path} to {value}"),
            edits,
            0,
            Some(canvas_of(&placed)),
        ));
    }
}

/// The smallest type of a figure shown `width` pixels wide, in units, where that is under
/// `floor` pixels: its kind and size in units, with what would do.
pub(crate) struct Small {
    kind: TypeKind,
    /// The type's size, in the figure's units.
    em: i128,
    /// The canvas, in units.
    canvas: i128,
    width: i128,
    floor: i128,
}

/// Exact: `em * width < floor * canvas`, all four fixed-point numbers of 1024 to one.
pub(crate) fn small(figure: &Figure, placed: &Placed, width: i32, floor: i32) -> Option<Small> {
    let (kind, em) = smallest(figure, placed, placed.drawing())
        .into_iter()
        .min_by_key(|&(kind, size)| (size, kind))?;
    let canvas = i128::from(placed.drawing().width);
    let (em, width, floor) = (i128::from(em), i128::from(width), i128::from(floor));
    // None of these products comes near the ends of i128.
    (em.saturating_mul(width) < floor.saturating_mul(canvas)).then_some(Small {
        kind,
        em,
        canvas,
        width,
        floor,
    })
}

/// `numerator / denominator` rounded down, with one decimal place where it has one.
fn tenths(numerator: i128, denominator: i128) -> String {
    let t = numerator
        .saturating_mul(10)
        .checked_div(denominator)
        .unwrap_or_default();
    match t.checked_rem(10).unwrap_or_default() {
        0 => t.saturating_div(10).to_string(),
        part => format!("{}.{part}", t.saturating_div(10)),
    }
}

impl Small {
    /// The least whole width in pixels at which the type is at the floor.
    fn needed_width(&self) -> i128 {
        let product = self.floor.saturating_mul(self.canvas);
        let per_pixel = self.em.saturating_mul(ONE).max(1);
        product
            .saturating_add(per_pixel.saturating_sub(1))
            .checked_div(per_pixel)
            .unwrap_or_default()
    }

    /// The widest canvas, in sub-units, that keeps the floor at this width.
    fn widest_canvas(&self) -> i128 {
        self.em
            .saturating_mul(self.width)
            .checked_div(self.floor.max(1))
            .unwrap_or_default()
    }

    /// The diagnostic, as `code`; `thin` says that routes have come down to the borders' width.
    pub(crate) fn said(&self, code: Code, thin: bool) -> Diagnostic {
        let what = match self.kind {
            TypeKind::Title => "the title",
            TypeKind::Heading => "a heading or table key",
            TypeKind::Label => "a box's label",
            TypeKind::Note => "a note",
            TypeKind::Edge => "the label of a line",
            TypeKind::Chart => "the chart's text",
        };
        let line = if thin {
            " A route is as thin as a border there."
        } else {
            ""
        };
        let widest = self.widest_canvas();
        let mut diagnostic = Diagnostic::new(
            code,
            format!(
                "Shown {} pixels wide, {what} is {} pixels high, under {}. The canvas is {} units \
                 wide: make it at most {}, or show the figure at least {} pixels wide.{line}",
                tenths(self.width, ONE),
                tenths(
                    self.em.saturating_mul(self.width),
                    self.canvas.saturating_mul(ONE)
                ),
                tenths(self.floor, ONE),
                tenths(self.canvas, ONE),
                tenths(widest, ONE),
                self.needed_width(),
            ),
        );
        if self.kind == TypeKind::Chart {
            diagnostic.message.push_str(CHART_SIZE);
        }
        let measurements = &mut diagnostic.measurements;
        let units = |v: i128| Units(i32::try_from(v).unwrap_or(i32::MAX));
        measurements.set("canvas_width", units(self.canvas));
        measurements.set("widest_canvas", units(widest));
        diagnostic
    }
}
