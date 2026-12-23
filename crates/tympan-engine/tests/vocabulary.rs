//! The fixtures of the vocabulary (#86): every hue, line style and arrowhead passes, in both
//! themes, snapped at 830 and 1660 pixels.

use tympan_engine::{Options, Want, run};

const FIGURES: [(&str, &str); 5] = [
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
];

#[test]
fn every_vocabulary_figure_passes_at_both_widths_in_both_themes() {
    for (name, source) in FIGURES {
        for theme in ["light", "dark"] {
            for width in [830, 1660] {
                let want = Want::Png {
                    width: Some(width),
                    scale: 1,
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
