//! A drawing's entries, one by one, into the page.

use tympan_model::border::border_ring;
use tympan_model::drawing::{
    Drawing, Op, OpKind, Stretch, area_outline, bends, cut_stretches, dashes, parted,
};
use tympan_model::geom::Point;
use tympan_model::kit::Rgb8;
use tympan_model::text::Outlines;

use super::SvgError;
use super::data::{half, hex};
use super::lettering::Lettering;
use super::page::Page;
use crate::cut;
use crate::decimal::decimal;
use crate::selectable::FontBook;

/// The file being written.
pub(super) struct Writer<'a> {
    pub(super) page: Page,
    pub(super) lettering: Lettering<'a>,
}

impl<'a> Writer<'a> {
    pub(super) fn new(
        outlines: &'a dyn Outlines,
        background: Rgb8,
        prefix: String,
        fonts: Option<FontBook>,
    ) -> Self {
        Self {
            page: Page::new(prefix),
            lettering: Lettering::new(outlines, background, fonts),
        }
    }

    /// The entries of a drawing whose paper is left out. One that parts what is under it is not
    /// painted: each entry it lies on is drawn through a mask that is black there. An entry
    /// nothing parts is written as in any file, so a figure without such paint has no mask.
    pub(super) fn cut_out(&mut self, drawing: &Drawing) -> Result<(), SvgError> {
        let (w, h) = (decimal(drawing.width), decimal(drawing.height));
        let mut masks = 0_usize;
        for (op, over) in cut::through(&drawing.ops) {
            if over.is_empty() {
                self.op(op)?;
                continue;
            }
            let id = format!("{}-m{masks}", self.page.prefix);
            masks = masks.saturating_add(1);
            let before = std::mem::take(&mut self.page.body);
            for parting in over {
                self.op(&cut::black(parting))?;
            }
            let holes = std::mem::replace(&mut self.page.body, before);
            self.page.defs.push_str(&format!(
                "<mask id=\"{id}\" maskUnits=\"userSpaceOnUse\" x=\"0\" y=\"0\" width=\"{w}\" \
                 height=\"{h}\">\n<rect width=\"{w}\" height=\"{h}\" fill=\"#ffffff\"/>\n\
                 {holes}</mask>\n"
            ));
            self.page
                .body
                .push_str(&format!("<g mask=\"url(#{id})\">\n"));
            self.op(op)?;
            self.page.body.push_str("</g>\n");
        }
        Ok(())
    }

    pub(super) fn op(&mut self, op: &Op) -> Result<(), SvgError> {
        match &op.kind {
            OpKind::Rect {
                rect,
                radius,
                fill,
                stroke,
                dash,
                gaps,
            } => match border_ring(*rect, *radius, *stroke, dash.as_ref(), gaps) {
                None => self.page.rect(*rect, *radius, *fill, *stroke),
                Some(border) => {
                    self.page.rect(*rect, *radius, *fill, None);
                    if !border.path.is_empty() {
                        self.page.symbol(Point { x: 0, y: 0 }, &[border], "");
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
                    self.page.route(points, &turns, *width, *color);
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
                            self.page.dashed(&own, *width, *color);
                            self.page.dashed(&shared, *width, stem.color);
                        }
                        None => self.page.dashed(&whole, *width, *color),
                    }
                }
            }
            OpKind::Curve {
                pieces,
                width,
                color,
                dash,
            } => self.page.curve(pieces, *width, *color, *dash),
            OpKind::Head {
                kind,
                tip,
                direction,
                size,
                color,
            } => self.page.head(&kind.path(*tip, *direction, *size), *color),
            OpKind::Polygon { points, fill } => self.page.polygon(points, *fill),
            OpKind::Area {
                upper, lower, fill, ..
            } => self.page.polygon(&area_outline(upper, lower), *fill),
            OpKind::Glyphs {
                line,
                origin,
                color,
            } => self.lettering.text(&mut self.page, line, *origin, *color)?,
            OpKind::Rule {
                from,
                to,
                width,
                color,
                dash,
                ..
            } => match dash {
                None => self.page.stroke(&[*from, *to], *width, *color, "butt"),
                Some(dash) => {
                    self.page
                        .dashed(&dashes(&[*from, *to], 0, *width, *dash), *width, *color)
                }
            },
            OpKind::Line {
                points,
                width,
                color,
                ..
            } => self.page.stroke(points, *width, *color, "round"),
            OpKind::Dot {
                centre,
                radius,
                color,
                ..
            } => self.page.body.push_str(&format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\"/>\n",
                decimal(centre.x),
                decimal(centre.y),
                decimal(*radius),
                hex(*color)
            )),
            OpKind::Symbol { origin, shapes } => self.page.symbol(*origin, shapes, ""),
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
                self.page.symbol(Point { x: 0, y: 0 }, &shapes, joins);
            }
        }
        Ok(())
    }
}
