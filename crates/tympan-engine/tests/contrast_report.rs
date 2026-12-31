//! What contrast was measured on a figure's text (#330), and the themes judged (#384).

use tympan_engine::embed::embed;
use tympan_engine::{Code, KitFiles, Options, Outcome, Report, Want, run};
use tympan_model::chart::NoData;
use tympan_model::scale::Scale;

struct Kit(&'static [u8]);

impl KitFiles for Kit {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        (path == "kit.toml").then(|| self.0.to_vec())
    }
}

const DUSK: Kit = Kit(include_bytes!("fixtures/accept/dusk/kit.toml"));
const FAINT: &str = include_str!("fixtures/accept/w002.toml");
const FAINT_LINE_KIT: Kit = Kit(include_bytes!("fixtures/accept/faint-line/kit.toml"));
const FAINT_LINE: &str = include_str!("fixtures/accept/w026.toml");

fn made(source: &str, kit: Option<&dyn KitFiles>, theme: &str, want: Want) -> Outcome {
    let options = Options {
        theme,
        want,
        geometry: false,
    };
    run("figure.toml", source.as_bytes(), kit, &options)
}

fn measured(report: &Report) -> Vec<&str> {
    report
        .looks
        .contrast
        .iter()
        .map(|c| c.theme.as_str())
        .collect()
}

fn judged(report: &Report) -> Vec<&str> {
    report
        .content
        .judged
        .iter()
        .map(|g| g.theme.as_str())
        .collect()
}

const SHELF: &str = "[figure]\nareas = \"desk shelf\"\n[box.desk]\nlabel = \"Desk\"\n\
                     [box.shelf]\nlabel = \"Shelf\"\n[[edge]]\nfrom = \"desk\"\nto = \
                     \"shelf\"\nlabel = \"returns\"\n";

fn format_lc(tenths: u32) -> String {
    if tenths.is_multiple_of(10) {
        (tenths / 10).to_string()
    } else {
        format!("{}.{}", tenths / 10, tenths % 10)
    }
}

#[test]
fn a_figure_that_passes_says_each_measure_it_has_and_no_other() {
    let report = made(SHELF, None, "", Want::ReportOnly).report;
    assert!(
        report.ok() && report.findings().diagnostics.is_empty(),
        "{report:?}"
    );
    assert_eq!(measured(&report), ["light", "dark"]);
    assert_eq!(judged(&report), ["light", "dark"]);
    for contrast in report.looks.contrast.as_slice() {
        let fill = contrast.text_on_fill.as_ref().unwrap();
        let paper = contrast.text_on_paper.as_ref().unwrap();
        let lines = contrast.lines.as_ref().unwrap();
        // `box` is 14px 600 -> APCA threshold 60 (600); `edge` is 12px 500 -> 75 (750);
        // lines need APCA_NON_TEXT = 30 (300).
        assert_eq!((fill.id.as_str(), fill.needs.0), ("desk.label", 600));
        assert_eq!(
            (paper.id.as_str(), paper.needs.0),
            ("desk>shelf.label", 750)
        );
        assert_eq!(lines.needs.0, 300);
        assert!(fill.ratio.0 >= fill.needs.0 && paper.ratio.0 >= paper.needs.0);
        assert!(lines.ratio.0 >= lines.needs.0);
        assert!(contrast.paper_on_solid.is_none());
    }
}

#[test]
fn a_faint_text_is_reported_at_the_ratio_its_warning_says() {
    let kit = Kit(include_bytes!("fixtures/accept/faint/kit.toml"));
    let source = FAINT.split_once("[[allow]]").unwrap().0;
    let report = made(source, Some(&kit), "dark", Want::ReportOnly).report;
    assert_eq!(measured(&report), ["dark", "light"]);
    let warning = report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::W002)
        .unwrap_or_else(|| panic!("expected W002: {report:?}"));
    let nearest = report.looks.contrast[0].text_on_fill.as_ref().unwrap();
    assert!(nearest.ratio.0 < nearest.needs.0);
    let said = format!("a contrast of Lc {}", format_lc(nearest.ratio.0));
    assert!(
        warning.message.contains(&said),
        "{said}: {}",
        warning.message
    );
}

#[test]
fn a_faint_border_and_route_are_w026_matching_reported_lines_contrast() {
    let source = "[figure]\nkit = \"faint-line\"\nareas = \"a b\"\n\
                  [box.a]\nlabel = \"Harbour\"\ncolor = \"blue\"\n\
                  [box.b]\nlabel = \"Pier\"\n\
                  [[edge]]\nfrom = \"a\"\nto = \"b\"\ncolor = \"blue\"\n";
    for theme in ["dark", "light"] {
        let report = made(source, Some(&FAINT_LINE_KIT), theme, Want::ReportOnly).report;
        assert!(report.ok(), "{theme}: {report:?}");
        let w026: Vec<_> = report
            .findings()
            .diagnostics
            .iter()
            .filter(|d| d.code() == Code::W026)
            .collect();
        assert_eq!(w026.len(), 1, "{theme}: {report:?}");
        let warning = w026[0];
        let dark = report
            .looks
            .contrast
            .iter()
            .find(|c| c.theme == "dark")
            .unwrap();
        let nearest = dark.lines.as_ref().unwrap();
        assert_eq!(nearest.needs.0, 300);
        assert!(nearest.ratio.0 < nearest.needs.0, "{nearest:?}");
        let said = format!("a contrast of Lc {}", format_lc(nearest.ratio.0));
        assert!(
            warning.message.contains(&said),
            "{said}: {}",
            warning.message
        );
        assert!(warning.message.contains("in the dark theme"), "{warning:?}");
    }

    // A faint route alone (between uncoloured boxes) also emits W026 naming the edge.
    let route_only = "[figure]\nkit = \"faint-line\"\nareas = \"a b\"\n\
                      [box.a]\nlabel = \"Harbour\"\n\
                      [box.b]\nlabel = \"Pier\"\n\
                      [[edge]]\nfrom = \"a\"\nto = \"b\"\ncolor = \"blue\"\n";
    let report = made(route_only, Some(&FAINT_LINE_KIT), "light", Want::ReportOnly).report;
    assert!(report.ok(), "{report:?}");
    let w026: Vec<_> = report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| d.code() == Code::W026)
        .collect();
    assert_eq!(w026.len(), 1, "{report:?}");
    assert_eq!(w026[0].subjects[0].id.as_deref(), Some("a>b"));
    let dark = report
        .looks
        .contrast
        .iter()
        .find(|c| c.theme == "dark")
        .unwrap();
    let nearest = dark.lines.as_ref().unwrap();
    assert_eq!(nearest.id, "a>b");
    assert!(nearest.ratio.0 < nearest.needs.0);

    // Accepting W026 on the faint-line fixture excuses it in every theme.
    for theme in ["light", "dark"] {
        let report = made(FAINT_LINE, Some(&FAINT_LINE_KIT), theme, Want::ReportOnly).report;
        let non_reading: Vec<_> = report
            .findings()
            .diagnostics
            .iter()
            .filter(|d| !d.code().is_reading_rule())
            .collect();
        assert!(report.ok() && non_reading.is_empty(), "{theme}: {report:?}");
        assert_eq!(report.findings().excused.len(), 1);
        assert_eq!(report.findings().excused[0].finding.code(), Code::W026);
    }
}

#[test]
fn container_panel_rims_and_chart_gridlines_do_not_trigger_w026() {
    let container = "[figure]\nareas = \"site\"\n\
                     [box.site]\nlabel = \"Site\"\nareas = \"a b\"\n\
                     [box.a]\nlabel = \"Tank\"\n\
                     [box.b]\nlabel = \"Pump\"\n\
                     [[edge]]\nfrom = \"a\"\nto = \"b\"\n";
    let report = made(container, None, "", Want::ReportOnly).report;
    assert!(
        report.ok() && report.findings().diagnostics.is_empty(),
        "{report:?}"
    );
    for contrast in report.looks.contrast.as_slice() {
        let lines = contrast.lines.as_ref().unwrap();
        assert_ne!(lines.id, "site", "panel container rim must not be measured");
        assert!(lines.ratio.0 >= lines.needs.0);
    }
}

#[test]
fn a_figure_with_an_error_says_no_ratio_as_it_gets_no_warning() {
    let source = SHELF.replace("label = \"Desk\"", "label = \"Desk\"\nwidth = 10");
    let report = made(&source, None, "", Want::ReportOnly).report;
    assert!(
        !report.ok() && report.looks.contrast.is_empty(),
        "{report:?}"
    );
}

const PNG: Want = Want::Png {
    width: Some(240),
    scale: Scale::TWO,
    upscale: true,
};

#[test]
fn a_single_theme_run_judges_the_selected_theme_first_then_the_rest_of_the_kit() {
    let check = Want::Check {
        width: Some(240),
        scale: Scale::TWO,
        upscale: true,
        plan: false,
    };
    for (want, themes) in [
        (check, ["dark", "dusk", "light"]),
        (PNG, ["dusk", "dark", "light"]),
        (Want::Svg, ["light", "dark", "dusk"]),
    ] {
        let outcome = made(FAINT, Some(&DUSK), themes[0], want);
        let report = outcome.report;
        assert!(report.ok(), "{want:?}: {report:?}");
        assert_eq!(outcome.artifact.is_some(), want != check);
        assert_eq!(report.findings().excused.len(), 1);
        assert_eq!(report.findings().excused[0].finding.code(), Code::W002);
        assert_eq!(measured(&report), themes);
        for contrast in report.looks.contrast.as_slice() {
            let fill = contrast.text_on_fill.as_ref().unwrap();
            assert_eq!(fill.ratio.0 < fill.needs.0, contrast.theme == "dusk");
        }
        if want == Want::Svg {
            assert!(report.content.judged.is_empty());
        } else {
            assert_eq!(judged(&report), themes);
            for grid in report.content.judged.as_slice() {
                assert_eq!(
                    (grid.width_px, grid.scale, grid.ok),
                    (240, Scale::TWO, true)
                );
            }
        }
    }
}

#[test]
fn a_snap_that_fails_in_every_theme_is_reported_once() {
    let want = Want::Check {
        width: Some(1),
        scale: Scale::ONE,
        upscale: false,
        plan: false,
    };
    let report = made(FAINT, Some(&DUSK), "light", want).report;
    assert!(!report.ok(), "{report:?}");
    assert_eq!(judged(&report), ["light", "dark", "dusk"]);
    assert_eq!(measured(&report), judged(&report));
    for grid in report.content.judged.as_slice() {
        assert_eq!((grid.width_px, grid.scale, grid.ok), (1, Scale::ONE, false));
    }
    let errors: Vec<_> = report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| !d.code().is_reading_rule())
        .collect();
    let [error] = errors.as_slice() else {
        panic!("{report:?}");
    };
    assert_eq!(error.code(), Code::X002);
    assert!(!error.message.starts_with("In the "), "{}", error.message);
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
    assert_eq!(measured(&drawn.report), themes);
    assert!(drawn.report.content.judged.is_empty());
}

#[test]
fn embedding_two_images_reports_every_theme_only_once() {
    for source in [FAINT, FAINT.split_once("[[allow]]").unwrap().0] {
        let drawn = embed(
            "figure.toml",
            source.as_bytes(),
            Some(&DUSK),
            &NoData,
            &["light", "dark"],
            PNG,
            false,
        );
        assert!(drawn.report.ok(), "{:?}", drawn.report);
        assert_eq!(drawn.images.len(), 2);
        assert!(drawn.images.iter().all(|image| image.bytes.is_some()));
        let single = made(source, Some(&DUSK), "light", PNG).report;
        assert_eq!(
            drawn.report.content.judged.as_slice(),
            single.content.judged.as_slice()
        );
        assert_eq!(
            drawn.report.looks.contrast.as_slice(),
            single.looks.contrast.as_slice()
        );
        assert_eq!(
            drawn.report.findings().diagnostics.as_slice(),
            single.findings().diagnostics.as_slice()
        );
        assert_eq!(
            drawn.report.findings().excused.as_slice(),
            single.findings().excused.as_slice()
        );
    }
}

#[test]
fn a_colour_missing_in_another_theme_prevents_output() {
    let kit = Kit(include_bytes!("fixtures/light-only/kit.toml"));
    let source = include_str!("fixtures/light-only.toml");
    for (want, theme) in [
        (Want::ReportOnly, "light"),
        (PNG, "light"),
        (Want::Svg, "light"),
        (Want::ReportOnly, "dark"),
        (PNG, "dark"),
        (Want::Svg, "dark"),
    ] {
        let outcome = made(source, Some(&kit), theme, want);
        assert!(
            !outcome.report.ok() && outcome.artifact.is_none(),
            "{outcome:?}"
        );
        let errors: Vec<_> = outcome
            .report
            .findings()
            .diagnostics
            .iter()
            .filter(|d| !d.code().is_reading_rule())
            .collect();
        let [error] = errors.as_slice() else {
            panic!("{:?}", outcome.report);
        };
        assert_eq!(error.code(), Code::K003);
        assert_eq!(
            error.message,
            "In the dark theme: The kit 'light-only' has no colour 'dawn'."
        );
        assert_eq!(error.subjects[0].path.as_deref(), Some("box.harbour.color"));
    }
}
