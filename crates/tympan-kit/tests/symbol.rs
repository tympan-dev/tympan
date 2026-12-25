//! The symbol reader: what it reads, what it refuses (K007) and that no input makes it panic.

mod symbol_support;

use std::path::PathBuf;

use symbol_support::{Probe, probe, read, svg};
use tympan_kit::{KitFiles, builtin, resolve};
use tympan_model::diag::Code;
use tympan_model::geom::{PathCommand, Point};
use tympan_model::id::Name;
use tympan_model::kit::{Paint, Rgb8, Shape, Symbol, Tone};

const U: i32 = 1024;
const SQUARE: &str = "[-20, -20, 40, 40]";

fn shapes(body: &str) -> Vec<Shape<Tone>> {
    read(&probe(SQUARE, svg(body).as_bytes()))
        .unwrap_or_else(|faults| panic!("{body}: {faults:#?}"))
        .shapes
}

fn one(body: &str) -> Shape<Tone> {
    let mut all = shapes(body);
    assert_eq!(all.len(), 1, "{body}");
    all.remove(0)
}

/// The message of the one K007 that `file` raises.
fn refused_bytes(bounds: &str, file: &[u8]) -> String {
    let faults = read(&probe(bounds, file)).expect_err("refused");
    assert_eq!(faults.len(), 1, "{faults:#?}");
    assert_eq!(faults[0].code(), Code::K007);
    let subject = &faults[0].subjects[0];
    assert_eq!(subject.path.as_deref(), Some("symbol.probe.file"));
    faults[0].message.clone()
}

fn refused(body: &str) -> String {
    refused_bytes(SQUARE, svg(body).as_bytes())
}

fn at(x: i32, y: i32) -> Point {
    Point { x: x * U, y: y * U }
}

#[test]
fn a_fixture_with_a_script_is_refused_and_the_element_is_named() {
    struct Dir(PathBuf);
    impl KitFiles for Dir {
        fn read(&self, path: &str) -> Option<Vec<u8>> {
            std::fs::read(self.0.join(path)).ok()
        }
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/k007-script");
    let faults = resolve(&Dir(dir), "light").expect_err("a script");
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].code(), Code::K007);
    // The script's text is met before its element is looked at.
    assert!(
        faults[0].message.contains("script"),
        "{}",
        faults[0].message
    );
    assert!(refused("<script/>").contains("`script`"));
}

#[test]
fn what_is_outside_the_subset_is_refused_by_name() {
    for (body, named) in [
        ("<text>a</text>", "text"),
        ("<text/>", "`text`"),
        ("<image href=\"https://example.org/a.png\"/>", "`image`"),
        ("<use href=\"#a\"/>", "`use`"),
        ("<style/>", "`style`"),
        ("<title/>", "`title`"),
        ("<foreignObject/>", "`foreignObject`"),
        ("<radialGradient/>", "`radialGradient`"),
        ("<a><path d=\"M0 0\"/></a>", "`a`"),
        ("<g><mask/></g>", "`mask`"),
        ("<rect style=\"fill:red\"/>", "`style`"),
        ("<rect class=\"a\"/>", "`class`"),
        ("<rect onload=\"a()\"/>", "`onload`"),
        ("<rect xlink:href=\"#a\"/>", "`xlink:href`"),
        ("<rect opacity=\"0.5\"/>", "`opacity`"),
        ("<path fill-rule=\"evenodd\"/>", "`fill-rule`"),
        ("<path stroke-linecap=\"square\"/>", "`stroke-linecap`"),
        ("<path stroke-linejoin=\"bevel\"/>", "`stroke-linejoin`"),
        ("<rect width=\"2\" height=\"2\"/>", "no `fill`"),
        ("<rect width=\"2\" height=\"2\" fill=\"red\"/>", "`fill`"),
        (
            "<rect width=\"2\" height=\"2\" fill=\"var(--accent)\"/>",
            "`fill`",
        ),
        (
            "<rect width=\"2\" height=\"2\" fill=\"url(https://example.org/#a)\"/>",
            "`fill`",
        ),
        (
            "<rect width=\"2\" height=\"2\" fill=\"url(#gone)\"/>",
            "`gone`",
        ),
        (
            "<rect width=\"-2\" height=\"2\" fill=\"#000000\"/>",
            "`width`",
        ),
        (
            "<rect width=\"2em\" height=\"2\" fill=\"#000000\"/>",
            "`width`",
        ),
        ("<path d=\"L1 1\" fill=\"none\"/>", "`d`"),
        ("<path d=\"M1\" fill=\"none\"/>", "`d`"),
        ("<path d=\"M1 1 Z 2 2\" fill=\"none\"/>", "`d`"),
        ("<path d=\"M1 1 X 2 2\" fill=\"none\"/>", "`d`"),
        ("<polygon points=\"1 1 2\" fill=\"none\"/>", "`points`"),
        ("<g transform=\"perspective(1)\"/>", "`transform`"),
        (
            "<rect width=\"2\" height=\"2\" fill=\"none\" stroke=\"#000000\" transform=\"scale(2 1)\"/>",
            "stretches",
        ),
        ("<rect><animate/></rect>", "`animate`"),
    ] {
        let message = refused(body);
        assert!(message.contains(named), "{body}: {message}");
    }
    for (file, named) in [
        ("<html/>", "`html`"),
        ("<svg/>", "xmlns"),
        (
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\"/>",
            "`width`",
        ),
        (
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 40 40\"/>",
            "`viewBox`",
        ),
        (
            "<!DOCTYPE svg [<!ENTITY a \"aaaa\">]><svg/>",
            "document type",
        ),
        ("<?xml-stylesheet href=\"a.css\"?><svg/>", "style sheet"),
        ("<svg xmlns=\"&a;\"/>", "entity"),
        (
            "<svg xmlns=\"http://www.w3.org/2000/svg\">&a;</svg>",
            "text",
        ),
        ("<svg><![CDATA[a]]></svg>", "CDATA"),
    ] {
        let message = refused_bytes(SQUARE, file.as_bytes());
        assert!(message.contains(named), "{file}: {message}");
    }
}

#[test]
fn ink_outside_the_declared_bounds_is_refused() {
    let bounds = "[-4, -4, 8, 8]";
    for body in [
        "<rect x=\"-4\" y=\"-4\" width=\"9\" height=\"8\" fill=\"#000000\"/>",
        // The stroke is ink too.
        "<rect x=\"-4\" y=\"-4\" width=\"8\" height=\"8\" fill=\"none\" stroke=\"#000000\"/>",
        // So is the point of a miter, past both of its arms.
        "<path d=\"M-3 3L0 -3L3 3\" fill=\"none\" stroke=\"#000000\"/>",
        // A curve's own extent counts, not only its ends.
        "<path d=\"M-3 0Q0 -12 3 0\" fill=\"#000000\"/>",
        "<path d=\"M-3 0A3 5 0 0 1 3 0\" fill=\"#000000\"/>",
        "<g transform=\"translate(3 0)\"><circle r=\"2\" fill=\"#000000\"/></g>",
    ] {
        let message = refused_bytes(bounds, svg(body).as_bytes());
        assert!(message.contains("outside"), "{body}: {message}");
    }
    // The same kinds of ink, just inside: a stroke's half width, butt caps that do not reach
    // past their ends, a control point outside a curve that stays in.
    for body in [
        "<rect x=\"-3\" y=\"-3\" width=\"6\" height=\"6\" fill=\"none\" stroke=\"#000000\" stroke-width=\"2\"/>",
        "<path d=\"M-4 0H4\" fill=\"none\" stroke=\"#000000\" stroke-width=\"2\"/>",
        "<path d=\"M-3 0Q0 -8 3 0\" fill=\"#000000\"/>",
    ] {
        read(&probe(bounds, svg(body).as_bytes())).unwrap_or_else(|f| panic!("{body}: {f:#?}"));
    }
}

#[test]
fn shapes_groups_and_transforms_flatten_to_paths_in_sub_units() {
    use PathCommand::{Close, CubicTo, LineTo, MoveTo, QuadTo};
    let rect = one(
        "<g fill=\"var(--paper)\" transform=\"translate(1 2) scale(2)\">\
                    <rect width=\"3\" height=\"4\" stroke=\"var(--ink, #000000)\"/></g>",
    );
    assert_eq!(
        rect.path,
        [
            MoveTo(at(1, 2)),
            LineTo(at(7, 2)),
            LineTo(at(7, 10)),
            LineTo(at(1, 10)),
            Close
        ]
    );
    assert_eq!(rect.fill, Some(Paint::Solid(Tone::Paper)));
    let stroke = rect.stroke.expect("a stroke");
    assert_eq!((stroke.color, stroke.width), (Tone::Ink, 2 * U));

    let path = one("<path fill=\"var(--text)\" d=\"m1 1 2 0v2h-2zl1-1q1 1 2 0t2 0\"/>");
    assert_eq!(
        path.path,
        [
            MoveTo(at(1, 1)),
            LineTo(at(3, 1)),
            LineTo(at(3, 3)),
            LineTo(at(1, 3)),
            Close,
            MoveTo(at(1, 1)),
            LineTo(at(2, 0)),
            QuadTo(at(3, 1), at(4, 0)),
            QuadTo(at(5, -1), at(6, 0)),
        ]
    );
    let turned = one("<line x2=\"5\" stroke=\"#102030\" transform=\"rotate(90)\"/>");
    assert_eq!(turned.path, [MoveTo(at(0, 0)), LineTo(at(0, 5))]);
    assert_eq!(turned.fill, None);
    let fixed = Tone::Fixed(Rgb8 {
        r: 16,
        g: 32,
        b: 48,
    });
    assert_eq!(turned.stroke.expect("a stroke").color, fixed);

    // Smooth cubics reflect the control before them; arc flags need no separators.
    let cubic = one("<path fill=\"none\" stroke=\"#000000\" d=\"M0 0C0 1 1 2 2 2S4 1 4 0\"/>");
    assert_eq!(cubic.path[2], CubicTo(at(3, 2), at(4, 1), at(4, 0)));
    let arcs = one("<path fill=\"#000000\" d=\"M-5 0a5 5 0 0110 0A5,5,0,0,1-5,0\"/>");
    assert_eq!(arcs.path.len(), 5);
    assert!(matches!(arcs.path[2], CubicTo(_, _, end) if end == at(5, 0)));
    assert!(matches!(arcs.path[4], CubicTo(_, _, end) if end == at(-5, 0)));
    let circle = one("<circle cx=\"1\" r=\"2\" fill=\"var(--fill)\"/>");
    assert_eq!(circle.path.len(), 6);
    assert_eq!(circle.path[0], MoveTo(at(1, -2)));
    let lines = shapes(
        "<g fill=\"none\" stroke=\"var(--line)\"><polyline points=\"0,0 1,1\"/>\
         <polygon points=\"0,0 1,1 0,1\"/><ellipse rx=\"2\" ry=\"1\"/>\
         <rect width=\"0\" height=\"4\"/></g>",
    );
    assert_eq!(lines.len(), 3, "a size of zero draws nothing");
    assert_eq!(lines[1].path.last(), Some(&Close));
}

#[test]
fn a_linear_gradient_follows_its_shape() {
    let gradient = "<defs><linearGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" x2=\"4\">\
                    <stop offset=\"0\" stop-color=\"var(--fill)\"/>\
                    <stop offset=\"75%\" stop-color=\"var(--line)\"/></linearGradient></defs>";
    let fill = |body: &str| match one(&format!("{body}{gradient}")).fill {
        Some(Paint::Linear { from, to, stops }) => (from, to, stops),
        other => panic!("{other:?}"),
    };
    let square = "<rect width=\"4\" height=\"4\" fill=\"url(#g)\"/>";
    let (from, to, stops) = fill(square);
    assert_eq!((from, to), (at(0, 0), at(4, 0)));
    assert_eq!(
        stops.iter().map(|s| (s.at, s.color)).collect::<Vec<_>>(),
        [(0, Tone::Fill), (768, Tone::Line)]
    );
    // Under a shear along x the lines of one colour lean, and the gradient's direction turns
    // to stay square to them.
    let (from, to, _) =
        fill("<rect width=\"4\" height=\"4\" fill=\"url(#g)\" transform=\"matrix(1 0 1 1 0 0)\"/>");
    assert_eq!((from, to), (at(0, 0), at(2, -2)));
    assert!(
        refused(&format!(
            "{gradient}<rect width=\"2\" height=\"2\" fill=\"none\" stroke=\"url(#g)\"/>"
        ))
        .contains("gradient stroke")
    );
}

#[test]
fn kit_entries_are_checked() {
    let shape = svg("<rect width=\"2\" height=\"2\" fill=\"#000000\"/>");
    let with = |entry: &str| {
        let kit = Probe {
            toml: format!("{}{entry}", symbol_support::HEAD),
            svg: shape.clone().into_bytes(),
        };
        let faults = read(&kit).expect_err(entry);
        (
            faults[0].code(),
            faults[0].subjects[0].path.clone().unwrap_or_default(),
        )
    };
    let ports = "ports = { n = [0, 0], e = [0, 0], s = [0, 0], w = [0, 0] }\n";
    let fault = |code, path: &str| (code, path.to_owned());
    assert_eq!(
        with(&format!(
            "file = \"gone.svg\"\nbounds = [0, 0, 4, 4]\n{ports}"
        )),
        fault(Code::K001, "symbol.probe.file")
    );
    assert_eq!(
        with(&format!(
            "file = \"../probe.svg\"\nbounds = [0, 0, 4, 4]\n{ports}"
        )),
        fault(Code::K001, "symbol.probe.file")
    );
    assert_eq!(
        with(&format!(
            "file = \"probe.svg\"\nbounds = [0, 0, 0, 4]\n{ports}"
        )),
        fault(Code::K005, "symbol.probe.bounds")
    );
    assert_eq!(
        with(
            "file = \"probe.svg\"\nbounds = [0, 0, 4, 4]\n\
              ports = { n = [0, 9], e = [0, 0], s = [0, 0], w = [0, 0] }\n"
        ),
        fault(Code::K005, "symbol.probe.ports.n")
    );
}

#[test]
fn hostile_files_are_refused_without_a_panic() {
    let deep = svg(&"<g>".repeat(5_000));
    assert!(refused_bytes(SQUARE, deep.as_bytes()).contains("deeper"));
    let many = svg(&"<g/>".repeat(1_000));
    assert!(refused_bytes(SQUARE, many.as_bytes()).contains("elements"));
    let long = svg(&" ".repeat(100_000));
    assert!(refused_bytes(SQUARE, long.as_bytes()).contains("bytes"));
    let steps = format!("<path fill=\"none\" d=\"M0 0{}\"/>", "h1".repeat(10_000));
    refused(&steps);
    for body in [
        "<circle r=\"1e999\" fill=\"#000000\"/>",
        "<circle r=\"NaN\" fill=\"#000000\"/>",
        "<circle r=\"999999999\" fill=\"#000000\"/>",
        "<path d=\"M1e6 1e6L-1e6 -1e6\" fill=\"#000000\"/>",
        "<g transform=\"scale(1e6) scale(1e6) scale(1e6)\"><circle r=\"9\" fill=\"#000000\"/></g>",
        "<path d=\"M0 0A1e-300 1e6 1e6 1 1 1 1\" fill=\"#000000\"/><circle r=\"99\" fill=\"#000000\"/>",
    ] {
        refused(body);
    }
    assert!(refused_bytes(SQUARE, b"<svg \xff").contains("UTF-8"));
}

#[test]
fn the_builtin_symbols_are_one_set() {
    let (light, dark) = (
        builtin("light").expect("light"),
        builtin("dark").expect("dark"),
    );
    // Symbols are the same in every theme: their colours are the box's.
    assert_eq!(light.symbols, dark.symbols);
    let line_height = light.text.label.line_height;
    for (
        name,
        Symbol {
            bounds,
            ports,
            shapes,
        },
    ) in &light.symbols
    {
        let name = Name::as_str(name);
        // A symbol never makes its box taller than its label does.
        assert_eq!(bounds.y1 - bounds.y0, line_height, "{name}");
        assert_eq!(bounds.x1 - bounds.x0, line_height, "{name}");
        assert!(
            ports.n.y < 0 && ports.s.y > 0 && ports.w.x < 0 && ports.e.x > 0,
            "{name}"
        );
        for shape in shapes {
            // One weight of line, and no colour of its own.
            if let Some(stroke) = shape.stroke {
                assert_eq!((stroke.color, stroke.width), (Tone::Line, 2 * U), "{name}");
            }
            assert!(
                matches!(
                    shape.fill,
                    None | Some(Paint::Solid(Tone::Line | Tone::Paper))
                ),
                "{name}"
            );
        }
    }
}

/// `butt` or `round` ends and `miter` or `round` corners, stated on the shape or inherited; and
/// `currentColor` is the box's line.
#[test]
fn ends_and_corners_may_be_round() {
    let line = |attributes: &str| {
        let body =
            format!("<path d=\"M0 0H5V5\" fill=\"none\" stroke=\"currentColor\" {attributes}/>");
        let shape = one(&body);
        assert_eq!(shape.stroke.unwrap().color, Tone::Line);
        (shape.round_caps, shape.round_joins)
    };
    assert_eq!(line(""), (false, false));
    assert_eq!(line("stroke-linecap=\"round\""), (true, false));
    assert_eq!(line("stroke-linejoin=\"round\""), (false, true));
    let inherited = "<g stroke-linecap=\"round\" stroke-linejoin=\"round\" stroke=\"#000000\">\
                     <path d=\"M0 0H5\" fill=\"none\"/>\
                     <path d=\"M0 0H5\" fill=\"none\" stroke-linecap=\"butt\" \
                     stroke-linejoin=\"miter\"/></g>";
    let ends: Vec<_> = shapes(inherited)
        .iter()
        .map(|s| (s.round_caps, s.round_joins))
        .collect();
    assert_eq!(ends, [(true, true), (false, false)]);
    // Without an outline there are no ends.
    let filled = one("<path d=\"M0 0H5V5Z\" fill=\"currentColor\" stroke-linecap=\"round\"/>");
    assert!(!filled.round_caps && filled.fill == Some(Paint::Solid(Tone::Line)));
}

/// A round end reaches half the width past the last point, and a round corner to every side its
/// arc passes; what that puts outside the bounds is refused by the amount.
#[test]
fn what_round_ends_paint_counts_against_the_bounds() {
    let stroked = |d: &str, attributes: &str| {
        format!(
            "<path d=\"{d}\" fill=\"none\" stroke=\"#000000\" stroke-width=\"4\" {attributes}/>"
        )
    };
    let round = "stroke-linecap=\"round\"";
    // A line to the side of the square: cut square it stays in, with a round end it does not.
    one(&stroked("M0 0H20", ""));
    one(&stroked("M0 0H18", round));
    for d in [
        "M0 0H20", "M20 0H0", "M0 0V20", "M0 -20V0", "M20 0h0", "M20 0Z",
    ] {
        let said = refused(&stroked(d, round));
        assert!(said.contains("2.000 units outside"), "{d}: {said}");
    }
    // A slanted end reaches as far as the circle, not as far as the square round it.
    one(&stroked("M0 0L18 18", round));
    let said = refused(&stroked("M0 0L19 19", round));
    assert!(said.contains("1.000 units outside"), "{said}");
    // A sharp corner mitred reaches far past its point; round, only half the width.
    let sharp = "M0 -6L18 0L0 6";
    let said = refused(&stroked(sharp, ""));
    assert!(said.contains("outside"), "{said}");
    one(&stroked(sharp, "stroke-linejoin=\"round\""));
    let said = refused(&stroked("M0 -6L19 0L0 6", "stroke-linejoin=\"round\""));
    assert!(said.contains("1.000 units outside"), "{said}");
    // The corner that closes a path is one too.
    one(&stroked("M18 0L0 6V-6Z", "stroke-linejoin=\"round\""));
}

#[test]
fn a_fixture_whose_round_end_paints_outside_is_refused_with_the_amount() {
    struct Dir(PathBuf);
    impl KitFiles for Dir {
        fn read(&self, path: &str) -> Option<Vec<u8>> {
            std::fs::read(self.0.join(path)).ok()
        }
    }
    let at = |name: &str| {
        Dir(PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name))
    };
    resolve(&at("round-ends"), "light").expect("three icons");
    let faults = resolve(&at("k007-round-end"), "light").expect_err("an end outside");
    assert_eq!(faults.len(), 1, "{faults:#?}");
    assert_eq!(faults[0].code(), Code::K007);
    assert!(
        faults[0].message.contains("1.000 units outside"),
        "{}",
        faults[0].message
    );
}
