//! A line over the top row keeps the title's gap from the title.

use tympan_engine::report::encode;
use tympan_engine::{Options, Want, run};

/// The return from `courier` goes up a column gap and over the top row.
const MARKET: &str = r#"
[figure]
title = "Ordering at the market"
areas = """
stall   desk     kitchen
stock   ledger   courier
"""
[box.stall]
label = "Stall"
[box.desk]
label = "Order desk"
[box.kitchen]
label = "Kitchen"
[box.stock]
label = "Stock room"
[box.ledger]
label = "Ledger"
[box.courier]
label = "Courier"
[[edge]]
from = "desk"
to = "kitchen"
label = "ticket"
[[edge]]
from = "courier"
to = "stall"
label = "receipt"
lane = "column:2"
to_port = "n"
"#;

#[test]
fn a_line_over_the_top_leaves_the_title_its_gap() {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: true,
    };
    let outcome = run("f.toml", MARKET.as_bytes(), None, &options);
    assert!(
        outcome.report.ok(),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    let report: serde_json::Value = serde_json::from_slice(&encode(&outcome.report)).unwrap();
    let items = report["geometry"]["items"].as_array().unwrap();
    let title = &items.iter().find(|i| i["id"] == "figure.title").unwrap()["rect"];
    let under = title["y"].as_f64().unwrap() + title["height"].as_f64().unwrap();
    let highest = report["geometry"]["routes"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|r| r["points"].as_array().unwrap())
        .map(|p| p[1].as_f64().unwrap())
        .chain(
            items
                .iter()
                .filter(|i| i["id"].as_str().unwrap().starts_with("edge["))
                .map(|i| i["rect"]["y"].as_f64().unwrap()),
        )
        .fold(f64::MAX, f64::min);
    // The kit's title gap.
    assert!(highest - under >= 18.0, "{highest} under {under}");
}
