//! What paints a symbol: tones, gradients, strokes and the symbol itself.

use crate::geom::{PathCommand, Point};
use tympan_kernel::Rect;

use super::{ColorRole, Rgb8};

/// A colour a symbol asks for, to be resolved against the box it is drawn on ([source and kit
/// RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// The box's [`ColorRole::fill`].
    Fill,
    /// The box's [`ColorRole::line`].
    Line,
    /// The box's [`ColorRole::text`].
    Text,
    /// The theme's paper.
    Paper,
    /// The theme's ink.
    Ink,
    /// This colour whatever the box.
    Fixed(Rgb8),
}

/// A stop of a linear gradient ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stop<C> {
    /// Where on the gradient, from 0 to 1024.
    pub at: u16,
    /// The colour there.
    pub color: C,
}

/// How an area is painted ([source and kit RFC, "A kit"]). `C` is [`Tone`] in a kit and
/// [`Rgb8`] in a drawing.
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Paint<C> {
    /// One colour.
    Solid(C),
    /// A linear gradient between two points.
    Linear {
        /// Where the gradient starts.
        from: Point,
        /// Where it ends.
        to: Point,
        /// Its colours, in order.
        stops: Vec<Stop<C>>,
    },
}

/// An outline drawn around a path ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stroke<C> {
    /// Its colour.
    pub color: C,
    /// Its width.
    pub width: i32,
}

/// One painted path of a symbol ([source and kit RFC, "A kit"]), in sub-units from the
/// symbol's origin.
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Shape<C> {
    /// The path.
    pub path: Vec<PathCommand>,
    /// Its inside.
    pub fill: Option<Paint<C>>,
    /// Its outline.
    pub stroke: Option<Stroke<C>>,
    /// Whether the outline's open ends are round, not cut square at the last point.
    pub round_caps: bool,
    /// Whether the outline's corners are round, not mitred.
    pub round_joins: bool,
}

/// Where edges meet a symbol, one place a side ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ports {
    /// Top.
    pub n: Point,
    /// Right.
    pub e: Point,
    /// Bottom.
    pub s: Point,
    /// Left.
    pub w: Point,
}

impl Symbol {
    /// The symbol's shapes in the colours of the box it is on, on a canvas of `paper` and `ink`.
    #[must_use]
    pub fn painted(&self, color: ColorRole, paper: Rgb8, ink: Rgb8) -> Vec<Shape<Rgb8>> {
        let tone = |tone: &Tone| match *tone {
            Tone::Fill => color.fill,
            Tone::Line => color.line,
            Tone::Text => color.text,
            Tone::Paper => paper,
            Tone::Ink => ink,
            Tone::Fixed(fixed) => fixed,
        };
        let paint = |paint: &Paint<Tone>| match paint {
            Paint::Solid(t) => Paint::Solid(tone(t)),
            Paint::Linear { from, to, stops } => Paint::Linear {
                from: *from,
                to: *to,
                stops: stops
                    .iter()
                    .map(|stop| Stop {
                        at: stop.at,
                        color: tone(&stop.color),
                    })
                    .collect(),
            },
        };
        self.shapes
            .iter()
            .map(|shape| Shape {
                path: shape.path.clone(),
                fill: shape.fill.as_ref().map(paint),
                stroke: shape.stroke.map(|s| Stroke {
                    color: tone(&s.color),
                    width: s.width,
                }),
                round_caps: shape.round_caps,
                round_joins: shape.round_joins,
            })
            .collect()
    }
}

/// A symbol: kit data with declared bounds and ports ([source and kit RFC, "A kit"]).
///
/// [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Symbol {
    /// Contains everything the shapes paint.
    pub bounds: Rect,
    /// Where edges attach.
    pub ports: Ports,
    /// Painted in order.
    pub shapes: Vec<Shape<Tone>>,
}
