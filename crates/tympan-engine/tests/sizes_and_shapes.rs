//! Finish-line and contract tests for RFC 2026-12-27-sizes-and-shapes (#389).

use serde_json::Value;
use tympan_engine::{KitFiles, Options, Want, run};

fn report(source: &str, files: Option<&dyn KitFiles>) -> Value {
    let options = Options {
        theme: "light",
        want: Want::Svg,
        geometry: true,
    };
    let outcome = run("figure.toml", source.as_bytes(), files, &options);
    serde_json::to_value(&outcome.report).unwrap_or_default()
}

fn rect(report: &Value, id: &str) -> (f64, f64, f64, f64) {
    let items = report["geometry"]["items"].as_array().expect("items");
    let item = items
        .iter()
        .find(|item| item["id"].as_str() == Some(id))
        .unwrap_or_else(|| panic!("missing item '{id}' in {report}"));
    let r = &item["rect"];
    (
        r["x"].as_f64().expect("x"),
        r["y"].as_f64().expect("y"),
        r["width"].as_f64().expect("width"),
        r["height"].as_f64().expect("height"),
    )
}

#[test]
fn ok_in_two_row_fixture_is_at_most_96_and_centred_under_dept() {
    let source = r#"[figure]
areas = """
in   dept   out
log  ok     alarm
"""

[box.in]
label = "In"
[box.dept]
label = "Long-term storage\nand retrieval"
[box.out]
label = "Out"
[box.log]
label = "Log"
[box.ok]
label = "OK"
[box.alarm]
label = "Alarm"
color = "red"
"#;
    let found = report(source, None);
    assert_eq!(found["ok"], true, "{found}");
    assert!(
        found["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["code"].as_str().unwrap_or("") != "W034"),
        "{found}"
    );

    let (dx, _, dw, dh) = rect(&found, "dept");
    let (ox, _, ow, oh) = rect(&found, "ok");
    let (_, _, iw, ih) = rect(&found, "in");
    assert!(ow <= 96.0, "ok width {ow} exceeded 96");
    assert!(((ox + ow / 2.0) - (dx + dw / 2.0)).abs() <= 0.5);
    assert!(ih < dh, "single-line leaf box keeps its natural height");
    assert_eq!(iw, ow, "peer short boxes share the first scale step");
    assert_eq!(ih, oh);

    // Explicit `align = "stretch"` still fills the column.
    let stretched = source.replace("label = \"OK\"", "label = \"OK\"\nalign = \"stretch\"");
    let found_stretch = report(&stretched, None);
    assert_eq!(found_stretch["ok"], true, "{found_stretch}");
    let (_, _, sw, _) = rect(&found_stretch, "ok");
    assert!((sw - dw).abs() <= 0.5, "stretched ok {sw} vs dept {dw}");
}

#[test]
fn diamonds_in_kayak_and_tree_are_at_most_2_2_to_1() {
    let kayak = include_str!("../../../gallery/tympan/11-kayak-out.toml");
    let found = report(kayak, None);
    assert_eq!(found["ok"], true, "{found}");
    assert!(
        found["diagnostics"].as_array().unwrap().iter().all(|d| {
            d["code"].as_str() != Some("W034") || d["measurements"].get("aspect_percent").is_none()
        }),
        "{found}"
    );
    for id in ["swim", "tide"] {
        let (_, _, w, h) = rect(&found, id);
        assert!(w / h <= 2.201, "kayak {id}: {w}x{h} ({:.2}:1)", w / h);
    }

    let tree = include_str!("../../../docs/studies/critique-0.4.0/tree.toml");
    let found = report(tree, None);
    assert_eq!(found["ok"], true, "{found}");
    assert!(
        found["diagnostics"].as_array().unwrap().iter().all(|d| {
            d["code"].as_str() != Some("W034") || d["measurements"].get("aspect_percent").is_none()
        }),
        "{found}"
    );
    for id in ["stay", "age", "visits"] {
        let (_, _, w, h) = rect(&found, id);
        assert!(w / h <= 2.201, "tree {id}: {w}x{h} ({:.2}:1)", w / h);
    }
}

#[test]
fn sibling_container_tops_and_bottoms_are_equal_in_arch_17_and_newsroom_18() {
    let arch = include_str!("fixtures/arch-17.toml");
    let found = report(arch, None);
    assert_eq!(found["ok"], true, "{found}");
    let (_, top0, _, h0) = rect(&found, "clients");
    for id in ["edge", "core", "data"] {
        let (_, top, _, h) = rect(&found, id);
        assert_eq!(top, top0, "arch-17 {id} top");
        assert_eq!(top + h, top0 + h0, "arch-17 {id} bottom");
    }
    // Spare vertical height goes below the inner grid so the first row stays under the heading.
    let (_, app_y, _, _) = rect(&found, "app");
    let (_, gw_y, _, _) = rect(&found, "gateway");
    let (_, rides_y, _, _) = rect(&found, "rides");
    let (_, ridedb_y, _, _) = rect(&found, "ridedb");
    assert!(
        (app_y - gw_y).abs() <= 4.0,
        "gateway stays in the top row under its heading: app_y={app_y}, gw_y={gw_y}"
    );
    assert!(
        (app_y - rides_y).abs() <= 4.0,
        "rides stays in the top row under its heading: app_y={app_y}, rides_y={rides_y}"
    );
    assert_eq!(app_y, ridedb_y);

    let newsroom = include_str!("fixtures/newsroom-18.toml");
    let found = report(newsroom, None);
    assert_eq!(found["ok"], true, "{found}");
    let (_, top0, _, h0) = rect(&found, "field");
    for id in ["newsroom", "production", "distribution"] {
        let (_, top, _, h) = rect(&found, id);
        assert_eq!(top, top0, "newsroom-18 {id} top");
        assert_eq!(top + h, top0 + h0, "newsroom-18 {id} bottom");
    }
}

struct NoScale;

impl KitFiles for NoScale {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let kit = "kit = 1\nname = \"noscale\"\nextends = \"tympan\"\n\
                   [box.plain]\nwidths = []\n";
        (path == "kit.toml").then(|| kit.as_bytes().to_vec())
    }
}

#[test]
fn empty_widths_disables_quantization() {
    let source = "[figure]\nareas = \"ok\"\n[box.ok]\nlabel = \"OK\"\n";
    let scaled = report(source, None);
    let unscaled = report(source, Some(&NoScale));
    assert_eq!(scaled["ok"], true);
    assert_eq!(unscaled["ok"], true);
    assert_eq!(rect(&scaled, "ok").2, 68.0);
    assert!(rect(&unscaled, "ok").2 < 68.0);
}

#[test]
fn cylinder_label_is_optically_centred_in_open_body() {
    let source =
        "[figure]\nareas = \"db\"\n[box.db]\nlabel = \"Star catalogue\"\nshape = \"cylinder\"\n";
    let found = report(source, None);
    assert_eq!(found["ok"], true, "{found}");
    let (_, by, _, bh) = rect(&found, "db");
    let (_, ly, _, lh) = rect(&found, "db.label");
    // Open cylinder body runs from stroke(1) + top ellipse(16) = 17 below top to stroke(1) above bottom.
    let body_top = by + 17.0;
    let body_bottom = by + bh - 1.0;
    let body_mid = (body_top + body_bottom) / 2.0;
    let label_mid = ly + lh / 2.0;
    assert!(
        (body_mid - label_mid).abs() <= 2.5,
        "cylinder label mid {label_mid} vs body mid {body_mid}"
    );
}
