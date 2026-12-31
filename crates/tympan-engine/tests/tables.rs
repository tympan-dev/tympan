//! Tables through the whole pipeline: in a container and beside plain boxes, in both themes and
//! at several sizes; what is refused, and the fixes that are offered.

use tympan_engine::fixes::apply;
use tympan_engine::{Before, Options, Outcome, Report, Severity, Want, run, run_against};
use tympan_model::scale::Scale;

const LIBRARY: &str = include_str!("fixtures/tables.toml");

fn drawn(source: &str, theme: &str, want: Want) -> Outcome {
    let options = Options {
        theme,
        want,
        geometry: true,
    };
    run("f.toml", source.as_bytes(), None, &options)
}

fn check(source: &str) -> Report {
    drawn(source, "", Want::ReportOnly).report
}

fn codes(report: &Report) -> Vec<String> {
    let found = report.findings().diagnostics.iter();
    found.map(|d| d.code().to_string()).collect()
}

/// A table in a container, two beside plain boxes in one row of the grid, and lines between
/// whole boxes: no error and no warning, in both themes, for every kind of file.
#[test]
fn tables_in_a_container_and_beside_plain_boxes_pass() {
    for theme in ["light", "dark"] {
        for width in [None, Some(830), Some(1660)] {
            for want in [
                Want::Png {
                    width,
                    scale: Scale::ONE,
                    upscale: true,
                },
                Want::Gif {
                    width,
                    scale: Scale::ONE,
                    upscale: true,
                },
            ] {
                let outcome = drawn(LIBRARY, theme, want);
                assert!(outcome.report.ok(), "{theme} {width:?}");
                assert_eq!(codes(&outcome.report), [""; 0], "{theme} {width:?}");
                assert!(outcome.artifact.is_some());
            }
        }
        assert!(drawn(LIBRARY, theme, Want::Svg).report.ok(), "{theme}");
    }
}

/// Each spelling with an answer is offered it as a fix, which was tried and repairs the figure.
#[test]
fn a_line_of_another_language_is_repaired_by_its_fix() {
    for (right, wrong) in [
        ("due: date\n", "due date\n"),
        ("due: date\n", "date due\n"),
        ("due: date\n", "due: date NOT NULL\n"),
        ("due: date\n", "due: date,\n"),
        ("due: date\n", "due: date\ndue: date\n"),
        ("id: integer PK\nmember", "id: integer PRIMARY KEY\nmember"),
        (
            "id: integer PK\nmember",
            "id: integer {constraint: primary_key}\nmember",
        ),
    ] {
        let source = LIBRARY.replacen(right, wrong, 1);
        assert_ne!(source, LIBRARY, "{right}");
        let report = check(&source);
        let [refused] = report.findings().diagnostics.as_slice() else {
            panic!("{wrong}: {report:?}");
        };
        let [fix] = refused.fixes.as_slice() else {
            panic!("{wrong}: {refused:?}");
        };
        let mended = apply(&source, fix.edits()).expect("applied");
        assert!(check(&mended).ok(), "{wrong}");
    }
}

/// A reference is drawn, and an `[[edge]]` that states it again is refused.
#[test]
fn a_reference_is_stated_once() {
    let source = LIBRARY.replacen("member_id: integer", "member_id: integer -> member.id", 1);
    assert!(check(&source).ok());
    let again = format!("{source}\n[[edge]]\nfrom = \"loan.member_id\"\nto = \"member.id\"\n");
    assert_eq!(codes(&check(&again)), ["S011"]);
}

/// A word that no font of the kit has is reported at the row it stands in.
#[test]
fn a_word_without_a_glyph_is_reported_at_its_row() {
    let report = check(&LIBRARY.replacen("due: date", "due: 日付", 1));
    let errors: Vec<_> = report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| d.severity() == Severity::Error)
        .collect();
    assert_eq!(errors.len(), 1, "{report:?}");
    assert_eq!(errors[0].subjects[0].id.as_deref(), Some("loan.due.type"));
}

/// The words of a table are data: a dollar sign starts no formula.
#[test]
fn a_dollar_in_a_table_is_a_dollar() {
    let source = LIBRARY
        .replacen("[figure]", "[figure]\nmath = true", 1)
        .replacen("due: date", "due: $a$", 1);
    let report = check(&source);
    assert!(report.ok(), "{report:?}");
    let json = serde_json::to_string(&report).unwrap_or_default();
    assert!(json.contains("loan.due.type"), "{json}");
}

/// An exception may name a word of a table.
#[test]
fn an_allow_names_a_word_of_a_table() {
    let allow = |item: &str| {
        format!(
            "{LIBRARY}\n[[allow]]\ncode = \"G004\"\nitems = [\"{item}\"]\nreason = \"Meant.\"\n"
        )
    };
    // It is found and excuses nothing.
    assert_eq!(codes(&check(&allow("loan.due.type"))), ["A001"]);
    // A row that is not there is refused.
    assert!(!check(&allow("loan.price")).ok());
}

/// `check --before` names the words of a row that was added.
#[test]
fn a_row_that_was_added_is_named_among_the_changes() {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    let source = LIBRARY.replacen("due: date\n", "due: date\nprice: numeric\n", 1);
    let before = Before {
        name: "f.toml",
        source: Ok(LIBRARY.as_bytes()),
    };
    let report = run_against("f.toml", source.as_bytes(), before, None, &options).report;
    let json = serde_json::to_value(&report).unwrap_or_default();
    let changes = json["changes"].to_string();
    assert!(changes.contains("loan.price.type"), "{json}");
    assert!(!changes.contains("loan.due"), "{changes}");
}
