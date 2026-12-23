//! Lines meet the middle of a side, not its corner (#155).

use serde_json::Value;
use tympan_engine::{Options, Want, run};

const GREENHOUSE: &str = r#"[figure]
title = "Watering the greenhouse"
alt = "On the bench a moisture probe opens a drip valve fed by the rain tank. The probe also reports to the climate unit, which alerts the gardener, who can water by hand."
areas = """
site phone
"""

[box.site]
label = "Allotment site"
areas = """
tank house
"""

[box.tank]
label = "Rain tank"
color = "blue"

[box.house]
label = "Greenhouse"
areas = """
bench climate
"""

[box.climate]
label = "Climate unit"
color = "iris"

[box.bench]
label = "Bench A"
areas = """
valve
probe
"""

[box.probe]
label = "Moisture probe"
color = "jade"

[box.valve]
label = "Drip valve"
color = "jade"

[box.phone]
label = "Gardener's phone"
color = "orange"

[[edge]]
from = "probe"
to = "valve"
label = "dry soil"

[[edge]]
from = "tank"
to = "valve"
label = "water"

[[edge]]
from = "probe"
to = "climate"
label = "readings"

[[edge]]
from = "climate"
to = "phone"
label = "alerts"

[[edge]]
from = "phone"
to = "valve"
label = "water now"
"#;

/// The corners of each route, as `[x, y]` in the geometry of the report.
fn routes(source: &str) -> Vec<Value> {
    let options = Options {
        theme: "light",
        want: Want::ReportOnly,
        geometry: true,
    };
    let report = run("f.toml", source.as_bytes(), None, &options).report;
    assert!(report.ok(), "{report:?}");
    let json = serde_json::to_value(&report).unwrap_or_default();
    let routes = json["geometry"]["routes"].as_array().cloned();
    routes
        .unwrap_or_default()
        .iter()
        .map(|r| r["points"].clone())
        .collect()
}

#[test]
fn lines_enter_a_box_from_both_sides_at_its_middle() {
    let routes = routes(GREENHOUSE);
    // probe to valve, tank to valve, probe to climate, climate to phone, phone to valve.
    let corners: Vec<usize> = routes
        .iter()
        .map(|r| r.as_array().map_or(0, Vec::len))
        .collect();
    assert_eq!(corners, [2, 2, 2, 3, 2]);
    // Water and water now arrive at the same height.
    assert_eq!(routes[1][1][1], routes[4][1][1]);
}

/// The length of the one line of a figure that stacks two boxes.
fn upright(source: &str) -> f64 {
    let routes = routes(source);
    let y = |n: usize| routes[0][n][1].as_f64().unwrap_or_default();
    y(1) - y(0)
}

#[test]
fn a_labelled_upright_leg_has_air_and_a_pinned_gap_stays() {
    let stacked = "[figure]\nareas = \"\"\"\na\nb\n\"\"\"\n[box.a]\nlabel = \"Sift\"\n\
                   [box.b]\nlabel = \"Sort\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\n";
    let labelled = format!("{stacked}label = \"weak lots\"\n");
    // The arrowhead, the label, and as much line again as a level leg has at each end of its own.
    assert!(upright(&labelled) >= 12.0 + 13.0 + 24.0);
    assert!(upright(stacked) < 40.0);
    let pinned = labelled.replace("[box.a]", "row_gap = 40\n[box.a]");
    assert!((upright(&pinned) - 40.0).abs() < 0.5);
}
