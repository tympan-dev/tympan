//! A figure that takes too long to route is refused by a named limit rather than run for
//! minutes.

use std::fmt::Write as _;

use tympan_engine::{Options, Want, run};

/// Boxes in eight columns, all labelled, and labelled edges between boxes picked by a fixed
/// congruential generator: the shape of a figure an agent writes by mistake.
fn tangle(boxes: u64, edges: u64) -> String {
    let columns = 8;
    let mut source = String::from("[figure]\nareas = \"\"\"\n");
    for row in 0..boxes / columns {
        for column in 0..columns {
            let _ = write!(source, "b{} ", row * columns + column);
        }
        source.push('\n');
    }
    source.push_str("\"\"\"\n");
    for n in 0..boxes {
        let _ = writeln!(source, "[box.b{n}]\nlabel = \"x\"");
    }
    let mut seed: u64 = 1;
    let mut pick = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) % boxes
    };
    for _ in 0..edges {
        let (from, to) = (pick(), pick());
        let _ = writeln!(
            source,
            "[[edge]]\nlabel = \"y\"\nfrom = \"b{from}\"\nto = \"b{to}\""
        );
    }
    source
}

#[test]
fn a_figure_too_slow_to_route_is_refused_by_the_routing_limit() {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let outcome = run("f.toml", tangle(64, 100).as_bytes(), None, &options);
    assert!(!outcome.report.ok() && outcome.artifact.is_none());
    let found = outcome.report.findings().diagnostics.as_slice();
    let limit: Vec<_> = found
        .iter()
        .filter(|d| d.code().to_string() == "S016")
        .collect();
    assert_eq!(limit.len(), 1);
    assert!(
        limit[0]
            .message
            .contains("routing limit of 8 million steps")
    );
    // Nothing is left of the budget to try fixes with.
    assert!(found.iter().all(|d| d.fixes.is_empty()));
}
