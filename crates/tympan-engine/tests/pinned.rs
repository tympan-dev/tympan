//! A size the report names is a size the figure accepts: the grid sizes of `--geometry`, written
//! into the source, draw the figure as it was (#135).

use tympan_engine::{Options, Report, Want, run};
use tympan_model::diag::Code;

const TIMETABLE: &str = include_str!("../../../gallery/tympan/05-school-timetable.toml");
const OBSERVATORY: &str = include_str!("../../../gallery/showcase/observatory.toml");

fn report(source: &str) -> Report {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: true,
    };
    run("figure.toml", source.as_bytes(), None, &options).report
}

/// `source` with `line` written under the table `header`.
fn pinned(source: &str, header: &str, line: &str) -> String {
    source.replacen(
        &format!("\n{header}\n"),
        &format!("\n{header}\n{line}\n"),
        1,
    )
}

fn drawn(source: &str) -> serde_json::Value {
    let report = report(source);
    assert!(report.ok(), "{report:?}");
    let value = serde_json::to_value(&report).unwrap_or_default();
    value["geometry"].clone()
}

/// While the lines into `collect` were tried straight, it was asked to be 78 high and the row,
/// pinned at the 50 it ends up with, was refused.
#[test]
fn a_row_pinned_at_its_reported_height_draws_as_before() {
    let source = pinned(TIMETABLE, "[box.service]", "rows = [50]");
    assert_ne!(source, TIMETABLE);
    assert_eq!(drawn(&source), drawn(TIMETABLE));
}

/// The box that spans two columns did not fit them until the gap between them had grown for the
/// labels.
#[test]
fn columns_pinned_at_their_reported_widths_draw_as_before() {
    let source = pinned(
        &format!("\n{OBSERVATORY}"),
        "[figure]",
        "columns = [150, 252, 222]",
    );
    assert_eq!(drawn(&source), drawn(OBSERVATORY));
}

/// A size that is really too small is refused, and the size the refusal names holds.
#[test]
fn the_size_a_refusal_names_is_accepted() {
    let short = report(&pinned(TIMETABLE, "[box.service]", "rows = [40]"));
    let [refused] = short.diagnostics() else {
        panic!("{short:?}");
    };
    assert_eq!(refused.code(), Code::G010);
    assert!(refused.message.contains("needs 50"), "{}", refused.message);
}
