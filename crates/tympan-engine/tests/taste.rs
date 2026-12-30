//! The declared type size (G011) and the warnings of taste (#35): each warns where an author
//! can see why and act, and the gallery gets only the warnings listed here.

use tympan_engine::fixes::apply;
use tympan_engine::{KitFiles, Options, Outcome, Want, run};

fn checked(source: &str) -> Outcome {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    run("figure.toml", source.as_bytes(), None, &options)
}

fn codes(outcome: &Outcome) -> Vec<String> {
    let found = outcome.report.findings().diagnostics.iter();
    found.map(|d| d.code().to_string()).collect()
}

/// Non-reading-rule codes, for pre-existing taste tests whose minimal synthetic fixtures have
/// repeated labels or unconnected layout scaffolding boxes.
fn non_reading_codes(outcome: &Outcome) -> Vec<String> {
    outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| !d.code().is_reading_rule())
        .map(|d| d.code().to_string())
        .collect()
}

/// Two boxes and one edge, placed `mm` wide with type of at least 8 pt.
fn placed(mm: u32) -> String {
    format!(
        "[figure]\nareas = \"a b\"\n[figure.target]\nwidth_mm = {mm}\nmin_pt = 8\n\
         [box.a]\nlabel = \"Alpha\"\n[box.b]\nlabel = \"Beta\"\n\
         [[edge]]\nfrom = \"a\"\nto = \"b\"\nlabel = \"x\"\n"
    )
}

#[test]
fn the_declared_type_size_is_tested_exactly() {
    // 12 units on a canvas 239 wide are 8 pt from 56.3 mm up.
    let fits = checked(&placed(57));
    assert!(fits.report.ok() && codes(&fits).is_empty(), "{fits:?}");
    let small = checked(&placed(56));
    assert_eq!(codes(&small), ["G011"]);
    assert!(small.artifact.is_none());
}

/// A nudge or an alignment removes the step, and the warning carries the one that was tried.
#[test]
fn a_bend_that_a_move_removes_is_w006() {
    let source = r#"[figure]
areas = """
rain  care
.     care
"""

[box.rain]
label = "Rain butt"
align = ["center", "start"]

[box.care]
label = "Care"
areas = """
water
weed
"""
[box.water]
label = "Watering"
[box.weed]
label = "Weeding"

[[edge]]
from = "rain"
to = "water"
label = "feeds"
"#;
    let outcome = checked(source);
    assert!(outcome.report.ok() && outcome.artifact.is_some());
    assert_eq!(non_reading_codes(&outcome), [""; 0]);
    let w028 = outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code().to_string() == "W028")
        .unwrap();
    let fix = &w028.fixes[0];
    let moved = apply(source, fix.edits()).expect("the edits fit");
    let after = checked(&moved);
    assert_eq!(non_reading_codes(&after), [""; 0], "{moved}");
    assert!(!codes(&after).contains(&"W028".to_owned()), "{moved}");
}

/// The fix of a crossing was tried: the two edges part and nothing else is warned of. The names
/// are found in `areas` written either way.
#[test]
fn a_crossing_that_a_swap_removes_carries_it() {
    let boxes: String = ["a", "b", "c", "d"]
        .iter()
        .map(|n| format!("[box.{n}]\nlabel = \"{n}\"\n"))
        .collect();
    let edges = "[[edge]]\nfrom = \"a\"\nto = \"d\"\n[[edge]]\nfrom = \"c\"\nto = \"b\"\n";
    for areas in ["\"a b\\nc d\"", "\"\"\"\na  b\nc  d\n\"\"\""] {
        let source = format!("[figure]\nareas = {areas}\n{boxes}{edges}");
        let outcome = checked(&source);
        assert_eq!(non_reading_codes(&outcome), ["W001"], "{source}");
        let w001 = outcome
            .report
            .findings()
            .diagnostics
            .iter()
            .find(|d| d.code().to_string() == "W001")
            .unwrap();
        let fix = &w001.fixes[0];
        let swapped = apply(&source, fix.edits()).expect("the edits fit");
        assert_eq!(non_reading_codes(&checked(&swapped)), [""; 0], "{swapped}");
    }
}

#[test]
fn a_row_too_wide_for_a_page_is_w014() {
    let names: Vec<String> = (0..9).map(|n| format!("b{n}")).collect();
    let boxes: String = names
        .iter()
        .map(|n| format!("[box.{n}]\nlabel = \"A rather long name\"\n"))
        .collect();
    let source = format!(
        "[figure]\nwrap = false\nareas = \"{}\"\n{boxes}",
        names.join(" ")
    );
    assert_eq!(non_reading_codes(&checked(&source)), ["W014"]);
}

#[test]
fn headings_count_even_when_no_page_is_stated() {
    let source = include_str!("fixtures/w014-heading.toml");
    let outcome = checked(source);
    assert_eq!(non_reading_codes(&outcome), ["W014"]);
    let message = &outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code().to_string() == "W014")
        .unwrap()
        .message;
    assert!(
        message.contains("830 pixels wide") && message.contains("pixels high"),
        "{message}"
    );
    let at = |width| {
        checked(&source.replace(
            "[figure]",
            &format!("[figure]\ntarget = {{ width_px = {width} }}"),
        ))
    };
    let canvas_w = outcome.report.run().canvas.unwrap().width.0 / 1024;
    let min_px = (i64::from(canvas_w) * 8 + 10) / 11;
    assert_eq!(non_reading_codes(&at(min_px - 1)), ["W014"]);
    assert!(non_reading_codes(&at(min_px)).is_empty());
}

/// Fan-outs step aside to stay apart and are left alone; the dense figure's crossings stand.
#[test]
fn the_gallery_is_warned_only_of_the_crossings_of_its_dense_figure() {
    let figures = [
        include_str!("../../../gallery/tympan/01-bakery-bread.toml"),
        include_str!("../../../gallery/tympan/02-library-return.toml"),
        include_str!("../../../gallery/tympan/03-museum-ticket.toml"),
        include_str!("../../../gallery/tympan/04-parcel-lockers.toml"),
        include_str!("../../../gallery/tympan/05-school-timetable.toml"),
        include_str!("../../../gallery/tympan/07-book-loan-states.toml"),
        include_str!("../../../gallery/tympan/08-bike-hub.toml"),
        include_str!("../../../gallery/tympan/09-seed-library.toml"),
    ];
    for source in figures {
        assert_eq!(non_reading_codes(&checked(source)), [""; 0], "{source}");
    }
    let dense = checked(include_str!(
        "../../../gallery/tympan/10-ferry-terminal.toml"
    ));
    assert_eq!(non_reading_codes(&dense), ["W001"; 3], "{dense:?}");
}

/// The built-in kit with the light theme's quiet ink turned pale.
struct Pale;

impl KitFiles for Pale {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let kit = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits/tympan");
        let bytes = std::fs::read(kit.join(path)).ok()?;
        if path != "kit.toml" {
            return Some(bytes);
        }
        let text = String::from_utf8(bytes).ok()?;
        let quiet = "muted = \"oklch(0.32 0.032 265)\"";
        assert!(text.contains(quiet));
        Some(
            text.replacen(quiet, "muted = \"oklch(0.75 0.035 265)\"", 1)
                .into_bytes(),
        )
    }
}

/// Each theme is judged, whichever the run asks for.
#[test]
fn pale_text_is_w002_in_either_theme_of_the_run() {
    let source = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"Desk\"\nnote = \"by the door\"\n";
    for theme in ["light", "dark"] {
        let options = Options {
            theme,
            want: Want::Svg,
            geometry: false,
        };
        let outcome = run("figure.toml", source.as_bytes(), Some(&Pale), &options);
        assert_eq!(
            non_reading_codes(&outcome),
            ["W002"],
            "{theme}: {outcome:?}"
        );
        let w002 = outcome
            .report
            .findings()
            .diagnostics
            .iter()
            .find(|d| d.code().to_string() == "W002")
            .unwrap();
        let message = &w002.message;
        assert!(message.contains("'a.note'"), "{message}");
        assert!(message.contains("in the light theme"), "{message}");
        assert!(outcome.artifact.is_some());
    }
}

/// A waypoint that sends a line far below two neighbours.
#[test]
fn a_long_way_round_that_need_not_be_is_w004() {
    let source = "[figure]\npadding = 180\nareas = \"\"\"\nx y\na b\n\"\"\"\n\
        [box.x]\nlabel = \"Attic\"\nmin_height = 120\n[box.y]\nlabel = \"Loft\"\n\
        [box.a]\nlabel = \"Desk\"\n[box.b]\nlabel = \"Shelf\"\n\
        [[edge]]\nfrom = \"a\"\nto = \"b\"\nvia = [[234, 540], [330, 540]]\n";
    let outcome = checked(source);
    assert_eq!(non_reading_codes(&outcome), [""; 0], "{outcome:?}");
    let w029 = outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code().to_string() == "W029")
        .unwrap_or_else(|| panic!("expected W029: {outcome:?}"));
    let fix = &w029.fixes[0];
    let fixed = apply(source, fix.edits()).expect("applies");
    let after = checked(&fixed);
    assert_eq!(non_reading_codes(&after), [""; 0], "{fixed}");
    assert!(!codes(&after).contains(&"W029".to_owned()), "{fixed}");
}

/// A label in the second row widens a column, and the first row's spaces differ for no reason
/// that it shows.
#[test]
fn spaces_that_differ_a_little_are_w003() {
    let source = |label: &str| {
        let boxes: String = ["a", "b", "c", "d", "e", "f"]
            .iter()
            .zip(["Desk", "Ledger", "Shelf", "Desk", "Ledger", "Shelf"])
            .map(|(id, label)| format!("[box.{id}]\nlabel = \"{label}\"\n"))
            .collect();
        format!(
            "[figure]\nwrap = false\nareas = \"\"\"\na b c\nd e f\n\"\"\"\n{boxes}\
             [[edge]]\nfrom = \"d\"\nto = \"e\"\nlabel = \"{label}\"\n"
        )
    };
    let uneven = source("in");
    let outcome = checked(&uneven);
    assert_eq!(non_reading_codes(&outcome), ["W003"], "{outcome:?}");
    let w003 = outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code().to_string() == "W003")
        .unwrap();
    let fix = &w003.fixes[0];
    let fixed = apply(&uneven, fix.edits()).expect("applies");
    assert_eq!(non_reading_codes(&checked(&fixed)), [""; 0], "{fixed}");
    // A space that is plainly larger is meant.
    assert_eq!(
        non_reading_codes(&checked(&source("sends the whole booking"))),
        [""; 0]
    );
}

#[test]
fn a_duplicate_edge_is_w022_with_removal_fix_and_near_misses_pass() {
    let dup = include_str!("fixtures/w022-duplicate-edge.toml");
    let outcome = checked(dup);
    // W022 is promoted: sound, not clean, blocks `ok`, writes no artifact.
    assert!(!outcome.report.ok() && outcome.artifact.is_none());
    assert!(outcome.report.sound() && !outcome.report.clean());
    assert_eq!(codes(&outcome), ["W022"]);
    let diag = &outcome.report.findings().diagnostics[0];
    assert!(diag.blocks);
    assert_eq!(
        diag.message,
        "'till>safe~2' says again what 'till>safe' says: the same ends, heads, style and label."
    );
    assert_eq!(diag.subjects.len(), 1);
    assert_eq!(diag.subjects[0].id.as_deref(), Some("till>safe~2"));
    assert_eq!(diag.fixes.len(), 1, "{diag:?}");
    let fix = &diag.fixes[0];
    assert!(fix.ok());
    let fixed = apply(dup, fix.edits()).expect("edits fit");
    let after = checked(&fixed);
    assert!(
        after.report.ok()
            && after.report.sound()
            && after.report.clean()
            && codes(&after).is_empty(),
        "{fixed}"
    );

    // Near misses: differing labels, differing heads, differing styles must NOT fire W022.
    let near = include_str!("fixtures/w022-near-miss.toml");
    let near_out = checked(near);
    assert!(near_out.report.ok());
    assert!(
        !codes(&near_out).contains(&"W022".to_owned()),
        "{:?}",
        near_out.report.findings().diagnostics.as_slice()
    );

    // Explicit `to_head = "triangle"` matches omitted `to_head` (both draw triangle).
    let explicit_head = format!("{dup}\n").replace(
        "[[edge]]\nfrom = \"till\"\nto = \"safe\"\n\n[[edge]]",
        "[[edge]]\nfrom = \"till\"\nto = \"safe\"\nto_head = \"triangle\"\n\n[[edge]]",
    );
    assert_eq!(codes(&checked(&explicit_head)), ["W022"]);

    // Duplicate in a list edge (`to = ["safe", "safe"]`) also fires and fixes cleanly.
    let list_dup = "[figure]\nareas = \"till safe\"\n[box.till]\nlabel = \"Till\"\n[box.safe]\nlabel = \"Safe\"\n[[edge]]\nfrom = \"till\"\nto = [\"safe\", \"safe\"]\n";
    let list_out = checked(list_dup);
    assert_eq!(codes(&list_out), ["W022"]);
    let list_fix = &list_out.report.findings().diagnostics[0].fixes[0];
    let list_fixed = apply(list_dup, list_fix.edits()).expect("list edits fit");
    assert!(codes(&checked(&list_fixed)).is_empty(), "{list_fixed}");
}
