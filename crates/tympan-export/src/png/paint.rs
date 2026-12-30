//! Filling one path with a colour, and the shapes made of a few such fills.

use tympan_model::geom::{Point, Rect};
use tympan_model::kit::{Paint, Rgb8, Shape};
use zeno::{Cap, Command, Fill, Join, Mask, Stroke, Style};

use super::blend::{
    as_light, blend_linear, laid_over, light_text, luma, mix, stop_colour, weighed,
};
use super::canvas::{Canvas, Source};
use super::path::{at, command, dotted, flattened, float, pixels, rounded};

impl Canvas {
    pub(super) fn paint<'s>(
        &mut self,
        path: &[Command],
        style: impl Into<Style<'s>>,
        source: &Source<'_>,
    ) {
        if path.is_empty() {
            return;
        }
        let path = flattened(path);
        let (mask, placement) = Mask::new(path.as_slice()).style(style).render();
        let Ok(across) = usize::try_from(placement.width) else {
            return;
        };
        let wide = usize::try_from(self.width).unwrap_or(0);
        let clip = self.clip.as_deref();
        for (row, covered) in (placement.top..).zip(mask.chunks_exact(across.max(1))) {
            let Some(line) = usize::try_from(row).ok().and_then(|y| {
                self.data
                    .chunks_exact_mut(wide.saturating_mul(3).max(1))
                    .nth(y)
            }) else {
                continue;
            };
            let (pixels, _) = line.as_chunks_mut::<3>();
            let mut clear = usize::try_from(row).ok().and_then(|y| {
                let rows = self.alpha.as_mut()?.chunks_exact_mut(wide.max(1));
                rows.into_iter().nth(y)
            });
            for (column, &coverage) in (placement.left..).zip(covered) {
                if coverage == 0 || clipped(clip, column, row) {
                    continue;
                }
                let Some([r, g, b]) = usize::try_from(column).ok().and_then(|x| pixels.get_mut(x))
                else {
                    continue;
                };
                let alpha = usize::try_from(column)
                    .ok()
                    .and_then(|x| clear.as_deref_mut()?.get_mut(x));
                if self.cutting {
                    if let Some(alpha) = alpha {
                        *alpha = mix(*alpha, 0, coverage);
                    }
                    continue;
                }
                let under = Rgb8 {
                    r: *r,
                    g: *g,
                    b: *b,
                };
                // Where the paper is left out and nothing hides it, the coverage is the pixel's
                // alpha, and its colour takes of the new one the share it has in the whole.
                let alpha = alpha.filter(|alpha| **alpha < u8::MAX);
                let on_paper = alpha.is_some();
                let coverage = alpha.map_or(coverage, |alpha| {
                    let coverage = match source {
                        Source::Text(c, share) if luma(*c) > luma(self.paper) => {
                            weighed(self.paper, *c, coverage, *share)
                        }
                        Source::Solid(_) | Source::Text(..) | Source::Gradient { .. } => coverage,
                    };
                    let share;
                    (*alpha, share) = laid_over(*alpha, coverage);
                    share
                });
                let colour = match source {
                    Source::Solid(c) => *c,
                    Source::Text(c, share) if !on_paper && luma(*c) > luma(under) => {
                        let mixed = light_text(under, *c, coverage, *share);
                        (*r, *g, *b) = (mixed.r, mixed.g, mixed.b);
                        continue;
                    }
                    Source::Text(c, _) => *c,
                    Source::Gradient { from, to, stops } => {
                        let (dx, dy) = (to.x - from.x, to.y - from.y);
                        let length = dx * dx + dy * dy;
                        let (x, y) = (float(column) + 0.5, float(row) + 0.5);
                        let t = if length > 0.0 {
                            ((x - from.x) * dx + (y - from.y) * dy) / length
                        } else {
                            1.0
                        };
                        stop_colour(stops, t.clamp(0.0, 1.0))
                    }
                };
                if self.linear_vectors && !on_paper && !matches!(source, Source::Text(..)) {
                    let mixed = blend_linear(under, colour, coverage);
                    (*r, *g, *b) = (mixed.r, mixed.g, mixed.b);
                } else {
                    *r = mix(under.r, colour.r, coverage);
                    *g = mix(under.g, colour.g, coverage);
                    *b = mix(under.b, colour.b, coverage);
                }
            }
        }
    }

    pub(super) fn fill(&mut self, path: &[Command], rule: Fill, color: Rgb8) {
        self.paint(path, rule, &Source::Solid(color));
    }

    /// The glyphs and rules of one line, whose largest em is `size` 1024ths of a pixel.
    pub(super) fn text(&mut self, path: &[Command], color: Rgb8, size: i32) {
        self.paint(path, Fill::NonZero, &Source::Text(color, as_light(size)));
    }

    pub(super) fn rect(
        &mut self,
        rect: Rect,
        radius: i32,
        fill: Option<Rgb8>,
        stroke: Option<(i32, Rgb8)>,
    ) {
        let across = rect.x1.saturating_sub(rect.x0);
        let down = rect.y1.saturating_sub(rect.y0);
        let radius = radius.min(across >> 1).min(down >> 1).max(0);
        let outer = rounded(rect, radius);
        let Some((border, line)) = stroke.filter(|&(w, _)| w > 0) else {
            if let Some(fill) = fill {
                self.fill(&outer, Fill::NonZero, fill);
            }
            return;
        };
        let inside = Rect {
            x0: rect.x0.saturating_add(border),
            y0: rect.y0.saturating_add(border),
            x1: rect.x1.saturating_sub(border),
            y1: rect.y1.saturating_sub(border),
        };
        if inside.x0 >= inside.x1 || inside.y0 >= inside.y1 {
            self.fill(&outer, Fill::NonZero, line);
            return;
        }
        let inner = rounded(inside, radius.saturating_sub(border).max(0));
        if let Some(fill) = fill {
            self.fill(&outer, Fill::NonZero, line);
            self.fill(&inner, Fill::NonZero, fill);
        } else {
            let ring: Vec<Command> = outer.into_iter().chain(inner).collect();
            self.fill(&ring, Fill::EvenOdd, line);
        }
    }

    /// The shapes of a symbol, painted in order about its origin.
    pub(super) fn symbol(&mut self, origin: Point, shapes: &[Shape<Rgb8>], join: Join) {
        let place = |p: Point| {
            at(Point {
                x: origin.x.saturating_add(p.x),
                y: origin.y.saturating_add(p.y),
            })
        };
        for shape in shapes {
            let path: Vec<Command> = shape.path.iter().map(|c| command(*c, place)).collect();
            match &shape.fill {
                None => {}
                Some(Paint::Solid(color)) => self.fill(&path, Fill::NonZero, *color),
                Some(Paint::Linear { from, to, stops }) => self.paint(
                    &path,
                    Fill::NonZero,
                    &Source::Gradient {
                        from: place(*from),
                        to: place(*to),
                        stops,
                    },
                ),
            }
            if let Some(stroke) = shape.stroke.filter(|s| s.width > 0) {
                let width = pixels(stroke.width);
                // Butt ends, and for a symbol mitre joins, as an SVG viewer draws by default,
                // unless the symbol says round.
                let mut style = Stroke::new(width);
                style.join(if shape.round_joins { Join::Round } else { join });
                if shape.round_caps {
                    style.cap(Cap::Round);
                    let outline: Vec<Command> = dotted(&shape.path)
                        .iter()
                        .map(|c| command(*c, place))
                        .collect();
                    self.paint(&outline, style, &Source::Solid(stroke.color));
                } else {
                    self.paint(&path, style, &Source::Solid(stroke.color));
                }
            }
        }
    }
}

fn clipped(clip: Option<&[Rect]>, x: i32, y: i32) -> bool {
    clip.is_some_and(|clip| {
        !clip
            .iter()
            .any(|r| r.x0 <= x && x < r.x1 && r.y0 <= y && y < r.y1)
    })
}
