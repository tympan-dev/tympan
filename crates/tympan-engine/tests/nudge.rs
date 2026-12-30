//! A nudge moves what it names and nothing else.

use tympan_engine::report::encode;
use tympan_engine::{Options, Want, run};

/// The edge turns in the gap between the columns; nudged, it is level and needs no turn.
const FIGURE: &str = r#"
[figure]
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

/// Where each box is drawn.
fn boxes(source: &str) -> Vec<String> {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: true,
    };
    let outcome = run("f.toml", source.as_bytes(), None, &options);
    assert!(
        outcome.report.ok(),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    let report: serde_json::Value = serde_json::from_slice(&encode(&outcome.report)).unwrap();
    report["geometry"]["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|i| ["care", "water", "weed"].iter().any(|id| i["id"] == *id))
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_nudge_that_straightens_an_edge_leaves_the_gap() {
    let nudged = FIGURE.replace("[box.rain]\n", "[box.rain]\noffset = [0, 30]\n");
    let before = boxes(FIGURE);
    assert_eq!(before.len(), 3);
    assert_eq!(boxes(&nudged), before);
}
