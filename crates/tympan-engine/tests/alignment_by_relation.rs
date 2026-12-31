//! Integration and finish-line tests for global constraint-based placement and symmetric
//! `align_with` (#391, `docs/rfcs/2026-12-27-alignment-by-relation.md`).

use std::fs;
use std::path::{Path, PathBuf};
use tympan_model::scale::Scale;

use serde_json::Value;
use tympan_engine::fixes::apply;
use tympan_engine::{Code, Options, Want, report, run, run_with};
use tympan_model::chart::NoData;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn check(source: &str) -> (tympan_engine::Report, Value) {
    let options = Options {
        theme: "light",
        want: Want::Check {
            width: None,
            scale: Scale::ONE,
            upscale: false,
            plan: false,
        },
        geometry: true,
    };
    let rep = run("figure.toml", source.as_bytes(), None, &options).report;
    let encoded = report::encode(&rep);
    let json = serde_json::from_slice(&encoded).unwrap();
    (rep, json)
}

fn box_rect(json: &Value, id: &str) -> (f64, f64, f64, f64) {
    let item = json["geometry"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["role"] == "box" && i["id"] == id)
        .unwrap_or_else(|| panic!("box '{id}' not found"));
    let r = &item["rect"];
    (
        r["x"].as_f64().unwrap(),
        r["y"].as_f64().unwrap(),
        r["width"].as_f64().unwrap(),
        r["height"].as_f64().unwrap(),
    )
}

fn edge_legs(json: &Value) -> Vec<(String, usize)> {
    json["geometry"]["routes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let pts = r["points"].as_array().unwrap().len();
            (r["id"].as_str().unwrap().to_owned(), pts.saturating_sub(1))
        })
        .collect()
}

#[test]
fn observatory_has_no_offsets_or_min_heights_and_zero_stepped_edges() {
    let path = root().join("gallery/showcase/observatory.toml");
    let source = fs::read_to_string(&path).unwrap();
    assert!(
        !source.contains("offset ="),
        "observatory.toml must not contain hand offset overrides"
    );
    assert!(
        !source.contains("min_height ="),
        "observatory.toml must not contain hand min_height overrides"
    );

    let (report, json) = check(&source);
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    assert_eq!(report.findings().counts.error, 0);
    let non_reading: Vec<_> = report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| !d.code().is_reading_rule() || d.code() == Code::W028)
        .collect();
    assert!(non_reading.is_empty(), "{non_reading:?}");

    let legs = edge_legs(&json);
    assert_eq!(legs.len(), 10);
    for (id, count) in &legs {
        if id == "mast>scheduler" {
            // Explicit from_port = "w", to_port = "n": clean 2-leg elbow.
            assert_eq!(*count, 2, "{id} should be a 2-leg elbow");
        } else {
            assert_eq!(
                *count, 1,
                "{id} should be dead straight (1 leg), got {count}"
            );
        }
    }

    // Renaming "Scheduler" to "Night-sky target scheduler" must add zero bends.
    let renamed = source.replace(
        "label = \"Scheduler\"",
        "label = \"Night-sky target scheduler\"",
    );
    assert_ne!(renamed, source);
    let (renamed_report, renamed_json) = check(&renamed);
    assert!(
        renamed_report.ok(),
        "{:?}",
        renamed_report.findings().diagnostics.as_slice()
    );
    assert_eq!(renamed_report.findings().counts.error, 0);
    let non_reading: Vec<_> = renamed_report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| !d.code().is_reading_rule() || d.code() == Code::W028)
        .collect();
    assert!(non_reading.is_empty(), "{non_reading:?}");
    assert_eq!(edge_legs(&renamed_json), legs);
}

#[test]
fn bakery_delivery_bicycle_to_quay_cafe_is_dead_straight() {
    let path = root().join("gallery/showcase/bakery.toml");
    let source = fs::read_to_string(&path).unwrap();
    let (report, json) = check(&source);
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    let legs = edge_legs(&json);
    let bicycle_to_cafe = legs
        .iter()
        .find(|(id, _)| id == "bicycle>cafe")
        .expect("bicycle>cafe edge");
    assert_eq!(
        bicycle_to_cafe.1, 1,
        "Delivery bicycle -> Quay café must be straight (1 leg)"
    );
}

#[test]
fn hive_auto_aligns_and_explicit_align_with_holds_symmetrically() {
    let path = root().join("crates/tympan-engine/tests/fixtures/hive.toml");
    let source = fs::read_to_string(&path).unwrap();
    let (report, json) = check(&source);
    assert!(
        report.ok(),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );
    assert!(
        report
            .findings()
            .diagnostics
            .iter()
            .all(|d| d.code().is_reading_rule()),
        "{:?}",
        report.findings().diagnostics.as_slice()
    );

    let (fx, _, fw, _) = box_rect(&json, "frames");
    let (sx, _, sw, _) = box_rect(&json, "spinner");
    assert!(
        ((fx + fw / 2.0) - (sx + sw / 2.0)).abs() <= 0.5,
        "frames cx={} vs spinner cx={}",
        fx + fw / 2.0,
        sx + sw / 2.0
    );
    assert_eq!(edge_legs(&json), vec![("frames>spinner".to_owned(), 1)]);

    // Explicit symmetric align_with holds even with no edge connecting the boxes.
    let no_edge_explicit = "\
[figure]
areas = \"\"\"
yard
shed
\"\"\"
[box]
yard = { label = \"Bee yard\", heading = \"nw\", areas = \"hives frames\" }
shed = { label = \"Honey shed\", heading = \"nw\", areas = \"jars spinner\" }
hives = { label = \"Hives\" }
frames = { label = \"Full frames\" }
jars = { label = \"Jars on the shelf\" }
spinner = { label = \"Spinner\", align_with = { x = \"frames\" } }
";
    let (report2, json2) = check(no_edge_explicit);
    assert!(
        report2.ok(),
        "{:?}",
        report2.findings().diagnostics.as_slice()
    );
    assert!(
        report2
            .findings()
            .diagnostics
            .iter()
            .all(|d| d.code().is_reading_rule()),
        "{:?}",
        report2.findings().diagnostics.as_slice()
    );
    let (fx2, _, fw2, _) = box_rect(&json2, "frames");
    let (sx2, _, sw2, _) = box_rect(&json2, "spinner");
    assert!(
        ((fx2 + fw2 / 2.0) - (sx2 + sw2 / 2.0)).abs() <= 0.5,
        "explicit align_with: frames cx={} vs spinner cx={}",
        fx2 + fw2 / 2.0,
        sx2 + sw2 / 2.0
    );
}

#[test]
fn align_with_validation_and_conflicts() {
    let base = "\
[figure]
areas = \"a b\"
[box.a]
label = \"Alpha\"
[box.b]
label = \"Beta\"
";

    // Unknown target -> S012
    let unknown = format!("{base}align_with = {{ x = \"ghost\" }}\n");
    let (r, _) = check(&unknown);
    assert!(!r.ok());
    assert_eq!(r.findings().diagnostics[0].code(), Code::S012);

    // Self-alignment -> S013
    let self_ref = format!("{base}align_with = {{ x = \"b\" }}\n");
    let (r, _) = check(&self_ref);
    assert!(!r.ok());
    assert_eq!(r.findings().diagnostics[0].code(), Code::S013);

    // Empty table -> S013
    let empty = format!("{base}align_with = {{}}\n");
    let (r, _) = check(&empty);
    assert!(!r.ok());
    assert_eq!(r.findings().diagnostics[0].code(), Code::S013);

    // Conflict with offset -> S013 naming conflicting line
    let with_offset = format!("{base}offset = [10, 0]\nalign_with = {{ x = \"a\" }}\n");
    let (r, _) = check(&with_offset);
    assert!(!r.ok());
    assert_eq!(r.findings().diagnostics[0].code(), Code::S013);
    assert!(
        r.findings().diagnostics[0].message.contains("line 7"),
        "{}",
        r.findings().diagnostics[0].message
    );

    // Conflict with align on same axis -> S013 naming conflicting line
    let with_align =
        format!("{base}align = [\"start\", \"center\"]\nalign_with = {{ x = \"a\" }}\n");
    let (r, _) = check(&with_align);
    assert!(!r.ok());
    assert_eq!(r.findings().diagnostics[0].code(), Code::S013);
    assert!(
        r.findings().diagnostics[0].message.contains("line 7"),
        "{}",
        r.findings().diagnostics[0].message
    );

    // Non-conflicting align on the OTHER axis succeeds
    let other_axis =
        format!("{base}align = [\"start\", \"center\"]\nalign_with = {{ y = \"a\" }}\n");
    let (r, _) = check(&other_axis);
    assert!(r.ok(), "{:?}", r.findings().diagnostics.as_slice());
}

#[test]
fn unsatisfiable_align_with_reports_g010_naming_conflicting_boxes() {
    // Two boxes side-by-side in the same row cannot share the same horizontal centre.
    let impossible = "\
[figure]
areas = \"a b\"
[box.a]
label = \"Alpha\"
[box.b]
label = \"Beta\"
align_with = { x = \"a\" }
";
    let (r, _) = check(impossible);
    assert!(!r.ok());
    assert_eq!(r.findings().diagnostics[0].code(), Code::G010);
    let msg = &r.findings().diagnostics[0].message;
    assert!(
        msg.contains("'a'") && msg.contains("'b'"),
        "expected conflicting boxes in G010 message: {msg}"
    );
}

#[test]
fn w006_and_w017_offer_align_with_never_pixel_offsets() {
    // W006: stepped edge from pinned start/end alignment -> offers align_with, not offset.
    let w006_src = "\
[figure]
areas = \"\"\"
a b tall
\"\"\"
[box.tall]
label = \"One\\nTwo\\nThree\\nFour\\nFive\"
[box.a]
label = \"Left\"
align = [\"center\", \"start\"]
[box.b]
label = \"Right\"
align = [\"center\", \"end\"]
[[edge]]
from = \"a\"
to = \"b\"
";
    let (r, _) = check(w006_src);
    let w028 = r
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::W028)
        .expect("expected W028");
    assert!(!w028.fixes.is_empty(), "expected tried fix on W028");
    assert!(
        w028.message.contains("align_with"),
        "W028 should recommend align_with: {}",
        w028.message
    );
    assert!(
        !w028.message.contains("offset"),
        "W028 must never recommend offset: {}",
        w028.message
    );
    for fix in &w028.fixes {
        assert!(
            fix.title().contains("align_with") && !fix.title().contains("offset"),
            "unexpected W028 fix title: {}",
            fix.title()
        );
    }
    let fixed = apply(w006_src, w028.fixes[0].edits()).unwrap();
    let (after, _) = check(&fixed);
    assert!(after.ok(), "{:?}", after.findings().diagnostics.as_slice());
    assert!(
        !after
            .findings()
            .diagnostics
            .iter()
            .any(|d| d.code() == Code::W028),
        "W028 should be gone after applying align_with fix"
    );

    // W017: off-centre straight edge -> offers align_with, not offset.
    let w017_src = "\
[figure]
padding = 80
areas = \"\"\"
camera
frames
\"\"\"
[box.camera]
label = \"Camera\"
width = 160
[box.frames]
label = \"Raw frames\"
width = 160
offset = [20, 0]
[[edge]]
from = \"camera\"
to = \"frames\"
";
    let (r2, _) = check(w017_src);
    let w017 = r2
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::W017)
        .expect("expected W017");
    assert!(!w017.fixes.is_empty(), "expected tried fix on W017");
    assert!(
        w017.message.contains("align_with") && !w017.message.contains("offset"),
        "W017 should recommend align_with: {}",
        w017.message
    );
    let fixed2 = apply(w017_src, w017.fixes[0].edits()).unwrap();
    let (after2, _) = check(&fixed2);
    assert!(
        after2.ok(),
        "{:?}",
        after2.findings().diagnostics.as_slice()
    );
    assert!(
        !after2
            .findings()
            .diagnostics
            .iter()
            .any(|d| d.code() == Code::W017),
        "W017 should be gone after applying align_with fix"
    );
}

#[test]
fn w027_reports_redundant_and_replaceable_offsets_with_tried_fixes() {
    // 1. Redundant offset (fixture) -> W027 with removal fix.
    let path = root().join("crates/tympan-engine/tests/fixtures/w027-replaceable-offset.toml");
    let source = fs::read_to_string(&path).unwrap();
    let (r, _) = check(&source);
    assert!(r.ok());
    let w027 = r
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::W027)
        .expect("expected W027 on redundant offset");
    assert_eq!(w027.fixes.len(), 1);
    let fixed = apply(&source, w027.fixes[0].edits()).unwrap();
    assert!(!fixed.contains("offset ="));
    let (after, _) = check(&fixed);
    assert!(after.ok());
    assert!(
        !after
            .findings()
            .diagnostics
            .iter()
            .any(|d| d.code() == Code::W027),
        "{:?}",
        after.findings().diagnostics.as_slice()
    );

    // 2. Non-zero offset that duplicates automatic global alignment -> W027 offers removal.
    let dup_auto = "\
[figure]
areas = \"\"\"
a b tall
\"\"\"
[box.tall]
label = \"One\\nTwo\\nThree\\nFour\\nFive\"
[box.a]
label = \"Left\"
align = [\"center\", \"start\"]
[box.b]
label = \"Right\"
offset = [0, -35]
[[edge]]
from = \"a\"
to = \"b\"
";
    let (r2, _) = check(dup_auto);
    assert!(r2.ok(), "{:?}", r2.findings().diagnostics.as_slice());
    let w027_2 = r2
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::W027)
        .expect("expected W027 when offset duplicates automatic alignment");
    assert_eq!(w027_2.fixes.len(), 1);
    let fixed2 = apply(dup_auto, w027_2.fixes[0].edits()).unwrap();
    let (after2, _) = check(&fixed2);
    assert!(after2.ok());
    assert!(
        !after2
            .findings()
            .diagnostics
            .iter()
            .any(|d| d.code() == Code::W027),
        "{:?}",
        after2.findings().diagnostics.as_slice()
    );

    // 3. Hand offset aligning two un-edged boxes -> W027 offers align_with replacement.
    let hand_align = "\
[figure]
areas = \"\"\"
a b tall
\"\"\"
[box.tall]
label = \"One\\nTwo\\nThree\\nFour\\nFive\"
[box.a]
label = \"Left\"
align = [\"center\", \"start\"]
[box.b]
label = \"Right\"
offset = [0, -35]
";
    let (r3, _) = check(hand_align);
    assert!(r3.ok(), "{:?}", r3.findings().diagnostics.as_slice());
    let w027_3 = r3
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::W027)
        .expect("expected W027 when hand offset aligns two boxes");
    assert_eq!(w027_3.fixes.len(), 1);
    assert!(
        w027_3.fixes[0].title().contains("align_with"),
        "expected align_with replacement fix, got: {}",
        w027_3.fixes[0].title()
    );
    let fixed3 = apply(hand_align, w027_3.fixes[0].edits()).unwrap();
    assert!(fixed3.contains("align_with = { y = \"a\" }"));
    assert!(!fixed3.contains("offset ="));
    let (after3, _) = check(&fixed3);
    assert!(after3.ok());
    assert!(
        !after3
            .findings()
            .diagnostics
            .iter()
            .any(|d| d.code() == Code::W027),
        "{:?}",
        after3.findings().diagnostics.as_slice()
    );

    // 4. Genuine visual offset that does not align with anything -> NO W027.
    let genuine = "\
[figure]
padding = 80
areas = \"a b\"
[box.a]
label = \"Alpha\"
[box.b]
label = \"Beta\"
offset = [0, 60]
";
    let (r4, _) = check(genuine);
    assert!(r4.ok());
    assert!(
        !r4.findings()
            .diagnostics
            .iter()
            .any(|d| d.code() == Code::W027),
        "non-alignment offset must not trigger W027: {:?}",
        r4.findings().diagnostics.as_slice()
    );
}

#[test]
fn fifty_box_multi_container_figure_places_cleanly_and_deterministically() {
    // 5 containers x 10 boxes = 50 boxes, with cross-container edges and explicit align_with.
    let mut src = String::from("[figure]\nareas = \"\"\"\nc0 c1 c2 c3 c4\n\"\"\"\n");
    for c in 0..5 {
        src.push_str(&format!(
            "[box.c{c}]\nlabel = \"Group {c}\"\nareas = \"\"\"\n"
        ));
        for r in 0..5 {
            src.push_str(&format!("b{c}_{r}_0 b{c}_{r}_1\n"));
        }
        src.push_str("\"\"\"\n");
        for r in 0..5 {
            for k in 0..2 {
                let extra = if c == 4 && r == 2 && k == 1 {
                    "align_with = { y = \"b0_2_0\" }\n"
                } else {
                    ""
                };
                src.push_str(&format!(
                    "[box.b{c}_{r}_{k}]\nlabel = \"Node {c}.{r}.{k}\"\n{extra}"
                ));
            }
        }
    }
    for c in 0..4 {
        for r in 0..5 {
            src.push_str(&format!(
                "[[edge]]\nfrom = \"b{c}_{r}_1\"\nto = \"b{}_{r}_0\"\n",
                c + 1
            ));
        }
    }
    let options = Options {
        theme: "light",
        want: Want::Svg,
        geometry: false,
    };
    let one = run_with("fifty.toml", src.as_bytes(), None, &NoData, &options);
    assert!(
        one.report.ok(),
        "{:?}",
        one.report.findings().diagnostics.as_slice()
    );
    let two = run_with("fifty.toml", src.as_bytes(), None, &NoData, &options);
    assert_eq!(
        one.artifact, two.artifact,
        "50-box SVG must be deterministic"
    );
}
