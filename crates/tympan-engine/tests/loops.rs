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
                outcome.report.ok(),
                "{first:?} and {second:?}: {:?}",
                outcome.report.diagnostics()
            );
        }
    }
}
