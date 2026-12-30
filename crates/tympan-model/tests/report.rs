//! The bytes of `tympan.report/v1`: reports are diffed, so they are asserted exactly.

use tympan_kernel::Rect;
use tympan_model::diag::{
    Artifact, Class, Code, Diagnostic, Edit, EditOp, Fix, Format, Geometry, KitInfo, Location,
    PlacedItem, Report, RunInfo, Severity, Size, Subject, Units,
};
use tympan_model::span::{LineIndex, Span};

const GOLDEN: &str = r#"{
  "schema": "tympan.report/v1",
  "tympan": "0.1.0",
  "ok": false,
  "sound": false,
  "clean": false,
  "figure": "readings.toml",
  "kit": {
    "name": "tympan",
    "theme": "light",
    "digest": "sha256:..."
  },
  "canvas": {
    "width": 1184,
    "height": 412
  },
  "counts": {
    "error": 1,
    "warning": 0,
    "excused": 0
  },
  "diagnostics": [
    {
      "code": "G004",
      "slug": "label-overflow",
      "severity": "error",
      "blocks": true,
      "message": "The label of edge[3] is 41.5 units wider than the gap it sits in.",
      "subjects": [
        {
          "id": "edge[3]",
          "path": "edge[3].label",
          "file": "readings.toml",
          "line": 58,
          "column": 9,
          "span": [
            1204,
            1214
          ]
        }
      ],
      "measurements": {
        "ink_width": 131.5,
        "slot_width": 90,
        "overflow_x": 41.5,
        "overflow_y": 0
      },
      "cause": null,
      "fixes": [
        {
          "title": "Widen the column gap after 'validate' to 138",
          "edits": [
            {
              "path": "figure.column_gap",
              "op": "set",
              "old": "40",
              "value": "138",
              "line": 6,
              "span": [
                120,
                122
              ],
              "text": "138"
            }
          ],
          "tried": true,
          "result": {
            "ok": true,
            "errors": 0,
            "canvas": {
              "width": 1232,
              "height": 412
            }
          }
        }
      ]
    }
  ],
  "excused": [],
  "artifacts": [],
  "reading": null
}"#;

fn units(scene: i32) -> Units {
    Units(scene * 1024)
}

fn size(width: i32, height: i32) -> Size {
    Size {
        width: units(width),
        height: units(height),
    }
}

fn run_info() -> RunInfo {
    RunInfo {
        tympan: "0.1.0".into(),
        figure: "readings.toml".into(),
        kit: Some(KitInfo {
            name: "tympan".into(),
            theme: "light".into(),
            digest: "sha256:...".into(),
        }),
        canvas: Some(size(1184, 412)),
    }
}

/// A source whose byte 1204 is line 58, column 9.
fn lines() -> LineIndex {
    let mut text = "x\n".repeat(56);
    text.push_str(&"x".repeat(1204 - 8 - text.len() - 1));
    text.push('\n');
    text.push_str("label = \"rejected\"\n");
    LineIndex::new(&text)
}

fn overflow() -> Diagnostic {
    let mut d = Diagnostic::new(
        Code::G004,
        "The label of edge[3] is 41.5 units wider than the gap it sits in.",
    );
    d.subjects.push(Subject {
        id: Some("edge[3]".into()),
        path: Some("edge[3].label".into()),
        file: "readings.toml".into(),
        location: Some(Location::new(&lines(), Span::new(1204, 1214))),
    });
    d.measurements.set("ink_width", Units(131 * 1024 + 512));
    d.measurements.set("slot_width", units(90));
    d.measurements.set("overflow_x", Units(41 * 1024 + 512));
    d.measurements.set("overflow_y", units(0));
    d.fixes.push(Fix::tried(
        "Widen the column gap after 'validate' to 138",
        vec![Edit {
            path: "figure.column_gap".into(),
            op: EditOp::Set,
            old: Some("40".into()),
            value: Some("138".into()),
            line: 6,
            span: Span::new(120, 122),
            text: "138".into(),
            file: None,
        }],
        0,
        Some(size(1232, 412)),
    ));
    d
}

fn slug(code: Code) -> String {
    match code {
        Code::G004 => "label-overflow",
        _ => "other",
    }
    .into()
}

fn artifact() -> Artifact {
    Artifact {
        path: "readings.svg".into(),
        format: Format::Svg,
        width: units(1184),
        height: units(412),
        clamped_from: None,
        shown: None,
        left_out: None,
    }
}

#[test]
fn the_report_of_the_rfc_is_these_bytes() {
    let report = Report::new(run_info(), vec![overflow()], slug);
    assert_eq!(serde_json::to_string_pretty(&report).unwrap(), GOLDEN);
}

#[test]
fn a_failed_report_takes_no_artifact() {
    let mut report = Report::new(run_info(), vec![overflow()], slug);
    assert!(!report.add_artifact(artifact()));
    assert!(report.artifacts().is_empty());

    let mut report = Report::new(run_info(), Vec::new(), slug);
    assert!(report.ok());
    assert!(report.add_artifact(artifact()));
    assert_eq!(report.artifacts(), [artifact()]);
}

#[test]
fn amending_the_findings_decides_the_verdict_again_and_cannot_lift_an_error() {
    let mut report = Report::new(run_info(), vec![overflow()], slug);
    report.amend(|found| {
        found.retain_warnings(|_| false);
        found.excuse(Vec::new(), slug);
    });
    assert_eq!(report.findings().counts.error, 1);
    assert!(!report.ok() && !report.sound() && !report.clean());
    assert!(!report.add_artifact(artifact()));

    // A promoted reading rule blocks, though it is a warning: the verdict follows it in.
    let mut report = Report::new(run_info(), Vec::new(), slug);
    let mut blocking = Diagnostic::new(Code::W022, "A line turns away.");
    blocking.blocks = true;
    report.amend(|found| found.add_warnings(&[blocking], "dark"));
    assert!(!report.ok() && report.sound() && !report.clean());
    assert!(!report.add_artifact(artifact()));
}

#[test]
fn ok_needs_a_scene_and_no_error() {
    let warning = Diagnostic::new(Code::W001, "Two edges cross.");
    assert!(Report::new(run_info(), vec![warning], slug).ok());
    let mut unchecked = run_info();
    unchecked.canvas = None;
    assert!(!Report::new(unchecked, Vec::new(), slug).ok());
}

#[test]
fn diagnostics_sort_by_severity_then_position_then_code() {
    let at = |code, start: usize| {
        let mut d = Diagnostic::new(code, "x");
        d.subjects.push(Subject {
            id: None,
            path: None,
            file: "a.toml".into(),
            location: Some(Location::new(
                &LineIndex::new("abcdef"),
                Span::new(start, start),
            )),
        });
        d
    };
    let report = Report::new(
        run_info(),
        vec![
            at(Code::W001, 0),
            at(Code::G005, 3),
            at(Code::G006, 1),
            at(Code::G003, 3),
            Diagnostic::new(Code::I001, "x"),
        ],
        slug,
    );
    let order: Vec<String> = report
        .findings()
        .diagnostics
        .iter()
        .map(|d| d.code().to_string())
        .collect();
    assert_eq!(order, ["I001", "G006", "G003", "G005", "W001"]);
    assert_eq!(
        (
            report.findings().counts.error,
            report.findings().counts.warning
        ),
        (4, 1)
    );
}

#[test]
fn numbers_are_exact_scene_units() {
    let json = |v: i32| serde_json::to_string(&Units(v)).unwrap();
    assert_eq!(json(41 * 1024 + 512), "41.5");
    assert_eq!(json(1), "0.0009765625");
    assert_eq!(json(-1), "-0.0009765625");
    assert_eq!(json(90 * 1024), "90");
    assert_eq!(json(0), "0");
    assert_eq!(json(i32::MAX), "2097151.9990234375");
    assert_eq!(json(i32::MIN), "-2097152");
}

#[test]
fn absent_values_are_null_and_geometry_is_left_out() {
    let mut d = Diagnostic::new(Code::S002, "Not TOML.");
    d.subjects.push(Subject {
        id: None,
        path: None,
        file: "a.toml".into(),
        location: None,
    });
    let mut run = run_info();
    run.kit = None;
    run.canvas = None;
    let mut report = Report::new(run, vec![d], slug);
    let json = serde_json::to_string(&report).unwrap();
    assert!(json.contains(r#""kit":null,"canvas":null"#), "{json}");
    assert!(
        json.contains(
            r#"{"id":null,"path":null,"file":"a.toml","line":null,"column":null,"span":null}"#
        ),
        "{json}"
    );
    assert!(
        json.ends_with(r#""artifacts":[],"reading":null}"#),
        "{json}"
    );

    report.content.geometry = Some(Geometry {
        items: vec![PlacedItem {
            id: "badge".into(),
            role: "box",
            rect: Rect::new(1024, 0, 3072, 512).unwrap().into(),
            slot: None,
            border: None,
        }],
        routes: Vec::new(),
        grids: Vec::new(),
    });
    let json = serde_json::to_string(&report).unwrap();
    assert!(
        json.ends_with(
            r#""reading":null,"geometry":{"items":[{"id":"badge","role":"box","rect":{"x":1,"y":0,"width":2,"height":0.5},"slot":null}],"routes":[],"grids":[]}}"#
        ),
        "{json}"
    );
}

#[test]
fn a_code_is_a_class_letter_and_three_digits() {
    for good in ["S001", "G012", "A001", "W004", "X002", "I001", "K999"] {
        assert_eq!(Code::parse(good).unwrap().to_string(), good);
    }
    for bad in [
        "", "G", "G1", "G0001", "g001", "Q001", "G000", "G+01", "G00x", "é001",
    ] {
        assert_eq!(Code::parse(bad), None, "{bad}");
    }
}

#[test]
fn the_reserved_codes_are_unique_and_only_taste_warns() {
    let mut seen = Code::RESERVED.to_vec();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), Code::RESERVED.len());
    for &code in Code::RESERVED {
        assert_eq!(Code::parse(&code.to_string()), Some(code));
        let warns = code.class() == Class::Taste;
        assert_eq!(code.class().severity() == Severity::Warning, warns);
    }
}
