//! The pixel audit: the drawing matches the checked scene. Every entry of the drawing, painted
//! alone at four pixels to a unit, leaves no ink further than a pixel outside the rectangles the
//! kernel checked for it; the SVG's shapes lie inside them too, as written and as snapped for
//! several widths; a PNG at those widths has no ink outside the snapped scene; and a GIF starts on
//! the still.
//!
//! A line of text is held to more, because its heights are fitted to the grid and so differ from
//! the font's: no point of it, by the file's own numbers, is a hair above or below its rectangle,
//! and it paints no pixel that its rectangle does not reach into.

use std::io::Cursor;

use crate::support::overlap::{Alone, Subject, render};
use crate::support::svg::{self, B, Shape as Painted};
use crate::support::{generate, parallel, passing, setting};
use tympan_engine::{KitFiles, Options, Want, run_frames};
use tympan_export::{per_metre, png, png_at, size, snapped, snapped_scene};
use tympan_kernel::{CurveKind, CurvePiece, Role, Scene};
use tympan_model::border::Broken;
use tympan_model::chart::Kind;
use tympan_model::drawing::{Dash, Drawing, Op, OpKind};
use tympan_model::geom::{PathCommand, Point, Rect};
use tympan_model::kit::{Paint, Rgb8, Shape};
use tympan_model::text::{Outlines, Part, Run};
use tympan_text::Fonts;

/// Device pixels to a scene unit in the audit.
const ZOOM: i32 = 4;
const PIXEL: i32 = 1024;
/// Room round an entry's rectangles in which stray ink would be seen.
const MARGIN: i32 = 48;
/// A ground nothing is painted in.
const NOTHING: Rgb8 = Rgb8 {
    r: 255,
    g: 0,
    b: 255,
};

/// The corpus and some generated figures that pass.
fn figures() -> Vec<(String, Vec<u8>)> {
    let mut figures = passing();
    let seed = setting("AUDIT_SEED", 28);
    let wanted = setting("AUDIT_PIXEL_FIGURES", 16) as usize;
    let kinds: [(&str, generate::Figures); 2] = [
        ("generated", generate::numbered),
        ("generated tables", generate::tabled),
    ];
    for (kind, write) in kinds {
        let more = (0..)
            .map(|i| (format!("{kind} {seed}/{i}"), write(seed, i).into_bytes()))
            .filter(|(_, source)| render(source, Want::Svg).report.ok())
            .take(wanted);
        figures.extend(more);
    }
    figures
}

struct Image {
    width: usize,
    height: usize,
    rgb: Vec<u8>,
}

fn decode(bytes: &[u8]) -> Image {
    let mut reader = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .expect("a PNG");
    let mut rgb = vec![0; reader.output_buffer_size().expect("a size")];
    let info = reader.next_frame(&mut rgb).expect("a frame");
    assert_eq!(info.color_type, png::ColorType::Rgb);
    Image {
        width: info.width as usize,
        height: info.height as usize,
        rgb,
    }
}

impl Image {
    /// The pixels that differ from `ground` and lie outside every rectangle grown by `room`
    /// pixels. The rectangles are in sub-units, `PIXEL` to a pixel.
    fn strays(
        &self,
        ground: Rgb8,
        rects: &[[i64; 4]],
        room: i64,
    ) -> (usize, Option<(usize, usize)>, usize) {
        let mut allowed = vec![false; self.width * self.height];
        for &[x0, y0, x1, y1] in rects {
            let low = |v: i64| (v.div_euclid(1024) - room).max(0) as usize;
            let high = |v: i64, most: usize| {
                (((v + 1023).div_euclid(1024) + room).max(0) as usize).min(most)
            };
            for y in low(y0)..high(y1, self.height) {
                for x in low(x0)..high(x1, self.width) {
                    allowed[y * self.width + x] = true;
                }
            }
        }
        let (mut strays, mut first, mut ink) = (0, None, 0);
        for (i, pixel) in self.rgb.as_chunks::<3>().0.iter().enumerate() {
            if *pixel != [ground.r, ground.g, ground.b] {
                ink += 1;
                if !allowed[i] {
                    strays += 1;
                    first.get_or_insert((i % self.width, i / self.width));
                }
            }
        }
        (strays, first, ink)
    }
}

/// The outlines of a run as they are painted at its own size, `ZOOM` times as large, from the
/// start of its baseline. A run enlarged by its size would be fitted anew, for that size.
fn letters(run: &Run, fonts: &Fonts) -> Vec<PathCommand> {
    let fitted = run.fit();
    let along = |units: i32| {
        let scaled = i64::from(units) * i64::from(run.size) * i64::from(ZOOM);
        i32::try_from(scaled.div_euclid(i64::from(run.upem))).expect("on the canvas")
    };
    let mut path = Vec::new();
    for glyph in &run.glyphs {
        let place = |p: Point| {
            let height = glyph.y + p.y;
            Point {
                x: along(glyph.x + p.x),
                y: match &fitted {
                    Some(on) => -tympan_kernel::fit(height, on, glyph.takes) * ZOOM,
                    None => along(-height),
                },
            }
        };
        let outline = fonts.outline(run.instance, glyph.id).expect("an outline");
        path.extend(outline.commands.iter().map(|c| moved(*c, place)));
    }
    path
}

fn moved(command: PathCommand, place: impl Fn(Point) -> Point) -> PathCommand {
    match command {
        PathCommand::MoveTo(p) => PathCommand::MoveTo(place(p)),
        PathCommand::LineTo(p) => PathCommand::LineTo(place(p)),
        PathCommand::QuadTo(a, p) => PathCommand::QuadTo(place(a), place(p)),
        PathCommand::CubicTo(a, b, p) => PathCommand::CubicTo(place(a), place(b), place(p)),
        PathCommand::Close => PathCommand::Close,
    }
}

/// The pattern of a border `ZOOM` times as large, its lines' ends moved as the entry is.
fn broken(border: &Broken, from: (i32, i32)) -> Broken {
    let rect = |r: &Rect| Rect {
        x0: r.x0 * ZOOM - from.0,
        y0: r.y0 * ZOOM - from.1,
        x1: r.x1 * ZOOM - from.0,
        y1: r.y1 * ZOOM - from.1,
    };
    Broken {
        dash: Dash {
            on: border.dash.on * ZOOM,
            off: border.dash.off * ZOOM,
            grid: border.dash.grid * ZOOM,
        },
        ends: border.ends.iter().map(rect).collect(),
        solid_to: border.solid_to.map(|y| y * ZOOM - from.1),
    }
}

/// An entry `ZOOM` times as large, moved so that `from` is the origin.
fn zoomed(op: &Op, from: (i32, i32), fonts: &Fonts) -> OpKind {
    let at = |p: Point| Point {
        x: p.x * ZOOM - from.0,
        y: p.y * ZOOM - from.1,
    };
    let own = |p: Point| Point {
        x: p.x * ZOOM,
        y: p.y * ZOOM,
    };
    let zoomed_rect = |r: &Rect| Rect {
        x0: r.x0 * ZOOM - from.0,
        y0: r.y0 * ZOOM - from.1,
        x1: r.x1 * ZOOM - from.0,
        y1: r.y1 * ZOOM - from.1,
    };
    match &op.kind {
        OpKind::Rect {
            rect,
            radius,
            fill,
            stroke,
            dash,
            gaps,
        } => OpKind::Rect {
            rect: zoomed_rect(rect),
            radius: radius * ZOOM,
            fill: *fill,
            stroke: stroke.map(|mut s| {
                s.width *= ZOOM;
                s
            }),
            dash: dash.as_ref().map(|b| broken(b, from)),
            gaps: gaps.iter().map(zoomed_rect).collect(),
        },
        OpKind::Route {
            points,
            radius,
            width,
            color,
            dash,
            stem,
            gaps,
        } => OpKind::Route {
            points: points.iter().map(|p| at(*p)).collect(),
            radius: radius * ZOOM,
            width: width * ZOOM,
            color: *color,
            dash: dash.map(|mut d| {
                d.on *= ZOOM;
                d.off *= ZOOM;
                d
            }),
            stem: stem.map(|mut s| {
                s.until = at(s.until);
                s
            }),
            gaps: gaps.iter().map(zoomed_rect).collect(),
        },
        OpKind::Curve {
            pieces,
            width,
            color,
            dash,
        } => OpKind::Curve {
            pieces: pieces
                .iter()
                .map(|piece| CurvePiece {
                    p0: at(piece.p0),
                    p3: at(piece.p3),
                    kind: match piece.kind {
                        CurveKind::Line => CurveKind::Line,
                        CurveKind::Quad { ctrl } => CurveKind::Quad { ctrl: at(ctrl) },
                        CurveKind::Cubic { c1, c2 } => CurveKind::Cubic {
                            c1: at(c1),
                            c2: at(c2),
                        },
                    },
                    half: piece.half * ZOOM,
                })
                .collect(),
            width: width * ZOOM,
            color: *color,
            dash: dash.map(|mut d| {
                d.on *= ZOOM;
                d.off *= ZOOM;
                d.grid *= ZOOM;
                d
            }),
        },
        OpKind::Outline {
            rect,
            shape,
            unit,
            radius,
            fill,
            stroke,
            dash,
        } => OpKind::Outline {
            rect: Rect {
                x0: rect.x0 * ZOOM - from.0,
                y0: rect.y0 * ZOOM - from.1,
                x1: rect.x1 * ZOOM - from.0,
                y1: rect.y1 * ZOOM - from.1,
            },
            shape: *shape,
            unit: unit * ZOOM,
            radius: radius * ZOOM,
            fill: *fill,
            stroke: stroke.map(|mut s| {
                s.width *= ZOOM;
                s
            }),
            dash: dash.as_ref().map(|b| broken(b, from)),
        },
        OpKind::Head {
            kind,
            tip,
            direction,
            size,
            color,
        } => {
            let mut size = *size;
            size.length *= ZOOM;
            size.width *= ZOOM;
            size.stroke *= ZOOM;
            OpKind::Head {
                kind: *kind,
                tip: at(*tip),
                direction: *direction,
                size,
                color: *color,
            }
        }
        OpKind::Polygon { points, fill } => OpKind::Polygon {
            points: points.iter().map(|p| at(*p)).collect(),
            fill: *fill,
        },
        OpKind::Glyphs {
            line,
            origin,
            color,
        } => {
            // The parts are placed from the line's baseline, so they grow and do not move.
            let shapes = line.parts.iter().map(|part| Shape {
                path: match part {
                    Part::Run { at: start, run } => letters(run, fonts)
                        .into_iter()
                        .map(|c| {
                            moved(c, |p| Point {
                                x: p.x + start.x * ZOOM,
                                y: p.y + start.y * ZOOM,
                            })
                        })
                        .collect(),
                    Part::Rule { rect } => {
                        let corner = |x: i32, y: i32| own(Point { x, y });
                        vec![
                            PathCommand::MoveTo(corner(rect.x0, rect.y0)),
                            PathCommand::LineTo(corner(rect.x1, rect.y0)),
                            PathCommand::LineTo(corner(rect.x1, rect.y1)),
                            PathCommand::LineTo(corner(rect.x0, rect.y1)),
                            PathCommand::Close,
                        ]
                    }
                },
                fill: Some(Paint::Solid(*color)),
                stroke: None,
                round_caps: false,
                round_joins: false,
            });
            OpKind::Symbol {
                origin: at(*origin),
                shapes: shapes.collect(),
            }
        }
        OpKind::Rule {
            from,
            to,
            width,
            color,
            group,
            dash,
        } => OpKind::Rule {
            from: at(*from),
            to: at(*to),
            width: width * ZOOM,
            color: *color,
            group: *group,
            dash: dash.map(|d| Dash {
                on: d.on * ZOOM,
                off: d.off * ZOOM,
                grid: d.grid * ZOOM,
            }),
        },
        OpKind::Line {
            points,
            width,
            color,
            group,
        } => OpKind::Line {
            points: points.iter().map(|p| at(*p)).collect(),
            width: width * ZOOM,
            color: *color,
            group: *group,
        },
        OpKind::Area {
            upper,
            lower,
            fill,
            group,
        } => OpKind::Area {
            upper: upper.iter().map(|p| at(*p)).collect(),
            lower: lower.iter().map(|p| at(*p)).collect(),
            fill: *fill,
            group: *group,
        },
        OpKind::Dot {
            centre,
            radius,
            color,
            group,
        } => OpKind::Dot {
            centre: at(*centre),
            radius: radius * ZOOM,
            color: *color,
            group: *group,
        },
        OpKind::Symbol { origin, shapes } => OpKind::Symbol {
            origin: at(*origin),
            shapes: shapes
                .iter()
                .map(|shape| Shape {
                    path: shape.path.iter().map(|c| moved(*c, own)).collect(),
                    fill: shape.fill.as_ref().map(|paint| match paint {
                        Paint::Solid(c) => Paint::Solid(*c),
                        Paint::Linear { from, to, stops } => Paint::Linear {
                            from: own(*from),
                            to: own(*to),
                            stops: stops.clone(),
                        },
                    }),
                    stroke: shape.stroke.map(|mut s| {
                        s.width *= ZOOM;
                        s
                    }),
                    round_caps: shape.round_caps,
                    round_joins: shape.round_joins,
                })
                .collect(),
        },
    }
}

/// The rectangles that the kernel checked for `drawing.ops[number]`.
///
/// Normally this is `scene.items[i].rect` for each `i` in `op.items()`. In a sequence,
/// activation bars (and the paper cutouts around them) carry their participant's header item so
/// `tympan-sequence::strokes` knows which lane they belong to, while the kernel checks each bar
/// as a `Stroke` in `scene.strokes` (and cutouts stay inside the sequence area `scene.items[0]`).
/// Certified curves (`OpKind::Curve`) are checked against their proved Bernstein control hulls,
/// and curve arrowheads / z-layer -1 zone backdrops / callout leaders are checked inside canvas.
fn checked_rects(drawing: &Drawing, scene: &Scene, number: usize) -> Vec<Rect> {
    let op = &drawing.ops[number];
    match &op.kind {
        OpKind::Curve { pieces, .. } => {
            return pieces
                .iter()
                .map(|p| tympan_kernel::curve::control_hull_ink(*p))
                .collect();
        }
        OpKind::Polygon { points, .. }
            if scene
                .items
                .get(op.item)
                .is_some_and(|i| i.role == Role::Box) =>
        {
            if let Some(first) = points.first() {
                let mut r = Rect {
                    x0: first.x,
                    y0: first.y,
                    x1: first.x,
                    y1: first.y,
                };
                for p in points.iter().skip(1) {
                    r.x0 = r.x0.min(p.x);
                    r.y0 = r.y0.min(p.y);
                    r.x1 = r.x1.max(p.x);
                    r.y1 = r.y1.max(p.y);
                }
                return vec![r];
            }
        }
        OpKind::Head {
            kind,
            tip,
            direction,
            size,
            ..
        } if scene
            .items
            .get(op.item)
            .is_some_and(|i| i.role == Role::Box) =>
        {
            let path = kind.path(*tip, *direction, *size);
            let mut r = Rect {
                x0: tip.x,
                y0: tip.y,
                x1: tip.x,
                y1: tip.y,
            };
            for cmd in path {
                let pts: &[Point] = match &cmd {
                    PathCommand::MoveTo(p) | PathCommand::LineTo(p) => std::slice::from_ref(p),
                    PathCommand::QuadTo(c, p) => &[*c, *p],
                    PathCommand::CubicTo(c1, c2, p) => &[*c1, *c2, *p],
                    PathCommand::Close => &[],
                };
                for p in pts {
                    r.x0 = r.x0.min(p.x);
                    r.y0 = r.y0.min(p.y);
                    r.x1 = r.x1.max(p.x);
                    r.y1 = r.y1.max(p.y);
                }
            }
            return vec![r];
        }
        OpKind::Symbol { .. }
            if op.item == 0 && scene.items.first().is_some_and(|i| i.role != Role::Box) =>
        {
            if let Some(ink) = tympan_export::symbol_ink(op) {
                return vec![ink];
            }
        }
        OpKind::Rect { rect, .. }
            if op.item == 0 && scene.items.first().is_some_and(|i| i.role != Role::Box) =>
        {
            return vec![*rect];
        }
        OpKind::Rule {
            from, to, width, ..
        } if op.item == 0 && scene.items.first().is_some_and(|i| i.role != Role::Box) => {
            let half = width.saturating_add(1) / 2;
            return vec![Rect {
                x0: from.x.min(to.x).saturating_sub(half),
                y0: from.y.min(to.y).saturating_sub(half),
                x1: from.x.max(to.x).saturating_add(half),
                y1: from.y.max(to.y).saturating_add(half),
            }];
        }
        _ => {}
    }
    let prior_box = !scene.strokes.is_empty()
        && matches!(&op.kind, OpKind::Rect { .. })
        && drawing.ops[..number]
            .iter()
            .any(|prev| prev.item == op.item && matches!(&prev.kind, OpKind::Rect { .. }));
    if !prior_box {
        return op.items().map(|i| scene.items[i].rect).collect();
    }
    // The cells of an embedded chart are paint of its panel; a mark of a sequence that is outside
    // its own item stands on the ground, which is the first.
    let own = scene.items[op.item].rect;
    let ground = match &op.kind {
        OpKind::Rect { rect, .. } if tympan_kernel::geom::contains(own, *rect) => own,
        _ => scene.items[0].rect,
    };
    if op.parts {
        return vec![ground];
    }
    // Collect the swept squares of every stroke in `scene.strokes` whose ink covers the bar's
    // group (a bar is checked by the kernel as a `Stroke` in `scene.strokes`).
    let rects: Vec<Rect> = scene
        .strokes
        .iter()
        .filter(|s| s.group >= 32 && s.group < 64)
        .map(|s| Rect {
            x0: s.a.x.min(s.b.x).saturating_sub(s.half),
            y0: s.a.y.min(s.b.y).saturating_sub(s.half),
            x1: s.a.x.max(s.b.x).saturating_add(s.half),
            y1: s.a.y.max(s.b.y).saturating_add(s.half),
        })
        .collect();
    if rects.is_empty() {
        vec![ground]
    } else {
        rects
    }
}

/// Paints each entry alone and looks for ink outside what the kernel checked for it.
pub fn alone(name: &str, subject: &Subject, fonts: &Fonts, faults: &mut Vec<String>) {
    let drawing = subject.placed.drawing();
    let scene = subject.placed.scene();
    for (number, op) in drawing.ops.iter().enumerate() {
        let rects = checked_rects(drawing, scene, number);
        let x0 = rects.iter().map(|r| r.x0).min().expect("a rectangle") * ZOOM;
        let y0 = rects.iter().map(|r| r.y0).min().expect("a rectangle") * ZOOM;
        let x1 = rects.iter().map(|r| r.x1).max().expect("a rectangle") * ZOOM;
        let y1 = rects.iter().map(|r| r.y1).max().expect("a rectangle") * ZOOM;
        let from = (
            (x0.div_euclid(PIXEL) - MARGIN) * PIXEL,
            (y0.div_euclid(PIXEL) - MARGIN) * PIXEL,
        );
        let across = (x1 - from.0).div_euclid(PIXEL) + 1 + MARGIN;
        let down = (y1 - from.1).div_euclid(PIXEL) + 1 + MARGIN;
        let single = Drawing {
            width: across * PIXEL,
            height: down * PIXEL,
            background: NOTHING,
            ops: vec![Op {
                item: op.item,
                parts: false,
                kind: zoomed(op, from, fonts),
            }],
        };
        let image = decode(&png(&single, fonts).expect("a PNG of one entry"));
        let allowed: Vec<[i64; 4]> = rects
            .iter()
            .map(|r| {
                [
                    i64::from(r.x0 * ZOOM - from.0),
                    i64::from(r.y0 * ZOOM - from.1),
                    i64::from(r.x1 * ZOOM - from.0),
                    i64::from(r.y1 * ZOOM - from.1),
                ]
            })
            .collect();
        let (strays, first, ink) = image.strays(NOTHING, &allowed, 1);
        let what = subject.placed.items().get(op.item).expect("an item");
        if strays > 0 {
            faults.push(format!(
                "{name}: entry {number} ({what}) has {strays} pixels of ink outside its \
                 rectangles, the first at {first:?}"
            ));
        }
        // Blank text is the one entry that may paint nothing.
        let blank = matches!(&op.kind, OpKind::Glyphs { .. })
            && rects.iter().all(|r| r.x0 == r.x1 || r.y0 == r.y1);
        if ink == 0 && !blank && !matches!(&op.kind, OpKind::Glyphs { .. }) {
            faults.push(format!("{name}: entry {number} ({what}) painted nothing"));
        }
    }
}

fn units(r: Rect) -> B {
    let v = |c: i32| f64::from(c) / 1024.0;
    B {
        x0: v(r.x0),
        y0: v(r.y0),
        x1: v(r.x1),
        y1: v(r.y1),
    }
}

/// The SVG's shapes, by their own numbers, lie inside the rectangles of `scene`, which was
/// checked for `drawing`.
pub fn in_the_svg(
    name: &str,
    drawing: &Drawing,
    scene: &Scene,
    file: &[u8],
    faults: &mut Vec<String>,
) {
    let picture = svg::read(file, drawing);
    // A sub-unit each way for the odd width the writer draws one thinner and for glyph scales
    // printed to ten places.
    const SLACK: f64 = 2.0 / 1024.0;
    // Fitted heights are written as whole sub-units, so they are held to the last one.
    const NONE: f64 = 1.0 / 1_048_576.0;
    for (number, (op, shape)) in drawing.ops.iter().zip(&picture.shapes).enumerate() {
        let fitted = matches!(&op.kind, OpKind::Glyphs { line, .. }
            if line.parts.len() == 1
                && line
                    .runs()
                    .all(|run| run.heights.is_some_and(|h| h.level) && run.fit().is_some()));
        let upright = if fitted { NONE } else { SLACK };
        let rects: Vec<B> = checked_rects(drawing, scene, number)
            .into_iter()
            .map(units)
            .collect();
        let inks: Vec<B> = match shape {
            Painted::Frame { rect, .. } | Painted::Shaped { rect, .. } => vec![*rect],
            Painted::Line { pieces, .. } => pieces.iter().map(|p| p.ink()).collect(),
            Painted::Head { corners } => corners
                .iter()
                .map(|&(x, y)| B {
                    x0: x,
                    y0: y,
                    x1: x,
                    y1: y,
                })
                .collect(),
            Painted::Text { glyphs } => glyphs.clone(),
            Painted::Symbol { ink } => vec![*ink],
            Painted::Data { ink } => ink.clone(),
            Painted::Blank => Vec::new(),
        };
        for ink in inks {
            if !rects.iter().any(|r| {
                r.holds(ink, SLACK) && ink.y0 >= r.y0 - upright && ink.y1 <= r.y1 + upright
            }) {
                faults.push(format!(
                    "{name}: SVG element of entry {number} at {ink:?} is outside {rects:?}"
                ));
                break;
            }
        }
    }
}

/// The PNG the engine writes is the snapped drawing, and its ink lies in the snapped scene.
pub fn at_width(
    name: &str,
    source: &[u8],
    files: Option<&dyn KitFiles>,
    subject: &Subject,
    fonts: &Fonts,
    width: Option<u32>,
    faults: &mut Vec<String>,
) -> Option<Vec<u8>> {
    at_width_with(name, source, files, &Alone, subject, fonts, width, faults)
}

/// As [`at_width`], reading sidecar CSV/kit files through `data`.
#[expect(
    clippy::too_many_arguments,
    reason = "audit helper mirrors at_width with a DataFiles provider"
)]
pub fn at_width_with(
    name: &str,
    source: &[u8],
    files: Option<&dyn KitFiles>,
    data: &dyn tympan_engine::DataFiles,
    subject: &Subject,
    fonts: &Fonts,
    width: Option<u32>,
    faults: &mut Vec<String>,
) -> Option<Vec<u8>> {
    let written = tympan_engine::run_with(
        "figure.toml",
        source,
        files,
        data,
        &Options {
            theme: "",
            want: Want::Png {
                width,
                scale: tympan_engine::Scale::ONE,
                upscale: true,
            },
            geometry: false,
        },
    )
    .artifact?;
    let drawing = subject.placed.drawing();
    let natural = u32::try_from((drawing.width + PIXEL / 2) / PIXEL).expect("a width");
    let asked = u64::from(width.unwrap_or(natural));
    let (across, _) = size(drawing.width, drawing.height, asked).expect("a size");
    let across = i32::try_from(across).expect("a width");
    let on_grid = snapped(drawing, drawing.width, across).expect("snaps");
    // The file says how dense it is: so that it is shown as wide as the figure's target, or
    // else at one unit to a CSS pixel.
    let pixels = u64::try_from(across).expect("a width");
    let density = match subject
        .figure
        .settings
        .target
        .as_ref()
        .and_then(|t| t.print.as_ref())
    {
        Some(target) => {
            let tenths = u64::try_from(target.width_mm.value).expect("a width") * 10;
            per_metre(pixels, tenths, 254 * 1024)
        }
        None => per_metre(pixels, u64::from(natural), 96),
    };
    let stated = png::Decoder::new(Cursor::new(&written))
        .read_info()
        .expect("a PNG")
        .info()
        .pixel_dims
        .map(|d| (d.xppu, d.yppu, d.unit));
    if stated != Some((density, density, png::Unit::Meter)) {
        faults.push(format!(
            "{name}: the PNG at {width:?} states {stated:?} pixels to a metre, not {density}"
        ));
    }
    if png_at(&on_grid, fonts, Some(density)).expect("a PNG") != written {
        faults.push(format!(
            "{name}: the PNG at {width:?} is not the snapped drawing"
        ));
    }
    let mut scene =
        snapped_scene(subject.placed.scene(), drawing, &on_grid, across).expect("snaps");
    if subject.figure.sequence().is_some() {
        scene.strokes = tympan_sequence::strokes(&on_grid);
    }
    let mut rects: Vec<[i64; 4]> = scene
        .items
        .iter()
        .map(|i| [i.rect.x0, i.rect.y0, i.rect.x1, i.rect.y1].map(i64::from))
        .collect();
    for number in 0..on_grid.ops.len() {
        for r in checked_rects(&on_grid, &scene, number) {
            rects.push([r.x0, r.y0, r.x1, r.y1].map(i64::from));
        }
    }
    let snapped_file = tympan_engine::run_with(
        "figure.toml",
        source,
        files,
        data,
        &Options {
            theme: "",
            want: Want::SnappedSvg {
                width: width.unwrap_or(natural),
                upscale: true,
            },
            geometry: false,
        },
    );
    match snapped_file.artifact {
        Some(file) => in_the_svg(
            &format!("{name} snapped for {width:?}"),
            &on_grid,
            &scene,
            &file,
            faults,
        ),
        None => faults.push(format!("{name}: no SVG where there is a PNG, at {width:?}")),
    }
    words(name, &on_grid, &scene, fonts, faults);
    let (strays, first, _) = decode(&written).strays(on_grid.background, &rects, 1);
    if strays > 0 {
        faults.push(format!(
            "{name}: the PNG at {width:?} has {strays} pixels outside the snapped scene, the first \
             at {first:?}"
        ));
    }
    Some(written)
}

/// Each line of text of a snapped drawing, painted alone as the PNG paints it, touches no pixel
/// that its rectangle in the snapped scene does not reach into.
fn words(name: &str, on_grid: &Drawing, scene: &Scene, fonts: &Fonts, faults: &mut Vec<String>) {
    for (number, op) in on_grid.ops.iter().enumerate() {
        let OpKind::Glyphs {
            line,
            origin,
            color,
        } = &op.kind
        else {
            continue;
        };
        let r = scene.items[op.item].rect;
        let from = Point {
            x: (r.x0.div_euclid(PIXEL) - MARGIN) * PIXEL,
            y: (r.y0.div_euclid(PIXEL) - MARGIN) * PIXEL,
        };
        let single = Drawing {
            width: ((r.x1 - from.x).div_euclid(PIXEL) + 1 + MARGIN) * PIXEL,
            height: ((r.y1 - from.y).div_euclid(PIXEL) + 1 + MARGIN) * PIXEL,
            background: NOTHING,
            ops: vec![Op {
                item: op.item,
                parts: false,
                kind: OpKind::Glyphs {
                    line: line.clone(),
                    origin: Point {
                        x: origin.x - from.x,
                        y: origin.y - from.y,
                    },
                    color: *color,
                },
            }],
        };
        let image = decode(&png(&single, fonts).expect("a PNG of one line"));
        let rect = [r.x0 - from.x, r.y0 - from.y, r.x1 - from.x, r.y1 - from.y].map(i64::from);
        let (strays, first, _) = image.strays(NOTHING, &[rect], 0);
        if strays > 0 {
            faults.push(format!(
                "{name}: the text of entry {number} paints {strays} pixels its rectangle does \
                 not reach, {} wide, the first at {first:?}",
                on_grid.width / PIXEL
            ));
        }
    }
}

/// The PNG of the first step of a figure that has more than one.
fn first_still(source: &[u8], width: Option<u32>) -> Option<Vec<u8>> {
    let options = Options {
        theme: "",
        want: Want::Png {
            width,
            scale: tympan_engine::Scale::ONE,
            upscale: true,
        },
        geometry: false,
    };
    let outcome = run_frames("figure.toml", source, None, &Alone, &options);
    outcome.earlier.into_iter().next()
}

/// How far the first frame of a GIF is from the still: the largest difference of a channel, and
/// the pixels that differ by more than a little.
fn first_frame(gif_file: &[u8], still: &Image) -> (u8, usize) {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(gif_file).expect("a GIF");
    assert_eq!(
        (usize::from(decoder.width()), usize::from(decoder.height())),
        (still.width, still.height),
        "the GIF and the PNG differ in size"
    );
    let frame = decoder
        .read_next_frame()
        .expect("readable")
        .expect("a frame");
    assert_eq!(
        (usize::from(frame.width), usize::from(frame.height)),
        (still.width, still.height),
        "the first frame is not the whole figure"
    );
    let (mut most, mut far) = (0, 0);
    for (a, b) in frame
        .buffer
        .as_chunks::<4>()
        .0
        .iter()
        .zip(still.rgb.as_chunks::<3>().0)
    {
        let difference = (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap_or(0);
        most = most.max(difference);
        far += usize::from(difference > 8);
    }
    (most, far)
}

/// A chart's own promises, asked of the drawing: no line or point paints inside a label's
/// rectangle, and every value the report counts is a corner of a data line.
pub fn of_a_chart(name: &str, subject: &Subject, fonts: &Fonts, faults: &mut Vec<String>) {
    if subject.figure.charts().all().is_empty() {
        return;
    }
    let drawing = subject.placed.drawing();
    let lines: Vec<Op> = drawing
        .ops
        .iter()
        .filter(|op| {
            matches!(
                op.kind,
                OpKind::Rule { .. } | OpKind::Line { .. } | OpKind::Dot { .. }
            )
        })
        .map(|op| Op {
            item: op.item,
            parts: false,
            kind: zoomed(op, (0, 0), fonts),
        })
        .collect();
    let only = Drawing {
        width: drawing.width * ZOOM,
        height: drawing.height * ZOOM,
        background: NOTHING,
        ops: lines,
    };
    let image = decode(&png(&only, fonts).expect("a PNG of the lines"));
    let scene = subject.placed.scene();
    for (n, item) in scene.items.iter().enumerate() {
        if item.role != Role::Label {
            continue;
        }
        let r = item.rect;
        let pixel = |v: i32| usize::try_from(v * ZOOM / PIXEL).expect("on the canvas");
        let painted = (pixel(r.y0)..pixel(r.y1)).any(|y| {
            (pixel(r.x0)..pixel(r.x1)).any(|x| {
                let at = 3 * (y * image.width + x);
                image.rgb.get(at..at + 3) != Some(&[NOTHING.r, NOTHING.g, NOTHING.b][..])
            })
        });
        if painted {
            let what = subject.placed.items().get(n).expect("an item");
            faults.push(format!("{name}: a line paints inside the label {what}"));
        }
    }
    let Some(chart) = subject.figure.charts().standalone() else {
        return;
    };
    let values: usize = chart
        .series
        .iter()
        .map(|s| s.values.iter().flatten().count())
        .sum();
    if matches!(chart.kind, Kind::Bar) {
        let tinted = chart.overlays.bands.len() + chart.overlays.spans.len();
        of_bars(name, subject, tinted, values, faults);
        return;
    }
    if matches!(chart.kind, Kind::Scatter) {
        of_points(name, subject, values, faults);
        return;
    }
    if matches!(chart.kind, Kind::Heatmap | Kind::Waffle) {
        of_cells(name, subject, faults);
        return;
    }
    let stacked = matches!(chart.kind, Kind::Area) && chart.bars.stack;
    // Data lines are the wide ones: rules and leaders are one unit.
    let corners: usize = drawing
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Line { points, width, .. } if *width > PIXEL => Some(points.len()),
            // A layer of a stack is its fill alone.
            OpKind::Area { upper, .. } if stacked => Some(upper.len()),
            _ => None,
        })
        .sum();
    if corners != values {
        faults.push(format!(
            "{name}: {values} values and {corners} corners of data lines"
        ));
    }
    // An area is filled under the whole of its line and nowhere else.
    if matches!(chart.kind, Kind::Area) && !stacked {
        let lines: Vec<&Vec<Point>> = drawing
            .ops
            .iter()
            .filter_map(|op| match &op.kind {
                OpKind::Line { points, width, .. } if *width > PIXEL && points.len() > 1 => {
                    Some(points)
                }
                _ => None,
            })
            .collect();
        let fills: Vec<&Vec<Point>> = drawing
            .ops
            .iter()
            .filter_map(|op| match &op.kind {
                OpKind::Area { upper, .. } => Some(upper),
                _ => None,
            })
            .collect();
        if lines != fills {
            faults.push(format!(
                "{name}: {} lines of an area and {} fills that do not follow them",
                lines.len(),
                fills.len()
            ));
        }
    }
}

/// A scatter chart's own promises: a point for every value the report counts and each where its
/// row says, no line that joins them, and paper round a point only under it.
fn of_points(name: &str, subject: &Subject, values: usize, faults: &mut Vec<String>) {
    let drawing = subject.placed.drawing();
    let mut points: Vec<Point> = Vec::new();
    let mut paper: Option<(Point, i32)> = None;
    for op in &drawing.ops {
        match &op.kind {
            // The points of the keys are of the gridlines' group.
            OpKind::Dot { group: 0, .. } => {}
            OpKind::Dot {
                centre,
                radius,
                color,
                ..
            } => {
                if let Some((under, wide)) = paper.take()
                    && (under != *centre || wide <= *radius || *color == drawing.background)
                {
                    faults.push(format!("{name}: paper at {under:?} is round no point"));
                }
                if *color == drawing.background {
                    paper = Some((*centre, *radius));
                } else {
                    points.push(*centre);
                }
            }
            OpKind::Line { width, .. } if *width > PIXEL => {
                faults.push(format!("{name}: a line joins points"));
            }
            _ => {}
        }
    }
    if points.len() != values {
        faults.push(format!(
            "{name}: {values} values and {} points",
            points.len()
        ));
    }
    // From left to right the points rise and fall as the rows do, by x.
    let chart = subject.figure.charts().standalone().expect("a chart");
    let x = tympan_chart::scale::points(&chart.x.values);
    let mut rows: Vec<(i128, i128)> = Vec::new();
    for series in &chart.series {
        let held = series.values.iter().zip(&x);
        rows.extend(held.filter_map(|(v, x)| Some((*x, (*v)?.parts()))));
    }
    rows.sort_unstable();
    points.sort_unstable_by_key(|p| (p.x, std::cmp::Reverse(p.y)));
    let pairs: Vec<_> = rows.iter().zip(&points).collect();
    for (i, two) in pairs.windows(2).enumerate() {
        let ((a, p), (b, q)) = (two[0], two[1]);
        // Rows whose x are too near to part may stand in either order.
        let shared = |i: usize| i > 0 && points.get(i).map(|p| p.x) == Some(points[i - 1].x);
        if (i..=i + 2).any(shared) {
            continue;
        }
        if a.0 == b.0 || (a.1 < b.1 && p.y < q.y) || (a.1 > b.1 && p.y > q.y) {
            faults.push(format!(
                "{name}: the points at {p:?} and {q:?} are not where their rows say"
            ));
        }
    }
}

/// A bar chart's own promises: a fill for every value the report counts, and no label half on
/// a bar.
fn of_bars(name: &str, subject: &Subject, bands: usize, values: usize, faults: &mut Vec<String>) {
    let drawing = subject.placed.drawing();
    let fills: Vec<(i32, i32, i32, i32)> = drawing
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Polygon { points, .. } if points.len() == 4 => {
                Some((points[0].x, points[0].y, points[2].x, points[2].y))
            }
            _ => None,
        })
        .skip(bands)
        .collect();
    // The squares of a key follow the bars.
    if fills.len() < values {
        faults.push(format!(
            "{name}: {values} values and {} fills of bars",
            fills.len()
        ));
    }
    let scene = subject.placed.scene();
    for (n, item) in scene.items.iter().enumerate() {
        if item.role != Role::Label {
            continue;
        }
        let r = item.rect;
        let half_on = fills.iter().any(|&(x0, y0, x1, y1)| {
            let over = r.x0 < x1 && r.x1 > x0 && r.y0 < y1 && r.y1 > y0;
            over && !(r.x0 >= x0 && r.x1 <= x1 && r.y0 >= y0 && r.y1 <= y1)
        });
        if half_on {
            let what = subject.placed.items().get(n).expect("an item");
            faults.push(format!("{name}: a bar cuts the label {what}"));
        }
    }
}

/// A cell-grid chart's own promises: every cell rect is drawn, and no label cuts across the edge
/// of a cell (either completely outside all cells, or completely inside its own cell).
fn of_cells(name: &str, subject: &Subject, faults: &mut Vec<String>) {
    let drawing = subject.placed.drawing();
    let rects: Vec<Rect> = drawing
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Rect { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect();
    if rects.is_empty() {
        faults.push(format!("{name}: cell-grid chart drew no cell rectangles"));
        return;
    }
    let scene = subject.placed.scene();
    for (n, item) in scene.items.iter().enumerate() {
        if item.role != Role::Label {
            continue;
        }
        let r = item.rect;
        let cut = rects.iter().any(|c| {
            let over = r.x0 < c.x1 && r.x1 > c.x0 && r.y0 < c.y1 && r.y1 > c.y0;
            over && !(r.x0 >= c.x0 && r.x1 <= c.x1 && r.y0 >= c.y0 && r.y1 <= c.y1)
        });
        if cut {
            let what = subject.placed.items().get(n).expect("an item");
            faults.push(format!("{name}: a cell border cuts the label {what}"));
        }
    }
}

/// The most a channel of the first frame may differ from the still: the GIF has 255 colours.
const GIF_MOST: u8 = 32;

#[test]
fn ink_stays_inside_what_was_checked() {
    let figures = figures();
    let looked = parallel(figures.len(), |n| {
        let (name, source) = &figures[n];
        let subject = Subject::new(source).expect("placed");
        let theme = subject
            .figure
            .style
            .theme
            .as_ref()
            .map_or("light", |t| t.value.as_str());
        let kit = tympan_kit::builtin(theme).expect("the kit");
        let math = kit.typography.math.filter(|_| subject.figure.settings.math);
        let fonts = Fonts::new(&kit.typography.fonts).with_math(math);
        let mut faults = Vec::new();
        alone(name, &subject, &fonts, &mut faults);
        of_a_chart(name, &subject, &fonts, &mut faults);
        let file = render(source, Want::Svg).artifact.expect("ok");
        let (drawing, scene) = (subject.placed.drawing(), subject.placed.scene());
        in_the_svg(name, drawing, scene, &file, &mut faults);
        let mut sizes = 0;
        // The figure's own size, a README's, and 0.64, 1.25 and 2 pixels to a unit.
        let units = u32::try_from(drawing.width / PIXEL).expect("a width");
        let ratio = |percent: u32| Some(units * percent / 100);
        for width in [
            None,
            Some(480),
            Some(830),
            ratio(64),
            ratio(125),
            ratio(200),
        ] {
            sizes += usize::from(
                at_width(name, source, None, &subject, &fonts, width, &mut faults).is_some(),
            );
        }
        // An animation of every edge is slow to make: of the corpus only.
        let mut worst = None;
        if !name.starts_with("generated") {
            let width = Some(830);
            let still = at_width(name, source, None, &subject, &fonts, width, &mut faults);
            let gif = render(
                source,
                Want::Gif {
                    width,
                    scale: tympan_engine::Scale::ONE,
                    upscale: true,
                },
            )
            .artifact;
            // A figure built up in steps starts its GIF with the first of them.
            let still = still.map(|whole| first_still(source, width).unwrap_or(whole));
            if let (Some(still), Some(gif)) = (still, gif) {
                let (most, far) = first_frame(&gif, &decode(&still));
                if most > GIF_MOST {
                    faults.push(format!(
                        "{name}: the GIF starts {most} from the still ({far} pixels)"
                    ));
                }
                worst = Some(most);
            }
        }
        (faults, subject.placed.drawing().ops.len(), sizes, worst)
    });
    let faults: Vec<&String> = looked.iter().flat_map(|l| &l.0).collect();
    let entries: usize = looked.iter().map(|l| l.1).sum();
    let sizes: usize = looked.iter().map(|l| l.2).sum();
    let gifs = looked.iter().filter(|l| l.3.is_some()).count();
    let worst = looked.iter().filter_map(|l| l.3).max();
    println!(
        "{} figures, {entries} entries, {sizes} PNG sizes, {gifs} GIFs (furthest {worst:?})",
        figures.len()
    );
    assert!(
        faults.is_empty(),
        "{}",
        faults
            .iter()
            .take(20)
            .map(|f| f.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(gifs >= 10, "only {gifs} animations were compared");
}

struct ShowcaseFiles(std::path::PathBuf);

impl tympan_engine::DataFiles for ShowcaseFiles {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(path)).ok()
    }
}

/// Every committed showcase and markdown figure (including sequences, timelines, CSV charts,
/// embedded charts, and diagrams) passes the 4x pixel audit across SVG and snapped PNG sizes
/// ([settled rules RFC, Step 1]).
#[test]
fn every_committed_showcase_and_markdown_figure_passes_pixel_audit() {
    let root = crate::support::root();
    let mut paths: Vec<(String, std::path::PathBuf)> = Vec::new();
    for dir in ["gallery/showcase", "examples/markdown"] {
        let full = root.join(dir);
        for entry in std::fs::read_dir(&full).expect("committed figure dir") {
            let path = entry.expect("entry").path();
            if path.extension().is_some_and(|e| e == "toml") {
                let name = format!("{dir}/{}", path.file_name().unwrap().to_string_lossy());
                paths.push((name, path));
            }
        }
    }
    paths.sort();
    assert!(
        paths.len() >= 30,
        "expected >= 30 showcase/markdown figures, got {}",
        paths.len()
    );

    let results = parallel(paths.len(), |idx| {
        let (name, path) = &paths[idx];
        let source = std::fs::read(path).expect("figure source");
        let dir = path.parent().expect("parent dir").to_path_buf();
        let data = ShowcaseFiles(dir);
        let subject = Subject::reading(&source, &tympan_kit::Builtin, &data)
            .unwrap_or_else(|| panic!("{name}: failed to place"));
        let is_seq = subject.figure.sequence().is_some();
        let is_tl = subject.figure.timeline().is_some();
        let fonts = Fonts::new(&subject.kit.typography.fonts).with_math(
            subject
                .kit
                .typography
                .math
                .filter(|_| subject.figure.settings.math),
        );
        let mut faults = Vec::new();
        alone(name, &subject, &fonts, &mut faults);
        of_a_chart(name, &subject, &fonts, &mut faults);
        let svg_out = tympan_engine::run_with(
            "figure.toml",
            &source,
            None,
            &data,
            &Options {
                theme: "",
                want: Want::Svg,
                geometry: false,
            },
        );
        if !svg_out.report.ok() {
            faults.push(format!(
                "{name}: SVG check failed: {:?}",
                svg_out.report.findings().diagnostics.as_slice()
            ));
            return (faults, is_seq, is_tl, 0usize);
        }
        let file = svg_out.artifact.expect("svg");
        let (drawing, scene) = (subject.placed.drawing(), subject.placed.scene());
        in_the_svg(name, drawing, scene, &file, &mut faults);
        let units = u32::try_from(drawing.width / PIXEL).expect("a width");
        let ratio = |percent: u32| Some(units * percent / 100);
        let mut sizes = 0;
        for width in [
            None,
            Some(480),
            Some(830),
            ratio(64),
            ratio(125),
            ratio(200),
        ] {
            sizes += usize::from(
                at_width_with(
                    name,
                    &source,
                    None,
                    &data,
                    &subject,
                    &fonts,
                    width,
                    &mut faults,
                )
                .is_some(),
            );
        }
        (faults, is_seq, is_tl, sizes)
    });

    let faults: Vec<&String> = results.iter().flat_map(|r| &r.0).collect();
    let sequences = results.iter().filter(|r| r.1).count();
    let timelines = results.iter().filter(|r| r.2).count();
    let sizes: usize = results.iter().map(|r| r.3).sum();
    println!(
        "{} showcase/markdown figures ({sequences} sequences, {timelines} timelines), {sizes} PNG sizes",
        paths.len()
    );
    assert!(
        sequences >= 3,
        "expected >= 3 showcase sequences, got {sequences}"
    );
    assert!(
        timelines >= 2,
        "expected >= 2 showcase timelines, got {timelines}"
    );
    assert!(
        faults.is_empty(),
        "{}",
        faults
            .iter()
            .take(20)
            .map(|f| f.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn cell_grid_showcase_passes_pixel_audit() {
    let showcase = crate::support::root().join("gallery/showcase");
    let data = ShowcaseFiles(showcase.clone());
    let mut faults = Vec::new();
    for name in ["oven-load", "sky-hours", "library-budget"] {
        let base = std::fs::read_to_string(showcase.join(format!("{name}.toml"))).expect("source");
        for theme in ["light", "dark"] {
            // Pin the theme in `[figure]` so Subject::reading and render draw that theme.
            let themed =
                base.replacen("[figure]\n", &format!("[figure]\ntheme = \"{theme}\"\n"), 1);
            let source = themed.as_bytes();
            let label = format!("{name} ({theme})");
            let subject = Subject::reading(source, &tympan_kit::Builtin, &data).expect("placed");
            let fonts = Fonts::new(&subject.kit.typography.fonts);
            alone(&label, &subject, &fonts, &mut faults);
            of_a_chart(&label, &subject, &fonts, &mut faults);
            let svg = tympan_engine::run_with(
                "figure.toml",
                source,
                None,
                &data,
                &Options {
                    theme,
                    want: Want::Svg,
                    geometry: false,
                },
            );
            assert!(
                svg.report.ok(),
                "{label}: {:?}",
                svg.report.findings().diagnostics.as_slice()
            );
            let file = svg.artifact.expect("svg");
            in_the_svg(
                &label,
                subject.placed.drawing(),
                subject.placed.scene(),
                &file,
                &mut faults,
            );
            for width in [None, Some(480), Some(830)] {
                let png = tympan_engine::run_with(
                    "figure.toml",
                    source,
                    None,
                    &data,
                    &Options {
                        theme,
                        want: Want::Png {
                            width,
                            scale: tympan_engine::Scale::ONE,
                            upscale: true,
                        },
                        geometry: false,
                    },
                );
                assert!(
                    png.report.ok(),
                    "{label} at {width:?}: {:?}",
                    png.report.findings().diagnostics.as_slice()
                );
                let written = png.artifact.expect("png");
                let drawing = subject.placed.drawing();
                let natural = u32::try_from((drawing.width + PIXEL / 2) / PIXEL).expect("width");
                let asked = u64::from(width.unwrap_or(natural));
                let (across, _) = size(drawing.width, drawing.height, asked).expect("size");
                let across = i32::try_from(across).expect("width");
                let on_grid = snapped(drawing, drawing.width, across).expect("snaps");
                let scene =
                    snapped_scene(subject.placed.scene(), drawing, &on_grid, across).expect("snap");
                words(&label, &on_grid, &scene, &fonts, &mut faults);
                let rects: Vec<[i64; 4]> = scene
                    .items
                    .iter()
                    .map(|i| [i.rect.x0, i.rect.y0, i.rect.x1, i.rect.y1].map(i64::from))
                    .collect();
                let (strays, first, _) = decode(&written).strays(on_grid.background, &rects, 1);
                if strays > 0 {
                    faults.push(format!(
                        "{label}: PNG at {width:?} has {strays} pixels outside snapped scene, \
                         first at {first:?}"
                    ));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn embedded_charts_showcase_passes_pixel_audit() {
    let showcase = crate::support::root().join("gallery/showcase");
    let data = ShowcaseFiles(showcase.clone());
    let mut faults = Vec::new();
    for name in ["gauge-flow", "twin-tides"] {
        let base = std::fs::read_to_string(showcase.join(format!("{name}.toml"))).expect("source");
        for theme in ["light", "dark"] {
            let themed =
                base.replacen("[figure]\n", &format!("[figure]\ntheme = \"{theme}\"\n"), 1);
            let source = themed.as_bytes();
            let label = format!("{name} ({theme})");
            let subject = Subject::reading(source, &tympan_kit::Builtin, &data).expect("placed");
            let fonts = Fonts::new(&subject.kit.typography.fonts);
            alone(&label, &subject, &fonts, &mut faults);
            of_a_chart(&label, &subject, &fonts, &mut faults);
            let svg = tympan_engine::run_with(
                "figure.toml",
                source,
                None,
                &data,
                &Options {
                    theme,
                    want: Want::Svg,
                    geometry: false,
                },
            );
            assert!(
                svg.report.ok(),
                "{label}: {:?}",
                svg.report.findings().diagnostics.as_slice()
            );
            let file = svg.artifact.expect("svg");
            in_the_svg(
                &label,
                subject.placed.drawing(),
                subject.placed.scene(),
                &file,
                &mut faults,
            );
            for width in [None, Some(480), Some(830)] {
                let png = tympan_engine::run_with(
                    "figure.toml",
                    source,
                    None,
                    &data,
                    &Options {
                        theme,
                        want: Want::Png {
                            width,
                            scale: tympan_engine::Scale::ONE,
                            upscale: true,
                        },
                        geometry: false,
                    },
                );
                assert!(
                    png.report.ok(),
                    "{label} at {width:?}: {:?}",
                    png.report.findings().diagnostics.as_slice()
                );
                let written = png.artifact.expect("png");
                let drawing = subject.placed.drawing();
                let natural = u32::try_from((drawing.width + PIXEL / 2) / PIXEL).expect("width");
                let asked = u64::from(width.unwrap_or(natural));
                let (across, _) = size(drawing.width, drawing.height, asked).expect("size");
                let across = i32::try_from(across).expect("width");
                let on_grid = snapped(drawing, drawing.width, across).expect("snaps");
                let scene =
                    snapped_scene(subject.placed.scene(), drawing, &on_grid, across).expect("snap");
                words(&label, &on_grid, &scene, &fonts, &mut faults);
                let rects: Vec<[i64; 4]> = scene
                    .items
                    .iter()
                    .map(|i| [i.rect.x0, i.rect.y0, i.rect.x1, i.rect.y1].map(i64::from))
                    .collect();
                let (strays, first, _) = decode(&written).strays(on_grid.background, &rects, 1);
                if strays > 0 {
                    faults.push(format!(
                        "{label}: PNG at {width:?} has {strays} pixels outside snapped scene, \
                         first at {first:?}"
                    ));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// Custom kit extending the built-in kit with `fallbacks`, `mono`, and `italic` for the 4x pixel
/// audit of #409 and #87.
struct MarkupKit;

impl KitFiles for MarkupKit {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        if path != "kit.toml" {
            return None;
        }
        Some(
            r#"
kit = 1
name = "markup-audit"
extends = "tympan"

[text.title]
fallbacks = ["math"]
mono = "display"

[text.box]
fallbacks = ["math"]
mono = "display"
italic = "display"

[text.note]
fallbacks = ["math"]
mono = "display"
italic = "display"

[text.group]
fallbacks = ["math"]
mono = "display"

[text.edge]
fallbacks = ["math"]
mono = "display"
italic = "display"
"#
            .as_bytes()
            .to_vec(),
        )
    }
}

#[test]
fn inline_markup_and_fallbacks_pass_pixel_audit() {
    let base = r#"[figure]
title = "Validating an **order** with `POST` and Ω"
alt = "API validates orders and writes to store."
math = true
areas = "api worker db"

[box.api]
label = "**Order** *API*"
note = 'accepts `POST /v1/orders` ($r_0$)'
color = "blue"

[box.worker]
label = "*Primary* **worker** αβ"
note = "retries on `503`"
color = "jade"

[box.db]
label = "`orders`"
table = '''
id: uuid PK
payload: jsonb
'''

[[edge]]
from = "api"
to = "worker"
label = "`OrderCreated`"

[[edge]]
from = "worker"
to = "db"
to_label = "0..*"
"#;
    let kit = MarkupKit;
    let mut faults = Vec::new();
    for theme in ["light", "dark"] {
        let themed = base.replacen("[figure]\n", &format!("[figure]\ntheme = \"{theme}\"\n"), 1);
        let source = themed.as_bytes();
        let label = format!("inline-markup ({theme})");
        let subject = Subject::reading(source, &kit, &Alone).expect("placed");
        let fonts = Fonts::new(&subject.kit.typography.fonts);
        alone(&label, &subject, &fonts, &mut faults);
        let svg = tympan_engine::run_with(
            "figure.toml",
            source,
            Some(&kit),
            &Alone,
            &Options {
                theme,
                want: Want::Svg,
                geometry: false,
            },
        );
        assert!(
            svg.report.ok(),
            "{label}: {:?}",
            svg.report.findings().diagnostics.as_slice()
        );
        let file = svg.artifact.expect("svg");
        in_the_svg(
            &label,
            subject.placed.drawing(),
            subject.placed.scene(),
            &file,
            &mut faults,
        );
        for width in [None, Some(480), Some(830)] {
            let png = tympan_engine::run_with(
                "figure.toml",
                source,
                Some(&kit),
                &Alone,
                &Options {
                    theme,
                    want: Want::Png {
                        width,
                        scale: tympan_engine::Scale::ONE,
                        upscale: true,
                    },
                    geometry: false,
                },
            );
            assert!(
                png.report.ok(),
                "{label} at {width:?}: {:?}",
                png.report.findings().diagnostics.as_slice()
            );
            let written = png.artifact.expect("png");
            let drawing = subject.placed.drawing();
            let natural = u32::try_from((drawing.width + PIXEL / 2) / PIXEL).expect("width");
            let asked = u64::from(width.unwrap_or(natural));
            let (across, _) = size(drawing.width, drawing.height, asked).expect("size");
            let across = i32::try_from(across).expect("width");
            let on_grid = snapped(drawing, drawing.width, across).expect("snaps");
            let scene =
                snapped_scene(subject.placed.scene(), drawing, &on_grid, across).expect("snap");
            words(&label, &on_grid, &scene, &fonts, &mut faults);
            let rects: Vec<[i64; 4]> = scene
                .items
                .iter()
                .map(|i| [i.rect.x0, i.rect.y0, i.rect.x1, i.rect.y1].map(i64::from))
                .collect();
            let (strays, first, _) = decode(&written).strays(on_grid.background, &rects, 1);
            if strays > 0 {
                faults.push(format!(
                    "{label}: PNG at {width:?} has {strays} pixels outside snapped scene, \
                     first at {first:?}"
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
