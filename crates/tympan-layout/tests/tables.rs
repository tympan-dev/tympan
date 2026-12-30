//! Tables: every word in its cell, every height on a whole unit, and what a table does to the
//! boxes beside it ([tables RFC, "What is measured"]).
//!
//! [tables RFC, "What is measured"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-tables-and-classes.md#what-is-measured

mod grid_support;

use grid_support::*;
use tympan_kernel::Rect;
use tympan_kernel::geom::contains;
use tympan_layout::layout;
use tympan_model::diag::Code;
use tympan_model::drawing::OpKind;
use tympan_model::figure::BoxDecl;
use tympan_model::id::{ItemRef, RowPart};
use tympan_model::kit::{Kit, TableStyle};
use tympan_model::outline::BoxShape;
use tympan_model::placed::Placed;
use tympan_model::table::{Row, Table, TableLine};

fn row(name: &str, kind: &str, primary: bool, unique: bool) -> TableLine {
    TableLine::Row(Row {
        name: at(name.to_owned(), "table"),
        kind: at(kind.to_owned(), "table"),
        primary,
        unique,
        refers: None,
    })
}

fn rest(said: &str) -> TableLine {
    TableLine::Rest(at(said.to_owned(), "table"))
}

fn tabled(id: &str, lines: Vec<TableLine>) -> BoxDecl {
    let mut decl = leaf(id, id);
    decl.inside.table = Some(Table { lines });
    decl
}

fn kit() -> Kit {
    Kit::new(kit_parts()).expect("a kit")
}

fn placed(rows: &[&str], boxes: Vec<BoxDecl>) -> Placed {
    let figure = figure(parts(rows, boxes));
    layout(&figure, &kit(), &Fake).unwrap_or_else(|found| panic!("{found:?}"))
}

/// The rectangle and the room of an item.
fn of(placed: &Placed, what: &ItemRef) -> (Rect, Rect) {
    let n = placed.items().iter().position(|i| i == what);
    let item = &placed.scene().items[n.unwrap_or_else(|| panic!("no {what}"))];
    (item.rect, item.slot)
}

fn outer(placed: &Placed, id: &str) -> Rect {
    of(placed, &ItemRef::Box(name(id))).0
}

fn word(placed: &Placed, id: &str, row: &str, part: RowPart) -> (Rect, Rect) {
    of(placed, &ItemRef::Row(name(id), row.to_owned(), part))
}

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }

    /// A word whose ink may reach left of its start (`j`) and right of its end (`f`).
    fn word(&mut self, longest: u64) -> String {
        let letters = ['j', 'f', 'a', 'm'];
        (0..=self.below(longest))
            .map(|_| letters[usize::try_from(self.below(4)).expect("small")])
            .collect()
    }
}

fn a_table(rng: &mut Rng, id: &str) -> BoxDecl {
    let mut lines: Vec<TableLine> = (0..=rng.below(7))
        .map(|n| {
            let name = format!("{}{n}{}", rng.word(12), rng.word(2));
            row(&name, &rng.word(16), rng.below(3) == 0, rng.below(4) == 0)
        })
        .collect();
    if rng.below(3) == 0 {
        lines.push(rest(&format!("... {}", rng.word(40))));
    }
    let mut decl = tabled(id, lines);
    decl.label = at(rng.word(30), "label");
    if rng.below(4) == 0 {
        let wide = i32::try_from(rng.below(400)).expect("small") * U + 128;
        decl.geometry.min_width = Some(at(wide, "min_width"));
    }
    decl
}

/// Every word of random tables is in its cell, the cells of one column stand under one another,
/// and every baseline, row edge and head edge is on a whole unit, hence on a whole pixel at one
/// and at two pixels to a unit.
#[test]
fn every_word_stands_in_its_cell_on_whole_units() {
    for seed in 0..600 {
        let rng = &mut Rng(seed);
        let boxes = ["a", "b", "c", "d"].map(|id| a_table(rng, id)).to_vec();
        let placed = placed(&["a b", "c d"], boxes.clone());
        assert_eq!(findings(&placed), [], "seed {seed}");
        let whole = |v: i32| assert_eq!(v % U, 0, "seed {seed}");
        for op in &placed.drawing().ops {
            match &op.kind {
                OpKind::Glyphs { origin, .. } => whole(origin.y),
                OpKind::Rect { rect, .. } => [rect.y0, rect.y1].into_iter().for_each(whole),
                _ => {}
            }
        }
        for decl in &boxes {
            let id = decl.name.value.as_str();
            let border = outer(&placed, id);
            let style = kit().boxes.table.clone();
            let mut top = border.y0 + style.head + style.inset;
            let lines = &decl.inside.table.as_ref().expect("a table").lines;
            let mut columns: [Vec<(i32, i32)>; 3] = Default::default();
            for line in lines {
                let parts = [RowPart::Name, RowPart::Kind, RowPart::Keys];
                for (part, column) in parts.into_iter().zip(&mut columns) {
                    let what = ItemRef::Row(name(id), line.name().value.clone(), part);
                    if !placed.items().iter().any(|i| *i == what) {
                        continue;
                    }
                    let (ink, cell) = of(&placed, &what);
                    assert!(contains(cell, ink), "seed {seed}: {what}");
                    assert!(contains(border, cell), "seed {seed}: {what}");
                    assert_eq!((cell.y0, cell.y1), (top, top + style.row), "seed {seed}");
                    if matches!(line, TableLine::Row(_)) {
                        column.push((cell.x0, cell.x1));
                    }
                }
                top += style.row;
            }
            assert_eq!(top + style.inset, border.y1, "seed {seed}: {id}");
            for column in &mut columns {
                column.dedup();
                assert!(column.len() <= 1, "seed {seed}: {column:?}");
            }
            let [names, kinds, keys] = columns;
            let ends: Vec<(i32, i32)> = [names, kinds, keys].concat();
            assert!(
                ends.windows(2).all(|w| w[0].1 < w[1].0),
                "seed {seed}: {ends:?}"
            );
        }
    }
}

/// One long word in any row, the first, a middle or the last, widens its column for all.
#[test]
fn each_row_counts_for_the_width_of_its_columns() {
    let width = |long: Option<(usize, RowPart)>| {
        let lines = (0..4)
            .map(|n| {
                let said = |part| {
                    if long == Some((n, part)) {
                        "a".repeat(20)
                    } else {
                        "aaa".to_owned()
                    }
                };
                let name = format!("{}{n}", said(RowPart::Name));
                row(&name, &said(RowPart::Kind), false, false)
            })
            .collect();
        let r = outer(&placed(&["t"], vec![tabled("t", lines)]), "t");
        r.x1 - r.x0
    };
    let short = width(None);
    for part in [RowPart::Name, RowPart::Kind] {
        let widths: Vec<i32> = (0..4).map(|n| width(Some((n, part)))).collect();
        assert!(widths.iter().all(|w| *w == widths[0] && *w > short));
    }
}

/// Several words may share one box, and the checker sees each: a word moved onto its neighbour
/// is refused.
#[test]
fn the_words_of_a_box_are_checked_one_by_one() {
    let lines = vec![
        row("a", "aaa", true, true),
        row("b", "aaaa", false, false),
        rest("... aa"),
    ];
    let placed = placed(&["t"], vec![tabled("t", lines)]);
    assert_eq!(findings(&placed), []);
    let words = placed.items().iter();
    assert_eq!(
        words.filter(|i| matches!(i, ItemRef::Row(..))).count(),
        3 + 2 + 1
    );
    let mut scene = placed.scene().clone();
    let at = |row: &str| {
        let what = ItemRef::Row(name("t"), row.to_owned(), RowPart::Name);
        placed.items().iter().position(|i| *i == what)
    };
    let (Some(a), Some(b)) = (at("a"), at("b")) else {
        panic!("two rows");
    };
    scene.items[b].rect = scene.items[a].rect;
    scene.items[b].slot = scene.items[a].slot;
    let admitted = tympan_kernel::admit(scene).expect("admitted");
    assert!(!tympan_kernel::check(&admitted).is_empty());
}

/// A table neither takes the height of its row nor gives it.
#[test]
fn a_table_keeps_its_own_height() {
    let long = (0..6)
        .map(|n| row(&format!("a{n}"), "a", false, false))
        .collect();
    let short = vec![row("a", "a", false, false)];
    let boxes = vec![
        tabled("long", long),
        tabled("short", short),
        leaf("plain", "Plain"),
        leaf("tall", "Plain\nof\ntwo lines"),
    ];
    let placed = placed(&["long short plain tall"], boxes);
    assert_eq!(findings(&placed), []);
    let height = |id| {
        let r = outer(&placed, id);
        (r.y1 - r.y0) / U
    };
    assert_eq!(height("long"), 34 + 12 + 6 * 26);
    assert_eq!(height("short"), 34 + 12 + 26);
    // Leaf boxes keep their own natural height too, and neither stretches to a table.
    assert!(height("plain") < height("tall"));
    assert!(height("tall") < height("long"));
}

/// A table wider than its rows keeps its columns at the left and its keys at the right.
#[test]
fn a_stretched_table_has_its_keys_at_the_right() {
    let lines = || vec![row("a", "aaa", true, false)];
    let mut wide = tabled("t", lines());
    wide.geometry.min_width = Some(at(400 * U, "min_width"));
    let placed = placed(&["t"], vec![wide]);
    let r = outer(&placed, "t");
    assert_eq!(r.x1 - r.x0, 400 * U);
    let (_, name) = word(&placed, "t", "a", RowPart::Name);
    let (_, keys) = word(&placed, "t", "a", RowPart::Keys);
    assert_eq!(name.x0 - r.x0, 14 * U);
    assert_eq!(r.x1 - keys.x1, 14 * U);
}

/// A size that is stated and too small is refused with the one that holds the rows.
#[test]
fn a_stated_size_that_is_too_small_is_refused() {
    for tall in [false, true] {
        let mut decl = tabled("t", vec![row("aaaaaaaa", "aaaaaaaa", false, false)]);
        let size = Some(at(40 * U, "size"));
        if tall {
            decl.geometry.height = size;
        } else {
            decl.geometry.width = size;
        }
        let figure = figure(parts(&["t"], vec![decl]));
        let codes: Vec<Code> = match layout(&figure, &kit(), &Fake) {
            Ok(_) => panic!("accepted"),
            Err(found) => found.iter().map(|d| d.code()).collect(),
        };
        assert_eq!(codes, [Code::G010]);
    }
}

/// The lengths a kit states are those a table is drawn with.
#[test]
fn a_table_is_drawn_in_the_sizes_of_its_kit() {
    let mut parts_of = kit_parts();
    parts_of.boxes.table = TableStyle {
        head: 40 * U,
        row: 30 * U,
        inset: 4 * U,
        ..parts_of.boxes.table
    };
    let kit = Kit::new(parts_of).expect("a kit");
    let figure = figure(parts(
        &["t"],
        vec![tabled("t", vec![row("a", "a", false, false)])],
    ));
    let placed = layout(&figure, &kit, &Fake).expect("placed");
    let r = outer(&placed, "t");
    assert_eq!(r.y1 - r.y0, (40 + 8 + 30) * U);
}

/// A table is a rectangle, also in a kit whose plain boxes have another outline.
#[test]
fn a_table_is_a_rectangle_whatever_a_plain_box_is() {
    let size = |shape: BoxShape| {
        let mut parts_of = kit_parts();
        parts_of.boxes.plain.shape = shape;
        let kit = Kit::new(parts_of).expect("a kit");
        let boxes = ["t", "u"].map(|id| tabled(id, vec![row("a", "a", true, false)]));
        let figure = figure(parts(&["t", "u"], boxes.to_vec()));
        let placed = layout(&figure, &kit, &Fake).expect("placed");
        (outer(&placed, "t"), outer(&placed, "u"))
    };
    let plain = size(BoxShape::Rectangle);
    assert_eq!(size(BoxShape::Diamond), plain);
    assert_eq!(size(BoxShape::Oval), plain);
}

/// The head of a table holds the round corners of its border, however round a plain box is.
#[test]
fn a_table_is_no_rounder_than_its_head_holds() {
    let mut parts_of = kit_parts();
    parts_of.boxes.plain.radius = 40 * U;
    let kit = Kit::new(parts_of).expect("a kit");
    let figure = figure(parts(
        &["t"],
        vec![tabled("t", vec![row("a", "a", false, false)])],
    ));
    let placed = layout(&figure, &kit, &Fake).expect("placed");
    let round = |op: &tympan_model::drawing::Op| match op.kind {
        OpKind::Rect { radius, .. } if radius > 0 => Some(radius),
        _ => None,
    };
    let radii: Vec<i32> = placed.drawing().ops.iter().filter_map(round).collect();
    // The frame, the head and the border once more.
    assert_eq!(radii, [34 * U / 8 * 3; 3]);
}
