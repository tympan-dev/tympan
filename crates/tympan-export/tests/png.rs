//! The PNG writer on small drawings made by hand: solid rules, concentric bends, symmetric
//! arrowheads, the limits.

use tympan_export::{ExportError, per_metre, png, png_at, png_bare, size, snapped};
use tympan_model::drawing::{Drawing, Op, OpKind, Stem};
use tympan_model::geom::{Point, Rect};
use tympan_model::kit::{Rgb8, Stroke};
use tympan_model::text::{FontInstance, Outline, Outlines};

/// One device pixel of a snapped drawing.
const PX: i32 = 1024;

const PAPER: Rgb8 = Rgb8 {
    r: 255,
    g: 255,
    b: 255,
};
const INK: Rgb8 = Rgb8 {
    r: 40,
    g: 60,
    b: 90,
};
const FILL: Rgb8 = Rgb8 {
    r: 200,
    g: 220,
    b: 240,
};

struct NoText;

impl Outlines for NoText {
    fn outline(&self, _: FontInstance, _: u16) -> Option<Outline> {
        None
    }
}

struct Image {
    width: usize,
    data: Vec<u8>,
}

impl Image {
    fn at(&self, x: usize, y: usize) -> Rgb8 {
        let at = (y * self.width + x) * 3;
        Rgb8 {
            r: self.data[at],
            g: self.data[at + 1],
            b: self.data[at + 2],
        }
    }
}

fn drawing(width: i32, height: i32, ops: Vec<OpKind>) -> Drawing {
    Drawing {
        width,
        height,
        background: PAPER,
        ops: ops
            .into_iter()
            .map(|kind| Op {
                item: 0,
                parts: false,
                kind,
            })
            .collect(),
    }
}

fn decode(bytes: &[u8]) -> Image {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut data = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut data).unwrap();
    assert_eq!(
        (info.color_type, info.bit_depth),
        (png::ColorType::Rgb, png::BitDepth::Eight)
    );
    assert!(reader.info().srgb.is_some(), "an sRGB chunk");
    Image {
        width: info.width as usize,
        data,
    }
}

fn drawn(px: &Drawing) -> Image {
    decode(&png(px, &NoText).unwrap())
}

#[test]
fn a_border_is_solid_pixels_of_one_colour_with_nothing_beside_it() {
    let rect = Rect {
        x0: 4 * PX,
        y0: 4 * PX,
        x1: 36 * PX,
        y1: 30 * PX,
    };
    let image = drawn(&drawing(
        40 * PX,
        34 * PX,
        vec![OpKind::Rect {
            rect,
            radius: 6 * PX,
            fill: Some(FILL),
            stroke: Some(Stroke {
                color: INK,
                width: 2 * PX,
            }),
            dash: None,
            gaps: Vec::new(),
        }],
    ));
    let column: Vec<Rgb8> = (2..8).map(|y| image.at(20, y)).collect();
    assert_eq!(column, [PAPER, PAPER, INK, INK, FILL, FILL]);
    let row: Vec<Rgb8> = (32..38).map(|x| image.at(x, 17)).collect();
    assert_eq!(row, [FILL, FILL, INK, INK, PAPER, PAPER]);
}

/// A route that goes down and then right, `width` pixels wide, its centre lines on the grid.
fn bent(width: i32) -> Image {
    // For an odd width the centre line is on the middle of a pixel.
    let half = PX / 2 * (width % 2);
    let at = |x: i32, y: i32| Point {
        x: x * PX + half,
        y: y * PX + half,
    };
    drawn(&drawing(
        40 * PX,
        40 * PX,
        vec![OpKind::Route {
            points: vec![at(10, 2), at(10, 30), at(38, 30)],
            radius: 9 * PX,
            width: width * PX,
            color: INK,
            dash: None,
            stem: None,
            gaps: Vec::new(),
        }],
    ))
}

#[test]
fn a_bend_has_one_width_and_mirrors_about_its_diagonal() {
    for width in [1, 2, 3, 4] {
        let image = bent(width);
        let low = (10 * 2 + width % 2 - width) / 2;
        let across = (30 * 2 + width % 2 - width) / 2;
        for k in 0..width {
            let (x, y) = ((low + k) as usize, (across + k) as usize);
            assert_eq!(image.at(x, 8), INK, "{width}: the leg going down");
            assert_eq!(image.at(30, y), INK, "{width}: the leg going right");
        }
        assert_eq!(image.at(low as usize - 1, 8), PAPER, "{width}");
        assert_eq!(image.at((low + width) as usize, 8), PAPER, "{width}");
        assert_eq!(image.at(30, across as usize - 1), PAPER, "{width}");
        assert_eq!(image.at(30, (across + width) as usize), PAPER, "{width}");
        // The turn's centre line x = 10 and y = 30 swap under (x, y) -> (40 - y, 40 - x).
        let shift = width % 2;
        for x in 0..20 {
            for y in 20..40 {
                let (u, v) = (39 + shift - y, 39 + shift - x);
                if !(0..40).contains(&u) || !(0..40).contains(&v) {
                    continue;
                }
                let (a, b) = (
                    image.at(x as usize, y as usize),
                    image.at(u as usize, v as usize),
                );
                assert!(
                    a.r.abs_diff(b.r) <= 8,
                    "{width}: ({x}, {y}) {} and ({u}, {v}) {}",
                    a.r,
                    b.r
                );
            }
        }
    }
}

/// An edge of 1 or 2 units with its arrowhead, on a canvas 120 units wide.
fn arrow(line: i32) -> Drawing {
    let unit = 1024;
    let tip = Point {
        x: 100 * unit + 300,
        y: 20 * unit + 100,
    };
    let base = Point {
        x: tip.x - 12 * unit,
        y: tip.y,
    };
    let wing = |sign: i32| Point {
        x: base.x,
        y: base.y + sign * 5 * unit,
    };
    drawing(
        120 * unit,
        40 * unit,
        vec![
            OpKind::Route {
                points: vec![Point { x: 0, y: tip.y }, base],
                radius: 0,
                width: line,
                color: INK,
                dash: None,
                stem: None,
                gaps: Vec::new(),
            },
            OpKind::Polygon {
                points: vec![tip, wing(1), wing(-1)],
                fill: INK,
            },
        ],
    )
}

/// An area's data points are scaled and not moved; its upright sides stand on pixel edges and a
/// level foot in the middle of the rule that is drawn there.
#[test]
fn an_area_keeps_its_data_and_stands_on_its_rule_at_every_size() {
    let at = |x: i32, y: i32| Point { x, y };
    let upper = vec![at(10_752, 9_000), at(47_111, 5_003), at(101_888, 20_017)];
    let foot = 33_280;
    let whole = drawing(
        120 * 1024,
        40 * 1024,
        vec![
            OpKind::Area {
                upper: upper.clone(),
                lower: vec![at(10_752, foot), at(101_888, foot)],
                fill: INK,
                group: 1,
            },
            OpKind::Rule {
                from: at(10_752, foot),
                to: at(101_888, foot),
                width: 1024,
                color: INK,
                group: 0,
                dash: None,
            },
        ],
    );
    for pixels in 40..300 {
        let px = snapped(&whole, 120 * 1024, pixels).unwrap();
        let (
            OpKind::Area {
                upper: up, lower, ..
            },
            OpKind::Rule { from, to, .. },
        ) = (&px.ops[0].kind, &px.ops[1].kind)
        else {
            panic!("an area and a rule");
        };
        let exact = |v: i32| f64::from(v) * f64::from(pixels) / 120.0;
        for (was, is) in upper.iter().zip(up) {
            assert!((exact(was.y) - f64::from(is.y)).abs() <= 1.0, "{pixels}");
        }
        assert!((exact(upper[1].x) - f64::from(up[1].x)).abs() <= 1.0);
        assert_eq!((up[0].x % PX, up[2].x % PX), (0, 0), "{pixels}");
        assert_eq!(lower, &[*from, *to], "{pixels}");
    }
}

#[test]
fn an_arrowhead_is_symmetric_about_its_line_at_every_size() {
    for line in [1024, 2048] {
        for pixels in 40..300 {
            let px = snapped(&arrow(line), 120 * 1024, pixels).unwrap();
            let OpKind::Route { points, width, .. } = &px.ops[0].kind else {
                panic!("a route");
            };
            let (centre, n) = (points[0].y, width / PX);
            // The line is whole pixels about its centre.
            assert_eq!((centre - n * PX / 2) % PX, 0, "{pixels}");
            let OpKind::Polygon { points, .. } = &px.ops[1].kind else {
                panic!("a head");
            };
            assert_eq!(points[0].y, centre, "{pixels}");
            assert_eq!(points[1].y - centre, centre - points[2].y, "{pixels}");
            // The base stands on pixel edges.
            assert!(points.iter().all(|p| p.x % PX == 0), "{pixels}");
            assert_eq!(points[1].y % PX, 0, "{pixels}");

            let image = drawn(&px);
            let (mid, height) = (centre as usize, px.height as usize / 1024);
            for x in 0..pixels as usize {
                // Rows mirrored about the line's middle, in half pixels.
                for y in 0..height {
                    let Some(other) = (2 * mid / 1024).checked_sub(y + 1) else {
                        continue;
                    };
                    if other < height {
                        let (a, b) = (image.at(x, y), image.at(x, other));
                        assert!(a.r.abs_diff(b.r) <= 2, "{pixels}: ({x}, {y}) {a:?} {b:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn equal_strokes_stay_equal() {
    let box_at = |x: i32| OpKind::Rect {
        rect: Rect {
            x0: x,
            y0: 1000,
            x1: x + 20_000,
            y1: 20_000,
        },
        radius: 0,
        fill: None,
        stroke: Some(Stroke {
            color: INK,
            width: 1536,
        }),
        dash: None,
        gaps: Vec::new(),
    };
    let source = drawing(
        200_000,
        30_000,
        (0..7).map(|k| box_at(k * 27_137)).collect(),
    );
    for pixels in [50, 101, 137, 260] {
        let px = snapped(&source, source.width, pixels).unwrap();
        let widths: Vec<i32> = px
            .ops
            .iter()
            .map(|op| match &op.kind {
                OpKind::Rect {
                    stroke: Some(s), ..
                } => s.width,
                other => panic!("{other:?}"),
            })
            .collect();
        assert!(
            widths
                .iter()
                .all(|&w| w == widths[0] && w % PX == 0 && w > 0)
        );
    }
}

#[test]
fn the_limits_are_of_each_side_and_of_the_whole() {
    assert_eq!(size(100, 50, 830), Ok((830, 415)));
    assert_eq!(size(2, 3, 1), Ok((1, 2)));
    assert_eq!(size(100, 100, 8000), Ok((8000, 8000)));
    for (width, height, pixels) in [(100, 1, 16_385), (1, 100, 200), (100, 100, 8001)] {
        assert!(
            matches!(
                size(width, height, pixels),
                Err(ExportError::TooLarge { .. })
            ),
            "{width} x {height} at {pixels}"
        );
    }
    assert_eq!(size(1000, 1, 100), Err(ExportError::TooSmall));
    assert_eq!(size(100, 100, 0), Err(ExportError::TooSmall));
}

/// The `pHYs` chunk of a PNG: pixels to a unit each way, and whether the unit is the metre.
fn density(bytes: &[u8]) -> Option<(u32, u32, bool)> {
    let reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    reader
        .info()
        .pixel_dims
        .map(|d| (d.xppu, d.yppu, matches!(d.unit, png::Unit::Meter)))
}

#[test]
fn a_density_is_to_the_nearest_pixel_a_metre() {
    // One unit of a figure is a CSS pixel, 96 to the inch: 3779.53 to the metre.
    assert_eq!(per_metre(830, 830, 96), 3780);
    assert_eq!(per_metre(1660, 830, 96), 7559);
    assert_eq!(per_metre(2490, 830, 96), 11339);
    assert_eq!(per_metre(529, 830, 96), 2409);
    // 1600 pixels across 160 mm, the width in 1024ths of a tenth of a millimetre.
    assert_eq!(per_metre(1600, 160 * 10 * 1024, 254 * 1024), 10_000);
    assert_eq!(per_metre(1000, 0, 96), 0);
    assert_eq!(per_metre(u64::MAX, 1, u64::MAX), u32::MAX);
}

#[test]
fn a_png_states_its_density_when_given_one() {
    let px = snapped(&arrow(2048), 120 * 1024, 240).unwrap();
    assert_eq!(density(&png(&px, &NoText).unwrap()), None);
    assert_eq!(density(&png_at(&px, &NoText, Some(0)).unwrap()), None);
    let stated = png_at(&px, &NoText, Some(7559)).unwrap();
    assert_eq!(density(&stated), Some((7559, 7559, true)));
    // The chunk changes no pixel.
    assert_eq!(decode(&stated).data, drawn(&px).data);
}

#[test]
fn the_same_drawing_gives_the_same_bytes() {
    let px = snapped(&arrow(2048), 120 * 1024, 333).unwrap();
    assert_eq!(png(&px, &NoText).unwrap(), png(&px, &NoText).unwrap());
}

/// A line with a stem in a second colour, which changes on its first leg.
fn stemmed() -> (Drawing, Rgb8) {
    const STEM: Rgb8 = Rgb8 {
        r: 120,
        g: 130,
        b: 140,
    };
    let at = |x: i32, y: i32| Point {
        x: x * PX + 300,
        y: y * PX + 500,
    };
    let route = OpKind::Route {
        points: vec![at(60, 10), at(60, 60), at(20, 60), at(20, 90)],
        radius: 8 * PX,
        width: 2 * PX,
        color: INK,
        dash: None,
        stem: Some(Stem {
            until: at(60, 31),
            at_end: false,
            color: STEM,
        }),
        gaps: Vec::new(),
    };
    (drawing(120 * PX, 100 * PX, vec![route]), STEM)
}

/// The two colours meet with nothing between: along the line's centre and across its whole
/// width, every pixel of the first leg is the stem's colour as far as the change and the line's
/// own from there.
#[test]
fn a_stem_changes_colour_with_no_seam() {
    let (figure, stem_color) = stemmed();
    // 0.64, 1.25 and 2 pixels to a unit of 120.
    for pixels in [77, 150, 240] {
        let px = snapped(&figure, figure.width, pixels).unwrap();
        let image = drawn(&px);
        let OpKind::Route {
            points,
            width,
            radius,
            stem: Some(stem),
            ..
        } = &px.ops[0].kind
        else {
            panic!("a route with a stem");
        };
        assert_eq!(stem.until.y % PX, 0, "{pixels}: on a pixel edge");
        let left = (points[0].x - width / 2) / PX;
        let change = stem.until.y / PX;
        let bend = (points[1].y - radius) / PX;
        assert!(change < bend, "{pixels}");
        for x in left..left + width / PX {
            for y in points[0].y / PX..bend {
                let want = if y < change { stem_color } else { INK };
                let at = image.at(usize::try_from(x).unwrap(), usize::try_from(y).unwrap());
                assert_eq!(at, want, "{pixels}: ({x}, {y})");
            }
        }
    }
}

/// The pixels of a picture without its paper.
fn clear(px: &Drawing) -> (usize, Vec<[u8; 4]>) {
    let bytes = png_bare(px, &NoText, None).unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(&bytes[..]))
        .read_info()
        .unwrap();
    let mut data = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut data).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    (info.width as usize, data.as_chunks::<4>().0.to_vec())
}

#[test]
fn without_the_paper_an_edge_keeps_its_colour_and_its_coverage() {
    let rule = |x0: i32, x1: i32, color| OpKind::Polygon {
        points: vec![
            Point { x: x0, y: 0 },
            Point { x: x1, y: 0 },
            Point { x: x1, y: PX },
            Point { x: x0, y: PX },
        ],
        fill: color,
    };
    // A quarter of a pixel, two whole ones and a half: then the second colour from the middle
    // of one that is whole to the middle of one that is half.
    let ink = rule(PX * 3 / 4, PX * 7 / 2, INK);
    let (_, row) = clear(&drawing(6 * PX, PX, vec![ink.clone()]));
    let of = |a: u8| [INK.r, INK.g, INK.b, a];
    let paper = [PAPER.r, PAPER.g, PAPER.b, 0];
    assert_eq!(row, [of(63), of(255), of(255), of(127), paper, paper]);

    let over = rule(PX * 5 / 2, PX * 4, FILL);
    let (_, row) = clear(&drawing(6 * PX, PX, vec![ink, over]));
    let opaque = |x: usize| row[x][3];
    assert_eq!((opaque(2), opaque(3), opaque(4)), (255, 255, 0));
    assert_eq!(row[3][..3], [FILL.r, FILL.g, FILL.b]);
}

/// Paper that parts takes away what is under it; without the flag it is paint like any other.
#[test]
fn what_parts_is_cut_out_and_not_painted() {
    let dot = |radius: i32, color| OpKind::Dot {
        centre: Point {
            x: 10 * PX,
            y: 10 * PX,
        },
        radius: radius * PX,
        color,
        group: 0,
    };
    let ground = OpKind::Rect {
        rect: Rect {
            x0: 0,
            y0: 0,
            x1: 10 * PX,
            y1: 20 * PX,
        },
        radius: 0,
        fill: Some(FILL),
        stroke: None,
        dash: None,
        gaps: Vec::new(),
    };
    let mut parted = drawing(20 * PX, 20 * PX, vec![ground, dot(8, PAPER), dot(4, INK)]);
    let at = |(wide, all): &(usize, Vec<[u8; 4]>), x: usize| all[10 * wide + x];
    // Beside the point on the left, where there is something under it, and on the right.
    let painted = clear(&parted);
    assert_eq!([at(&painted, 4)[3], at(&painted, 15)[3]], [255, 255]);
    let opaque = drawn(&parted);
    parted.ops[1].parts = true;
    let cut = clear(&parted);
    assert_eq!([at(&cut, 4)[3], at(&cut, 15)[3]], [0, 0]);
    assert_eq!(at(&cut, 1), [FILL.r, FILL.g, FILL.b, 255]);
    assert_eq!(at(&cut, 10), [INK.r, INK.g, INK.b, 255]);
    // With the paper it is painted, whatever it is for.
    assert_eq!(drawn(&parted).data, opaque.data);
    // Over the paper the two are one picture, but for rounding.
    for (n, [r, g, b, a]) in cut.1.iter().enumerate() {
        let want = opaque.at(n % 20, n / 20);
        for (c, paper, w) in [
            (r, PAPER.r, want.r),
            (g, PAPER.g, want.g),
            (b, PAPER.b, want.b),
        ] {
            let mixed = u32::from(*c) * u32::from(*a) + u32::from(paper) * u32::from(255 - a);
            let seen = u8::try_from((mixed + 127) / 255).unwrap();
            assert!(seen.abs_diff(w) <= 2, "{n}: {seen} and {w}");
        }
    }
}
