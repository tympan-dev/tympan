//! Each entry of a drawing on the canvas.

use tympan_model::border::border_ring;
use tympan_model::drawing::{OpKind, Stretch, area_outline, bends, cut_stretches, dashes, parted};
use tympan_model::geom::{Point, Rect};
use tympan_model::text::Outlines;
use zeno::{Cap, Command, Fill, Join, Stroke};

use super::canvas::{Canvas, Source};
use super::path::{at, command, pixels, polygon, rounded, route, text};
use crate::snapdraw::ExportError;

impl Canvas {
    /// Paints one entry of a drawing in device pixels.
    pub(crate) fn op(&mut self, kind: &OpKind, outlines: &dyn Outlines) -> Result<(), ExportError> {
        match kind {
            OpKind::Rect {
                rect,
                radius,
                fill,
                stroke,
                dash,
                gaps,
            } => match border_ring(*rect, *radius, *stroke, dash.as_ref(), gaps) {
                None => self.rect(*rect, *radius, *fill, stroke.map(|s| (s.width, s.color))),
                Some(border) => {
                    self.rect(*rect, *radius, *fill, None);
                    if !border.path.is_empty() {
                        self.symbol(Point { x: 0, y: 0 }, &[border], Join::Miter);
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
                if dash.is_none() && stem.is_none() && gaps.is_empty() {
                    let turns = bends(points, *radius, *width);
                    self.fill(&route(points, &turns, *width), Fill::NonZero, *color);
                } else {
                    let whole = match dash {
                        Some(dash) => dashes(points, *radius, *width, *dash),
                        None => vec![Stretch {
                            points: points.clone(),
                            bends: bends(points, *radius, *width),
                        }],
                    };
                    let whole = if gaps.is_empty() {
                        whole
                    } else {
                        cut_stretches(points, *radius, *width, &whole, gaps)
                    };
                    match stem {
                        Some(stem) => {
                            let (own, shared) = parted(points, &whole, *stem, *width);
                            for (part, color) in [(own, *color), (shared, stem.color)] {
                                let path: Vec<Command> = part
                                    .iter()
                                    .flat_map(|s| route(&s.points, &s.bends, *width))
                                    .collect();
                                self.fill(&path, Fill::NonZero, color);
                            }
                        }
                        None => {
                            let path: Vec<Command> = whole
                                .iter()
                                .flat_map(|s| route(&s.points, &s.bends, *width))
                                .collect();
                            self.fill(&path, Fill::NonZero, *color);
                        }
                    }
                }
            }
            OpKind::Curve {
                pieces,
                width,
                color,
                dash,
            } => {
                let mut path = Vec::new();
                for (i, piece) in pieces.iter().enumerate() {
                    if i == 0 {
                        path.push(Command::MoveTo(at(piece.p0)));
                    }
                    match piece.kind {
                        tympan_kernel::CurveKind::Line => {
                            path.push(Command::LineTo(at(piece.p3)));
                        }
                        tympan_kernel::CurveKind::Quad { ctrl } => {
                            path.push(Command::QuadTo(at(ctrl), at(piece.p3)));
                        }
                        tympan_kernel::CurveKind::Cubic { c1, c2 } => {
                            path.push(Command::CurveTo(at(c1), at(c2), at(piece.p3)));
                        }
                    }
                }
                let w = pixels(*width);
                let mut base_stroke = zeno::Stroke::new(w);
                base_stroke.cap(Cap::Round).join(Join::Round);
                let dash_arr;
                if let Some(d) = dash {
                    dash_arr = [pixels(d.on), pixels(d.off)];
                    base_stroke.dash(&dash_arr, 0.0);
                }
                self.paint(&path, base_stroke, &Source::Solid(*color));
            }
            OpKind::Head {
                kind,
                tip,
                direction,
                size,
                color,
            } => {
                let path: Vec<Command> = kind
                    .path(*tip, *direction, *size)
                    .into_iter()
                    .map(|c| command(c, at))
                    .collect();
                self.fill(&path, Fill::NonZero, *color);
            }
            OpKind::Polygon { points, fill } => {
                self.fill(&polygon(points), Fill::NonZero, *fill);
            }
            OpKind::Area {
                upper, lower, fill, ..
            } => {
                let outline = area_outline(upper, lower);
                self.fill(&polygon(&outline), Fill::NonZero, *fill);
            }
            OpKind::Glyphs {
                line,
                origin,
                color,
            } => {
                // A line is one path, so that a rule which meets a glyph is one shape with it:
                // its strength is that of its words, the largest type in it.
                let size = line.runs().map(|run| run.size).max().unwrap_or(0);
                self.text(&text(line, *origin, outlines, self.fit_text)?, *color, size);
            }
            OpKind::Rule {
                from,
                to,
                width,
                color,
                dash,
                ..
            } => {
                let ends = |a: Point, b: Point| [Command::MoveTo(at(a)), Command::LineTo(at(b))];
                let path: Vec<Command> = match dash {
                    None => ends(*from, *to).to_vec(),
                    Some(dash) => dashes(&[*from, *to], 0, *width, *dash)
                        .iter()
                        .flat_map(|s| match s.points.as_slice() {
                            [a, .., b] => ends(*a, *b).to_vec(),
                            _ => Vec::new(),
                        })
                        .collect(),
                };
                self.paint(&path, Stroke::new(pixels(*width)), &Source::Solid(*color));
            }
            OpKind::Line {
                points,
                width,
                color,
                ..
            } => {
                let mut path = polygon(points);
                // The line is open: without the closing command.
                path.pop();
                let mut style = Stroke::new(pixels(*width));
                style.join(Join::Round).cap(Cap::Round);
                self.paint(&path, style, &Source::Solid(*color));
            }
            OpKind::Dot {
                centre,
                radius,
                color,
                ..
            } => {
                let square = Rect {
                    x0: centre.x.saturating_sub(*radius),
                    y0: centre.y.saturating_sub(*radius),
                    x1: centre.x.saturating_add(*radius),
                    y1: centre.y.saturating_add(*radius),
                };
                self.fill(&rounded(square, *radius), Fill::NonZero, *color);
            }
            OpKind::Symbol { origin, shapes } => self.symbol(*origin, shapes, Join::Miter),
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
                self.symbol(Point { x: 0, y: 0 }, &shapes, Join::Round);
            }
        }
        Ok(())
    }
}
