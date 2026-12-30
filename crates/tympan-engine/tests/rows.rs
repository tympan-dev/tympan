//! Lines that end at rows of tables: where they stand, how they are ordered, levelled and
//! nested, and what is refused ([tables RFC, "Lines from row to row"]).
//!
//! [tables RFC, "Lines from row to row"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-tables-and-classes.md

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde_json::Value;
use tympan_engine::fixes::apply;
use tympan_engine::{Options, Report, Want, run};

const LIBRARY: &str = include_str!("fixtures/rows-library.toml");
const BOTH_WAYS: &str = include_str!("fixtures/rows-both-ways.toml");
const GAP: &str = include_str!("fixtures/rows-gap.toml");
const COLUMN: &str = include_str!("fixtures/rows-column.toml");
const MIXED: &str = include_str!("fixtures/rows-mixed.toml");
const ALL: [&str; 5] = [LIBRARY, BOTH_WAYS, GAP, COLUMN, MIXED];

fn check(source: &str) -> Report {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: true,
    };
    run("f.toml", source.as_bytes(), None, &options).report
}

type Point = (f64, f64);
/// Left, top, right, bottom.
type Frame = [f64; 4];

struct Drawn {
    /// Boxes by id, and the room of every row by `box.row`.
    frames: BTreeMap<String, Frame>,
    routes: BTreeMap<String, Vec<Point>>,
}

fn drawn(source: &str) -> Drawn {
    let report = check(source);
    assert!(report.ok(), "{report:?}\n{source}");
    let json = serde_json::to_value(&report).expect("json");
    let number = |v: &Value| v.as_f64().expect("a number");
    let frame = |r: &Value| {
        let (x, y) = (number(&r["x"]), number(&r["y"]));
        [x, y, x + number(&r["width"]), y + number(&r["height"])]
    };
    let items = json["geometry"]["items"].as_array().expect("items");
    let frames = items.iter().map(|item| {
        let of = if item["slot"].is_null() {
            "rect"
        } else {
            "slot"
        };
        (
            item["id"].as_str().expect("an id").to_owned(),
            frame(&item[of]),
        )
    });
    let routes = json["geometry"]["routes"].as_array().expect("routes");
    let routes = routes.iter().map(|route| {
        let points = route["points"].as_array().expect("points");
        let points = points.iter().map(|p| (number(&p[0]), number(&p[1])));
        (
            route["id"].as_str().expect("an id").to_owned(),
            points.collect(),
        )
    });
    Drawn {
        frames: frames.collect(),
        routes: routes.collect(),
    }
}

/// The references of a figure: the row that refers and the row referred to, as `box.row`.
fn references(source: &str) -> Vec<(String, String)> {
    let mut table = "";
    let mut all = Vec::new();
    for line in source.lines() {
        if let Some(id) = line.strip_prefix("[box.").and_then(|l| l.strip_suffix(']')) {
            table = id;
        }
        if let (Some((name, _)), Some((_, to))) = (line.split_once(": "), line.split_once(" -> ")) {
            all.push((format!("{table}.{name}"), to.to_owned()));
        }
    }
    all
}

/// That `end` is on the left or the right side of the box of `row`, at the middle of the row.
fn stands_at(drawn: &Drawn, end: Point, row: &str) {
    let (table, _) = row.split_once('.').expect("a row");
    let (frame, room) = (drawn.frames[table], drawn.frames[row]);
    assert!(end.0 == frame[0] || end.0 == frame[2], "{row}: {end:?}");
    assert_eq!(end.1, f64::midpoint(room[1], room[3]), "{row}");
}

/// Numbers for figures, the same in every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963);
        usize::try_from(self.0 >> 33).unwrap_or(0) % n
    }
}

/// Two tables side by side with `lines` references between them, both ways, no two of them at
/// one row.
fn two_tables(dice: &mut Dice, lines: usize) -> String {
    let rows = lines + 1 + dice.below(3);
    let mut ends: Vec<[usize; 2]> = Vec::new();
    while ends.len() < lines {
        let end = [dice.below(rows), dice.below(rows)];
        if ends.iter().all(|e| e[0] != end[0] && e[1] != end[1]) {
            ends.push(end);
        }
    }
    // The first two go one each way, so that each figure has both.
    let left: Vec<bool> = (0..lines)
        .map(|n| if n < 2 { n == 0 } else { dice.below(2) == 0 })
        .collect();
    let mut out = "[figure]\nareas = \"left right\"\n".to_owned();
    for (side, name, other) in [(0, "left", "right"), (1, "right", "left")] {
        let _ = write!(out, "\n[box.{name}]\ntable = '''\n");
        for row in 0..rows {
            let line = (0..lines).find(|&n| ends[n][side] == row && left[n] == (side == 0));
            let _ = match line {
                Some(n) => writeln!(out, "r{row}: integer -> {other}.r{}", ends[n][1 - side]),
                None => writeln!(out, "r{row}: integer"),
            };
        }
        out.push_str("'''\n");
    }
    out
}

/// An end that names a row is on the left or right side of its box, at the middle of the row.
#[test]
fn an_end_at_a_row_is_at_the_middle_of_its_row() {
    let mut dice = Dice(7);
    let more = (0..40).map(|n| two_tables(&mut dice, 3 + n % 5));
    for source in ALL.map(str::to_owned).into_iter().chain(more) {
        let drawn = drawn(&source);
        let mut lines = 0;
        for (from, to) in references(&source) {
            let route = &drawn.routes[&format!("{from}.line")];
            stands_at(&drawn, route[0], &from);
            stands_at(&drawn, route[route.len() - 1], &to);
            lines += 1;
        }
        assert!(lines > 0, "{source}");
    }
    // And one that an `[[edge]]` names.
    let drawn = drawn(MIXED);
    stands_at(&drawn, drawn.routes["app>loan.due"][1], "loan.due");
    stands_at(&drawn, drawn.routes["loan.back>audit"][0], "loan.back");
}

/// On whole pixels too: a line without a head starts on the pixel nearest the middle of its row.
#[test]
fn an_end_at_a_row_is_at_its_row_in_a_snapped_file() {
    let source = r#"[figure]
areas = "shelf book"
[box.shelf]
table = """
id: integer
top: integer
low: integer
"""
[box.book]
label = "Book"
[[edge]]
from = "shelf.low"
to = "book"
color = "pink"
"#;
    let drawn = drawn(source);
    let row = drawn.frames["shelf.low"];
    let middle = f64::midpoint(row[1], row[3]);
    let report = serde_json::to_value(check(source)).expect("json");
    let canvas = report["canvas"]["width"].as_f64().expect("a width");
    for width in [401_u32, 500, 677, 830, 1013, 1660] {
        let options = Options {
            theme: "",
            want: Want::SnappedSvg {
                width,
                upscale: true,
            },
            geometry: false,
        };
        let outcome = run("f.toml", source.as_bytes(), None, &options);
        let file = outcome.artifact.expect("a file");
        let file = String::from_utf8(file).expect("text");
        let line = file
            .lines()
            .rfind(|l| l.contains("stroke="))
            .expect("a line");
        let start = line.split_once("d=\"M").expect("a path").1;
        let y = start.split([' ', 'L']).nth(1).expect("a height");
        let y: f64 = y.parse().expect("a number");
        let scaled = middle * f64::from(width) / canvas;
        assert!((y - scaled).abs() <= 1.0, "{width}: {y} for {scaled}");
    }
}

/// How often lines cross in the gap of two tables, `None` where two lie on one another. Each
/// is its height at the left, its height at the right and where it turns.
fn crossings(lines: &[(f64, f64, f64)]) -> Option<usize> {
    let within = |y: f64, a: f64, b: f64| a.min(b) < y && y < a.max(b);
    let mut count = 0;
    for (i, a) in lines.iter().enumerate() {
        for b in lines.get(i + 1..)? {
            for (one, other) in [(a, b), (b, a)] {
                // The level legs of `one` over the upright of `other`.
                let y = if other.2 < one.2 { one.0 } else { one.1 };
                count += usize::from(within(y, other.0, other.1));
            }
            // A leg at one height with a leg of the other, one from each side.
            let (first, last) = if a.2 < b.2 { (a, b) } else { (b, a) };
            if first.1 == last.0 {
                return None;
            }
        }
    }
    Some(count)
}

/// The fewest crossings over every order of the lanes.
fn fewest(lines: &mut Vec<(f64, f64, f64)>, from: usize) -> Option<usize> {
    if from == lines.len() {
        return crossings(lines);
    }
    let mut best = None;
    for other in from..lines.len() {
        let swap = |lines: &mut Vec<(f64, f64, f64)>| {
            let (a, b) = (lines[from].2, lines[other].2);
            lines[from].2 = b;
            lines[other].2 = a;
            lines.swap(from, other);
        };
        swap(lines);
        best = match (best, fewest(lines, from + 1)) {
            (Some(a), Some(b)) => Some(usize::min(a, b)),
            (a, b) => a.or(b),
        };
        swap(lines);
    }
    best
}

/// Five to seven lines at rows in one gap, both ways: the lanes stand in an order that crosses
/// no more than the best of all orders does.
#[test]
fn lines_at_rows_cross_no_more_than_in_the_best_order() {
    let mut dice = Dice(88);
    let (mut all, mut least, mut round) = (0, 0, 0);
    for n in 0..60 {
        let source = two_tables(&mut dice, 5 + n % 3);
        let drawn = drawn(&source);
        let gap = (drawn.frames["left"][2], drawn.frames["right"][0]);
        let mut lines = Vec::new();
        for route in drawn.routes.values() {
            let mut route = route.clone();
            if route[0].0 > route[route.len() - 1].0 {
                route.reverse();
            }
            let inside = route.iter().all(|p| gap.0 <= p.0 && p.0 <= gap.1);
            match route[..] {
                [a, b] if inside => lines.push((a.1, b.1, gap.0)),
                [a, b, _, c] if inside => lines.push((a.1, c.1, b.0)),
                _ => round += 1,
            }
        }
        // A straight line has no lane.
        let (straight, mut turning): (Vec<_>, Vec<_>) = lines.into_iter().partition(|l| l.0 == l.1);
        let over = |lines: &[(f64, f64, f64)]| {
            let level = |s: &(f64, f64, f64)| {
                lines
                    .iter()
                    .filter(|l| l.0.min(l.1) < s.0 && s.0 < l.0.max(l.1))
                    .count()
            };
            straight.iter().map(level).sum::<usize>()
        };
        let seen = crossings(&turning).expect("no two on one another") + over(&turning);
        // Lines that do not meet may stand on one track; in the search each has its own.
        for (track, line) in (0_u8..).zip(&mut turning) {
            line.2 = f64::from(track);
        }
        let best = fewest(&mut turning, 0).expect("an order") + over(&turning);
        assert_eq!(seen, best, "{source}");
        all += seen;
        least += best;
    }
    println!("{all} crossings drawn, {least} the fewest, {round} lines round the gap");
}

fn codes(report: &Report) -> Vec<String> {
    report
        .findings()
        .diagnostics
        .iter()
        .map(|d| d.code().to_string())
        .collect()
}

/// Rows that refer to one another stand level, where the cell of the box allows it.
#[test]
fn tables_joined_row_to_row_stand_level() {
    let drawn = drawn(LIBRARY);
    for (id, corners) in [
        ("loan.member_id.line", 2),
        ("tool_tag.tag_id.line", 2),
        ("tool.branch_id.line", 2),
        ("loan.tool_id.line", 4),
    ] {
        assert_eq!(drawn.routes[id].len(), corners, "{id}");
    }
}

/// Lines between tables above one another run beside them, the shorter inside, and what refers
/// to one row comes in on one line.
#[test]
fn lines_in_one_column_nest() {
    let drawn = drawn(COLUMN);
    let turn = |id: &str| {
        let route = &drawn.routes[id];
        assert_eq!(route.len(), 4, "{id}");
        assert_eq!(route[1].0, route[2].0, "{id}");
        route[1].0
    };
    assert_eq!(turn("case.room_id.line"), turn("item.room_id.line"));
    assert!(turn("case.key_item.line") < turn("item.case_id.line"));
    let room = drawn.frames["room"];
    assert!(turn("room.leads_to.line") > room[2]);
}

/// Lines at two rows of one box never share a port, even in one trunk; two at one row may, as a
/// trunk or a fork.
#[test]
fn only_lines_at_one_row_share_its_port() {
    let figure = |a: &str, b: &str, trunk: &str| {
        format!(
            "[figure]\nareas = \"\"\"\nshelf book\n.     reader\n\"\"\"\n[box.shelf]\ntable = \
             '''\none: a\ntwo: b\n'''\n[box.book]\nlabel = \"Book\"\n[box.reader]\nlabel = \
             \"Reader\"\n[[edge]]\nfrom = \"shelf.{a}\"\nto = \"book\"\n{trunk}[[edge]]\nfrom = \
             \"shelf.{b}\"\nto = \"reader\"\n{trunk}"
        )
    };
    let start = |source: &str| {
        let drawn = drawn(source);
        let of = |end: &str| {
            let found = drawn.routes.iter().find(|(id, _)| id.ends_with(end));
            found.expect("an edge").1[0]
        };
        (of(">book"), of(">reader"))
    };
    for trunk in ["", "trunk = \"t\"\n"] {
        let (one, two) = start(&figure("one", "two", trunk));
        assert_ne!(one.1, two.1);
    }
    let (one, two) = start(&figure("one", "one", "trunk = \"t\"\n"));
    assert_eq!(one, two);
    // Two alike are a fork without being told. One of another style is a line of its own, and
    // has to leave by the other side.
    let (one, two) = start(&figure("one", "one", ""));
    assert_eq!(one, two);
    let apart = format!("{}style = \"dashed\"\n", figure("one", "one", ""));
    let (one, two) = start(&apart);
    assert_eq!(one.1, two.1);
    assert_ne!(one.0, two.0);
}

/// A row that is not there is S028, whichever way it was named, and its fix was tried.
#[test]
fn an_unknown_row_is_refused_with_the_nearest() {
    for (right, wrong) in [
        ("-> member.id", "-> member.idd"),
        ("-> tool.id", "-> tool.ids"),
    ] {
        let source = LIBRARY.replacen(right, wrong, 1);
        let report = check(&source);
        assert_eq!(codes(&report), ["S028"], "{wrong}");
        let [fix] = report.findings().diagnostics[0].fixes.as_slice() else {
            panic!("{report:?}");
        };
        assert!(check(&apply(&source, fix.edits()).expect("applied")).ok());
    }
    let source = MIXED.replacen("loan.due", "loan.dew", 1);
    assert_eq!(codes(&check(&source)), ["S028"]);
    // A plain box has no rows.
    let source = MIXED.replacen("to = \"audit\"", "to = \"audit.id\"", 1);
    let report = check(&source);
    assert_eq!(codes(&report), ["S028"]);
    let fixes = &report.findings().diagnostics[0].fixes;
    assert_eq!(fixes.len(), 1);
    assert!(check(&apply(&source, fixes[0].edits()).expect("applied")).ok());
}

/// A table that moves to stand level stays in its cell: the gap to the box below is no less
/// than between boxes that did not move.
#[test]
fn a_levelled_table_stays_in_its_cell() {
    let gap = |drawn: &Drawn, a: &str, b: &str| drawn.frames[b][1] - drawn.frames[a][3];
    let still = drawn(COLUMN);
    let least = gap(&still, "room", "case");
    let library = drawn(LIBRARY);
    for (a, b) in [("loan", "tool_tag"), ("member", "tool"), ("tool", "tag")] {
        assert!(gap(&library, a, b) >= least, "{a} {b}");
    }
    let mut dice = Dice(3);
    for n in 0..20 {
        // The same two tables, over and under a plain box each.
        let source = two_tables(&mut dice, 3 + n % 5).replacen(
            "\"left right\"\n",
            "\"\"\"\na b\nleft right\nc d\n\"\"\"\n[box.a]\nlabel = \"A\"\n[box.b]\nlabel = \
             \"B\"\n[box.c]\nlabel = \"C\"\n[box.d]\nlabel = \"D\"\n",
            1,
        );
        let drawn = drawn(&source);
        for (a, b) in [("a", "left"), ("b", "right"), ("left", "c"), ("right", "d")] {
            assert!(gap(&drawn, a, b) >= least, "{a} {b}\n{source}");
        }
    }
}

/// A row of the grid whose height is stated does not grow, so rows of its tables that would
/// stand level only past the cell stay as they are.
#[test]
fn a_table_does_not_leave_a_cell_of_a_stated_height() {
    let figure = |height: &str| {
        format!(
            "[figure]\nareas = \"\"\"\na b\nc d\n\"\"\"\n{height}[box.a]\ntable = \"\"\"\none: x\ntwo: x -> b.one\nthree: x\n\"\"\"\n[box.b]\ntable = \"\"\"\none: x\ntwo: x\nthree: x\n\"\"\"\n\
             [box.c]\nlabel = \"C\"\n[box.d]\nlabel = \"D\"\n"
        )
    };
    let corners = |drawn: &Drawn| drawn.routes["a.two.line"].len();
    let free = drawn(&figure(""));
    assert_eq!(corners(&free), 2);
    let height = free.frames["a"][3] - free.frames["a"][1];
    let held = drawn(&figure(&format!("rows = [{}, \"fit\"]\n", height + 10.0)));
    assert_eq!(corners(&held), 4);
    let top = held.frames["a"][1].min(held.frames["b"][1]);
    let bottom = held.frames["a"][3].max(held.frames["b"][3]);
    assert!(bottom - top <= height + 10.0);
}

/// A table is the source of a fork like any box. Lines from one row of it are a fork too, and
/// lines from two rows are not.
#[test]
fn a_table_and_a_row_of_it_may_be_the_source_of_a_fork() {
    let figure = |areas: &str, ends: [&str; 2]| {
        let mut out = format!(
            "[figure]\nareas = \"\"\"\n{areas}\n\"\"\"\n[box.shelf]\ntable = \"\"\"\none: x\ntwo: x\n\"\"\"\n"
        );
        for id in ["book", "reader"] {
            let _ = write!(out, "[box.{id}]\nlabel = \"{id}\"\n");
        }
        for (from, to) in ends.iter().zip(["book", "reader"]) {
            let _ = write!(out, "[[edge]]\nfrom = \"{from}\"\nto = \"{to}\"\n");
        }
        out
    };
    let below = ".    shelf .\nbook .     reader";
    let beside = ".     book\nshelf .\n.     reader";
    let routes = |source: &str| {
        let mut drawn = drawn(source);
        [">book", ">reader"].map(|end| {
            let id = drawn.routes.keys().find(|id| id.ends_with(end)).cloned();
            drawn.routes.remove(&id.expect("an edge")).expect("a route")
        })
    };
    // From the box, below and beside: one port, and one turn.
    for areas in [below, beside] {
        let [a, b] = routes(&figure(areas, ["shelf", "shelf"]));
        assert_eq!((a.len(), b.len()), (4, 4), "{areas}");
        assert_eq!(a[..2], b[..2], "{areas}");
    }
    // From one row, beside, at the middle of the row.
    let source = figure(beside, ["shelf.two", "shelf.two"]);
    let [a, b] = routes(&source);
    assert_eq!(a[..2], b[..2]);
    stands_at(&drawn(&source), a[0], "shelf.two");
    // From two rows: two lines.
    let source = figure(beside, ["shelf.one", "shelf.two"]);
    let [a, b] = routes(&source);
    assert_ne!(a[0], b[0]);
    // And so below, where a row takes no line.
    let [a, b] = routes(&figure(below, ["shelf.one", "shelf.two"]));
    assert_ne!(a[0], b[0]);
}
