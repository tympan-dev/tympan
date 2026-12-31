//! The fixtures of the vocabulary (#86): every hue, line style and arrowhead passes, in both
//! themes, snapped at 830 and 1660 pixels.

use tympan_engine::{Options, Want, run};
use tympan_model::scale::Scale;

const FIGURES: [(&str, &str); 11] = [
    (
        "borders",
        include_str!("../../../examples/vocabulary/borders.toml"),
    ),
    (
        "remarks",
        include_str!("../../../examples/vocabulary/remarks.toml"),
    ),
    (
        "shapes",
        include_str!("../../../examples/vocabulary/shapes.toml"),
    ),
    (
        "hues",
        include_str!("../../../examples/vocabulary/hues.toml"),
    ),
    (
        "hues-busy",
        include_str!("../../../examples/vocabulary/hues-busy.toml"),
    ),
    (
        "lines",
        include_str!("../../../examples/vocabulary/lines.toml"),
    ),
    (
        "heads",
        include_str!("../../../examples/vocabulary/heads.toml"),
    ),
    (
        "upright",
        include_str!("../../../examples/vocabulary/upright.toml"),
    ),
    (
        "sized",
        include_str!("../../../examples/vocabulary/sized.toml"),
    ),
    (
        "points",
        include_str!("../../../examples/vocabulary/points.toml"),
    ),
    (
        "clouds",
        include_str!("../../../examples/vocabulary/clouds.toml"),
    ),
];

#[test]
fn every_vocabulary_figure_passes_at_both_widths_in_both_themes() {
    for (name, source) in FIGURES {
        for theme in ["light", "dark"] {
            for width in [830, 1660] {
                let want = Want::Png {
                    width: Some(width),
                    scale: Scale::ONE,
                    upscale: true,
                };
                let options = Options {
                    theme,
                    want,
                    geometry: false,
                };
                let outcome = run(name, source.as_bytes(), None, &options);
                assert!(
                    outcome.report.ok() && outcome.artifact.is_some(),
                    "{name} {theme} {width}: {:?}",
                    outcome.report
                );
            }
        }
    }
}

/// Two lines that share a side of a cylinder cannot both be on its one point there.
#[test]
fn a_line_that_misses_an_outline_is_refused_and_a_port_answers_it() {
    let fixture = include_str!("fixtures/g017-off-outline.toml");
    let check = |source: String| {
        let options = Options {
            theme: "light",
            want: Want::ReportOnly,
            geometry: false,
        };
        run("figure", source.as_bytes(), None, &options).report
    };
    let refused = check(fixture.to_owned());
    let codes: Vec<String> = refused
        .findings()
        .diagnostics
        .iter()
        .map(|d| d.code().to_string())
        .collect();
    assert_eq!(codes, ["G017"], "{refused:?}");
    // The port at the middle of the side it is on was tried, and passes.
    let fixes = &refused.findings().diagnostics[0].fixes;
    assert!(fixes[0].edits()[0].text.contains("s:1/2"), "{fixes:?}");
    assert!(check(fixture.replace("s:1/8", "s:1/2")).ok());
}
