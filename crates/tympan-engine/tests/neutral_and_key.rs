//! Neutral edges by default, `edge_color`, uniform forks with neutral distributor bars, and the
//! checked figure key `[[key]]` (RFC 2026-12-27-neutral-lines-and-a-key, #387, #332).

use serde_json::Value;
use tympan_engine::{Code, FixOptions, Options, Want, fix, fixes::apply, report::encode, run};
use tympan_model::chart::NoData;
use tympan_model::scale::Scale;

fn checked(source: &str) -> tympan_engine::Outcome {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: true,
    };
    run("figure.toml", source.as_bytes(), None, &options)
}

fn json(report: &tympan_engine::Report) -> Value {
    serde_json::from_slice(&encode(report)).expect("JSON report")
}

fn codes(report: &tympan_engine::Report) -> Vec<String> {
    report
        .findings()
        .diagnostics
        .iter()
        .map(|d| d.code().to_string())
        .collect()
}

fn plan_json(source: &str) -> Value {
    let options = Options {
        theme: "",
        want: Want::Plan,
        geometry: false,
    };
    let outcome = run("figure.toml", source.as_bytes(), None, &options);
    assert!(outcome.report.ok(), "{:#}", json(&outcome.report));
    json(&outcome.report)["plan"].clone()
}

#[test]
fn edge_color_defaults_to_neutral_and_supports_target_and_source_including_tables() {
    let base = r#"[figure]
EDGE_COLOR
areas = "a b"

[box.a]
color = "blue"
table = """
id: integer PK
b_id: integer -> b.id
"""

[box.b]
color = "orange"
table = """
id: integer PK
"""

[[edge]]
from = "a"
to = "b"

[[edge]]
from = "b"
to = "a"
color = "red"
"#;

    let line_colors = |setting: &str| -> Vec<String> {
        let source = base.replace("EDGE_COLOR", setting);
        let plan = plan_json(&source);
        plan["steps"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["draw"] == "line")
            .map(|s| s["stroke"]["color"].as_str().unwrap().to_owned())
            .collect()
    };

    // Light theme hexes: slate=#5f6b85, blue=#1e79ff, orange=#ed6f14, red=#d02940.
    // Order of edges: a>b, b>a (red), a.b_id.line (table -> ref).
    assert_eq!(line_colors(""), ["#5f6b85", "#d02940", "#5f6b85"]);
    assert_eq!(
        line_colors("edge_color = \"neutral\""),
        ["#5f6b85", "#d02940", "#5f6b85"]
    );
    assert_eq!(
        line_colors("edge_color = \"target\""),
        ["#ed6f14", "#d02940", "#ed6f14"]
    );
    assert_eq!(
        line_colors("edge_color = \"source\""),
        ["#1e79ff", "#d02940", "#1e79ff"]
    );

    let bad = base.replace("EDGE_COLOR", "edge_color = \"both\"");
    let out = checked(&bad);
    assert!(!out.report.ok());
    assert_eq!(codes(&out.report), ["S013"]);
}

#[test]
fn distributor_bar_paints_neutral_up_to_each_child_turn_on_multi_colour_fork() {
    // Three children in different colours: two on one side of the parent, one on the other.
    let source = r#"[figure]
areas = """
.    top  .    .
left mid  right .
"""

[box.top]
label = "Choose?"
shape = "hexagon"

[box.left]
label = "Left"
[box.mid]
label = "Middle"
[box.right]
label = "Right"

[[edge]]
from = "top"
to = "left"
label = "one"
color = "orange"

[[edge]]
from = "top"
to = "mid"
label = "two"
color = "red"

[[edge]]
from = "top"
to = "right"
label = "three"
color = "blue"
"#;

    let plan = plan_json(source);
    let lines: Vec<&Value> = plan["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["draw"] == "line")
        .collect();
    assert_eq!(lines.len(), 3);
    for line in &lines {
        let shared = line["shared"].as_array().unwrap();
        assert_eq!(shared.len(), 1, "{line}");
        assert_eq!(shared[0]["end"], "from");
        assert_eq!(shared[0]["color"], "#5f6b85");
        let until = shared[0]["until"].as_array().unwrap();
        let pts = line["points"].as_array().unwrap();
        if pts.len() == 4 {
            // Bent branch: `until` lies on the horizontal distributor bar (y == pts[1][1])
            // right before the child's turn at pts[2][0], NOT on leg 0.
            assert_eq!(
                until[1], pts[1][1],
                "until should sit on distributor bar: {line}"
            );
            let ux = until[0].as_f64().unwrap();
            let p2x = pts[2][0].as_f64().unwrap();
            assert!(
                (ux - p2x).abs() <= 10.0,
                "until x={ux} should reach near child turn x={p2x}: {line}"
            );
            // Branch label sits on leg 3 (the drop leg, 1-based).
            let label = &line["text"][0];
            assert_eq!(label["on"]["leg"], 3, "label should be on drop leg: {line}");
        }
    }
}

#[test]
fn birds_showcase_draws_cleanly_without_trunk_or_from_port() {
    let source = include_str!("../../../gallery/showcase/birds.toml");
    assert!(
        !source.contains("trunk ="),
        "birds.toml should need no trunk"
    );
    assert!(
        !source.contains("from_port ="),
        "birds.toml should need no from_port"
    );
    let out = checked(source);
    assert!(out.report.ok(), "{:#}", json(&out.report));
    assert!(
        out.report
            .findings()
            .diagnostics
            .iter()
            .all(|d| d.code().is_reading_rule()),
        "{:#}",
        json(&out.report)
    );
    let report = json(&out.report);
    let routes = report["geometry"]["routes"].as_array().unwrap();
    // Every one of the 9 edges belongs to one of the four decision forks.
    assert_eq!(routes.len(), 9);
    for route in routes {
        assert!(
            route.get("stem").and_then(Value::as_str).is_some(),
            "expected fork stem on {route}"
        );
    }
}

#[test]
fn key_draws_all_swatch_kinds_wraps_without_widening_and_emits_plan_steps() {
    let base = r##"[figure]
title = "Roasting a batch"
areas = """
sort  roast    taste  pack
.     profile  .      .
"""

[colors]
ember = "#B4530F"

[box.sort]
label = "Sort"
shape = "circle"
[box.roast]
label = "Roast"
color = "ember"
[box.profile]
label = "Profile"
border = "dashed"
[box.taste]
label = "Taste?"
shape = "hexagon"
[box.pack]
label = "Pack"
color = "jade"

[[edge]]
from = "sort"
to = "roast"
[[edge]]
from = "roast"
to = "taste"
[[edge]]
from = "taste"
to = "pack"
label = "good"
[[edge]]
from = "taste"
to = "profile"
label = "too dark"
color = "red"
style = "dashed"
[[edge]]
from = "profile"
to = "roast"
style = "dotted"
"##;

    let without_key = checked(base);
    assert!(without_key.report.ok());
    let base_width = without_key.report.run().canvas.unwrap().width;
    let base_height = without_key.report.run().canvas.unwrap().height;

    let with_key = format!(
        r#"{base}
[[key]]
color = "ember"
label = "Heated stage in the roaster"
[[key]]
color = "jade"
label = "Ready to ship to shops"
[[key]]
border = "dashed"
label = "Updated on rework pass"
[[key]]
shape = "hexagon"
label = "Quality decision point"
[[key]]
shape = "circle"
label = "Start of the batch"
[[key]]
style = "solid"
label = "Normal flow"
[[key]]
color = "red"
style = "dashed"
label = "Rework route"
[[key]]
style = "dotted"
label = "Feedback adjustment"
"#
    );

    for theme in ["light", "dark"] {
        let out = run(
            "figure.toml",
            with_key.as_bytes(),
            None,
            &Options {
                theme,
                want: Want::Png {
                    width: Some(830),
                    scale: Scale::ONE,
                    upscale: false,
                },
                geometry: true,
            },
        );
        assert!(out.report.ok(), "{theme}: {:#}", json(&out.report));
        assert!(out.artifact.is_some());
        let canvas = out.report.run().canvas.unwrap();
        // The key wraps into rows and never widens the canvas.
        assert_eq!(canvas.width, base_width);
        assert!(canvas.height > base_height);
    }

    // Plan emits box, line (from/to null) and text steps for the key entries.
    let plan = plan_json(&with_key);
    let steps = plan["steps"].as_array().unwrap();
    let key_boxes = steps
        .iter()
        .filter(|s| s["draw"] == "box" && s["id"].as_str().is_some_and(|id| id.starts_with("key[")))
        .count();
    let key_lines: Vec<&Value> = steps
        .iter()
        .filter(|s| {
            s["draw"] == "line" && s["id"].as_str().is_some_and(|id| id.starts_with("key["))
        })
        .collect();
    let key_texts = steps
        .iter()
        .filter(|s| {
            s["draw"] == "text" && s["id"].as_str().is_some_and(|id| id.starts_with("key["))
        })
        .count();
    assert_eq!(key_boxes, 5);
    assert_eq!(key_lines.len(), 3);
    for line in key_lines {
        assert!(line["from"].is_null());
        assert!(line["to"].is_null());
    }
    assert_eq!(key_texts, 8);
}

#[test]
fn key_source_validation_refuses_bad_forms_and_wrong_figure_kinds() {
    let base = "[figure]\nareas = \"a b\"\n[box.a]\n[box.b]\n[[edge]]\nfrom = \"a\"\nto = \"b\"\n";

    // Empty criteria.
    let empty = format!("{base}[[key]]\nlabel = \"Nothing\"\n");
    assert_eq!(codes(&checked(&empty).report), ["S013"]);

    // shape = "text" is refused.
    let text_shape = format!("{base}[[key]]\nshape = \"text\"\nlabel = \"Words\"\n");
    assert_eq!(codes(&checked(&text_shape).report), ["S013"]);

    // style combined with border or shape is refused.
    let combo =
        format!("{base}[[key]]\nstyle = \"dashed\"\nborder = \"dashed\"\nlabel = \"Both\"\n");
    assert_eq!(codes(&checked(&combo).report), ["S013"]);

    // Blank label is refused.
    let blank = format!("{base}[[key]]\ncolor = \"blue\"\nlabel = \"   \"\n");
    assert_eq!(codes(&checked(&blank).report), ["S013"]);

    // [[key]] beside [chart.*] is refused with S003.
    let chart = "[figure]\ntitle = \"C\"\n[chart.c]\ndata = { x = [1, 2], y = [1, 2] }\nx = \"x\"\nseries = [{ column = \"y\" }]\n[[key]]\ncolor = \"blue\"\nlabel = \"No\"\n";
    assert!(codes(&checked(chart).report).contains(&"S003".to_owned()));

    // [[key]] beside [sequence] is refused with S003.
    let seq = "[figure]\ntitle = \"S\"\n[sequence]\nlifelines = [\"a\", \"b\"]\nsteps = \"a -> b: hi\"\n[[key]]\ncolor = \"blue\"\nlabel = \"No\"\n";
    assert!(codes(&checked(seq).report).contains(&"S003".to_owned()));
}

#[test]
fn unused_key_fails_with_a002_offers_tried_removal_and_tympan_fix_applies_it() {
    let source = r#"[figure]
areas = "a b"

[box.a]
label = "Alpha"
color = "blue"

[box.b]
label = "Beta"

[[edge]]
from = "a"
to = "b"
color = "red"

[[key]]
color = "blue"
label = "Used box"

[[key]]
color = "red"
label = "Edge only"

[[key]]
style = "dashed"
label = "Dashed line"
"#;

    let out = checked(source);
    assert!(!out.report.ok());
    assert!(out.artifact.is_none(), "A002 must never write an artifact");
    assert_eq!(codes(&out.report), ["A002", "A002"]);
    assert_eq!(Code::A002.class().exit_status(), 1);

    // Every A002 offers a tried removal fix.
    for diag in out.report.findings().diagnostics.as_slice() {
        assert_eq!(diag.code(), Code::A002);
        assert_eq!(diag.fixes.len(), 1, "{diag:?}");
        let edited = apply(source, diag.fixes[0].edits()).expect("valid edit");
        let after = checked(&edited);
        assert_eq!(codes(&after.report), ["A002"]);
    }

    // `tympan fix` removes both unused [[key]] tables and lists them under `applied`.
    let fixed = fix(
        "figure.toml",
        source.as_bytes(),
        None,
        &NoData,
        &FixOptions {
            check: Options {
                theme: "",
                want: Want::ReportOnly,
                geometry: false,
            },
            codes: Vec::new(),
            pick: None,
            dry_run: true,
        },
    );
    assert!(fixed.report.ok(), "{:#}", json(&fixed.report));
    let fixed_json = json(&fixed.report);
    let applied = fixed_json["applied"].as_array().unwrap();
    assert_eq!(applied.len(), 2, "{applied:?}");
    assert!(applied.iter().all(|f| f["code"] == "A002"));
    let rewritten = fixed.source.expect("rewritten source");
    assert!(rewritten.contains("Used box"));
    assert!(!rewritten.contains("Edge only"));
    assert!(!rewritten.contains("Dashed line"));
}
