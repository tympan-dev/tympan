//! End-to-end `0.10.0` regression tests covering `#430`–`#436`:
//! - `#430`/`#431`: Certified curve clearance (`G006`/`G007`/`G008`), exact de Casteljau curve
//!   label placement, aspect-aware Hobby/Hermite cubics, and proved `direct_incidence_cone_ok`.
//! - `#432`/`#433`/`#434`: `slots` modular width snapping & `W/H >= 0.72` floor, multi-slot QP
//!   spring alignment (eliminating the `32u` Z-jog on `foundry.toml`).
//! - `#435`/`#436`: Nine-slice adaptive scallop `cloud-backdrop` envelope, OKLab auto-docked
//!   framed floating `[key]` card (`title`, `surface = "card"`, `columns = 2`), and `slots`
//!   pill padding + `1u` footer hairline divider rule.

use tympan_engine::{Options, Want, run, run_drawing};
use tympan_model::chart::NoData;
use tympan_model::drawing::OpKind;

#[test]
fn foundry_showcase_passes_010_kernel_curves_scallop_and_framed_floating_key() {
    let src = include_str!("../../../gallery/showcase/foundry.toml");
    let opts = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let (outcome, checked) = run_drawing("foundry.toml", src.as_bytes(), None, &NoData, &opts);
    assert!(
        outcome.report.ok(),
        "expected foundry.toml to pass all 0.10.0 checks cleanly, diagnostics: {:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    let checked = checked.expect("ok report must produce CheckedDrawing");
    let svg = outcome.artifact.expect("must emit SVG");
    let svg_str = std::str::from_utf8(&svg).expect("valid utf8");

    // 1. Floating [key] with title + columns = 2 emits a docked framed card rect.
    let has_framed_key_card = checked
        .drawing
        .ops
        .iter()
        .any(|op| matches!(op.kind, OpKind::Rect { rect, .. } if rect.y0 > 180 * 1024));
    assert!(
        has_framed_key_card,
        "floating [key] card must be docked as a framed card rect"
    );
    assert!(svg_str.contains("<svg"), "must emit valid SVG");

    // 2. Certified curves + footer hairline rule + adaptive scallop backdrop are all emitted.
    let has_curve = checked
        .drawing
        .ops
        .iter()
        .any(|op| matches!(op.kind, OpKind::Curve { .. }));
    let has_hairline = checked
        .drawing
        .ops
        .iter()
        .any(|op| matches!(op.kind, OpKind::Rule { width: 1024, .. }));
    let has_scallop = checked.drawing.ops.iter().any(|op| {
        matches!(
            &op.kind,
            OpKind::Symbol { shapes, .. }
                if shapes.iter().any(|s| s.path.len() >= 10)
        )
    });
    assert!(has_curve, "must emit certified OpKind::Curve");
    assert!(
        has_hairline,
        "slots footer must emit 1u (1024 sub-unit) hairline divider rule"
    );
    assert!(
        has_scallop,
        "cloud-backdrop zone must emit nine-slice adaptive scallop path"
    );
}

#[test]
fn herbarium_and_signalbox_showcases_pass_all_010_checks() {
    let opts = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    for (name, src) in [
        (
            "herbarium.toml",
            include_str!("../../../gallery/showcase/herbarium.toml"),
        ),
        (
            "signalbox.toml",
            include_str!("../../../gallery/showcase/signalbox.toml"),
        ),
    ] {
        let out = run(name, src.as_bytes(), None, &opts);
        assert!(
            out.report.ok(),
            "{name} failed 0.10.0 checks: {:?}",
            out.report.findings().diagnostics.as_slice()
        );
    }
}

#[test]
fn multi_slot_edges_stay_straight_with_row_scoped_springs() {
    let src = r#"
[figure]
areas = """
  a  hub
  b  hub
"""
flow = "right"
row_gap = 16
edges = '''
  a -> hub.top: "first"
  b -> hub.bot: "second"
'''

[box.a]
label = "Alpha"

[box.b]
label = "Beta"

[box.hub]
label = "Dispatch"
footer = "four ports"
slots = '''
  top: "Top lane" [meta = "p0"]
  m1: "Middle one" [meta = "p1"]
  m2: "Middle two" [meta = "p2"]
  bot: "Bottom lane" [meta = "p3"]
'''
"#;
    let opts = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let (outcome, checked) = run_drawing("multi_slot.toml", src.as_bytes(), None, &NoData, &opts);
    assert!(
        outcome.report.ok(),
        "multi-slot figure must pass cleanly: {:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    let checked = checked.expect("checked drawing");
    // Both straight routes from a and b into distinct slot rows of hub should be 2-point straight lines!
    let route_point_counts: Vec<usize> = checked
        .drawing
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Route { points, .. } => Some(points.len()),
            _ => None,
        })
        .collect();
    assert_eq!(
        route_point_counts,
        vec![2, 2],
        "expected both multi-slot edges to be straight 2-point routes without Z-jog"
    );
}
