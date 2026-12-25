//! The report says what contrast was measured on a figure's text (#330).

use std::path::{Path, PathBuf};

use tympan_engine::embed::embed;
use tympan_engine::{KitFiles, Options, Report, Want, run};
use tympan_model::chart::NoData;

/// The kit `w002.toml` names: the built-in one with a text too faint in its dark theme.
struct Faint(PathBuf);

impl KitFiles for Faint {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(path)).ok()
    }
}

fn faint() -> Faint {
    Faint(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/accept/faint"))
}

fn checked(source: &str, theme: &str) -> Report {
    let kit = faint();
    let kit = source
        .contains("kit = \"faint\"")
        .then_some(&kit as &dyn KitFiles);
    let options = Options {
        theme,
        want: Want::ReportOnly,
        geometry: false,
    };
    run("figure.toml", source.as_bytes(), kit, &options).report
}

const SHELF: &str = "[figure]\nareas = \"desk shelf\"\n[box.desk]\nlabel = \"Desk\"\n\
                     [box.shelf]\nlabel = \"Shelf\"\n[[edge]]\nfrom = \"desk\"\nto = \
                     \"shelf\"\nlabel = \"returns\"\n";

#[test]
fn a_figure_that_passes_says_each_measure_it_has_and_no_other() {
    let report = checked(SHELF, "");
    assert!(report.ok() && report.diagnostics().is_empty(), "{report:?}");
    let [measured] = report.contrast() else {
        panic!("{report:?}");
    };
    assert_eq!(measured.theme, "light");
    let fill = measured.text_on_fill.as_ref().unwrap();
    let paper = measured.text_on_paper.as_ref().unwrap();
    assert_eq!((fill.id.as_str(), fill.needs.0), ("desk.label", 450));
    assert_eq!(paper.id, "desk>shelf.label");
    assert!(fill.ratio.0 >= 450 && paper.ratio.0 >= 450);
    assert!(measured.paper_on_solid.is_none());
}

#[test]
fn a_faint_text_is_reported_at_the_ratio_its_warning_says() {
    let source = include_str!("fixtures/accept/w002.toml");
    let source = source.split_once("[[allow]]").unwrap().0;
    let report = checked(source, "dark");
    let warning = &report.diagnostics()[0];
    assert_eq!(warning.code().to_string(), "W002", "{report:?}");
    let nearest = report.contrast()[0].text_on_fill.as_ref().unwrap();
    assert!(nearest.ratio.0 < nearest.needs.0);
    let said = format!(
        "a contrast of {}.{:02} to 1",
        nearest.ratio.0 / 100,
        nearest.ratio.0 % 100
    );
    assert!(
        warning.message.contains(&said),
        "{said}: {}",
        warning.message
    );
}

#[test]
fn a_figure_with_an_error_says_no_ratio_as_it_gets_no_warning() {
    let source = SHELF.replace("label = \"Desk\"", "label = \"Desk\"\nwidth = 10");
    let report = checked(&source, "");
    assert!(!report.ok() && report.contrast().is_empty(), "{report:?}");
}

#[test]
fn each_theme_drawn_has_its_own() {
    let themes = ["light", "dark"];
    let drawn = embed(
        "figure.toml",
        SHELF.as_bytes(),
        None,
        &NoData,
        &themes,
        Want::Svg,
        false,
    );
    let said: Vec<&str> = drawn
        .report
        .contrast()
        .iter()
        .map(|c| c.theme.as_str())
        .collect();
    assert_eq!(said, themes);
}
