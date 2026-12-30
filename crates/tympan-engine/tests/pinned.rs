//! A size the report names is a size the figure accepts: the grid sizes of `--geometry`, written
//! into the source, draw the figure as it was (#135).

use tympan_engine::{Options, Report, Want, run};
use tympan_model::diag::Code;

const TIMETABLE: &str = include_str!("../../../gallery/tympan/05-school-timetable.toml");
const OBSERVATORY: &str = include_str!("pinned_figures/observatory.toml");
const KAYAK: &str = include_str!("../../../gallery/tympan/11-kayak-out.toml");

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
    let source = pinned(TIMETABLE, "[box.service]", "rows = [42]");
    assert_ne!(source, TIMETABLE);
    assert_eq!(drawn(&source), drawn(TIMETABLE));
}

/// The box that spans two columns did not fit them until the gap between them had grown for the
/// labels.
#[test]
fn columns_pinned_at_their_reported_widths_draw_as_before() {
    let was = drawn(OBSERVATORY);
    let cols: Vec<String> = was["grids"][0]["columns"]
        .as_array()
        .expect("root columns")
        .iter()
        .map(ToString::to_string)
        .collect();
    let source = pinned(
        &format!("\n{OBSERVATORY}"),
        "[figure]",
        &format!("columns = [{}]", cols.join(", ")),
    );
    assert_eq!(drawn(&source), was);
}

/// A size that is really too small is refused, and the size the refusal names holds.
#[test]
fn the_size_a_refusal_names_is_accepted() {
    let short = report(&pinned(TIMETABLE, "[box.service]", "rows = [30]"));
    let [refused] = short.findings().diagnostics.as_slice() else {
        panic!("{short:?}");
    };
    assert_eq!(refused.code(), Code::G010);
    assert!(refused.message.contains("needs 42"), "{}", refused.message);
}

/// The heights the diamonds of one column take together, and their widths, are sizes the figure
/// accepts: of each alone, and of both.
#[test]
fn diamonds_pinned_at_their_reported_sizes_draw_as_before() {
    let was = drawn(KAYAK);
    let size = |id: &str, field: &str| {
        let items = was["items"].as_array().into_iter().flatten();
        let mut rects = items.filter(|item| item["id"] == id);
        let value = rects.next().and_then(|item| item["rect"][field].as_f64());
        value.unwrap_or_default()
    };
    let line = |id: &str, key: &str| format!("{key} = {}", size(id, key));
    let mut both = KAYAK.to_owned();
    for (id, header) in [("swim", "[box.swim]"), ("tide", "[box.tide]")] {
        for key in ["width", "height"] {
            let one = pinned(KAYAK, header, &line(id, key));
            assert_ne!(one, KAYAK);
            assert_eq!(drawn(&one), was, "{id} {key}");
            both = pinned(&both, header, &line(id, key));
        }
    }
    assert_eq!(drawn(&both), was);
}
