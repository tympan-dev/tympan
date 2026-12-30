//! A box with two loops to itself draws both.

use std::fmt::Write as _;

use tympan_engine::{Options, Want, run};

/// One box with a loop for each entry, with the lane it names.
fn looped(lanes: &[Option<&str>]) -> String {
    let mut source = String::from("[figure]\nareas = \"a\"\n[box.a]\nlabel = \"x\"\n");
    for lane in lanes {
        source.push_str("[[edge]]\nfrom = \"a\"\nto = \"a\"\n");
        if let Some(lane) = lane {
            let _ = writeln!(source, "lane = \"{lane}\"");
        }
    }
    source
}

#[test]
fn any_two_loops_of_one_box_are_drawn() {
    let lanes = [
        None,
        Some("above"),
        Some("below"),
        Some("left"),
        Some("right"),
    ];
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    for first in lanes {
        for second in lanes {
            let outcome = run(
                "f.toml",
                looped(&[first, second]).as_bytes(),
                None,
                &options,
            );
            assert!(
                outcome.report.sound(),
                "{first:?} and {second:?}: {:?}",
                outcome.report.findings().diagnostics.as_slice()
            );
        }
    }
}

/// Nudged into its container's padding, a box has no room for a loop at the top right.
const CROWDED: &str = r#"[figure]
areas = """
b0 b0
. b1
b2 .
"""
column_gap = 90

[box.b0]
label = "x"
areas = """
b0-0 b0-0 .
. . b0-3
"""
heading = "sw"
columns = ["fit", "fit", 215]
padding = 3

[box.b0-0]
label = "gjpqy Internationalisation"

[box.b0-3]
label = "x"
offset = [16, 26]

[box.b1]
label = "x"
areas = """
b1-0
"""

[box.b1-0]
label = "(draft) (draft) Harbour"

[box.b2]
label = "W W W Kiosk Harbour"

[[edge]]
from = "b0-3"
to = "b0-3"
"#;

#[test]
fn a_loop_takes_another_corner_when_the_first_is_shut() {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let outcome = run("f.toml", CROWDED.as_bytes(), None, &options);
    assert!(
        outcome.report.ok(),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
}
