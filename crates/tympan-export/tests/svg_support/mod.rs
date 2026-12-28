//! Hand-built drawings, fake outlines and a small XML reader for the SVG tests.

use tympan_export::{SvgOptions, svg};
use tympan_model::drawing::{Drawing, Op, OpKind};
use tympan_model::geom::{PathCommand, Point, Rect};
use tympan_model::kit::{FontId, Paint, Rgb8, Shape, Stop, Stroke};
use tympan_model::text::{FontInstance, Glyph, Outline, Outlines, Run, Takes};

/// Sub-units in a scene unit.
pub const U: i32 = 1024;

pub fn p(x: i32, y: i32) -> Point {
    Point { x, y }
}

pub fn u(x: i32, y: i32) -> Point {
    p(x * U, y * U)
}

pub fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
    Rect { x0, y0, x1, y1 }
}

pub const INK: Rgb8 = Rgb8 {
    r: 0x1c,
    g: 0x24,
    b: 0x33,
};
pub const PAPER: Rgb8 = Rgb8 {
    r: 0xff,
    g: 0xfd,
    b: 0xf8,
};
const TEAL: Rgb8 = Rgb8 {
    r: 0x00,
    g: 0x8f,
    b: 0x86,
};
const MINT: Rgb8 = Rgb8 {
    r: 0xd6,
    g: 0xf5,
    b: 0xef,
};
const CORAL: Rgb8 = Rgb8 {
    r: 0xe8,
    g: 0x55,
    b: 0x3f,
};

/// Block letters in a font of 1000 units: 0 is blank, 1 an `L`, 2 a `D` of quadratics with a
/// counter, 3 a ring of cubics with a counter.
pub struct Blocks;

impl Outlines for Blocks {
    fn outline(&self, _: FontInstance, glyph: u16) -> Option<Outline> {
        use PathCommand::{Close, CubicTo, LineTo, MoveTo, QuadTo};
        let commands = match glyph {
            0 => vec![],
            1 => vec![
                MoveTo(p(60, 0)),
                LineTo(p(60, 700)),
                LineTo(p(180, 700)),
                LineTo(p(180, 110)),
                LineTo(p(480, 110)),
                LineTo(p(480, 0)),
                Close,
            ],
            2 => vec![
                MoveTo(p(60, 0)),
                LineTo(p(60, 700)),
                LineTo(p(260, 700)),
                QuadTo(p(560, 700), p(560, 350)),
                QuadTo(p(560, 0), p(260, 0)),
                Close,
                MoveTo(p(180, 110)),
                LineTo(p(260, 110)),
                QuadTo(p(440, 110), p(440, 350)),
                QuadTo(p(440, 590), p(260, 590)),
                LineTo(p(180, 590)),
                Close,
            ],
            3 => vec![
                MoveTo(p(300, -10)),
                CubicTo(p(130, -10), p(40, 140), p(40, 350)),
                CubicTo(p(40, 560), p(130, 710), p(300, 710)),
                CubicTo(p(470, 710), p(560, 560), p(560, 350)),
                CubicTo(p(560, 140), p(470, -10), p(300, -10)),
                Close,
                MoveTo(p(300, 100)),
                CubicTo(p(390, 100), p(440, 200), p(440, 350)),
                CubicTo(p(440, 500), p(390, 600), p(300, 600)),
                CubicTo(p(210, 600), p(160, 500), p(160, 350)),
                CubicTo(p(160, 200), p(210, 100), p(300, 100)),
                Close,
            ],
            _ => return None,
        };
        Some(Outline { commands })
    }
}

/// A line of the glyphs given, 620 font units apart.
pub fn run(ids: &[u16], size: i32) -> Run {
    let advance = i32::try_from(ids.len()).unwrap() * 620;
    let scaled = |v: i32, up: bool| {
        let n = i64::from(v) * i64::from(size);
        let r = n.div_euclid(1000) + i64::from(up && n.rem_euclid(1000) != 0);
        i32::try_from(r).unwrap()
    };
    let ink = rect(
        scaled(40, false),
        scaled(-710, false),
        scaled(advance, true),
        scaled(10, true),
    );
    Run {
        text: "x".repeat(ids.len()),
        instance: FontInstance {
            font: FontId(0),
            weight: 500,
            optical_size: size,
        },
        upem: 1000,
        size,
        glyphs: ids
            .iter()
            .enumerate()
            .map(|(i, &id)| Glyph {
                id,
                x: i32::try_from(i).unwrap() * 620,
                y: 0,
                cluster: i,
                takes: Takes {
                    x: false,
                    cap: true,
                },
            })
            .collect(),
        advance: scaled(advance, true),
        ascent: scaled(800, true),
        descent: scaled(200, true),
        ink,
        unfitted: ink,
        heights: None,
    }
}

pub fn a_box() -> Op {
    Op {
        item: 0,
        parts: false,
        kind: OpKind::Rect {
            rect: rect(20 * U, 20 * U, 180 * U, 88 * U),
            radius: 12 * U,
            fill: Some(MINT),
            stroke: Some(Stroke {
                color: TEAL,
                width: 1536,
            }),
            dash: None,
            gaps: Vec::new(),
        },
    }
}

/// An edge with two bends, stopping at the base of its arrowhead.
pub fn a_route() -> Op {
    Op {
        item: 1,
        parts: false,
        kind: OpKind::Route {
            points: vec![u(100, 88), u(100, 130), u(260, 130), u(260, 166)],
            radius: 8 * U,
            width: 1536,
            color: TEAL,
            dash: None,
            stem: None,
            gaps: Vec::new(),
        },
    }
}

pub fn an_arrowhead() -> Op {
    Op {
        item: 6,
        parts: false,
        kind: OpKind::Polygon {
            points: vec![
                u(260, 174),
                p(256 * U - 512, 166 * U),
                p(264 * U + 512, 166 * U),
            ],
            fill: TEAL,
        },
    }
}

pub fn a_line_of_text() -> Op {
    Op {
        item: 7,
        parts: false,
        kind: OpKind::Glyphs {
            line: run(&[1, 2, 3, 0, 1, 3], 24 * U).into(),
            origin: u(48, 64),
            color: INK,
        },
    }
}

/// A rounded square with a gradient under a dot, 48 units across around its origin.
pub fn a_symbol() -> Op {
    use PathCommand::{Close, CubicTo, LineTo, MoveTo, QuadTo};
    let square = vec![
        MoveTo(u(-16, -24)),
        LineTo(u(16, -24)),
        QuadTo(u(24, -24), u(24, -16)),
        LineTo(u(24, 16)),
        QuadTo(u(24, 24), u(16, 24)),
        LineTo(u(-16, 24)),
        QuadTo(u(-24, 24), u(-24, 16)),
        LineTo(u(-24, -16)),
        QuadTo(u(-24, -24), u(-16, -24)),
        Close,
    ];
    let dot = vec![
        MoveTo(u(0, -10)),
        CubicTo(u(6, -10), u(10, -6), u(10, 0)),
        CubicTo(u(10, 6), u(6, 10), u(0, 10)),
        CubicTo(u(-6, 10), u(-10, 6), u(-10, 0)),
        CubicTo(u(-10, -6), u(-6, -10), u(0, -10)),
        Close,
    ];
    let stop = |at, color| Stop { at, color };
    Op {
        item: 8,
        parts: false,
        kind: OpKind::Symbol {
            origin: u(260, 204),
            shapes: vec![
                Shape {
                    path: square,
                    fill: Some(Paint::Linear {
                        from: u(-24, -24),
                        to: u(24, 24),
                        stops: vec![stop(0, CORAL), stop(512, MINT), stop(1024, TEAL)],
                    }),
                    stroke: Some(Stroke {
                        color: INK,
                        width: 1536,
                    }),
                    round_caps: false,
                    round_joins: false,
                },
                Shape {
                    path: dot,
                    fill: Some(Paint::Solid(PAPER)),
                    stroke: None,
                    round_caps: false,
                    round_joins: false,
                },
            ],
        },
    }
}

pub fn drawing(ops: Vec<Op>) -> Drawing {
    Drawing {
        width: 320 * U,
        height: 248 * U,
        background: PAPER,
        ops,
    }
}

/// Every kind of entry.
pub fn everything() -> Drawing {
    drawing(vec![
        a_box(),
        a_route(),
        an_arrowhead(),
        a_line_of_text(),
        a_symbol(),
    ])
}

pub fn options(prefix: &str) -> SvgOptions<'_> {
    SvgOptions {
        title: "Readings",
        desc: "A box sends to a store.",
        id_prefix: prefix,
        paper: true,
        selectable_text: false,
    }
}

pub fn write(d: &Drawing) -> String {
    String::from_utf8(svg(d, &Blocks, &options("t1")).unwrap()).unwrap()
}

/// An element of the document.
#[derive(Debug)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Element>,
    pub text: String,
}

impl Element {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// This element and all below it.
    pub fn all(&self) -> Vec<&Element> {
        let mut found = vec![self];
        for child in &self.children {
            found.extend(child.all());
        }
        found
    }
}

/// Reads the part of XML the writer may produce, strictly: one root, matched tags, quoted
/// attributes without repeats, only the predefined and numeric references.
pub fn parse(document: &str) -> Result<Element, String> {
    let mut chars = document;
    let root = element(&mut chars)?;
    if chars.trim().is_empty() {
        Ok(root)
    } else {
        Err(format!("text after the root: {chars}"))
    }
}

fn name(input: &mut &str) -> Result<String, String> {
    let end = input
        .find(|c: char| !(c.is_ascii_alphanumeric() || "-_:".contains(c)))
        .unwrap_or(input.len());
    if end == 0 || !input.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return Err(format!("expected a name at {input:.30}"));
    }
    let (found, rest) = input.split_at(end);
    *input = rest;
    Ok(found.to_owned())
}

fn eat(input: &mut &str, token: &str) -> bool {
    match input.strip_prefix(token) {
        Some(rest) => {
            *input = rest;
            true
        }
        None => false,
    }
}

fn unescape(raw: &str) -> Result<String, String> {
    if raw.contains('<') {
        return Err(format!("`<` in text: {raw}"));
    }
    if raw.chars().any(|c| c < ' ' && !"\t\n\r".contains(c)) {
        return Err("a control character".to_owned());
    }
    let mut parts = raw.split('&');
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let (reference, rest) = part.split_once(';').ok_or("a bare `&`")?;
        out.push(match reference {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "#39" => '\'',
            "#13" => '\r',
            other => return Err(format!("unknown reference &{other};")),
        });
        out.push_str(rest);
    }
    Ok(out)
}

fn element(input: &mut &str) -> Result<Element, String> {
    if !eat(input, "<") {
        return Err(format!("expected `<` at {input:.30}"));
    }
    let mut found = Element {
        name: name(input)?,
        attributes: Vec::new(),
        children: Vec::new(),
        text: String::new(),
    };
    loop {
        if eat(input, "/>") {
            return Ok(found);
        }
        if eat(input, ">") {
            break;
        }
        if !eat(input, " ") {
            return Err(format!("expected a space at {input:.30}"));
        }
        let key = name(input)?;
        if !eat(input, "=\"") {
            return Err(format!("unquoted attribute {key}"));
        }
        let (value, rest) = input.split_once('"').ok_or("unclosed attribute")?;
        *input = rest;
        if found.get(&key).is_some() {
            return Err(format!("repeated attribute {key}"));
        }
        found.attributes.push((key, unescape(value)?));
    }
    loop {
        let next = input.find('<').ok_or("unclosed element")?;
        let (text, rest) = input.split_at(next);
        found.text.push_str(&unescape(text)?);
        *input = rest;
        if eat(input, "</") {
            if name(input)? != found.name || !eat(input, ">") {
                return Err(format!("mismatched end of {}", found.name));
            }
            return Ok(found);
        }
        found.children.push(element(input)?);
    }
}
