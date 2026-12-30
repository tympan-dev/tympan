//! The catalogue, the encoding and the schema.

use std::collections::BTreeSet;

use tympan_engine::catalogue::{CATALOGUE, explain, promoted, slug};
use tympan_engine::report::{build, encode};
use tympan_model::diag::Bounds;
use tympan_model::diag::KitInfo;
use tympan_model::diag::{
    Artifact, Code, Contrast, Diagnostic, Edit, EditOp, Fix, Format, Geometry, LeftOut, Nearest,
    NoPaper, PlacedBorder, PlacedGrid, PlacedItem, PlacedRoute, Ratio, RunInfo, Severity, Size,
    Units,
};
use tympan_model::span::Span;

mod report_schema_support;
use report_schema_support::validate;

fn codes() -> Vec<&'static str> {
    CATALOGUE
        .lines()
        .filter_map(|l| l.strip_prefix('[')?.strip_suffix(']'))
        .collect()
}

#[test]
fn every_line_of_the_catalogue_is_of_the_narrow_form() {
    let valid_keys = |code: Option<&str>, keys: &[&str]| {
        if keys.is_empty() {
            return true;
        }
        if keys == ["slug", "severity", "description"] {
            return true;
        }
        code.is_some_and(|c| c.starts_with('W'))
            && keys == ["slug", "severity", "description", "promoted"]
    };
    let mut keys = Vec::new();
    let mut current: Option<&str> = None;
    for line in CATALOGUE.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            assert!(valid_keys(current, &keys), "{current:?}: {keys:?}");
            let header = line.strip_prefix('[').and_then(|s| s.strip_suffix(']'));
            assert!(header.is_some(), "{line}");
            current = header;
            keys.clear();
            continue;
        }
        let (key, value) = line.split_once(" = ").unwrap();
        let inner = value.strip_prefix('"').and_then(|v| v.strip_suffix('"'));
        let inner = inner.unwrap();
        assert!(!inner.is_empty() && !inner.contains(['"', '\\']), "{line}");
        keys.push(key);
    }
    assert!(valid_keys(current, &keys), "{current:?}: {keys:?}");
    assert_eq!(promoted(Code::W022), Some("0.6.0"));
    assert_eq!(promoted(Code::W001), None);
    assert_eq!(promoted(Code::W025), None);
    assert_eq!(promoted(Code::W026), None);
    assert_eq!(slug(Code::W026), "faint-line");
}

#[test]
fn codes_and_slugs_are_unique_and_every_reserved_code_is_listed() {
    let listed = codes();
    let unique: BTreeSet<_> = listed.iter().collect();
    assert_eq!(unique.len(), listed.len());
    let slugs: BTreeSet<_> = listed
        .iter()
        .map(|c| slug(Code::parse(c).unwrap()))
        .collect();
    assert_eq!(slugs.len(), listed.len());
    assert!(!slugs.contains("unlisted"));
    let reserved: BTreeSet<String> = Code::RESERVED.iter().map(Code::to_string).collect();
    let listed: BTreeSet<String> = listed.iter().map(|&c| c.to_owned()).collect();
    assert_eq!(listed, reserved);
}

#[test]
fn explain_returns_the_description_and_severity_follows_the_class() {
    for text in codes() {
        let description = explain(text).unwrap();
        assert!(description.ends_with('.'), "{text}");
        let table = CATALOGUE.split(&format!("[{text}]\n")).nth(1).unwrap();
        let severity = match Code::parse(text).unwrap().class().severity() {
            Severity::Error => "severity = \"error\"",
            Severity::Warning => "severity = \"warning\"",
        };
        assert_eq!(table.lines().nth(1), Some(severity), "{text}");
    }
    assert!(explain("G004").unwrap().contains("never shortens a label"));
    assert_eq!(explain("G999"), None);
    assert_eq!(explain("slug"), None);
    assert_eq!(explain(""), None);
}

fn run_info() -> RunInfo {
    RunInfo {
        tympan: "0.1.0".into(),
        figure: "a.toml".into(),
        kit: None,
        canvas: None,
    }
}

/// A report of a source fault, and one with everything a report can hold.
#[test]
fn the_schema_accepts_every_shape_and_the_bytes_are_stable() {
    let fault = Diagnostic::new(Code::S002, "The file is not valid TOML.");
    let bytes = encode(&build(run_info(), vec![fault]));
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(text.ends_with("}\n") && text.contains("\"slug\": \"toml-syntax\""));
    validate(&text).unwrap();
    let again = Diagnostic::new(Code::S002, "The file is not valid TOML.");
    assert_eq!(encode(&build(run_info(), vec![again])), bytes);

    let size = Size {
        width: Units(1024),
        height: Units(512),
    };
    let mut run = run_info();
    run.kit = Some(KitInfo {
        name: "tympan".into(),
        theme: "light".into(),
        digest: "sha256:0".into(),
    });
    run.canvas = Some(size);
    let mut warning = Diagnostic::new(Code::W001, "Two edges cross.");
    warning.fixes.push(Fix::tried(
        "x",
        vec![Edit {
            path: "figure.gap".into(),
            op: EditOp::Add,
            old: None,
            value: Some("8".into()),
            line: 2,
            span: Span::new(9, 9),
            text: "\ngap = 8".into(),
            file: None,
        }],
        0,
        Some(size),
    ));
    let mut full = build(run, vec![warning]);
    assert!(full.add_artifact(Artifact {
        path: "a.svg".into(),
        format: Format::Svg,
        width: Units(1024),
        height: Units(512),
        clamped_from: None,
        shown: None,
        left_out: Some(LeftOut {
            paper: NoPaper::None,
            theme_paper: "#ffffff".into(),
        }),
    }));
    assert!(full.add_artifact(Artifact {
        path: "a.png".into(),
        format: Format::Png,
        width: Units(2 * 1024),
        height: Units(1024),
        clamped_from: Some(830),
        shown: None,
        left_out: None,
    }));
    let bounds = Bounds {
        x: Units(0),
        y: Units(0),
        width: Units(1),
        height: Units(1),
    };
    full.content.geometry = Some(Geometry {
        items: vec![PlacedItem {
            id: "badge".into(),
            role: "label",
            rect: bounds,
            slot: Some(bounds),
            border: Some(PlacedBorder {
                stroke: Units(1),
                dash: Some([Units(1), Units(1)]),
            }),
        }],
        routes: vec![PlacedRoute {
            id: "edge[0]".into(),
            points: vec![[Units(0), Units(1)]],
            stem: Some("edge[0]".into()),
        }],
        grids: vec![PlacedGrid {
            id: None,
            columns: vec![Units(1), Units(1)],
            column_gaps: vec![Units(1)],
            rows: vec![Units(1)],
            row_gaps: Vec::new(),
        }],
    });
    full.looks.contrast = vec![Contrast {
        theme: "light".into(),
        text_on_fill: Some(Nearest {
            ratio: Ratio(855),
            needs: Ratio(575),
            id: "badge.label".into(),
        }),
        text_on_paper: Some(Nearest {
            ratio: Ratio(934),
            needs: Ratio(650),
            id: "edge[0].label".into(),
        }),
        paper_on_solid: None,
        lines: Some(Nearest {
            ratio: Ratio(563),
            needs: Ratio(300),
            id: "badge".into(),
        }),
    }];
    let text = String::from_utf8(encode(&full)).unwrap();
    validate(&text).unwrap();
    let mut report: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(report["artifacts"][0].get("clamped_from").is_none());
    assert_eq!(report["artifacts"][1]["clamped_from"], 830);
    report["artifacts"][1]["clamped_from"] = 0.into();
    assert!(validate(&report.to_string()).is_err());
}

#[test]
fn the_schema_refuses_what_is_not_a_report() {
    let good = String::from_utf8(encode(&build(run_info(), Vec::new()))).unwrap();
    validate(&good).unwrap();
    for (from, to) in [
        ("report/v1", "report/v2"),
        ("\"ok\": false", "\"ok\": 0"),
        ("\"kit\": null,", ""),
        ("\"artifacts\": []", "\"artifacts\": [], \"extra\": 1"),
    ] {
        let bad = good.replace(from, to);
        assert_ne!(bad, good);
        assert!(validate(&bad).is_err(), "{from}");
    }
}
