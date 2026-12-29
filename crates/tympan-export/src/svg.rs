//! The SVG writer ([export RFC, "SVG"]).
//!
//! The file uses presentation attributes only: no script, style sheet, font, raster or
//! external reference, so that it draws the same inside an `<img>` under a strict content
//! policy. Every mark stays where the drawing puts it:
//!
//! - a box's border is painted inside its rectangle, as the whole shape in the border's colour
//!   with the inside painted over it, so no half widths and no seam at the outer edge;
//! - a route is stroked with butt ends, centred on its points, with the bends of
//!   [`tympan_model::drawing::bends`], whose ink the scene holds as marks. A segment item is
//!   exactly as wide as its stroke ([kernel RFC, "The segment convention"]), so an odd width in
//!   sub-units is drawn one sub-unit thinner;
//! - a glyph's outline is defined once and placed with `<use>`, under one exact transform for
//!   its line. Its widths are in font units. Its heights are too where the text is not fitted;
//!   where it is ([type RFC, "Fitted heights"]), they are the sub-units the kernel's fit gives,
//!   whole numbers, and a glyph is defined once for each size.
//!
//! [export RFC, "SVG"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#svg
//! [type RFC, "Fitted heights"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-type-on-the-grid.md#fitted-heights
//! [kernel RFC, "The segment convention"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#the-segment-convention

use std::collections::BTreeMap;
use std::fmt;

use tympan_kernel::fit;
use tympan_kernel::geom::{height, width};
use tympan_model::border::border_ring;
use tympan_model::drawing::{
    Bend, Drawing, Op, OpKind, Stretch, area_outline, bends, cut_stretches, dashes, parted,
};
use tympan_model::geom::{PathCommand, Point, Rect};
use tympan_model::kit::{Paint, Rgb8, Shape, Stroke};
use tympan_model::text::{FontInstance, Glyph, Line, Outlines, Part, Run};

use crate::cut;
use crate::decimal::{decimal, font_scale};
use crate::selectable::{self, FontBook};

/// What the drawing does not say about the file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SvgOptions<'a> {
    /// The figure's title, for `<title>`.
    pub title: &'a str,
    /// The figure's `alt`, for `<desc>`.
    pub desc: &'a str,
    /// Starts every `id` in the file, so that figures inlined in one page stay apart. ASCII
    /// letters, digits and `-` are kept; anything else is encoded.
    pub id_prefix: &'a str,
    /// Whether the paper is painted under the figure.
    pub paper: bool,
    /// Whether text is written as `<text>` with embedded subsetted WOFF2 fonts instead of
    /// outlined `<path>` definitions (D5: `false` by default).
    pub selectable_text: bool,
}

/// Why a drawing cannot be written. Text is never left out silently.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SvgError {
    /// The outlines given have no such glyph.
    MissingOutline {
        /// The cut asked for.
        instance: FontInstance,
        /// The glyph asked for.
        glyph: u16,
    },
}

impl fmt::Display for SvgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SvgError::MissingOutline { instance, glyph } => write!(
                f,
                "no outline for glyph {glyph} of font {} at weight {}",
                instance.font.0, instance.weight
            ),
        }
    }
}

impl std::error::Error for SvgError {}

/// Writes a drawing as an SVG document, the same bytes for the same inputs.
///
/// # Errors
///
/// [`SvgError::MissingOutline`] when `outlines` lacks a glyph of the drawing.
pub fn svg(
    drawing: &Drawing,
    outlines: &dyn Outlines,
    options: &SvgOptions,
) -> Result<Vec<u8>, SvgError> {
    let prefix = id_prefix(options.id_prefix);
    let fonts = options.selectable_text.then(|| FontBook::new(&prefix));
    let mut writer = Writer {
        outlines,
        background: drawing.background,
        prefix,
        defs: String::new(),
        body: String::new(),
        glyphs: BTreeMap::new(),
        gradients: Vec::new(),
        fonts,
    };
    if options.paper {
        for op in &drawing.ops {
            writer.op(op)?;
        }
    } else {
        writer.cut_out(drawing)?;
    }
    let style = writer
        .fonts
        .as_ref()
        .map_or_else(String::new, FontBook::style_element);
    let (w, h) = (decimal(drawing.width), decimal(drawing.height));
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" \
         viewBox=\"0 0 {w} {h}\" role=\"img\">\n<title>{}</title>\n<desc>{}</desc>\n",
        escape(options.title),
        escape(options.desc),
    );
    if !style.is_empty() || !writer.defs.is_empty() {
        out.push_str(&format!("<defs>\n{style}{}</defs>\n", writer.defs));
    }
    if options.paper {
        out.push_str(&format!(
            "<rect width=\"{w}\" height=\"{h}\" fill=\"{}\"/>\n",
            hex(drawing.background)
        ));
    }
    out.push_str(&writer.body);
    out.push_str("</svg>\n");
    Ok(out.into_bytes())
}

/// Some entries of a drawing as a small SVG of their own, transparent and on one line, whose
/// `viewBox` is `view`, so that every coordinate is the one the whole file has
/// ([plan RFC, "What each kind of step holds"]).
///
/// # Errors
///
/// As [`svg`].
///
/// [plan RFC, "What each kind of step holds"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-drawing-plan.md#what-each-kind-of-step-holds
pub fn artwork(
    ops: &[Op],
    view: Rect,
    outlines: &dyn Outlines,
    prefix: &str,
) -> Result<String, SvgError> {
    artwork_on(
        ops,
        view,
        Rgb8 {
            r: 255,
            g: 255,
            b: 255,
        },
        outlines,
        prefix,
    )
}

/// As [`artwork`], given the drawing's paper colour so dark-theme optical weight compensation
/// matches the full SVG export.
///
/// # Errors
///
/// As [`svg`].
pub fn artwork_on(
    ops: &[Op],
    view: Rect,
    background: Rgb8,
    outlines: &dyn Outlines,
    prefix: &str,
) -> Result<String, SvgError> {
    let mut writer = Writer {
        outlines,
        background,
        prefix: id_prefix(prefix),
        defs: String::new(),
        body: String::new(),
        glyphs: BTreeMap::new(),
        gradients: Vec::new(),
        fonts: None,
    };
    for op in ops {
        writer.op(op)?;
    }
    let (w, h) = (decimal(width(view)), decimal(height(view)));
    let defs = match writer.defs.as_str() {
        "" => String::new(),
        defs => format!("<defs>{defs}</defs>"),
    };
    let whole = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" \
         viewBox=\"{} {} {w} {h}\">{defs}{}</svg>",
        decimal(view.x0),
        decimal(view.y0),
        writer.body
    );
    Ok(whole.replace('\n', ""))
}

/// Path data for a filled outline, in scene units.
#[must_use]
pub fn outline_data(path: &[PathCommand]) -> String {
    path_data(path, pair)
}

/// `#rrggbb`.
#[must_use]
pub fn hex_color(color: Rgb8) -> String {
    hex(color)
}

/// What tells one definition of a glyph from another: its cut, itself, where it is fitted the
/// size, its height over the baseline, whether it takes the lowercase line, and whether dark-theme
/// optical weight compensation is active.
type Defined = (FontInstance, u16, Option<(i32, i32, bool)>, bool);

/// One sub-unit in scene units, `1 / 1024`, which is exact.
const SUBUNIT: &str = "0.0009765625";

/// The file being written.
struct Writer<'a> {
    outlines: &'a dyn Outlines,
    background: Rgb8,
    prefix: String,
    defs: String,
    body: String,
    /// The id of each glyph already defined; `None` for a blank one.
    glyphs: BTreeMap<Defined, Option<String>>,
    /// The gradients already defined; a gradient's id is its place here.
    gradients: Vec<Paint<Rgb8>>,
    /// Embedded subsetted WOFF2 fonts when `selectable_text` is enabled.
    fonts: Option<FontBook>,
}

impl Writer<'_> {
    /// The entries of a drawing whose paper is left out. One that parts what is under it is not
    /// painted: each entry it lies on is drawn through a mask that is black there. An entry
    /// nothing parts is written as in any file, so a figure without such paint has no mask.
    fn cut_out(&mut self, drawing: &Drawing) -> Result<(), SvgError> {
        let (w, h) = (decimal(drawing.width), decimal(drawing.height));
        let mut masks = 0_usize;
        for (op, over) in cut::through(&drawing.ops) {
            if over.is_empty() {
                self.op(op)?;
                continue;
            }
            let id = format!("{}-m{masks}", self.prefix);
            masks = masks.saturating_add(1);
            let before = std::mem::take(&mut self.body);
            for parting in over {
                self.op(&cut::black(parting))?;
            }
            let holes = std::mem::replace(&mut self.body, before);
            self.defs.push_str(&format!(
                "<mask id=\"{id}\" maskUnits=\"userSpaceOnUse\" x=\"0\" y=\"0\" width=\"{w}\" \
                 height=\"{h}\">\n<rect width=\"{w}\" height=\"{h}\" fill=\"#ffffff\"/>\n\
                 {holes}</mask>\n"
            ));
            self.body.push_str(&format!("<g mask=\"url(#{id})\">\n"));
            self.op(op)?;
            self.body.push_str("</g>\n");
        }
        Ok(())
    }

    fn op(&mut self, op: &Op) -> Result<(), SvgError> {
        match &op.kind {
            OpKind::Rect {
                rect,
                radius,
                fill,
                stroke,
                dash,
                gaps,
            } => match border_ring(*rect, *radius, *stroke, dash.as_ref(), gaps) {
                None => self.rect(*rect, *radius, *fill, *stroke),
                Some(border) => {
                    self.rect(*rect, *radius, *fill, None);
                    if !border.path.is_empty() {
                        self.symbol(Point { x: 0, y: 0 }, &[border], "");
                    }
                }
            },
            OpKind::Route {
                points,
                radius,
                width,
                color,
                dash,
                stem,
                gaps,
            } => {
                let drawn = half(*width).saturating_mul(2);
                if dash.is_none() && stem.is_none() && gaps.is_empty() {
                    let turns = bends(points, *radius, drawn);
                    self.route(points, &turns, *width, *color);
                } else {
                    let whole = match dash {
                        Some(dash) => dashes(points, *radius, drawn, *dash),
                        None => vec![Stretch {
                            points: points.clone(),
                            bends: bends(points, *radius, drawn),
                        }],
                    };
                    let whole = if gaps.is_empty() {
                        whole
                    } else {
                        cut_stretches(points, *radius, drawn, &whole, gaps)
                    };
                    match stem {
                        Some(stem) => {
                            let (own, shared) = parted(points, &whole, *stem, drawn);
                            self.dashed(&own, *width, *color);
                            self.dashed(&shared, *width, stem.color);
                        }
                        None => self.dashed(&whole, *width, *color),
                    }
                }
            }
            OpKind::Curve {
                pieces,
                width,
                color,
                dash,
            } => self.curve(pieces, *width, *color, *dash),
            OpKind::Head {
                kind,
                tip,
                direction,
                size,
                color,
            } => self.head(&kind.path(*tip, *direction, *size), *color),
            OpKind::Polygon { points, fill } => self.polygon(points, *fill),
            OpKind::Area {
                upper, lower, fill, ..
            } => self.polygon(&area_outline(upper, lower), *fill),
            OpKind::Glyphs {
                line,
                origin,
                color,
            } => self.text(line, *origin, *color)?,
            OpKind::Rule {
                from,
                to,
                width,
                color,
                dash,
                ..
            } => match dash {
                None => self.stroke(&[*from, *to], *width, *color, "butt"),
                Some(dash) => self.dashed(&dashes(&[*from, *to], 0, *width, *dash), *width, *color),
            },
            OpKind::Line {
                points,
                width,
                color,
                ..
            } => self.stroke(points, *width, *color, "round"),
            OpKind::Dot {
                centre,
                radius,
                color,
                ..
            } => self.body.push_str(&format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\"/>\n",
                decimal(centre.x),
                decimal(centre.y),
                decimal(*radius),
                hex(*color)
            )),
            OpKind::Symbol { origin, shapes } => self.symbol(*origin, shapes, ""),
            OpKind::Outline {
                rect,
                shape,
                unit,
                radius,
                fill,
                stroke,
                dash,
            } => {
                let shapes = shape.painted(*rect, *unit, *radius, *fill, *stroke, dash.as_ref());
                // Round, so that a sharp corner inks no further than half the border.
                let joins = " stroke-linejoin=\"round\"";
                self.symbol(Point { x: 0, y: 0 }, &shapes, joins);
            }
        }
        Ok(())
    }

    fn rect(&mut self, rect: Rect, radius: i32, fill: Option<Rgb8>, stroke: Option<Stroke<Rgb8>>) {
        let radius = radius.min(half(width(rect))).min(half(height(rect))).max(0);
        let Some(border) = stroke.filter(|s| s.width > 0) else {
            if let Some(fill) = fill {
                self.body.push_str(&rect_element(rect, radius, fill));
            }
            return;
        };
        // The inside of the border, when the two sides do not meet.
        let inner = (border.width < half(width(rect).saturating_add(1))
            && border.width < half(height(rect).saturating_add(1)))
        .then(|| Rect {
            x0: rect.x0.saturating_add(border.width),
            y0: rect.y0.saturating_add(border.width),
            x1: rect.x1.saturating_sub(border.width),
            y1: rect.y1.saturating_sub(border.width),
        });
        let inner_radius = radius.saturating_sub(border.width).max(0);
        match (inner, fill) {
            (None, _) => self
                .body
                .push_str(&rect_element(rect, radius, border.color)),
            (Some(inner), Some(fill)) => {
                self.body
                    .push_str(&rect_element(rect, radius, border.color));
                self.body.push_str(&rect_element(inner, inner_radius, fill));
            }
            // An open inside: a ring, the two outlines filled with the even-odd rule.
            (Some(inner), None) => self.body.push_str(&format!(
                "<path d=\"{}{}\" fill-rule=\"evenodd\" fill=\"{}\"/>\n",
                rounded(rect, radius),
                rounded(inner, inner_radius),
                hex(border.color)
            )),
        }
    }

    /// A chart's line: `ends` is `butt` or `round`, and a round one has round joins too.
    fn stroke(&mut self, points: &[Point], width: i32, color: Rgb8, ends: &str) {
        if width <= 0 || points.len() < 2 {
            return;
        }
        let corners: Vec<String> = points.iter().map(|p| pair(*p)).collect();
        let joins = if ends == "round" {
            " stroke-linecap=\"round\" stroke-linejoin=\"round\""
        } else {
            ""
        };
        self.body.push_str(&format!(
            "<path d=\"M{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"{joins}/>\n",
            corners.join("L"),
            hex(color),
            decimal(width)
        ));
    }

    fn route(&mut self, points: &[Point], turns: &[Option<Bend>], width: i32, color: Rgb8) {
        // The segment covers `width / 2`, rounded down, before its centre line.
        let width = half(width).saturating_mul(2);
        if width <= 0 || points.len() < 2 {
            return;
        }
        self.stroked(&line_data(points, turns), width, color);
    }

    /// The pieces of a dashed or interrupted line, as one path of many subpaths.
    fn dashed(&mut self, stretches: &[Stretch], width: i32, color: Rgb8) {
        let width = half(width).saturating_mul(2);
        if width <= 0 || stretches.is_empty() {
            return;
        }
        let d: String = stretches
            .iter()
            .map(|s| line_data(&s.points, &s.bends))
            .collect();
        if !d.is_empty() {
            self.stroked(&d, width, color);
        }
    }

    fn stroked(&mut self, d: &str, width: i32, color: Rgb8) {
        self.body.push_str(&format!(
            "<path d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>\n",
            hex(color),
            decimal(width)
        ));
    }

    fn curve(
        &mut self,
        pieces: &[tympan_kernel::CurvePiece],
        width: i32,
        color: Rgb8,
        dash: Option<tympan_model::drawing::Dash>,
    ) {
        let mut d = String::new();
        for (i, piece) in pieces.iter().enumerate() {
            if i == 0 {
                d.push('M');
                d.push_str(&pair(piece.p0));
            }
            match piece.kind {
                tympan_kernel::CurveKind::Line => {
                    d.push('L');
                    d.push_str(&pair(piece.p3));
                }
                tympan_kernel::CurveKind::Quad { ctrl } => {
                    d.push('Q');
                    d.push_str(&pair(ctrl));
                    d.push(' ');
                    d.push_str(&pair(piece.p3));
                }
                tympan_kernel::CurveKind::Cubic { c1, c2 } => {
                    d.push('C');
                    d.push_str(&pair(c1));
                    d.push(' ');
                    d.push_str(&pair(c2));
                    d.push(' ');
                    d.push_str(&pair(piece.p3));
                }
            }
        }
        if d.is_empty() {
            return;
        }
        let dash_attr = match dash {
            Some(dd) => format!(
                " stroke-dasharray=\"{} {}\"",
                decimal(dd.on),
                decimal(dd.off)
            ),
            None => String::new(),
        };
        self.body.push_str(&format!(
            "<path d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" \
             stroke-linecap=\"round\" stroke-linejoin=\"round\"{dash_attr}/>\n",
            hex(color),
            decimal(width),
        ));
    }

    fn head(&mut self, path: &[PathCommand], fill: Rgb8) {
        self.body.push_str(&format!(
            "<path d=\"{}\" fill=\"{}\"/>\n",
            path_data(path, pair),
            hex(fill)
        ));
    }

    fn polygon(&mut self, points: &[Point], fill: Rgb8) {
        let corners: Vec<String> = points.iter().map(|p| pair(*p)).collect();
        if !corners.is_empty() {
            self.body.push_str(&format!(
                "<path d=\"M{}Z\" fill=\"{}\"/>\n",
                corners.join("L"),
                hex(fill)
            ));
        }
    }

    fn text(&mut self, line: &Line, origin: Point, color: Rgb8) -> Result<(), SvgError> {
        let from_origin = |p: Point| Point {
            x: origin.x.saturating_add(p.x),
            y: origin.y.saturating_add(p.y),
        };
        let mut pending = Vec::new();
        for part in &line.parts {
            match part {
                Part::Run { at, run } => {
                    let at = from_origin(*at);
                    if self.fonts.is_some() && FontBook::can_select(run) {
                        let fitted = optical_fit(run);
                        let dark = fitted.is_none()
                            && luma(self.background) < 128
                            && luma(color) > luma(self.background);
                        if let Some(fonts) = &mut self.fonts {
                            let clusters =
                                fonts.register_run(run, at, fitted, dark, self.outlines)?;
                            pending.extend(clusters);
                        }
                    } else {
                        if !pending.is_empty() {
                            self.body
                                .push_str(&selectable::format_text(&pending, color));
                            pending.clear();
                        }
                        self.run(run, at, color)?;
                    }
                }
                Part::Rule { rect } => {
                    if !pending.is_empty() {
                        self.body
                            .push_str(&selectable::format_text(&pending, color));
                        pending.clear();
                    }
                    let (low, high) = (
                        from_origin(Point {
                            x: rect.x0,
                            y: rect.y0,
                        }),
                        from_origin(Point {
                            x: rect.x1,
                            y: rect.y1,
                        }),
                    );
                    let corners = [
                        low,
                        Point {
                            x: high.x,
                            y: low.y,
                        },
                        high,
                        Point {
                            x: low.x,
                            y: high.y,
                        },
                    ];
                    self.polygon(&corners, color);
                }
            }
        }
        if !pending.is_empty() {
            self.body
                .push_str(&selectable::format_text(&pending, color));
        }
        Ok(())
    }

    fn run(&mut self, run: &Run, origin: Point, color: Rgb8) -> Result<(), SvgError> {
        let mut uses = String::new();
        // Standard SVGs emit pure unfitted optical glyph outlines; only explicitly snapped
        // drawings (`heights.level == true`) apply vertical pixel-fitting.
        let fitted = optical_fit(run);
        let dark =
            fitted.is_none() && luma(self.background) < 128 && luma(color) > luma(self.background);
        for glyph in &run.glyphs {
            let Some(id) = self.glyph(run, glyph, fitted, dark)? else {
                continue;
            };
            uses.push_str(&format!("<use href=\"#{id}\" x=\"{}\"", glyph.x));
            // A fitted definition stands at its height already.
            if glyph.y != 0 && fitted.is_none() {
                uses.push_str(&format!(" y=\"{}\"", glyph.y));
            }
            uses.push_str("/>");
        }
        if !uses.is_empty() {
            let scale = font_scale(run.size, run.upem);
            let upright = if fitted.is_some() { SUBUNIT } else { &scale };
            // Glyphs have y upwards, the drawing downwards: the second factor flips them.
            self.body.push_str(&format!(
                "<g transform=\"translate({}) scale({scale} -{upright})\" fill=\"{}\">{uses}</g>\n",
                pair(origin),
                hex(color)
            ));
        }
        Ok(())
    }

    /// The id of a glyph's definition, written on first use; `None` for a blank glyph.
    fn glyph(
        &mut self,
        run: &Run,
        glyph: &Glyph,
        fitted: Option<fit::Fit>,
        dark: bool,
    ) -> Result<Option<String>, SvgError> {
        let apart = fitted.map(|_| (run.size, glyph.y, glyph.takes.x));
        let defined = (run.instance, glyph.id, apart, dark);
        if let Some(known) = self.glyphs.get(&defined) {
            return Ok(known.clone());
        }
        let outline = if dark {
            self.outlines.dark_outline(run.instance, glyph.id)
        } else {
            self.outlines.outline(run.instance, glyph.id)
        }
        .ok_or(SvgError::MissingOutline {
            instance: run.instance,
            glyph: glyph.id,
        })?;
        let id = (!outline.commands.is_empty())
            .then(|| format!("{}-g{}", self.prefix, self.glyphs.len()));
        if let Some(id) = &id {
            let d = path_data(&outline.commands, |p| {
                let y = match &fitted {
                    Some(on) => fit(glyph.y.saturating_add(p.y), on, glyph.takes),
                    None => p.y,
                };
                format!("{} {y}", p.x)
            });
            self.defs
                .push_str(&format!("<path id=\"{id}\" d=\"{d}\"/>\n"));
        }
        self.glyphs.insert(defined, id.clone());
        Ok(id)
    }

    fn symbol(&mut self, origin: Point, shapes: &[Shape<Rgb8>], joins: &str) {
        if shapes.is_empty() {
            return;
        }
        let mut group = format!("<g transform=\"translate({})\">", pair(origin));
        for shape in shapes {
            let fill = match &shape.fill {
                None => "none".to_owned(),
                Some(Paint::Solid(color)) => hex(*color),
                Some(paint @ Paint::Linear { .. }) => format!("url(#{})", self.gradient(paint)),
            };
            group.push_str(&format!(
                "<path d=\"{}\" fill=\"{fill}\"",
                path_data(&shape.path, pair)
            ));
            if let Some(stroke) = shape.stroke.filter(|s| s.width > 0) {
                group.push_str(&format!(
                    " stroke=\"{}\" stroke-width=\"{}\"{joins}",
                    hex(stroke.color),
                    decimal(stroke.width)
                ));
                if shape.round_caps {
                    group.push_str(" stroke-linecap=\"round\"");
                }
                if shape.round_joins && joins.is_empty() {
                    group.push_str(" stroke-linejoin=\"round\"");
                }
            }
            group.push_str("/>");
        }
        group.push_str("</g>\n");
        self.body.push_str(&group);
    }

    /// The id of a gradient's definition, written on first use. Its coordinates are in the
    /// user space of the path that uses it, so equal symbols share it.
    fn gradient(&mut self, paint: &Paint<Rgb8>) -> String {
        if let Some(known) = self.gradients.iter().position(|g| g == paint) {
            return format!("{}-p{known}", self.prefix);
        }
        let id = format!("{}-p{}", self.prefix, self.gradients.len());
        if let Paint::Linear { from, to, stops } = paint {
            self.defs.push_str(&format!(
                "<linearGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" \
                 y1=\"{}\" x2=\"{}\" y2=\"{}\">",
                decimal(from.x),
                decimal(from.y),
                decimal(to.x),
                decimal(to.y)
            ));
            for stop in stops {
                self.defs.push_str(&format!(
                    "<stop offset=\"{}\" stop-color=\"{}\"/>",
                    decimal(i32::from(stop.at.min(1024))),
                    hex(stop.color)
                ));
            }
            self.defs.push_str("</linearGradient>\n");
        }
        self.gradients.push(paint.clone());
        id
    }
}

/// Half of a length, rounded down.
/// The path data of one unbroken line.
fn line_data(points: &[Point], turns: &[Option<Bend>]) -> String {
    let Some(first) = points.first() else {
        return String::new();
    };
    let mut d = format!("M{}", pair(*first));
    for (corner, bend) in points.iter().skip(1).zip(turns) {
        match bend {
            Some(b) => d.push_str(&format!(
                "L{}A{r} {r} 0 0 {} {}",
                pair(b.enter),
                u8::from(b.clockwise),
                pair(b.leave),
                r = decimal(b.radius),
            )),
            None => d.push_str(&format!("L{}", pair(*corner))),
        }
    }
    if let Some(last) = points.last() {
        d.push_str(&format!("L{}", pair(*last)));
    }
    d
}

fn half(length: i32) -> i32 {
    length.checked_div(2).unwrap_or(0)
}

/// Only snapped runs (`heights.level == true`) apply vertical pixel-fitting in SVG.
fn optical_fit(run: &Run) -> Option<fit::Fit> {
    run.heights
        .is_some_and(|h| h.level)
        .then(|| run.fit())
        .flatten()
}

/// Rec. 709 luma of an sRGB colour, `0..=255`.
fn luma(c: Rgb8) -> u32 {
    u32::from(c.r)
        .saturating_mul(54)
        .saturating_add(u32::from(c.g).saturating_mul(183))
        .saturating_add(u32::from(c.b).saturating_mul(19))
        >> 8
}

fn pair(p: Point) -> String {
    format!("{} {}", decimal(p.x), decimal(p.y))
}

fn path_data(commands: &[PathCommand], point: impl Fn(Point) -> String) -> String {
    let mut d = String::new();
    for command in commands {
        let step = match *command {
            PathCommand::MoveTo(p) => format!("M{}", point(p)),
            PathCommand::LineTo(p) => format!("L{}", point(p)),
            PathCommand::QuadTo(c, p) => format!("Q{} {}", point(c), point(p)),
            PathCommand::CubicTo(a, b, p) => {
                format!("C{} {} {}", point(a), point(b), point(p))
            }
            PathCommand::Close => "Z".to_owned(),
        };
        d.push_str(&step);
    }
    d
}

/// A `<rect>`; `radius` is already clamped.
fn rect_element(rect: Rect, radius: i32, fill: Rgb8) -> String {
    let corners = if radius > 0 {
        format!(" rx=\"{}\"", decimal(radius))
    } else {
        String::new()
    };
    format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{corners} fill=\"{}\"/>\n",
        decimal(rect.x0),
        decimal(rect.y0),
        decimal(width(rect)),
        decimal(height(rect)),
        hex(fill)
    )
}

/// The outline of a rounded rectangle as path data, clockwise; `radius` is already clamped.
fn rounded(rect: Rect, radius: i32) -> String {
    let (x0, y0, x1, y1) = (rect.x0, rect.y0, rect.x1, rect.y1);
    let at = |x: i32, y: i32| pair(Point { x, y });
    if radius <= 0 {
        return format!(
            "M{}L{}L{}L{}Z",
            at(x0, y0),
            at(x1, y0),
            at(x1, y1),
            at(x0, y1)
        );
    }
    let (left, right) = (x0.saturating_add(radius), x1.saturating_sub(radius));
    let (top, bottom) = (y0.saturating_add(radius), y1.saturating_sub(radius));
    let r = decimal(radius);
    let arc = format!("A{r} {r} 0 0 1 ");
    format!(
        "M{}L{}{arc}{}L{}{arc}{}L{}{arc}{}L{}{arc}{}Z",
        at(left, y0),
        at(right, y0),
        at(x1, top),
        at(x1, bottom),
        at(right, y1),
        at(left, y1),
        at(x0, bottom),
        at(x0, top),
        at(left, y0),
    )
}

fn hex(c: Rgb8) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// Text for element content or a quoted attribute. A character XML cannot hold at all becomes
/// U+FFFD.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '\r' => out.push_str("&#13;"),
            '\t' | '\n' => out.push(c),
            '\0'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => out.push('\u{fffd}'),
            other => out.push(other),
        }
    }
    out
}

/// A prefix that is safe in an `id` and in `url(#...)`, different for different inputs:
/// other characters, `_` included, become `_hex_`, and `_-` marks a prefix that had to be
/// given a start.
fn id_prefix(given: &str) -> String {
    let start = if given.starts_with(|c: char| c.is_ascii_alphabetic()) {
        ""
    } else {
        "_-"
    };
    let mut out = start.to_owned();
    for c in given.chars() {
        if c.is_ascii_alphanumeric() || c == '-' {
            out.push(c);
        } else {
            out.push_str(&format!("_{:x}_", u32::from(c)));
        }
    }
    out
}
