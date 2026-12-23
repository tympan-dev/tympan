//! The declared bounds and ports of the built-in symbols, against their ink as tiny-skia
//! rasterises it at eight times their size.

mod symbol_support;

use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};
use tympan_kit::builtin;
use tympan_model::geom::{PathCommand, Point};
use tympan_model::kit::{Symbol, Tone};

use symbol_support::{probe, read, svg};

const U: f32 = 1024.0;
const SCALE: f32 = 8.0;
/// Room around the bounds in the pixmap, in units, so that ink outside them is seen.
const ROOM: f32 = 8.0;

fn unit(v: i32) -> f32 {
    v as f32 / U
}

/// The rectangle of the pixels the symbol paints, in units from its origin: x0, y0, x1, y1.
fn ink(symbol: &Symbol) -> [f32; 4] {
    let b = symbol.bounds;
    let left = unit(b.x0) - ROOM;
    let top = unit(b.y0) - ROOM;
    let size = |from: i32, to: i32| ((unit(to - from) + 2.0 * ROOM) * SCALE).ceil() as u32;
    let mut pixmap = Pixmap::new(size(b.x0, b.x1), size(b.y0, b.y1)).expect("a pixmap");
    let transform = Transform::from_row(SCALE, 0.0, 0.0, SCALE, -left * SCALE, -top * SCALE);
    let paint = Paint::default();
    let x = |p: Point| unit(p.x);
    let y = |p: Point| unit(p.y);
    for shape in &symbol.shapes {
        let mut builder = PathBuilder::new();
        for command in &shape.path {
            match *command {
                PathCommand::MoveTo(p) => builder.move_to(x(p), y(p)),
                PathCommand::LineTo(p) => builder.line_to(x(p), y(p)),
                PathCommand::QuadTo(c, p) => builder.quad_to(x(c), y(c), x(p), y(p)),
                PathCommand::CubicTo(c, d, p) => {
                    builder.cubic_to(x(c), y(c), x(d), y(d), x(p), y(p));
                }
                PathCommand::Close => builder.close(),
            }
        }
        let path = builder.finish().expect("a path");
        if shape.fill.is_some() {
            pixmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
        }
        if let Some(stroke) = shape.stroke {
            // The defaults are SVG's: butt caps, miter joins, limit 4.
            let stroke = Stroke {
                width: unit(stroke.width),
                ..Stroke::default()
            };
            pixmap.stroke_path(&path, &paint, &stroke, transform, None);
        }
    }
    let width = pixmap.width() as usize;
    let mut found = [usize::MAX, usize::MAX, 0, 0];
    for (i, pixel) in pixmap.pixels().iter().enumerate() {
        if pixel.alpha() > 0 {
            let (px, py) = (i % width, i / width);
            found = [
                found[0].min(px),
                found[1].min(py),
                found[2].max(px + 1),
                found[3].max(py + 1),
            ];
        }
    }
    [
        left + found[0] as f32 / SCALE,
        top + found[1] as f32 / SCALE,
        left + found[2] as f32 / SCALE,
        top + found[3] as f32 / SCALE,
    ]
}

#[test]
fn every_builtin_symbol_paints_inside_its_bounds_and_has_its_ports_on_its_ink() {
    let kit = builtin("light").expect("light");
    assert_eq!(kit.symbols.len(), 5);
    for (name, symbol) in &kit.symbols {
        let name = name.as_str();
        let [x0, y0, x1, y1] = ink(symbol);
        let b = symbol.bounds;
        // At most one unit of slack is the issue's allowance; these need none.
        assert!(x0 >= unit(b.x0) && y0 >= unit(b.y0), "{name}: {x0} {y0}");
        assert!(x1 <= unit(b.x1) && y1 <= unit(b.y1), "{name}: {x1} {y1}");
        // Optical size: each fills most of the square and sits in its middle.
        assert!(
            x1 - x0 >= 18.0 && y1 - y0 >= 18.0,
            "{name}: {} by {}",
            x1 - x0,
            y1 - y0
        );
        assert!((x0 + x1).abs() <= 0.5 && (y0 + y1).abs() <= 0.5, "{name}");
        // Each port is where the ink ends on its side.
        let p = symbol.ports;
        for (side, port, edge) in [
            ("n", unit(p.n.y), y0),
            ("e", unit(p.e.x), x1),
            ("s", unit(p.s.y), y1),
            ("w", unit(p.w.x), x0),
        ] {
            assert!(
                (port - edge).abs() <= 0.25,
                "{name}.{side}: {port} and {edge}"
            );
        }
    }
}

/// The reader's own rectangle is what keeps a kit's symbol honest, so it is held against the
/// rasteriser too: whatever it accepts in tight bounds paints inside them.
#[test]
fn what_the_reader_accepts_the_rasteriser_paints_inside() {
    let stroke = "fill=\"none\" stroke=\"#000000\" stroke-width=\"1.5\"";
    let shapes = [
        "M-6 2C-9 -9 9 9 6 -2",
        "M-6 5L-1 -5L4 5Z",
        "M-6 0A7 3 30 1 1 5 2",
        "M-6 4Q0 -14 6 4T7 -3",
        "M-5 -5L5 -5L-5 -3",
        "M0 0L6 6M6 -6L-6 6",
    ];
    let mut accepted = 0;
    for d in shapes {
        for half_side in 6..=16 {
            let bounds = format!("[-{half_side}, -{half_side}, {0}, {0}]", 2 * half_side);
            let file = svg(&format!("<path d=\"{d}\" {stroke}/>"));
            let Ok(symbol) = read(&probe(&bounds, file.as_bytes())) else {
                continue;
            };
            accepted += 1;
            let [x0, y0, x1, y1] = ink(&symbol);
            let edge = half_side as f32 + 0.13;
            assert!(
                x0 >= -edge && y0 >= -edge && x1 <= edge && y1 <= edge,
                "{d} in {half_side}: {x0} {y0} {x1} {y1}"
            );
            assert!(
                symbol.shapes[0]
                    .stroke
                    .is_some_and(|s| matches!(s.color, Tone::Fixed(_)))
            );
        }
    }
    assert!(accepted > 20, "{accepted}");
}
