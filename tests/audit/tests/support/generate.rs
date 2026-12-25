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
    /// Tables among the boxes. Without it no random number is drawn for them, so that the
    /// figures of a seed stay what they were.
    pub tables: bool,
    /// Words without a box among the boxes, with no random number drawn without it, as tables.
    pub words: bool,
}

fn number(rng: &mut Rng, low: i64, high: i64) -> String {
    let at = low + rng.below((high - low + 1) as usize) as i64;
    if rng.chance(25) {
        format!("{}", at as f64 + 0.125 * rng.below(8) as f64)
    } else {
        at.to_string()
    }
}

/// One word for a row, so without a space; awkward words may hold what a row reads apart.
fn row_word(rng: &mut Rng) -> String {
    let word = words(rng, false);
    let joined = word
        .replace("\\n", "_")
        .replace([' ', '#', '.', '"', ':'], "_");
    joined.chars().take(24).collect()
}

/// The keys of a box that is a table.
fn rows(rng: &mut Rng, out: &mut String, style: Style) {
    if rng.chance(30) {
        let _ = writeln!(
            out,
            "label = \"{}\"",
            words(rng, style.odd).replace("\\n", " ")
        );
    }
    out.push_str("table = '''\n");
    for n in 0..=rng.below(9) {
        let name = row_word(rng);
        let kind = *rng.pick(&[
            "integer",
            "text",
            "date?",
            "timestamp with time zone",
            "numeric(8, 2)",
            "j",
        ]);
        let keys = *rng.pick(&["", "", "", " PK", " unique", " PK unique"]);
        let _ = writeln!(out, "{name}{n}: {kind}{keys}");
    }
    if rng.chance(25) {
        let _ = writeln!(out, "... {} more columns", rng.below(90));
    }
    out.push_str("'''\n");
}

/// Writes a box; whether it is a table or words alone, which hold no other boxes.
fn box_table(rng: &mut Rng, out: &mut String, name: &str, style: Style) -> bool {
    if style.tables && rng.chance(60) {
        let _ = writeln!(out, "\n[box.{name}]");
        rows(rng, out, style);
        if rng.chance(50) {
            let color = rng.pick(&["blue", "jade", "iris", "orange", "slate"]);
            let _ = writeln!(out, "color = \"{color}\"");
        }
        placing(rng, out, style);
        return true;
    }
    let alone = style.words && rng.chance(40);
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
    if alone {
        out.push_str("shape = \"text\"\n");
        if rng.chance(50) {
            let side = rng.pick(&["start", "center", "end"]);
            let _ = writeln!(out, "text = \"note\"\nalign = \"{side}\"");
            return true;
        }
    }
    placing(rng, out, style);
    alone
}

/// Where an author puts a box, and how large.
fn placing(rng: &mut Rng, out: &mut String, style: Style) {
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
        if box_table(rng, &mut out, name, style) || !rng.chance(14) {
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
            if !box_table(rng, &mut out, child, style) && rng.chance(6) {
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
    if style.tables {
        return at_rows(rng, &out);
    }
    out
}

/// The figure with some rows that refer to others, and some edges that end at rows or in heads
/// of every kind.
fn at_rows(rng: &mut Rng, source: &str) -> String {
    let mut all: Vec<(String, String)> = Vec::new();
    let (mut table, mut inside) = (String::new(), false);
    for line in source.lines() {
        if let Some(id) = line.strip_prefix("[box.").and_then(|l| l.strip_suffix(']')) {
            table = id.to_owned();
        }
        if line.ends_with("'''") {
            inside = line.starts_with("table");
        } else if let Some((row, _)) = line.split_once(": ").filter(|_| inside) {
            all.push((table.clone(), row.to_owned()));
        }
    }
    if all.is_empty() {
        return source.to_owned();
    }
    let mut out = String::new();
    let mut inside = false;
    for line in source.lines() {
        out.push_str(line);
        if line.ends_with("'''") {
            inside = line.starts_with("table");
        } else if inside && line.contains(": ") && rng.chance(14) {
            let (to, row) = rng.pick(&all);
            let _ = write!(out, " -> {to}.{row}");
        } else if line.starts_with("from = ") || line.starts_with("to = ") {
            let id = line.split('"').nth(1).unwrap_or_default();
            let rows: Vec<_> = all.iter().filter(|(table, _)| table == id).collect();
            if !rows.is_empty() && rng.chance(40) {
                out.pop();
                let _ = write!(out, ".{}\"", rng.pick(&rows).1);
            }
        }
        out.push('\n');
        if line.starts_with("to = ") {
            for key in ["from_head", "to_head"] {
                if rng.chance(30) {
                    let _ = writeln!(out, "{key} = \"{}\"", rng.pick(&HEADS));
                }
            }
        }
    }
    out
}

/// The heads of [the vocabulary], but the default.
///
/// [the vocabulary]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-vocabulary.md
const HEADS: [&str; 12] = [
    "none",
    "open",
    "hollow-triangle",
    "diamond",
    "hollow-diamond",
    "circle",
    "hollow-circle",
    "cross",
    "cf-one",
    "cf-many",
    "cf-one-required",
    "cf-many-required",
];

/// Writes the figure of a seed and a number: [`numbered`] or [`tabled`].
pub type Figures = fn(u64, u64) -> String;

/// The figure with the number `index` of a run that started at `seed`: a third plain, a third
/// with awkward text, a third with overrides.
#[must_use]
pub fn numbered(seed: u64, index: u64) -> String {
    of(seed, index, false, false)
}

/// As [`numbered`], with tables among the boxes, and lines at their rows.
#[must_use]
pub fn tabled(seed: u64, index: u64) -> String {
    of(seed, index, true, false)
}

/// As [`numbered`], with words without a box among the boxes, and lines at them.
#[must_use]
pub fn worded(seed: u64, index: u64) -> String {
    of(seed, index, false, true)
}

fn of(seed: u64, index: u64, tables: bool, words: bool) -> String {
    let style = Style {
        overrides: index % 3 == 2,
        odd: index % 3 == 1,
        tables,
        words,
    };
    figure(Rng(seed ^ (index << 20)).word(), style)
}
