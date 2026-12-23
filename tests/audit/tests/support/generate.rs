//! Random figures: grids, containers, edges, lanes, self-loops, trunks, long and non-Latin text
//! and, in some, the overrides an author may write. The same seed gives the same figure.

use std::fmt::Write;

use crate::support::Rng;

const WORDS: &[&str] = &[
    "Feed",
    "Jar",
    "Rise",
    "Bake",
    "Sort",
    "Pack",
    "Ship",
    "Store",
    "Queue",
    "Gauge",
    "Basket",
    "Orchard",
    "Lantern",
    "Harbour",
    "Kiosk",
    "Ledger",
    "a",
    "of",
    "Q",
    "gjpqy",
    "ÅÉÎ",
    "Überprüfung",
    "Žluťoučký",
    "fi ffl",
    "1 000 000",
    "—",
    "(draft)",
    "extraordinarily",
    "Internationalisation",
    "W W W",
];

/// Text that is awkward to measure: stacked marks, nothing visible, deep descenders.
const ODD: &[&str] = &[
    "Z\u{302}\u{301}\u{308}\u{30a}",
    "a\u{200b}b",
    "  padded  ",
    "Ǻ\u{301}",
    "|[{(jy)}]|",
    "\u{a0}",
    "f\u{30c}",
    "T.",
    "/\\/\\",
];

fn words(rng: &mut Rng, odd: bool) -> String {
    let long = if rng.chance(8) { 5 } else { 1 };
    let count = (1 + rng.below(3)) * long;
    // A script the kit has no glyphs for: refused, and it must be.
    if rng.chance(1) {
        return rng.pick(&["Ωμέγα", "Склад", "o\u{323}"]).to_string();
    }
    let mut text = String::new();
    for i in 0..count {
        if i > 0 {
            text.push_str(if rng.chance(12) { "\\n" } else { " " });
        }
        let word = if odd && rng.chance(20) {
            rng.pick(ODD)
        } else {
            rng.pick(WORDS)
        };
        text.push_str(&word.replace('\\', "\\\\").replace('"', "\\\""));
    }
    text
}

struct Grid {
    areas: String,
    names: Vec<String>,
    columns: usize,
    rows: usize,
}

/// A grid of up to `columns` by `rows`, some cells empty, some boxes over two cells.
fn grid(rng: &mut Rng, prefix: &str, columns: usize, rows: usize) -> Grid {
    let (columns, rows) = (1 + rng.below(columns), 1 + rng.below(rows));
    let mut cells = vec![vec![".".to_owned(); columns]; rows];
    let mut names = Vec::new();
    for r in 0..rows {
        for c in 0..columns {
            if cells[r][c] != "." || (rng.chance(30) && !(names.is_empty() && r + 1 == rows)) {
                continue;
            }
            let name = format!("{prefix}{}", names.len());
            let wide = if rng.chance(10) && c + 1 < columns && cells[r][c + 1] == "." {
                2
            } else {
                1
            };
            let high = if rng.chance(10) && r + 1 < rows { 2 } else { 1 };
            for row in cells.iter_mut().skip(r).take(high) {
                for cell in row.iter_mut().skip(c).take(wide) {
                    cell.clone_from(&name);
                }
            }
            names.push(name);
        }
    }
    if names.is_empty() {
        cells[0][0] = format!("{prefix}0");
        names.push(format!("{prefix}0"));
    }
    let areas = cells
        .iter()
        .map(|row| row.join(" "))
        .collect::<Vec<_>>()
        .join("\n");
    Grid {
        areas,
        names,
        columns,
        rows,
    }
}

/// How much a figure strays from what layout chooses by itself.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// Ports, offsets, sizes, gaps, label places.
    pub overrides: bool,
    /// Text that is awkward to measure.
    pub odd: bool,
}

fn number(rng: &mut Rng, low: i64, high: i64) -> String {
    let at = low + rng.below((high - low + 1) as usize) as i64;
    if rng.chance(25) {
        format!("{}", at as f64 + 0.125 * rng.below(8) as f64)
    } else {
        at.to_string()
    }
}

fn box_table(rng: &mut Rng, out: &mut String, name: &str, style: Style) {
    let _ = write!(
        out,
        "\n[box.{name}]\nlabel = \"{}\"\n",
        words(rng, style.odd)
    );
    if rng.chance(20) {
        let _ = writeln!(out, "note = \"{}\"", words(rng, style.odd));
    }
    if rng.chance(15) {
        let symbol = rng.pick(&["store", "queue", "service", "document", "screen"]);
        let _ = writeln!(out, "symbol = \"{symbol}\"");
    }
    if rng.chance(30) {
        let color = rng.pick(&["blue", "jade", "iris", "orange", "slate"]);
        let _ = writeln!(out, "color = \"{color}\"");
    }
    if !style.overrides {
        return;
    }
    for (key, low, high) in [
        ("width", 30, 260),
        ("height", 20, 140),
        ("min_width", 10, 300),
    ] {
        if rng.chance(4) {
            let _ = writeln!(out, "{key} = {}", number(rng, low, high));
        }
    }
    if rng.chance(8) {
        let x = rng.pick(&["start", "center", "end", "stretch"]);
        let y = rng.pick(&["start", "center", "end", "stretch"]);
        let _ = writeln!(out, "align = [\"{x}\", \"{y}\"]");
    }
    if rng.chance(6) {
        let _ = writeln!(
            out,
            "offset = [{}, {}]",
            number(rng, -90, 90),
            number(rng, -60, 60)
        );
    }
}

fn grid_keys(rng: &mut Rng, out: &mut String, grid: &Grid) {
    for (key, gaps) in [("column_gap", grid.columns), ("row_gap", grid.rows)] {
        if gaps > 1 && rng.chance(8) {
            let _ = writeln!(out, "{key} = {}", number(rng, 0, 90));
        }
    }
    if rng.chance(4) {
        let columns = vec!["\"fit\""; grid.columns - 1].join(", ");
        let comma = if grid.columns > 1 { ", " } else { "" };
        let _ = writeln!(out, "columns = [{columns}{comma}{}]", number(rng, 60, 260));
    }
}

/// The source of the figure of `seed`.
#[must_use]
pub fn figure(seed: u64, style: Style) -> String {
    let rng = &mut Rng(seed);
    let top = grid(rng, "b", 4, 3);
    let mut out = String::from("[figure]\n");
    if rng.chance(30) {
        let _ = writeln!(out, "title = \"{}\"", words(rng, style.odd));
    }
    let _ = write!(out, "areas = \"\"\"\n{}\n\"\"\"\n", top.areas);
    if style.overrides {
        grid_keys(rng, &mut out, &top);
    }

    let mut all = top.names.clone();
    for name in &top.names {
        box_table(rng, &mut out, name, style);
        if !rng.chance(14) {
            continue;
        }
        let inner = grid(rng, &format!("{name}-"), 3, 2);
        let _ = write!(out, "areas = \"\"\"\n{}\n\"\"\"\n", inner.areas);
        if rng.chance(30) {
            let heading = rng.pick(&["nw", "n", "ne", "sw", "s", "se"]);
            let _ = writeln!(out, "heading = \"{heading}\"");
        }
        if style.overrides {
            grid_keys(rng, &mut out, &inner);
            if rng.chance(10) {
                let _ = writeln!(out, "padding = {}", number(rng, 0, 30));
            }
        }
        for child in &inner.names {
            box_table(rng, &mut out, child, style);
            if rng.chance(6) {
                let deepest = grid(rng, &format!("{child}-"), 2, 1);
                let _ = write!(out, "areas = \"\"\"\n{}\n\"\"\"\n", deepest.areas);
                for leaf in &deepest.names {
                    box_table(rng, &mut out, leaf, style);
                    all.push(leaf.clone());
                }
            }
        }
        all.extend(inner.names);
    }

    let edges = rng.below(all.len() + 3).min(12);
    let trunks = rng.chance(25);
    for _ in 0..edges {
        let from = rng.pick(&all).clone();
        let mut to = if rng.chance(8) {
            from.clone()
        } else {
            rng.pick(&all).clone()
        };
        // A box and what holds it can seldom be joined: a child's name starts with its
        // container's.
        let nested = |a: &str, b: &str| a.starts_with(&format!("{b}-"));
        if (nested(&from, &to) || nested(&to, &from)) && rng.chance(90) {
            to.clone_from(&from);
        }
        let _ = write!(out, "\n[[edge]]\nfrom = \"{from}\"\nto = \"{to}\"\n");
        let labelled = rng.chance(55);
        if labelled {
            let _ = writeln!(out, "label = \"{}\"", words(rng, style.odd));
        }
        if rng.chance(18) {
            let lane = if from == to || rng.chance(85) {
                (*rng.pick(&["above", "below", "left", "right"])).to_owned()
            } else {
                format!("{}:{}", rng.pick(&["row", "column"]), 1 + rng.below(2))
            };
            let _ = writeln!(out, "lane = \"{lane}\"");
        }
        if trunks && rng.chance(60) {
            let _ = writeln!(out, "trunk = \"{}\"", rng.pick(&["t", "u"]));
        }
        if !style.overrides {
            continue;
        }
        for key in ["from_port", "to_port"] {
            if !rng.chance(10) {
                continue;
            }
            let side = rng.pick(&["n", "e", "s", "w"]);
            let at = match rng.below(3) {
                0 => String::new(),
                1 => format!(":{}/4", rng.below(5)),
                _ => format!(
                    ":{}{}",
                    rng.pick(&["+", "-"]),
                    number(rng, 0, 60).replace('-', "")
                ),
            };
            let _ = writeln!(out, "{key} = \"{side}{at}\"");
        }
        // Waypoints are mostly refused, being blind guesses; those that pass are looked at.
        if rng.chance(3) {
            let (x, y) = (number(rng, 0, 500), number(rng, 0, 300));
            let _ = writeln!(out, "via = [[{x}, {y}], [{}, {y}]]", number(rng, 0, 500));
        }
        if labelled && rng.chance(10) {
            let _ = writeln!(out, "label_at = {}", 1 + rng.below(3));
        }
        if labelled && rng.chance(8) {
            let _ = writeln!(
                out,
                "label_offset = [{}, {}]",
                number(rng, -60, 60),
                number(rng, -40, 40)
            );
        }
    }
    out
}

/// The figure with the number `index` of a run that started at `seed`: a third plain, a third
/// with awkward text, a third with overrides.
#[must_use]
pub fn numbered(seed: u64, index: u64) -> String {
    let style = Style {
        overrides: index % 3 == 2,
        odd: index % 3 == 1,
    };
    figure(Rng(seed ^ (index << 20)).word(), style)
}
