//! W017: a straight line between boxes whose centres are a little apart meets one of them off its
//! middle; the move that brings them into line is offered, and it is tried (#164).

use tympan_engine::{Options, Want, run};
use tympan_model::diag::{Code, Diagnostic};

fn check(source: &str) -> Vec<Diagnostic> {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    let outcome = run("figure.toml", source.as_bytes(), None, &options);
    assert!(outcome.report.ok(), "{:?}", outcome.report);
    outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| !d.code().is_reading_rule())
        .cloned()
        .collect()
}

/// One box over another, `across` units to the side of it.
fn apart(across: i32) -> String {
    format!(
        "[figure]\npadding = 80\nareas = \"\"\"\ncamera\nframes\n\"\"\"\n\n[box.camera]\nlabel = \"Camera\"\n\
         width = 160\nalign = \"center\"\n\n[box.frames]\nlabel = \"Raw frames\"\nwidth = 160\n\
         align = \"center\"\noffset = [{across}, 0]\n\n[[edge]]\nfrom = \"camera\"\nto = \
         \"frames\"\n"
    )
}

#[test]
fn a_line_off_the_middle_is_offered_the_move_that_centres_it() {
    let found = check(&apart(20));
    let [warning] = found.as_slice() else {
        panic!("{found:?}");
    };
    assert_eq!(warning.code(), Code::W017);
    assert!(
        warning
            .message
            .contains("align_with = { x = \"camera\" } on box 'frames'"),
        "{}",
        warning.message
    );
    let fixed = tympan_engine::fixes::apply(&apart(20), warning.fixes[0].edits())
        .expect("align_with fix applies");
    assert_eq!(check(&fixed), [], "{fixed}");
    // A zero offset is redundant (W027), not W017.
    assert!(check(&apart(0)).iter().all(|d| d.code() != Code::W017));
}

/// Far enough to the side is another arrangement, not a miss.
#[test]
fn boxes_well_apart_are_left_alone() {
    assert_eq!(check(&apart(60)), []);
}

/// The warden's line to the log and the log's line on stood 3 units apart, though one box lies
/// between them: each took the middle of its own shorter side.
#[test]
fn lines_through_a_box_stand_at_one_height() {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: true,
    };
    let source = include_bytes!("fixtures/w017-row-lines.toml");
    let report = run("figure.toml", source, None, &options).report;
    let found = serde_json::to_value(&report).unwrap_or_default();
    let height =
        |edge: usize, end: usize| found["geometry"]["routes"][edge]["points"][end][1].as_f64();
    // The seventh line enters the log and the eighth leaves it.
    let into = height(6, 1);
    assert!(into.is_some(), "{found}");
    assert_eq!(into, height(7, 0));
}

/// The container at the end of the first row of the readings study is two rows tall. Its middle
/// is not the row's: the lines stay at the middle of the boxes.
#[test]
fn a_tall_box_beside_the_row_does_not_pull_its_lines() {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: true,
    };
    let source =
        include_bytes!("../../tympan-source/tests/fixtures/valid/rfc-readings.toml").as_slice();
    let report = run("figure.toml", source, None, &options).report;
    let found = serde_json::to_value(&report).unwrap_or_default();
    let items = found["geometry"]["items"].as_array();
    let stations = items
        .into_iter()
        .flatten()
        .find(|item| item["id"] == "stations")
        .and_then(|item| {
            let rect = &item["rect"];
            Some(rect["y"].as_f64()? + rect["height"].as_f64()? / 2.0)
        });
    assert!(stations.is_some(), "{found}");
    assert_eq!(
        found["geometry"]["routes"][0]["points"][0][1].as_f64(),
        stations
    );
}
