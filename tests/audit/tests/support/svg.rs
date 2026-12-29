//! Reading Tympan's SVG back: what is painted, and where, from the file's own numbers.
//!
//! The drawing says only which element is which: its entries are written one to an element, in
//! order. Every coordinate here comes from the file.

use std::collections::BTreeMap;

use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::geom::Point;
use tympan_model::text::Part;

/// A closed rectangle, in the file's units.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct B {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl B {
    pub const NONE: B = B {
        x0: f64::INFINITY,
        y0: f64::INFINITY,
        x1: f64::NEG_INFINITY,
        y1: f64::NEG_INFINITY,
    };

    pub fn add(&mut self, x: f64, y: f64) {
        self.x0 = self.x0.min(x);
        self.y0 = self.y0.min(y);
        self.x1 = self.x1.max(x);
        self.y1 = self.y1.max(y);
    }

    pub fn union(&mut self, other: B) {
        self.add(other.x0, other.y0);
        self.add(other.x1, other.y1);
    }

    #[must_use]
    pub fn grown(self, by: f64) -> B {
        B {
            x0: self.x0 - by,
            y0: self.y0 - by,
            x1: self.x1 + by,
            y1: self.y1 + by,
        }
    }

    /// Whether `inner` is inside, to within `slack`.
    #[must_use]
    pub fn holds(self, inner: B, slack: f64) -> bool {
        inner.x0 >= self.x0 - slack
            && inner.y0 >= self.y0 - slack
            && inner.x1 <= self.x1 + slack
            && inner.y1 <= self.y1 + slack
    }
}

/// One painted element.
#[derive(Clone, Debug)]
pub enum Shape {
    /// A box: the outer rectangle, how thick its border is, and the radius of its corners.
    Frame { rect: B, border: f64, radius: f64 },
    /// A shaped box: the rectangle round its ink, and its outline as a closed polyline.
    Shaped {
        rect: B,
        border: f64,
        outline: Vec<(f64, f64)>,
        /// The outer edge of the border's ink at the mitred corners of a diamond, which
        /// reaches further than half the border; empty for other shapes.
        tips: Vec<(f64, f64)>,
    },
    /// A route: its straight legs and bends, in order, and its ends.
    Line {
        pieces: Vec<Piece>,
        width: f64,
        start: (f64, f64),
        end: (f64, f64),
    },
    /// A filled polygon; for a head drawn as a path, the rectangle around it.
    Head { corners: Vec<(f64, f64)> },
    /// One line of text: the ink of each glyph.
    Text { glyphs: Vec<B> },
    /// A symbol's ink.
    Symbol { ink: B },
    /// A chart's line or point: the ink of each straight piece.
    Data { ink: Vec<B> },
    /// An entry that writes nothing.
    Blank,
}

/// A part of a route's ink.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Piece {
    Across(B),
    Down(B),
    /// A small step of a bend; bends are numbered by `bend`.
    Arc {
        ink: B,
        bend: usize,
    },
}

impl Piece {
    #[must_use]
    pub fn ink(self) -> B {
        match self {
            Piece::Across(ink) | Piece::Down(ink) | Piece::Arc { ink, .. } => ink,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Picture {
    pub width: f64,
    pub height: f64,
    /// One for each entry of the drawing.
    pub shapes: Vec<Shape>,
}

fn attribute<'a>(element: &'a str, name: &str) -> Option<&'a str> {
    let from = element.find(&format!(" {name}=\""))? + name.len() + 3;
    let rest = &element[from..];
    Some(&rest[..rest.find('"')?])
}

fn number(element: &str, name: &str) -> f64 {
    attribute(element, name)
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| panic!("no number '{name}' in {element}"))
}

fn numbers(text: &str) -> Vec<f64> {
    text.split_whitespace()
        .map(|n| n.parse().expect("a number"))
        .collect()
}

/// The commands of path data: each letter with its numbers.
fn commands(d: &str) -> Vec<(char, Vec<f64>)> {
    let mut found = Vec::new();
    let mut letter = None;
    let mut from = 0;
    for (at, c) in d.char_indices() {
        if c.is_ascii_uppercase() {
            if let Some(l) = letter {
                found.push((l, numbers(&d[from..at])));
            }
            letter = Some(c);
            from = at + 1;
        }
    }
    if let Some(l) = letter {
        found.push((l, numbers(&d[from..])));
    }
    found
}

/// Where a Bezier coordinate turns, for parameters strictly inside the curve.
fn turns(p: &[f64]) -> Vec<f64> {
    let inside = |t: f64| t > 0.0 && t < 1.0;
    let roots = if p.len() == 3 {
        vec![(p[0] - p[1]) / (p[0] - 2.0 * p[1] + p[2])]
    } else {
        let a = -p[0] + 3.0 * p[1] - 3.0 * p[2] + p[3];
        let b = 2.0 * (p[0] - 2.0 * p[1] + p[2]);
        let c = p[1] - p[0];
        if a.abs() < 1e-12 {
            vec![-c / b]
        } else {
            let root = (b * b - 4.0 * a * c).sqrt();
            vec![(-b + root) / (2.0 * a), (-b - root) / (2.0 * a)]
        }
    };
    roots.into_iter().filter(|&t| inside(t)).collect()
}

fn at(p: &[f64], t: f64) -> f64 {
    let mut p = p.to_vec();
    while p.len() > 1 {
        p = p.windows(2).map(|w| w[0] + (w[1] - w[0]) * t).collect();
    }
    p[0]
}

/// The tight bounds of a path without arcs.
fn outline_bounds(d: &str) -> B {
    let mut ink = B::NONE;
    let mut here = (0.0, 0.0);
    for (letter, n) in commands(d) {
        match letter {
            'M' => here = (n[0], n[1]),
            'L' => {
                ink.add(here.0, here.1);
                here = (n[0], n[1]);
                ink.add(here.0, here.1);
            }
            'Q' | 'C' => {
                let xs: Vec<f64> = std::iter::once(here.0)
                    .chain(n.iter().step_by(2).copied())
                    .collect();
                let ys: Vec<f64> = std::iter::once(here.1)
                    .chain(n.iter().skip(1).step_by(2).copied())
                    .collect();
                ink.add(here.0, here.1);
                here = (*xs.last().unwrap(), *ys.last().unwrap());
                ink.add(here.0, here.1);
                for t in turns(&xs).into_iter().chain(turns(&ys)) {
                    ink.add(at(&xs, t), at(&ys, t));
                }
            }
            'Z' => {}
            other => panic!("a path command {other}"),
        }
    }
    ink
}

/// The legs and bends of a route's path.
fn route(element: &str) -> Shape {
    let width = number(element, "stroke-width");
    let half = width / 2.0;
    let mut pieces = Vec::new();
    let mut here = (0.0, 0.0);
    let mut start = None;
    let mut bend = 0;
    let across = |a: (f64, f64), b: (f64, f64)| B {
        x0: a.0.min(b.0),
        x1: a.0.max(b.0),
        y0: a.1 - half,
        y1: a.1 + half,
    };
    let down = |a: (f64, f64), b: (f64, f64)| B {
        x0: a.0 - half,
        x1: a.0 + half,
        y0: a.1.min(b.1),
        y1: a.1.max(b.1),
    };
    // A straight stretch from `a` to `b`, joined to the one it runs on from: a dashed line is
    // read as the whole line it stands for, gaps and all, so it is held to all a solid one is.
    let straight = |pieces: &mut Vec<Piece>, a: (f64, f64), b: (f64, f64)| {
        if a == b {
            return;
        }
        let level = a.1 == b.1;
        assert!(level || a.0 == b.0, "a slanted leg: {element}");
        let new = if level { across(a, b) } else { down(a, b) };
        match pieces.last_mut() {
            Some(Piece::Across(last))
                if level && last.y0 == new.y0 && last.x0 <= new.x1 && new.x0 <= last.x1 =>
            {
                last.union(new);
            }
            Some(Piece::Down(last))
                if !level && last.x0 == new.x0 && last.y0 <= new.y1 && new.y0 <= last.y1 =>
            {
                last.union(new);
            }
            _ => pieces.push(if level {
                Piece::Across(new)
            } else {
                Piece::Down(new)
            }),
        }
    };
    for (letter, n) in commands(attribute(element, "d").expect("d")) {
        match letter {
            'M' => {
                let to = (n[0], n[1]);
                if start.is_none() {
                    start = Some(to);
                } else if (to.0 - here.0).abs() <= 1e-9 || (to.1 - here.1).abs() <= 1e-9 {
                    // A straight gap (from a dash or a crossing cutout): read as the line it
                    // stands for so overlap checks still hold the full line.
                    straight(&mut pieces, here, to);
                }
                here = to;
            }
            'L' => {
                let to = (n[0], n[1]);
                straight(&mut pieces, here, to);
                here = to;
            }
            'A' => {
                // A quarter circle from `here`: its centre is the corner of the square that the
                // turn's direction picks.
                let (r, clockwise, to) = (n[0], n[4] == 1.0, (n[5], n[6]));
                let a = (to.0, here.1);
                let cross =
                    |c: (f64, f64)| (here.0 - c.0) * (to.1 - c.1) - (here.1 - c.1) * (to.0 - c.0);
                let b = (here.0, to.1);
                let centre = if (cross(a) > 0.0) == clockwise { a } else { b };
                let angle = |p: (f64, f64)| (p.1 - centre.1).atan2(p.0 - centre.0);
                let from = angle(here);
                let mut sweep = angle(to) - from;
                if clockwise && sweep < 0.0 {
                    sweep += std::f64::consts::TAU;
                }
                if !clockwise && sweep > 0.0 {
                    sweep -= std::f64::consts::TAU;
                }
                const STEPS: u32 = 6;
                for i in 0..STEPS {
                    let mut ink = B::NONE;
                    for t in [i, i + 1] {
                        let angle = from + sweep * f64::from(t) / f64::from(STEPS);
                        for radius in [r - half, r + half] {
                            let radius = radius.max(0.0);
                            ink.add(
                                centre.0 + radius * angle.cos(),
                                centre.1 + radius * angle.sin(),
                            );
                        }
                    }
                    pieces.push(Piece::Arc { ink, bend });
                }
                bend += 1;
                here = to;
            }
            other => panic!("a route command {other}"),
        }
    }
    Shape::Line {
        pieces,
        width,
        start: start.expect("a start"),
        end: here,
    }
}

fn curve(element: &str) -> Shape {
    let width = number(element, "stroke-width");
    let half = width / 2.0;
    let mut pieces = Vec::new();
    let mut start = None;
    let mut here = (0.0, 0.0);
    let mut bend = 0usize;
    const STEPS: u32 = 8;
    for (letter, n) in commands(attribute(element, "d").expect("d")) {
        match letter {
            'M' => {
                let to = (n[0], n[1]);
                if start.is_none() {
                    start = Some(to);
                }
                here = to;
            }
            'L' => {
                let to = (n[0], n[1]);
                for i in 0..STEPS {
                    let t0 = f64::from(i) / f64::from(STEPS);
                    let t1 = f64::from(i + 1) / f64::from(STEPS);
                    let mut ink = B::NONE;
                    ink.add(here.0 + (to.0 - here.0) * t0, here.1 + (to.1 - here.1) * t0);
                    ink.add(here.0 + (to.0 - here.0) * t1, here.1 + (to.1 - here.1) * t1);
                    pieces.push(Piece::Arc {
                        ink: ink.grown(half),
                        bend,
                    });
                }
                bend += 1;
                here = to;
            }
            'Q' => {
                let c = (n[0], n[1]);
                let to = (n[2], n[3]);
                let eval = |t: f64| {
                    let u = 1.0 - t;
                    (
                        u * u * here.0 + 2.0 * u * t * c.0 + t * t * to.0,
                        u * u * here.1 + 2.0 * u * t * c.1 + t * t * to.1,
                    )
                };
                for i in 0..STEPS {
                    let p0 = eval(f64::from(i) / f64::from(STEPS));
                    let p1 = eval(f64::from(i + 1) / f64::from(STEPS));
                    let mut ink = B::NONE;
                    ink.add(p0.0, p0.1);
                    ink.add(p1.0, p1.1);
                    pieces.push(Piece::Arc {
                        ink: ink.grown(half),
                        bend,
                    });
                }
                bend += 1;
                here = to;
            }
            'C' => {
                let c1 = (n[0], n[1]);
                let c2 = (n[2], n[3]);
                let to = (n[4], n[5]);
                let eval = |t: f64| {
                    let u = 1.0 - t;
                    (
                        u * u * u * here.0
                            + 3.0 * u * u * t * c1.0
                            + 3.0 * u * t * t * c2.0
                            + t * t * t * to.0,
                        u * u * u * here.1
                            + 3.0 * u * u * t * c1.1
                            + 3.0 * u * t * t * c2.1
                            + t * t * t * to.1,
                    )
                };
                for i in 0..STEPS {
                    let p0 = eval(f64::from(i) / f64::from(STEPS));
                    let p1 = eval(f64::from(i + 1) / f64::from(STEPS));
                    let mut ink = B::NONE;
                    ink.add(p0.0, p0.1);
                    ink.add(p1.0, p1.1);
                    pieces.push(Piece::Arc {
                        ink: ink.grown(half),
                        bend,
                    });
                }
                bend += 1;
                here = to;
            }
            other => panic!("a curve command {other}"),
        }
    }
    Shape::Line {
        pieces,
        width,
        start: start.expect("a start"),
        end: here,
    }
}

fn frame_of(element: &str) -> B {
    let (x, y) = (number(element, "x"), number(element, "y"));
    B {
        x0: x,
        y0: y,
        x1: x + number(element, "width"),
        y1: y + number(element, "height"),
    }
}

/// The argument of `name(` in a transform.
fn argument(transform: &str, name: &str) -> Vec<f64> {
    let from = transform.find(&format!("{name}(")).expect("a transform") + name.len() + 1;
    let rest = &transform[from..];
    numbers(&rest[..rest.find(')').expect(")")])
}

fn starts_at(element: &str, origin: Point) -> bool {
    let at = argument(
        attribute(element, "transform").expect("a transform"),
        "translate",
    );
    at == [f64::from(origin.x) / 1024.0, f64::from(origin.y) / 1024.0]
}

fn text(element: &str, glyphs: &BTreeMap<&str, B>) -> Shape {
    let transform = attribute(element, "transform").expect("a transform");
    let origin = argument(transform, "translate");
    let scale = argument(transform, "scale");
    let inks = element
        .split("<use")
        .skip(1)
        .map(|placed| {
            let id = attribute(placed, "href")
                .expect("href")
                .trim_start_matches('#');
            let x = number(placed, "x");
            let y = attribute(placed, "y").map_or(0.0, |v| v.parse().expect("y"));
            let glyph = glyphs[id];
            let mut ink = B::NONE;
            ink.add(
                origin[0] + scale[0] * (x + glyph.x0),
                origin[1] + scale[1] * (y + glyph.y0),
            );
            ink.add(
                origin[0] + scale[0] * (x + glyph.x1),
                origin[1] + scale[1] * (y + glyph.y1),
            );
            ink
        })
        .collect();
    Shape::Text { glyphs: inks }
}

/// The straight pieces of an open path, each with half its width round it.
fn stroke(element: &str) -> Shape {
    let half = number(element, "stroke-width") / 2.0;
    let round = attribute(element, "stroke-linecap") == Some("round");
    let mut ink = Vec::new();
    let mut last: Option<(f64, f64)> = None;
    for (cmd, n) in commands(attribute(element, "d").expect("d")) {
        let p = (n[0], n[1]);
        if cmd == 'L'
            && let Some(prev) = last
        {
            let mut b = B::NONE;
            b.add(prev.0, prev.1);
            b.add(p.0, p.1);
            let grown = if !round && prev.1 == p.1 {
                B {
                    x0: b.x0,
                    y0: b.y0 - half,
                    x1: b.x1,
                    y1: b.y1 + half,
                }
            } else if !round && prev.0 == p.0 {
                B {
                    x0: b.x0 - half,
                    y0: b.y0,
                    x1: b.x1 + half,
                    y1: b.y1,
                }
            } else {
                b.grown(half)
            };
            ink.push(grown);
        }
        last = Some(p);
    }
    Shape::Data { ink }
}

fn dot(element: &str) -> Shape {
    let (x, y) = (number(element, "cx"), number(element, "cy"));
    let mut ink = B::NONE;
    ink.add(x, y);
    Shape::Data {
        ink: vec![ink.grown(number(element, "r"))],
    }
}

/// The first path of a shaped box: its outline, in straight steps.
fn shaped(element: &str) -> Shape {
    let path = element.split("<path").nth(1).expect("an outline");
    let d = attribute(path, "d").expect("d");
    let border = attribute(path, "stroke-width").map_or(0.0, |w| w.parse().expect("a width"));
    let mut outline: Vec<(f64, f64)> = Vec::new();
    for (letter, n) in commands(d) {
        match letter {
            'M' | 'L' => outline.push((n[0], n[1])),
            'C' => {
                let from = *outline.last().expect("a start");
                let xs = [from.0, n[0], n[2], n[4]];
                let ys = [from.1, n[1], n[3], n[5]];
                for step in 1..=64 {
                    let t = f64::from(step) / 64.0;
                    outline.push((at(&xs, t), at(&ys, t)));
                }
            }
            'Z' => {}
            other => panic!("`{other}` in an outline: {d}"),
        }
    }
    let mut rect = outline_bounds(d).grown(border / 2.0);
    // A round join inks no further than half the border. Any other join is taken to run on
    // until its edges meet: of every straight-sided outline, and of one with curves too.
    let tips = if attribute(path, "stroke-linejoin") == Some("round") {
        Vec::new()
    } else {
        mitred(&outline, border / 2.0)
    };
    // Outward to the eighth of a unit that lengths are counted in.
    for &(x, y) in &tips {
        rect.add((x * 8.0).floor() / 8.0, (y * 8.0).floor() / 8.0);
        rect.add((x * 8.0).ceil() / 8.0, (y * 8.0).ceil() / 8.0);
    }
    Shape::Shaped {
        rect,
        border,
        outline,
        tips,
    }
}

/// The corners of a convex polygon moved outward by `half` a stroke, joined as SVG joins them
/// when no join is named: the two edges run on until they meet.
fn mitred(corners: &[(f64, f64)], half: f64) -> Vec<(f64, f64)> {
    let count = corners.len();
    let area: f64 = (0..count)
        .map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % count]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum();
    let turn = if area > 0.0 { 1.0 } else { -1.0 };
    let outward = |a: (f64, f64), b: (f64, f64)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy);
        (turn * dy / length, -turn * dx / length)
    };
    (0..count)
        .map(|i| {
            let corner = corners[i];
            let one = outward(corners[(i + count - 1) % count], corner);
            let two = outward(corner, corners[(i + 1) % count]);
            let scale = half / (1.0 + one.0 * two.0 + one.1 * two.1);
            (
                corner.0 + scale * (one.0 + two.0),
                corner.1 + scale * (one.1 + two.1),
            )
        })
        .collect()
}

/// The bounds of a stroked symbol path: half the width beyond its points, except past the open
/// end of a level or upright line, which a butt cap ends where the line ends. A round end goes on.
fn stroked(d: &str, own: B, half: f64) -> B {
    let all = commands(d);
    let points: Vec<(f64, f64)> = all
        .iter()
        .flat_map(|(_, n)| n.as_chunks().0.iter().map(|&[x, y]| (x, y)))
        .collect();
    let mut ink = own.grown(half);
    let open = all.iter().all(|(letter, _)| *letter != 'Z');
    let (Some(&first), Some(&last), true) = (points.first(), points.last(), open) else {
        return ink;
    };
    let count = points.len();
    let ends = match all.as_slice() {
        [_, ('L', _), ..] => Some((first, points[1], 0)),
        _ => None,
    };
    let finish = match all.last() {
        Some(('L', _)) if count > 1 => Some((last, points[count - 2], count - 1)),
        _ => None,
    };
    // Where every point at a side's edge is such an end of a level line, the side stops there.
    let level = |end: &((f64, f64), (f64, f64), usize)| end.0.1 == end.1.1;
    let flat: Vec<usize> = [ends, finish]
        .iter()
        .flatten()
        .filter(|end| level(end))
        .map(|end| end.2)
        .collect();
    let stops = |at: f64| {
        points
            .iter()
            .enumerate()
            .all(|(n, p)| p.0 != at || flat.contains(&n))
    };
    if stops(own.x0) {
        ink.x0 = own.x0;
    }
    if stops(own.x1) {
        ink.x1 = own.x1;
    }
    ink
}

/// The dashes of a border: what holds their ink, and how wide they are.
fn dashes(element: &str) -> (B, f64) {
    let mut ink = B::NONE;
    let mut width = 0.0;
    for path in element.split("<path").skip(1) {
        width = number(path, "stroke-width");
        assert_eq!(attribute(path, "fill"), Some("none"), "{path}");
        ink.union(outline_bounds(attribute(path, "d").expect("d")).grown(width / 2.0));
    }
    (ink, width)
}

fn symbol(element: &str) -> Shape {
    let origin = argument(
        attribute(element, "transform").expect("a transform"),
        "translate",
    );
    let mut ink = B::NONE;
    for path in element.split("<path").skip(1) {
        let d = attribute(path, "d").expect("d");
        let mut own = outline_bounds(d);
        if let Some(width) = attribute(path, "stroke-width") {
            let half = width.parse::<f64>().expect("a width") / 2.0;
            let round = attribute(path, "stroke-linecap") == Some("round");
            own = if round {
                own.grown(half)
            } else {
                stroked(d, own, half)
            };
        }
        ink.union(own);
    }
    ink.x0 += origin[0];
    ink.x1 += origin[0];
    ink.y0 += origin[1];
    ink.y1 += origin[1];
    Shape::Symbol { ink }
}

/// The picture in `file`, whose entries are those of `drawing` (the same drawing, or the one it
/// was snapped from).
///
/// # Panics
///
/// When the file does not have the elements the drawing's entries call for.
#[must_use]
pub fn read(file: &[u8], drawing: &Drawing) -> Picture {
    let file = std::str::from_utf8(file).expect("UTF-8");
    let mut glyphs: BTreeMap<&str, B> = BTreeMap::new();
    let mut lines = file.lines();
    let root = lines.next().expect("a root");
    let (width, height) = (number(root, "width"), number(root, "height"));
    for line in lines.by_ref() {
        if line.starts_with("<path id=") {
            glyphs.insert(
                attribute(line, "id").expect("id"),
                outline_bounds(attribute(line, "d").expect("d")),
            );
        }
        // The paper.
        if line.starts_with("<rect width=") {
            break;
        }
    }
    let mut body = lines.take_while(|l| *l != "</svg>").peekable();
    let mut shapes = Vec::new();
    for op in &drawing.ops {
        let shape = match &op.kind {
            // An inside, if it has one, and the border segments over it (dashed or cut by
            // crossing routes).
            OpKind::Rect {
                fill,
                stroke,
                dash,
                gaps,
                ..
            } if stroke.is_some_and(|s| s.width > 0) && (dash.is_some() || !gaps.is_empty()) => {
                let inside = fill.map(|_| body.next().expect("a dashed box"));
                let (ink, border) = dashes(body.next().expect("its dashes"));
                let radius = inside.and_then(|i| attribute(i, "rx"));
                if let Some(inside) = inside.map(frame_of) {
                    assert!(inside.holds(ink, 1.0 / 512.0), "{ink:?} outside {inside:?}");
                }
                Shape::Frame {
                    rect: inside.map_or(ink, frame_of),
                    border,
                    radius: radius.map_or(0.0, |r| r.parse().expect("a radius")),
                }
            }
            OpKind::Rect { fill, stroke, .. } => {
                let outer = body.next().expect("a box");
                if outer.starts_with("<path") {
                    let d = attribute(outer, "d").expect("d");
                    let mut rect = B::NONE;
                    for (_, n) in commands(d) {
                        if n.len() >= 2 {
                            rect.add(n[n.len() - 2], n[n.len() - 1]);
                        }
                    }
                    Shape::Frame {
                        rect,
                        border: 0.0,
                        radius: 0.0,
                    }
                } else {
                    let rect = frame_of(outer);
                    let mut border = 0.0;
                    if fill.is_some() && stroke.is_some_and(|s| s.width > 0) {
                        let inner = frame_of(body.next().expect("a box's inside"));
                        assert!(rect.holds(inner, 0.0), "not a box's inside: {inner:?}");
                        border = inner.x0 - rect.x0;
                    }
                    let radius =
                        attribute(outer, "rx").map_or(0.0, |r| r.parse().expect("a radius"));
                    Shape::Frame {
                        rect,
                        border,
                        radius,
                    }
                }
            }
            OpKind::Outline { dash: Some(_), .. } => {
                let element = body.next().expect("a shaped box");
                let (inside, over) = element.split_at(element.find("/>").expect("an outline") + 2);
                let (ink, width) = dashes(over);
                let Shape::Shaped {
                    mut rect,
                    outline,
                    tips,
                    ..
                } = shaped(inside)
                else {
                    panic!("an outline")
                };
                rect.union(ink);
                Shape::Shaped {
                    rect,
                    border: width,
                    outline,
                    tips,
                }
            }
            OpKind::Outline { .. } => shaped(body.next().expect("a shaped box")),
            OpKind::Route { stem: None, .. } => route(body.next().expect("a route")),
            // A line with a stem is two paths, its own colour's and the stem's; read as one,
            // in the order the line runs.
            OpKind::Route {
                stem: Some(stem), ..
            } => {
                let own = body.next().expect("a route");
                let shared = body.next().expect("a route's stem");
                let (first, then) = if stem.at_end {
                    (own, shared)
                } else {
                    (shared, own)
                };
                let d = |element| attribute(element, "d").expect("d");
                let whole = format!(
                    "<path d=\"{}{}\" stroke-width=\"{}\"/>",
                    d(first),
                    d(then),
                    number(own, "stroke-width")
                );
                route(&whole)
            }
            OpKind::Curve { pieces, .. } => {
                if pieces.is_empty() {
                    Shape::Blank
                } else {
                    curve(body.next().expect("a curve"))
                }
            }
            OpKind::Polygon { .. } | OpKind::Area { .. } => {
                let element = body.next().expect("a polygon");
                let corners = commands(attribute(element, "d").expect("d"))
                    .into_iter()
                    .filter(|(l, _)| *l != 'Z')
                    .map(|(_, n)| (n[0], n[1]))
                    .collect();
                Shape::Head { corners }
            }
            OpKind::Head { .. } => {
                let element = body.next().expect("a head");
                let ink = outline_bounds(attribute(element, "d").expect("d"));
                Shape::Head {
                    corners: vec![
                        (ink.x0, ink.y0),
                        (ink.x1, ink.y0),
                        (ink.x1, ink.y1),
                        (ink.x0, ink.y1),
                    ],
                }
            }
            // A line of blank glyphs writes nothing, and the next element is another's: a
            // run's element is told by where it starts. A formula writes several, and a
            // filled outline for each of its rules; all of their ink is the line's.
            OpKind::Glyphs { line, origin, .. } => {
                let mut inks = Vec::new();
                for part in &line.parts {
                    match part {
                        Part::Run { at, .. } => {
                            let start = Point {
                                x: origin.x + at.x,
                                y: origin.y + at.y,
                            };
                            if body.peek().is_some_and(|l| {
                                l.starts_with("<g ") && l.contains("<use") && starts_at(l, start)
                            }) && let Shape::Text { glyphs } =
                                text(body.next().expect("a run"), &glyphs)
                            {
                                inks.extend(glyphs);
                            }
                        }
                        Part::Rule { .. } => {
                            let element = body.next().expect("a formula's rule");
                            assert!(element.starts_with("<path d="), "not a rule: {element}");
                            inks.push(outline_bounds(attribute(element, "d").expect("d")));
                        }
                    }
                }
                if inks.is_empty() {
                    Shape::Blank
                } else {
                    Shape::Text { glyphs: inks }
                }
            }
            OpKind::Rule { .. } | OpKind::Line { .. } => {
                stroke(body.next().expect("a chart's line"))
            }
            OpKind::Dot { .. } => dot(body.next().expect("a chart's point")),
            OpKind::Symbol { shapes, .. } => {
                if shapes.is_empty() {
                    Shape::Blank
                } else {
                    symbol(body.next().expect("a symbol"))
                }
            }
        };
        shapes.push(shape);
    }
    let left: Vec<&str> = body.collect();
    assert!(
        left.is_empty(),
        "elements the drawing does not have: {left:?}"
    );
    Picture {
        width,
        height,
        shapes,
    }
}
