//! What a dashed border looks like, read from the pixels of a picture: where a line ends there is
//! ink, every round corner is ink, and there are gaps between. Where the dashes were meant to be
//! is not asked.
//!
//! The figures are the committed one of borders, one with several lines at one side of every
//! shape, and generated ones whose boxes were all given a border.

use std::io::Cursor;

use crate::support::overlap::{Subject, render};
use crate::support::{generate, parallel, root, setting};
use tympan_engine::Want;
use tympan_export::{png, size, snapped};
use tympan_model::border::Broken;
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::geom::{Point, Rect};
use tympan_model::kit::{Rgb8, Stroke};
use tympan_text::Fonts;

const PIXEL: i32 = 1024;

/// Pixels to a unit. At 1 the edge of a slanted border is mostly blend, so shapes start at 2.
const SCALES: [i32; 3] = [1, 2, 3];

/// The committed figure, lines at the sides of shapes, and generated figures.
fn figures() -> Vec<(String, Vec<u8>)> {
    let committed = root().join("examples/vocabulary/borders.toml");
    let mut all = vec![(
        "borders".to_owned(),
        std::fs::read(committed).expect("the figure"),
    )];
    for border in ["dashed", "dotted"] {
        for shape in ["oval", "cylinder", "diamond", "hexagon", "person", "cloud"] {
            let source = beside(shape, border);
            // A shape with no room for three lines at a side is refused, by name.
            if render(&source, Want::Svg).report.ok() {
                all.push((format!("three lines at a {border} {shape}"), source));
            }
        }
    }
    // Labels over the boxes, for which all that was drawn is moved down (#327).
    let moved = root().join("crates/tympan-engine/tests/fixtures/tables-moved.toml");
    all.push((
        "tables that are moved".to_owned(),
        std::fs::read(moved).expect("the figure"),
    ));
    let seed = setting("AUDIT_SEED", 28);
    let wanted = setting("AUDIT_BORDER_FIGURES", 200) as usize;
    let more = (0..)
        .map(|i| {
            let source = generate::tabled(seed, i);
            (format!("generated {seed}/{i}"), bordered(&source))
        })
        .filter(|(_, source)| render(source, Want::Svg).report.ok())
        .take(wanted);
    all.extend(more);
    all
}

/// Three lines that arrive at one side of a shape and one that leaves it.
fn beside(shape: &str, border: &str) -> Vec<u8> {
    let mut source = "[figure]\nalt = \"Three beds are watered from one place.\"\n\
        areas = \"\"\"\na store\nb store\nc store\n\"\"\"\n"
        .to_owned();
    source +=
        &format!("[box.store]\nlabel = \"Water\"\nshape = \"{shape}\"\nborder = \"{border}\"\n");
    for id in ["a", "b", "c"] {
        source += &format!("[box.{id}]\nlabel = \"Bed\"\nborder = \"{border}\"\n");
    }
    for id in ["a", "b", "c"] {
        source += &format!("[[edge]]\nfrom = \"{id}\"\nto = \"store\"\n");
    }
    source.into_bytes()
}

/// A figure whose boxes are dashed and dotted in turn.
pub fn bordered(source: &str) -> Vec<u8> {
    let mut out = String::new();
    let mut borders = ["dashed", "dotted"].into_iter().cycle();
    for line in source.lines() {
        out.push_str(line);
        out.push('\n');
        if line.starts_with("[box.") {
            out += &format!("border = \"{}\"\n", borders.next().expect("a cycle"));
        }
    }
    out.into_bytes()
}

struct Image {
    width: usize,
    rgb: Vec<u8>,
}

impl Image {
    fn read(bytes: &[u8]) -> Image {
        let mut reader = png::Decoder::new(Cursor::new(bytes))
            .read_info()
            .expect("a PNG");
        let mut rgb = vec![0; reader.output_buffer_size().expect("a size")];
        let info = reader.next_frame(&mut rgb).expect("a frame");
        assert_eq!(info.color_type, png::ColorType::Rgb);
        Image {
            width: info.width as usize,
            rgb,
        }
    }

    fn at(&self, x: i32, y: i32) -> Rgb8 {
        let at = 3 * ((y / PIXEL) as usize * self.width + (x / PIXEL) as usize);
        let [r, g, b] = [0, 1, 2].map(|n| self.rgb[at + n]);
        Rgb8 { r, g, b }
    }

    /// How much of the pixel at a place is `ink` on `ground`: 1 is all.
    fn ink(&self, x: i32, y: i32, ink: Rgb8, ground: Rgb8) -> f64 {
        let (x, y) = ((x / PIXEL) as usize, (y / PIXEL) as usize);
        let at = 3 * (y * self.width + x);
        let channels = |c: Rgb8| [c.r, c.g, c.b].map(f64::from);
        let (ink, ground) = (channels(ink), channels(ground));
        let (mut along, mut whole) = (0.0, 0.0);
        for n in 0..3 {
            along += (f64::from(self.rgb[at + n]) - ground[n]) * (ink[n] - ground[n]);
            whole += (ink[n] - ground[n]).powi(2);
        }
        along / whole
    }
}

/// Where a line stops at a box: the place, the way it goes, its width.
struct End {
    at: Point,
    way: (i32, i32),
    wide: i32,
}

/// The ends of every line, and the tip of every head: the line stops short of it.
fn ends(drawing: &Drawing) -> Vec<End> {
    let way = |from: Point, to: Point| ((to.x - from.x).signum(), (to.y - from.y).signum());
    let mut all = Vec::new();
    let mut wide = 0;
    for op in &drawing.ops {
        match &op.kind {
            OpKind::Route { points, width, .. } => {
                wide = *width;
                let last = points.len() - 1;
                for (at, before) in [(0, 1), (last, last - 1)] {
                    all.push(End {
                        at: points[at],
                        way: way(points[before], points[at]),
                        wide,
                    });
                }
            }
            OpKind::Head { tip, direction, .. } => all.push(End {
                at: *tip,
                way: *direction,
                wide,
            }),
            OpKind::Polygon { points, .. } => {
                let base = Point {
                    x: (points[1].x + points[2].x) / 2,
                    y: (points[1].y + points[2].y) / 2,
                };
                all.push(End {
                    at: points[0],
                    way: way(base, points[0]),
                    wide,
                });
            }
            _ => {}
        }
    }
    all
}

/// What was looked at: ends of lines, corners, gaps.
#[derive(Default, Clone, Copy)]
struct Seen {
    ends: usize,
    at_shapes: usize,
    corners: usize,
    gaps: usize,
    headings: usize,
}

struct Look<'a> {
    name: &'a str,
    image: Image,
    scale: i32,
    ends: Vec<End>,
    seen: Seen,
    faults: Vec<String>,
}

impl Look<'_> {
    /// A line that ends at the border of a box meets its ink, on both sides of its middle.
    fn ends_at(&mut self, rect: Rect, stroke: Stroke<Rgb8>, ground: Rgb8, shaped: bool) {
        for end in &self.ends {
            let (Point { x, y }, (dx, dy)) = (end.at, end.way);
            // It goes into the box by the side it stands on.
            let held = x >= rect.x0 && x <= rect.x1 && y >= rect.y0 && y <= rect.y1;
            let side = (dx > 0 && x == rect.x0)
                || (dx < 0 && x == rect.x1)
                || (dy > 0 && y == rect.y0)
                || (dy < 0 && y == rect.y1);
            if !held || !(side || shaped) {
                continue;
            }
            let deep = stroke.width / 2;
            let off = end.wide / 4;
            let shares = [-off, off - 1].map(|o| {
                let (x, y) = (x + dx * deep + dy.abs() * o, y + dy * deep + dx.abs() * o);
                let inwards = |v: i32, d: i32| if d < 0 { v - 1 } else { v };
                self.image
                    .ink(inwards(x, dx), inwards(y, dy), stroke.color, ground)
            });
            self.seen.ends += 1;
            self.seen.at_shapes += usize::from(shaped);
            if shares.iter().any(|&s| s < 0.5) {
                self.faults.push(format!(
                    "{} at {}: the line that ends at {:?} going {:?} meets {shares:.2?} of ink",
                    self.name, self.scale, end.at, end.way
                ));
            }
        }
    }

    /// The middle of every round corner is ink, and the foot of a wide box has gaps.
    fn around(&mut self, rect: Rect, radius: i32, stroke: Stroke<Rgb8>, ground: Rgb8) {
        let middle = f64::from(radius) - f64::from(stroke.width) / 2.0;
        let from_side = (f64::from(radius) - middle * std::f64::consts::FRAC_1_SQRT_2) as i32;
        if self.scale == 3 {
            for x in [rect.x0 + from_side, rect.x1 - from_side - 1] {
                for y in [rect.y0 + from_side, rect.y1 - from_side - 1] {
                    self.seen.corners += 1;
                    let share = self.image.ink(x, y, stroke.color, ground);
                    if share < 0.5 {
                        self.faults.push(format!(
                            "{}: the corner of {rect:?} at {x}, {y} has {share:.2} of ink",
                            self.name
                        ));
                    }
                }
            }
        }
        if rect.x1 - rect.x0 - 2 * radius < 40 * PIXEL * self.scale {
            return;
        }
        let foot = rect.y1 - stroke.width / 2 - 1;
        let row = (rect.x0 + radius..rect.x1 - radius).step_by(PIXEL as usize);
        let open = row
            .filter(|&x| self.image.ink(x, foot, stroke.color, ground) < 0.1)
            .count();
        self.seen.gaps += open;
        if open == 0 {
            self.faults
                .push(format!("{}: the foot of {rect:?} has no gap", self.name));
        }
    }
}

impl Look<'_> {
    /// Round the heading of a table the border is as solid as a plain one's, down to its foot,
    /// and there it opens.
    fn heading(&mut self, rect: Rect, foot: i32, radius: i32, stroke: Stroke<Rgb8>, paper: Rgb8) {
        let deep = stroke.width / 2;
        let (left, right) = (rect.x0 + deep, rect.x1 - deep - 1);
        let pixels = |from: i32, to: i32| (from..to).step_by(PIXEL as usize);
        let mut round: Vec<(i32, i32)> = pixels(rect.x0 + radius, rect.x1 - radius)
            .map(|x| (x, rect.y0 + deep))
            .collect();
        round.extend(pixels(rect.y0 + radius, foot).flat_map(|y| [(left, y), (right, y)]));
        let open = round
            .iter()
            .filter(|&&(x, y)| self.image.at(x, y) != stroke.color)
            .count();
        // The gap is closed where a line ends in it.
        let ended = |x: i32| {
            self.ends.iter().any(|e| {
                (e.at.x - x).abs() <= stroke.width && (e.at.y - foot).abs() < 8 * PIXEL * self.scale
            })
        };
        let shut = [left, right]
            .iter()
            .filter(|&&x| !ended(x))
            .filter(|&&x| self.image.ink(x, foot + PIXEL / 2, stroke.color, paper) > 0.5)
            .count();
        self.seen.headings += 1;
        if open > 0 || shut > 0 {
            self.faults.push(format!(
                "{} at {}: {open} gaps round the heading of {rect:?}, {shut} sides shut under it",
                self.name, self.scale
            ));
        }
    }
}

/// What is wrong with the picture of a drawing.
fn looked(name: &str, drawing: &Drawing, file: &[u8], scale: i32) -> (Seen, Vec<String>) {
    let mut look = Look {
        name,
        image: Image::read(file),
        scale,
        ends: ends(drawing),
        seen: Seen::default(),
        faults: Vec::new(),
    };
    for op in &drawing.ops {
        match &op.kind {
            OpKind::Rect {
                rect,
                radius,
                fill,
                stroke: Some(stroke),
                dash: Some(_),
                ..
            } => {
                // What a table stands on is drawn before its border.
                let ground = fill.unwrap_or(drawing.background);
                look.ends_at(*rect, *stroke, ground, false);
                look.around(*rect, *radius, *stroke, ground);
                // The heading is painted in the table's own item, from its top.
                let foot = drawing.ops.iter().find_map(|other| match &other.kind {
                    OpKind::Rect { rect: head, .. }
                        if other.item == op.item && head.y0 == rect.y0 && head.y1 < rect.y1 =>
                    {
                        Some(head.y1)
                    }
                    _ => None,
                });
                if let Some(foot) = foot {
                    look.heading(*rect, foot, *radius, *stroke, ground);
                }
            }
            OpKind::Outline {
                rect,
                fill,
                stroke: Some(stroke),
                dash: Some(_),
                ..
            } if scale > 1 => look.ends_at(*rect, *stroke, *fill, true),
            _ => {}
        }
    }
    (look.seen, look.faults)
}

/// The snapped drawing of a figure, and how many pixels it is wide.
fn on_grid(subject: &Subject, scale: i32) -> (Drawing, u32) {
    let drawing = subject.placed.drawing();
    let asked = (drawing.width + PIXEL / 2) / PIXEL * scale;
    let asked = u32::try_from(asked).expect("a width");
    let (across, _) = size(drawing.width, drawing.height, u64::from(asked)).expect("a size");
    let across = i32::try_from(across).expect("a width");
    let grid = snapped(drawing, drawing.width, across).expect("snaps");
    (grid, asked)
}

#[test]
fn a_line_that_ends_at_a_dashed_border_meets_ink() {
    let figures = figures();
    let all = parallel(figures.len(), |n| {
        let (name, source) = &figures[n];
        let subject = Subject::new(source).expect("placed");
        SCALES.map(|scale| {
            let (grid, width) = on_grid(&subject, scale);
            let want = Want::Png {
                width: Some(width),
                scale: tympan_engine::Scale::ONE,
                upscale: true,
            };
            let file = render(source, want).artifact.expect("ok");
            looked(name, &grid, &file, scale)
        })
    });
    let mut seen = Seen::default();
    let mut faults = Vec::new();
    for (one, found) in all.into_iter().flatten() {
        seen.ends += one.ends;
        seen.at_shapes += one.at_shapes;
        seen.corners += one.corners;
        seen.gaps += one.gaps;
        seen.headings += one.headings;
        faults.extend(found);
    }
    println!(
        "{} figures: {} ends of lines, {} of them at shapes, {} corners, {} pixels of gap, {} headings",
        figures.len(),
        seen.ends,
        seen.at_shapes,
        seen.corners,
        seen.gaps,
        seen.headings
    );
    faults.truncate(20);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    assert!(seen.ends > 200 && seen.at_shapes > 40 && seen.corners > 200 && seen.headings >= 6);
}

/// The look above is not blind: a drawing that forgot where its lines end has some in a gap.
#[test]
fn a_line_that_ends_in_a_gap_is_found() {
    let (_, source) = figures().swap_remove(0);
    let subject = Subject::new(&source).expect("placed");
    let fonts = Fonts::new(&subject.kit.typography.fonts);
    let mut found = 0;
    for scale in SCALES {
        let (mut grid, _) = on_grid(&subject, scale);
        for op in &mut grid.ops {
            if let OpKind::Rect { dash, .. } | OpKind::Outline { dash, .. } = &mut op.kind
                && let Some(Broken { ends, .. }) = dash
            {
                ends.clear();
            }
        }
        let file = png(&grid, &fonts).expect("a PNG");
        found += looked("forgetful", &grid, &file, scale).1.len();
    }
    assert!(found > 0, "no line ended in a gap");
}
