//! A measurer with fixed metrics, a hand-built kit and short ways to write figures.

use std::collections::BTreeMap;

use tympan_kernel::{Finding, Rect, admit, check};
use tympan_model::figure::{Areas, BoxDecl, Figure, FigureParts, Grid};
use tympan_model::geom::{Insets, PathCommand, Point};
use tympan_model::id::Name;
use tympan_model::kit::{
    BoxStyle, BoxStyles, ColorRole, EdgeStyle, EdgeStyles, FontData, FontId, KitIdentity, KitParts,
    Palette, Ports, Rgb8, RoleStyles, Shape, Spacing, Symbol, TableStyle, TextRoles, TextStyle,
    Tone, Typography,
};
use tympan_model::placed::Placed;
use tympan_model::span::{LineIndex, Located, Span};
use tympan_model::text::{FontInstance, Glyph, Line, Measure, MissingChar, Run, Takes, TextError};

pub const U: i32 = 1024;

/// Every character is half an em wide, plus the tracking; the ascent is three quarters of an
/// em and the descent a quarter. A few characters have ink outside that box, as real ones do:
/// `j` to the left, `f` to the right, `Â` above and `q` below. `☃` has no glyph.
pub struct Fake;

impl Measure for Fake {
    fn shape(&self, line: &str, style: &TextStyle) -> Result<Line, TextError> {
        if let Some(cluster) = line.find('☃') {
            return Err(TextError::MissingGlyph {
                missing: vec![MissingChar::new(cluster, '☃')],
            });
        }
        let size = style.size;
        let step = size / 2 + style.tracking;
        let count = i32::try_from(line.chars().count())
            .ok()
            .ok_or(TextError::TooLarge)?;
        let advance = step.checked_mul(count).ok_or(TextError::TooLarge)?;
        let (ascent, descent) = (size * 3 / 4, size / 4);
        let blank = line.chars().all(char::is_whitespace);
        let mut ink = Rect {
            x0: 0,
            y0: -(size * 7 / 10),
            x1: advance - style.tracking,
            y1: descent / 2,
        };
        if line.starts_with('j') {
            ink.x0 = -3 * U;
        }
        if line.ends_with('f') {
            ink.x1 += 5 * U;
        }
        if line.contains('Â') {
            ink.y0 = -(size + 4 * U);
        }
        if line.contains('q') {
            ink.y1 = size;
        }
        if blank {
            ink = Rect {
                x0: 0,
                y0: 0,
                x1: 0,
                y1: 0,
            };
        }
        let glyphs = line
            .char_indices()
            .zip(0..)
            .filter(|((_, c), _)| !c.is_whitespace())
            .map(|((cluster, _), n)| Glyph {
                id: 1,
                x: n * 500,
                y: 0,
                cluster,
                takes: Takes {
                    x: false,
                    cap: true,
                },
            })
            .collect();
        Ok(Run {
            text: line.to_owned(),
            instance: FontInstance {
                font: style.font,
                weight: style.weight,
                optical_size: size,
            },
            upem: 1000,
            size,
            glyphs,
            advance,
            ascent,
            descent,
            ink,
            unfitted: ink,
            heights: None,
        }
        .into())
    }
}

pub fn style(size: i32, line_height: i32) -> TextStyle {
    TextStyle {
        font: FontId(0),
        size: size * U,
        weight: 400,
        optical_size: None,
        tracking: 0,
        features: Vec::new(),
        line_height: line_height * U,
        uppercase: false,
        wrap_width: None,
        fallbacks: Vec::new(),
        mono: None,
        italic: None,
    }
}

pub fn all_round(v: i32) -> Insets {
    Insets {
        top: v,
        right: v,
        bottom: v,
        left: v,
    }
}

pub fn name(text: &str) -> Name {
    Name::new(text).expect("a name")
}

fn color(n: u8) -> ColorRole {
    let rgb = |r| Rgb8 { r, g: n, b: n };
    ColorRole {
        fill: rgb(1),
        line: rgb(2),
        border: rgb(2),
        text: rgb(3),
        solid: rgb(4),
    }
}

pub fn kit_parts() -> KitParts {
    let plain = BoxStyle {
        dash: None,
        shape: Default::default(),
        radius: 8 * U,
        stroke: U,
        padding: Insets {
            top: 14 * U,
            right: 18 * U,
            bottom: 14 * U,
            left: 18 * U,
        },
        color: None,
        heading_gap: 0,
        widths: Vec::new(),
    };
    let container = BoxStyle {
        dash: None,
        shape: Default::default(),
        padding: all_round(20 * U),
        heading_gap: 10 * U,
        ..plain.clone()
    };
    let corner = |x, y| Point { x, y };
    let store = Symbol {
        bounds: Rect {
            x0: -16 * U,
            y0: -16 * U,
            x1: 16 * U,
            y1: 16 * U,
        },
        ports: Ports {
            n: corner(0, -16 * U),
            e: corner(16 * U, 0),
            s: corner(0, 16 * U),
            w: corner(-16 * U, 0),
        },
        shapes: vec![Shape {
            path: vec![PathCommand::MoveTo(corner(0, 0))],
            fill: None,
            stroke: Some(tympan_model::kit::Stroke {
                color: Tone::Line,
                width: U,
            }),
            round_caps: false,
            round_joins: false,
        }],
    };
    let white = Rgb8 {
        r: 255,
        g: 255,
        b: 255,
    };
    let dark = Rgb8 { r: 0, g: 0, b: 0 };
    let text = TextRoles {
        title: style(24, 32),
        label: style(16, 22),
        note: style(12, 18),
        group: style(14, 20),
        edge: style(12, 16),
    };
    KitParts {
        identity: KitIdentity {
            name: "test".to_owned(),
            theme: "light".to_owned(),
            digest: "sha256:0".to_owned(),
            themes: Vec::new(),
        },
        palette: Palette {
            paper: white,
            ink: dark,
            muted: Rgb8 {
                r: 90,
                g: 90,
                b: 90,
            },
            neutral: color(0),
            panel_depths: [color(0); 3],
            colors: BTreeMap::from([(name("blue"), color(10)), (name("jade"), color(20))]),
            moved: std::collections::BTreeMap::new(),
            color_words: BTreeMap::new(),
        },
        boxes: BoxStyles {
            table: TableStyle::standard(&text, 12 * U),
            plain,
            container,
            named: BTreeMap::new(),
            borders: BTreeMap::new(),
            roles: RoleStyles::default(),
        },
        typography: Typography {
            min_px: 8 * 1024,
            fonts: vec![FontData {
                id: FontId(0),
                bytes: Vec::new(),
            }],
            text,
            text_styles: BTreeMap::new(),
            math: None,
        },
        edges: EdgeStyles {
            default: EdgeStyle {
                stroke: U,
                corner: 8 * U,
                head: None,
                label_gap: 4 * U,
                label_margin: 8 * U,
                dash: None,
            },
            named: BTreeMap::new(),
        },
        symbols: BTreeMap::from([(name("store"), store)]),
        sequence: Default::default(),
        timeline: Default::default(),
        spacing: Spacing {
            column_gap: 40 * U,
            row_gap: 32 * U,
            clearance: 12 * U,
            lane_pitch: 12 * U,
            margin: all_round(24 * U),
            title_gap: 20 * U,
        },
    }
}

pub fn at<T>(value: T, path: &str) -> Located<T> {
    Located::new(value, Span::new(0, 0), path)
}

/// Rows of names separated by spaces; `.` is empty.
pub fn grid(rows: &[&str]) -> Grid {
    let cells = rows
        .iter()
        .map(|row| {
            row.split_whitespace()
                .map(|cell| (cell != ".").then(|| name(cell)))
                .collect()
        })
        .collect();
    Grid::new(at(Areas::new(cells).expect("areas"), "areas"))
}

pub fn leaf(id: &str, label: &str) -> BoxDecl {
    BoxDecl::new(at(name(id), id), at(label.to_owned(), "label"))
}

pub fn parts(rows: &[&str], boxes: Vec<BoxDecl>) -> FigureParts {
    FigureParts {
        file: "test.toml".to_owned(),
        lines: LineIndex::new(""),
        title: None,
        subtitle: None,
        alt: None,
        kit: None,
        theme: None,
        edge_color: None,
        grid: grid(rows),
        boxes,
        edges: Vec::new(),
        zones: Vec::new(),
        callouts: Vec::new(),
        key: Vec::new(),
        key_card: Default::default(),
        allows: Vec::new(),
        warning_allows: Vec::new(),
        target: None,
        math: false,
        colors: Vec::new(),
        wrap: None,
        flow: None,
        imports: Vec::new(),
        shapes: Default::default(),
        imports_digest: String::new(),
    }
}

pub fn figure(parts: FigureParts) -> Figure {
    Figure::new(parts).expect("a figure")
}

pub fn findings(placed: &Placed) -> Vec<Finding> {
    check(&admit(placed.scene().clone()).expect("admitted"))
}
