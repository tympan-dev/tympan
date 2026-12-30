//! The shapes of the file, and the definitions they use.

use tympan_kernel::geom::{height, width};
use tympan_model::drawing::{Bend, Stretch};
use tympan_model::geom::{PathCommand, Point, Rect};
use tympan_model::kit::{Paint, Rgb8, Shape, Stroke};

use super::data::{half, hex, line_data, pair, path_data, rect_element, rounded};
use crate::decimal::decimal;

/// The markup written so far.
pub(super) struct Page {
    /// Starts every id.
    pub(super) prefix: String,
    pub(super) defs: String,
    pub(super) body: String,
    /// The gradients already defined; a gradient's id is its place here.
    gradients: Vec<Paint<Rgb8>>,
}

impl Page {
    pub(super) fn new(prefix: String) -> Self {
        Self {
            prefix,
            defs: String::new(),
            body: String::new(),
            gradients: Vec::new(),
        }
    }

    pub(super) fn rect(
        &mut self,
        rect: Rect,
        radius: i32,
        fill: Option<Rgb8>,
        stroke: Option<Stroke<Rgb8>>,
    ) {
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
    pub(super) fn stroke(&mut self, points: &[Point], width: i32, color: Rgb8, ends: &str) {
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

    pub(super) fn route(
        &mut self,
        points: &[Point],
        turns: &[Option<Bend>],
        width: i32,
        color: Rgb8,
    ) {
        // The segment covers `width / 2`, rounded down, before its centre line.
        let width = half(width).saturating_mul(2);
        if width <= 0 || points.len() < 2 {
            return;
        }
        self.stroked(&line_data(points, turns), width, color);
    }

    /// The pieces of a dashed or interrupted line, as one path of many subpaths.
    pub(super) fn dashed(&mut self, stretches: &[Stretch], width: i32, color: Rgb8) {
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

    pub(super) fn curve(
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

    pub(super) fn head(&mut self, path: &[PathCommand], fill: Rgb8) {
        self.body.push_str(&format!(
            "<path d=\"{}\" fill=\"{}\"/>\n",
            path_data(path, pair),
            hex(fill)
        ));
    }

    pub(super) fn polygon(&mut self, points: &[Point], fill: Rgb8) {
        let corners: Vec<String> = points.iter().map(|p| pair(*p)).collect();
        if !corners.is_empty() {
            self.body.push_str(&format!(
                "<path d=\"M{}Z\" fill=\"{}\"/>\n",
                corners.join("L"),
                hex(fill)
            ));
        }
    }

    pub(super) fn symbol(&mut self, origin: Point, shapes: &[Shape<Rgb8>], joins: &str) {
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
