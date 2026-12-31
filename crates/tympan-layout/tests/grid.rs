//! Boxes and containers on the grid: exact rectangles and text positions.

mod grid_support;

use grid_support::*;
use tympan_kernel::{Rect, Rule};
use tympan_layout::{Demand, arrange, layout};
use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::drawing::OpKind;
use tympan_model::figure::{BoxDecl, Container};
use tympan_model::figure::{FigureParts, Heading, TrackSpec};
use tympan_model::geom::{Insets, Point};
use tympan_model::id::{FigurePart, ItemRef};
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;

fn kit() -> Kit {
    Kit::new(kit_parts()).expect("a kit")
}

fn container(id: &str, label: &str, rows: &[&str]) -> BoxDecl {
    let mut decl = leaf(id, label);
    decl.inside.container = Some(Container {
        grid: grid(rows),
        heading: None,
    });
    decl
}

fn place(parts: FigureParts) -> Placed {
    tympan_layout::layout(&figure(parts), &kit(), &Fake).expect("placed")
}

/// A rectangle given in whole units.
fn units(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
    Rect {
        x0: x0 * U,
        y0: y0 * U,
        x1: x1 * U,
        y1: y1 * U,
    }
}

fn item(placed: &Placed, what: &ItemRef) -> usize {
    placed
        .items()
        .iter()
        .position(|r| r == what)
        .unwrap_or_else(|| panic!("no item {what}"))
}

fn boxed(placed: &Placed, id: &str) -> Rect {
    placed.scene().items[item(placed, &ItemRef::Box(name(id)))].rect
}

/// The baseline starts of an item's lines.
fn origins(placed: &Placed, what: &ItemRef) -> Vec<(i32, i32)> {
    let index = item(placed, what);
    placed
        .drawing()
        .ops
        .iter()
        .filter(|op| op.item == index)
        .filter_map(|op| match &op.kind {
            OpKind::Glyphs { origin, .. } => Some((origin.x, origin.y)),
            _ => None,
        })
        .collect()
}

fn three() -> FigureParts {
    parts(
        &["a b c"],
        vec![leaf("a", "abcd"), leaf("b", "ab"), leaf("c", "abcdee")],
    )
}

fn refused(parts: FigureParts) -> Vec<Diagnostic> {
    layout(&figure(parts), &kit(), &Fake).expect_err("diagnostics")
}

fn codes(diagnostics: &[Diagnostic]) -> Vec<Code> {
    diagnostics.iter().map(Diagnostic::code).collect()
}

fn label(id: &str) -> ItemRef {
    ItemRef::BoxLabel(name(id))
}

fn note(id: &str) -> ItemRef {
    ItemRef::BoxNote(name(id))
}

#[test]
fn a_row_of_three() {
    let placed = place(three());
    assert_eq!(boxed(&placed, "a"), units(24, 24, 94, 76));
    assert_eq!(boxed(&placed, "b"), units(134, 24, 188, 76));
    assert_eq!(boxed(&placed, "c"), units(228, 24, 314, 76));
    assert_eq!(placed.scene().canvas, units(0, 0, 338, 100));
    assert_eq!(placed.scene().clearance, 12 * U);
    assert_eq!(findings(&placed), []);

    let a = &placed.scene().items[item(&placed, &label("a"))];
    // The content rectangle of the box, and the ink inside it.
    assert_eq!(a.slot, units(43, 39, 75, 61));
    assert_eq!((a.rect.x0, a.rect.x1), (43 * U, 75 * U));
    assert_eq!(a.parent, Some(item(&placed, &ItemRef::Box(name("a")))));
    // The capitals, 11.2 high, are centred on the middle of the box at 50: a baseline at 55.6,
    // which goes to the nearest whole unit.
    assert_eq!(origins(&placed, &label("a")), [(43 * U, 56 * U)]);
}

#[test]
fn a_spanning_box_shares_what_it_lacks_among_its_columns() {
    let placed = place(parts(
        &["a b", "c c"],
        vec![
            leaf("a", "abcd"),
            leaf("b", "ab"),
            leaf("c", "abcdefghijklmnopxrstuvwxyzabcd"),
        ],
    ));
    // c needs 278; the columns and their gap give 164; 114 more, 58 and 56.
    // Leaf boxes keep their own width and centre in their columns: col 0 is 24..152 (width 128),
    // col 1 is 192..302 (width 110), so a (width 70) centres at 53..123 and b (width 54) at 220..274.
    assert_eq!(boxed(&placed, "a"), units(53, 24, 123, 76));
    assert_eq!(boxed(&placed, "b"), units(220, 24, 274, 76));
    assert_eq!(boxed(&placed, "c"), units(24, 108, 302, 160));
    assert_eq!(placed.scene().canvas, units(0, 0, 326, 184));
    assert_eq!(findings(&placed), []);
}

fn nested() -> FigureParts {
    parts(
        &["a g"],
        vec![
            leaf("a", "ab"),
            container("g", "grp", &["x y"]),
            leaf("x", "ab"),
            leaf("y", "ab"),
        ],
    )
}

#[test]
fn a_container_is_its_padding_heading_and_grid() {
    let placed = place(nested());
    assert_eq!(boxed(&placed, "a"), units(24, 60, 78, 112));
    assert_eq!(boxed(&placed, "g"), units(118, 24, 308, 148));
    assert_eq!(boxed(&placed, "x"), units(139, 75, 193, 127));
    assert_eq!(boxed(&placed, "y"), units(233, 75, 287, 127));
    assert_eq!(placed.scene().canvas, units(0, 0, 332, 172));
    let g = item(&placed, &ItemRef::Box(name("g")));
    let x = &placed.scene().items[item(&placed, &ItemRef::Box(name("x")))];
    assert_eq!(x.parent, Some(g));
    let heading = &placed.scene().items[item(&placed, &label("g"))];
    // No wider than the text, so that a route may pass beside it.
    assert_eq!(heading.slot, units(139, 45, 160, 65));
    // The line box puts the baseline at 58.5, and it goes to a whole unit: a tie goes down.
    assert_eq!(origins(&placed, &label("g")), [(139 * U, 59 * U)]);
    assert_eq!(findings(&placed), []);
}

#[test]
fn three_levels_nest() {
    let placed = place(parts(
        &["o"],
        vec![
            container("o", "o", &["m"]),
            container("m", "m", &["i"]),
            leaf("i", "ab"),
        ],
    ));
    assert_eq!(boxed(&placed, "o"), units(24, 24, 162, 220));
    assert_eq!(boxed(&placed, "m"), units(45, 75, 141, 199));
    assert_eq!(boxed(&placed, "i"), units(66, 126, 120, 178));
    assert_eq!(placed.scene().canvas, units(0, 0, 186, 244));
    assert_eq!(findings(&placed), []);
}

#[test]
fn headings_take_their_six_places() {
    let cases = [
        (Heading::Nw, 45, 139 * U, (139, 160)),
        // Centred and right: the heading is 21 wide in 148 of content.
        (Heading::N, 45, 202 * U + U / 2, (202, 224)),
        (Heading::Ne, 45, 266 * U, (266, 287)),
        (Heading::Sw, 107, 139 * U, (139, 160)),
        (Heading::S, 107, 202 * U + U / 2, (202, 224)),
        (Heading::Se, 107, 266 * U, (266, 287)),
    ];
    for (heading, band_top, x, (from, to)) in cases {
        let mut parts = nested();
        if let Some(c) = &mut parts.boxes[1].inside.container {
            c.heading = Some(at(heading, "box.g.heading"));
        }
        let arrangement =
            arrange(&figure(parts.clone()), &kit(), &Fake, &Demand::default()).expect("arranged");
        let taken = arrangement.boxes[&name("g")].heading;
        assert_eq!(taken, Some(units(from, band_top, to, band_top + 20)));
        let placed = place(parts);
        assert_eq!(findings(&placed), []);
        let baseline = band_top * U + 14 * U;
        assert_eq!(
            origins(&placed, &label("g")),
            [(x, baseline)],
            "{heading:?}"
        );
        // The children move down only for a heading at the top.
        let top = if band_top == 45 { 75 } else { 45 };
        assert_eq!(boxed(&placed, "x").y0, top * U);
    }
}

#[test]
fn baselines_depend_on_the_lines_and_not_on_the_letters() {
    let mut boxes = vec![leaf("a", "ace"), leaf("b", "Âjf"), leaf("c", "x")];
    for b in &mut boxes {
        b.note = Some(at("note".to_owned(), "note"));
    }
    let placed = place(parts(&["a b c"], boxes));
    assert_eq!(findings(&placed), []);
    let baselines = |what: &ItemRef| {
        origins(&placed, what)
            .iter()
            .map(|o| o.1)
            .collect::<Vec<_>>()
    };
    // Ink above and below the line box makes b's box taller by the same on both sides, so its
    // baselines stay on the line of its neighbours.
    for id in ["b", "c"] {
        assert_eq!(baselines(&label("a")), baselines(&label(id)));
        assert_eq!(baselines(&note("a")), baselines(&note(id)));
    }
    let (a, c) = (boxed(&placed, "a"), boxed(&placed, "c"));
    assert_eq!((a.y0 + a.y1) / 2, (c.y0 + c.y1) / 2);
}

#[test]
fn label_and_note_are_one_block() {
    let mut a = leaf("a", "ab\nabcd");
    a.note = Some(at("abcdee".to_owned(), "note"));
    let placed = place(parts(&["a"], vec![a]));
    // 2 * 22 + 3 (label-note gap) + 18 = 65 high, padded by 15: 95 -> even 96.
    assert_eq!(boxed(&placed, "a"), units(24, 24, 98, 120));
    assert_eq!(
        origins(&placed, &label("a")),
        [(53 * U, 56 * U), (45 * U, 78 * U)]
    );
    assert_eq!(origins(&placed, &note("a")), [(43 * U, 100 * U)]);
    let items = placed.scene().items.clone();
    let (l, n) = (
        &items[item(&placed, &label("a"))],
        &items[item(&placed, &note("a"))],
    );
    assert_eq!(
        l.slot,
        Rect {
            x0: 43 * U,
            y0: 39 * U,
            x1: 79 * U,
            y1: 83 * U + U / 2,
        }
    );
    assert_eq!(
        n.slot,
        Rect {
            x0: 43 * U,
            y0: 83 * U + U / 2,
            x1: 79 * U,
            y1: 105 * U,
        }
    );
    assert_eq!(findings(&placed), []);
}

#[test]
fn a_symbol_sits_beside_its_label() {
    let mut a = leaf("a", "abcd");
    a.look.symbol = Some(at(name("store"), "box.a.symbol"));
    let placed = place(parts(&["a"], vec![a]));
    // 32 of symbol, 9 of gap, 32 of text; 32 high.
    assert_eq!(boxed(&placed, "a"), units(24, 24, 136, 86));
    // The group is 73 wide in 74 of room.
    assert_eq!(origins(&placed, &label("a"))[0].0, 84 * U + U / 2);
    let slot = placed.scene().items[item(&placed, &label("a"))].slot;
    assert_eq!(slot.x0, 84 * U + U / 2);
    assert_eq!(findings(&placed), []);
}

#[test]
fn beside_a_symbol_the_label_and_note_are_flush_left() {
    let mut a = leaf("a", "abcdefgh");
    a.look.symbol = Some(at(name("store"), "box.a.symbol"));
    a.note = Some(at("ab".to_owned(), "box.a.note"));
    a.geometry.width = Some(at(160 * U, "box.a.width"));
    let placed = place(parts(&["a"], vec![a]));
    // 32 of symbol, 9 of gap and 64 of label: 105, centred in the box from 24 to 184.
    let note = ItemRef::BoxNote(name("a"));
    let text = 92 * U + U / 2;
    assert_eq!(origins(&placed, &label("a"))[0].0, text);
    assert_eq!(origins(&placed, &note)[0].0, text);
    assert_eq!(findings(&placed), []);
}

#[test]
fn a_symbol_that_leaves_a_fixed_box_is_reported() {
    let mut a = leaf("a", "abcd");
    a.look.symbol = Some(at(name("store"), "box.a.symbol"));
    a.geometry.height = Some(at(20 * U, "box.a.height"));
    let found = refused(parts(&["a"], vec![a]));
    assert_eq!(codes(&found), [Code::G002]);
    assert_eq!(found[0].measurements.get("overflow_y"), Some(Units(6 * U)));
}

#[test]
fn a_title_wider_than_the_grid_widens_the_canvas() {
    let mut parts = parts(&["a"], vec![leaf("a", "ab")]);
    parts.header.title = Some(at("jbcdefghijklmnopxrsf".to_owned(), "figure.title"));
    let placed = place(parts);
    // 240 of advance, 3 of overhang left and 5 right. The line box starts 5 units up in the
    // margin, where the capitals of a title then begin 24 units down.
    assert_eq!(placed.scene().canvas, units(0, 0, 296, 147));
    assert_eq!(
        origins(&placed, &ItemRef::Figure(FigurePart::Title)),
        [(27 * U, 41 * U)]
    );
    assert_eq!(boxed(&placed, "a"), units(24, 71, 78, 123));
    assert_eq!(findings(&placed), []);
}

#[test]
fn a_fixed_track_that_is_too_small_is_g010() {
    let mut fixed = three();
    fixed.grid.columns = Some(vec![
        at(TrackSpec::Fixed(40 * U), "figure.columns[0]"),
        at(TrackSpec::Fit, "figure.columns[1]"),
        at(TrackSpec::Fixed(80 * U), "figure.columns[2]"),
    ]);
    fixed.grid.rows = Some(vec![at(TrackSpec::Fixed(50 * U), "figure.rows[0]")]);
    let found = refused(fixed);
    assert_eq!(codes(&found), [Code::G010; 3]);
    let numbers: Vec<_> = found[0].measurements.iter().collect();
    assert_eq!(
        numbers,
        [
            ("content", Units(70 * U)),
            ("fixed", Units(40 * U)),
            ("shortfall", Units(30 * U)),
        ]
    );
    assert_eq!(
        found[0].subjects[0].path.as_deref(),
        Some("figure.columns[0]")
    );
    assert_eq!(found[1].measurements.get("shortfall"), Some(Units(6 * U)));
    assert_eq!(found[2].measurements.get("shortfall"), Some(Units(2 * U)));
}

#[test]
fn a_span_over_fixed_columns_that_are_too_small_is_g010() {
    let mut parts = parts(
        &["a b", "c c"],
        vec![
            leaf("a", "a"),
            leaf("b", "b"),
            leaf("c", "abcdefghijklmnop"),
        ],
    );
    let narrow = || at(TrackSpec::Fixed(50 * U), "figure.columns[0]");
    parts.grid.columns = Some(vec![narrow(), narrow()]);
    let found = refused(parts);
    assert_eq!(codes(&found), [Code::G010]);
    // 166 wanted, 50 + 40 + 50 given.
    assert_eq!(found[0].measurements.get("shortfall"), Some(Units(26 * U)));
}

#[test]
fn a_label_longer_than_its_fixed_box_overflows_its_slot() {
    let mut a = leaf("a", "abcdefgh");
    a.geometry.width = Some(at(40 * U, "box.a.width"));
    let placed = place(parts(&["a"], vec![a]));
    assert_eq!(boxed(&placed, "a"), units(24, 24, 64, 76));
    let found = findings(&placed);
    // 64 of ink, centred in 2 of room; it also leaves the box, which is found first.
    let overflow = found.iter().find(|f| f.rule == Rule::LabelOverflow);
    assert_eq!(overflow.map(|f| (f.dx, f.dy)), Some((31 * U, 0)));
}

#[test]
fn unknown_roles_and_missing_glyphs() {
    let mut a = leaf("a", "a");
    a.look.color = Some(at(name("puce"), "box.a.color"));
    a.look.symbol = Some(at(name("anvil"), "box.a.symbol"));
    let mut b = leaf("b", "b");
    b.note = Some(at("x☃".to_owned(), "box.b.note"));
    let found = refused(parts(&["a b"], vec![a, b]));
    assert_eq!(codes(&found), [Code::K003, Code::K003, Code::T001]);
    assert_eq!(found[2].subjects[0].id.as_deref(), Some("b.note"));
}

#[test]
fn huge_content_is_a_diagnostic() {
    let long = "a".repeat(10_000);
    assert_eq!(
        codes(&refused(parts(&["a"], vec![leaf("a", &long)]))),
        [Code::G001]
    );
    let tall = "a\n".repeat(4_000);
    assert_eq!(
        codes(&refused(parts(&["a"], vec![leaf("a", &tall)]))),
        [Code::G001]
    );
    let mut wide = leaf("a", "a");
    wide.geometry.width = Some(at(i32::MAX, "box.a.width"));
    assert_eq!(codes(&refused(parts(&["a"], vec![wide]))), [Code::G001]);
    let mut titled = parts(&["a"], vec![leaf("a", "a")]);
    titled.header.title = Some(at(long, "figure.title"));
    assert_eq!(codes(&refused(titled)), [Code::G001]);
    let mut gapped = three();
    gapped.grid.column_gaps = Some(vec![at(TrackSpec::Fixed(i32::MAX), "figure.gap"); 2]);
    assert_eq!(codes(&refused(gapped)), [Code::G001]);

    let ids: Vec<String> = (0..2_100).map(|i| format!("b{i}")).collect();
    let row = ids.join(" ");
    let many = parts(&[&row], ids.iter().map(|id| leaf(id, "a")).collect());
    assert_eq!(codes(&refused(many)), [Code::S016]);
}

#[test]
fn demands_widen_gaps_and_make_lanes() {
    let figure = figure(nested());
    let mut demand = Demand::default();
    demand.require_column_gap(None, 0, 100 * U);
    demand.require_column_gap(None, 0, 60 * U);
    demand.require_column_gap(Some(&name("g")), 0, 50 * U + 1);
    demand.require_lanes(
        Some(&name("g")),
        Insets {
            bottom: 24 * U,
            ..Insets::default()
        },
    );
    demand.require_lanes(
        None,
        Insets {
            top: 10 * U,
            ..Insets::default()
        },
    );
    let found = arrange(&figure, &kit(), &Fake, &demand).expect("arranged");
    let top: &[tympan_kernel::tracks::Placed] = &found.grids[&None].columns;
    assert_eq!(top[1].start - top[0].end, 100 * U);
    let inner = &found.grids[&Some(name("g"))];
    assert_eq!(inner.columns[1].start - inner.columns[0].end, 51 * U);
    let g: Rect = found.boxes[&name("g")].rect;
    // 159 of grid and 42 of insets, made even.
    assert_eq!(g, units(178, 34, 380, 182));
    // The lane is below the children, inside the padding.
    assert_eq!(found.boxes[&name("x")].rect.y1, g.y1 - 21 * U - 24 * U);
    assert_eq!(found.canvas, units(0, 0, 404, 206));
}

#[test]
fn a_fixed_gap_does_not_grow() {
    let mut fixed = three();
    fixed.grid.column_gaps = Some(vec![at(TrackSpec::Fixed(20 * U), "figure.gap"); 2]);
    let mut demand = Demand::default();
    demand.require_column_gap(None, 0, 100 * U);
    let found = arrange(&figure(fixed), &kit(), &Fake, &demand).expect("arranged");
    let columns = &found.grids[&None].columns;
    assert_eq!(columns[1].start - columns[0].end, 20 * U);
}

#[test]
fn rows_beside_a_tall_box_line_up_with_it() {
    let mut tall = leaf("t", "ab");
    tall.geometry.min_height = Some(at(200 * U, "min_height"));
    let beside = |fixed: bool| {
        let mut parts = parts(
            &["a t", "b t"],
            vec![leaf("a", "ab"), leaf("b", "ab"), tall.clone()],
        );
        if fixed {
            parts.grid.row_gaps = Some(vec![at(TrackSpec::Fixed(32 * U), "figure.row_gap")]);
        }
        let placed = place(parts);
        assert_eq!(findings(&placed), []);
        (
            boxed(&placed, "a"),
            boxed(&placed, "b"),
            boxed(&placed, "t"),
        )
    };
    // The gap takes what the two rows lack.
    let (a, b, t) = beside(false);
    assert_eq!((a.y0, b.y1), (t.y0, t.y1));
    assert_eq!((a.y1 - a.y0, b.y0 - a.y1), (52 * U, 96 * U));
    // A fixed gap stays, and the rows take it: each box is centred in a row of 84.
    let (a, b, t) = beside(true);
    assert_eq!((a.y0 - t.y0, t.y1 - b.y1), (16 * U, 16 * U));
}

#[test]
fn leaf_boxes_keep_their_own_height_and_sibling_containers_stretch() {
    let mut noted = leaf("b", "ab");
    noted.note = Some(at("cd".to_owned(), "box.b.note"));
    let mut fixed = leaf("c", "ab");
    fixed.geometry.height = Some(at(40 * U, "box.c.height"));
    let placed = place(parts(
        &["a b c o p d", "a . . . . ."],
        vec![
            leaf("a", "ab"),
            noted,
            fixed,
            container("o", "", &["e", "f"]),
            leaf("e", "ab"),
            leaf("f", "ab"),
            container("p", "", &["g"]),
            leaf("g", "ab"),
            leaf("d", "ab"),
        ],
    ));
    let height = |id: &str| boxed(&placed, id).y1 - boxed(&placed, id).y0;
    // Leaf boxes keep their natural height instead of stretching to a taller neighbour with a note.
    assert!(height("d") < height("b"));
    assert_eq!(height("d"), height("e"));
    assert_eq!(height("c"), 40 * U);
    // Sibling containers in one row share equal top and bottom edges.
    assert_eq!(boxed(&placed, "o").y0, boxed(&placed, "p").y0);
    assert_eq!(boxed(&placed, "o").y1, boxed(&placed, "p").y1);
    assert!(height("o") > height("b"));
    assert_eq!(height("a"), height("e"));
    assert!(height("e") < height("b"));
}

#[test]
fn a_box_over_three_rows_is_centred_on_the_middle_one() {
    let mut noted = leaf("a", "ab");
    noted.note = Some(at("cd".to_owned(), "box.a.note"));
    let placed = place(parts(
        &["a m", "b m", "c m"],
        vec![noted, leaf("b", "ab"), leaf("c", "ab"), leaf("m", "ab")],
    ));
    let middle = |id: &str| boxed(&placed, id).y0 + boxed(&placed, id).y1;
    assert_eq!(middle("m"), middle("b"));
    assert_ne!(middle("a") + middle("c"), 2 * middle("b"));
}

/// The baselines of every line of text in a drawing.
fn all_baselines(placed: &Placed) -> Vec<i32> {
    let ops = placed.drawing().ops.iter();
    ops.filter_map(|op| match &op.kind {
        OpKind::Glyphs { origin, .. } => Some(origin.y),
        _ => None,
    })
    .collect()
}

#[test]
fn every_baseline_is_on_a_whole_unit() {
    let mut noted = three();
    for b in &mut noted.boxes {
        b.note = Some(at("note".to_owned(), "note"));
    }
    let mut titled = nested();
    titled.header.title = Some(at("A title".to_owned(), "figure.title"));
    for parts in [three(), noted, nested(), titled] {
        let placed = place(parts);
        let baselines = all_baselines(&placed);
        assert!(!baselines.is_empty());
        assert!(baselines.iter().all(|y| y % U == 0), "{baselines:?}");
    }
}

#[test]
fn a_box_is_centred_by_the_capitals_of_its_text() {
    // The test font leaves a twentieth of an em above its capitals and a quarter below its
    // baseline. Centred by its line box, the capitals would sit 1.6 units above the middle.
    let capital = 16 * U * 7 / 10;
    let mut noted = leaf("b", "ab\nabcd");
    noted.note = Some(at("abcdee".to_owned(), "note"));
    let placed = place(parts(&["a b"], vec![leaf("a", "abcd"), noted]));
    assert_eq!(findings(&placed), []);
    for id in ["a", "b"] {
        let frame = boxed(&placed, id);
        let first = origins(&placed, &label(id))[0].1;
        let texts = [note(id), label(id)];
        let last = texts.iter().find_map(|what| {
            let found = placed.items().iter().any(|r| r == what);
            found.then(|| origins(&placed, what).last().map(|o| o.1))?
        });
        // Twice the middle of the text against twice the middle of the box: half a unit.
        let text = (first - capital) + last.expect("a last line");
        let middle = frame.y0 + frame.y1;
        assert!((text - middle).abs() <= U, "{id}: {}", text - middle);
    }
}

/// `Â` reaches above its line box and `q` below it, and the label's room is made for exactly
/// that ink: from 39.5 to 75.5 with the baseline at 59.5, in a room from 39 to 75.5.
fn tight() -> BoxDecl {
    let mut tight = leaf("a", "Âq");
    tight.note = Some(at("ab".to_owned(), "note"));
    tight
}

#[test]
fn text_that_would_leave_its_room_moves_back_by_whole_units() {
    // Centred by its capitals the baseline would be at 60.6, and at 61 the ink would reach
    // into the note's room: it goes back to 59, the whole baseline its room holds.
    let placed = place(parts(&["a"], vec![tight()]));
    assert_eq!(findings(&placed), []);
    assert_eq!(origins(&placed, &label("a")), [(43 * U, 59 * U)]);
}

#[test]
fn text_whose_ink_fills_its_room_stands_where_the_room_is() {
    // A quarter of a unit lower, the room holds a baseline from 59.25 to 59.75 and none of
    // them is whole: the label stands where its room puts it, as it did before.
    let mut moved = tight();
    moved.geometry.offset = Some(at(Point { x: 0, y: U / 4 }, "box.a.offset"));
    let placed = place(parts(&["a"], vec![moved]));
    assert_eq!(findings(&placed), []);
    assert_eq!(origins(&placed, &label("a")), [(43 * U, 59 * U + U / 4)]);
}

#[test]
fn fifty_box_multi_container_global_placement_is_fast_and_exact() {
    use std::time::Instant;
    use tympan_model::figure::{AlignWith, EdgeDecl};

    // 5 sibling containers x 10 leaf boxes = 50 leaf boxes + 5 containers, with 20 cross-container
    // edges and an explicit cross-container align_with.
    let mut boxes = Vec::new();
    let mut edges = Vec::new();
    for c in 0..5 {
        let rows: Vec<String> = (0..5).map(|r| format!("b{c}_{r}_0 b{c}_{r}_1")).collect();
        let row_refs: Vec<&str> = rows.iter().map(String::as_str).collect();
        boxes.push(container(
            &format!("c{c}"),
            &format!("Group {c}"),
            &row_refs,
        ));
        for r in 0..5 {
            for k in 0..2 {
                let mut decl = leaf(&format!("b{c}_{r}_{k}"), &format!("Node {c}.{r}.{k}"));
                if c == 4 && r == 2 && k == 1 {
                    decl.geometry.align_with = Some(AlignWith {
                        span: tympan_model::span::Span::new(0, 1),
                        x: None,
                        y: Some(at(name("b0_2_0"), "box.b4_2_1.align_with.y")),
                    });
                }
                boxes.push(decl);
            }
        }
    }
    for c in 0..4 {
        for r in 0..5 {
            edges.push(EdgeDecl::new(
                tympan_model::span::Span::new(0, 1),
                at(name(&format!("b{c}_{r}_1")), "edge.from"),
                at(name(&format!("b{}_{r}_0", c + 1)), "edge.to"),
            ));
        }
    }
    let mut p = parts(&["c0 c1 c2 c3 c4"], boxes);
    p.edges = edges;
    let fig = figure(p);
    let k = kit();
    // Full layout passes the kernel checker and honours explicit align_with.
    let placed = layout(&fig, &k, &Fake).expect("placed");
    assert_eq!(findings(&placed), []);
    let a = boxed(&placed, "b0_2_0");
    let b = boxed(&placed, "b4_2_1");
    assert_eq!(a.y0 + a.y1, b.y0 + b.y1, "explicit align_with.y must hold");

    // Measure pure global placement (arrange: measure + X/Y constraint solve).
    // The quickest of some runs is what the work costs; one run alone also measures what else the
    // machine does.
    let elapsed = (0..20)
        .map(|_| {
            let start = Instant::now();
            let _ = arrange(&fig, &k, &Fake, &Demand::default()).expect("arranged");
            start.elapsed()
        })
        .min()
        .expect("a run");
    // The gate builds its tests optimised; a plain `cargo test` does the same work far slower.
    let optimised = option_env!("CARGO_PROFILE_DEV_OPT_LEVEL").is_some_and(|level| level != "0");
    let limit_ms = if optimised { 5 } else { 50 };
    assert!(
        elapsed.as_millis() < limit_ms,
        "50-box global placement took {elapsed:?} (limit {limit_ms} ms)"
    );
}
