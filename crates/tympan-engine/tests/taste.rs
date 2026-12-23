//! The declared type size (G011) and the warnings of taste (#35): each warns where an author
//! can see why and act, and the gallery gets only the warnings listed here.

use tympan_engine::fixes::apply;
use tympan_engine::{Options, Outcome, Want, run};

fn checked(source: &str) -> Outcome {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    run("figure.toml", source.as_bytes(), None, &options)
}

fn codes(outcome: &Outcome) -> Vec<String> {
    let found = outcome.report.diagnostics().iter();
    found.map(|d| d.code().to_string()).collect()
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
    // 14 units on a canvas 274 wide are 8 pt from 55.3 mm up.
    let fits = checked(&placed(56));
    assert!(fits.report.ok() && codes(&fits).is_empty(), "{fits:?}");
    let small = checked(&placed(55));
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
    assert_eq!(codes(&outcome), ["W006"]);
    let fix = &outcome.report.diagnostics()[0].fixes[0];
    let moved = apply(source, fix.edits()).expect("the edits fit");
    assert_eq!(codes(&checked(&moved)), [""; 0], "{moved}");
}

#[test]
fn a_row_too_wide_for_a_page_is_w005() {
    let names: Vec<String> = (0..9).map(|n| format!("b{n}")).collect();
    let boxes: String = names
        .iter()
        .map(|n| format!("[box.{n}]\nlabel = \"A rather long name\"\n"))
        .collect();
    let source = format!("[figure]\nareas = \"{}\"\n{boxes}", names.join(" "));
    assert_eq!(codes(&checked(&source)), ["W005"]);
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
        assert_eq!(codes(&checked(source)), [""; 0], "{source}");
    }
    let dense = checked(include_str!(
        "../../../gallery/tympan/10-ferry-terminal.toml"
    ));
    assert!(codes(&dense).iter().all(|c| c == "W001"), "{dense:?}");
}
