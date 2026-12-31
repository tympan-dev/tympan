//! Math between dollars (#95): the fixtures pass in both themes at both widths, what cannot be
//! set is refused with a repair that was tried, and a figure without `math = true` keeps its
//! dollars.

use tympan_engine::{Options, Outcome, Want, run};
use tympan_model::scale::Scale;

const FIGURES: [(&str, &str); 4] = [
    (
        "cooling",
        include_str!("../../../examples/math/cooling.toml"),
    ),
    ("decay", include_str!("../../../examples/math/decay.toml")),
    ("fall", include_str!("../../../examples/math/fall.toml")),
    (
        "formulas",
        include_str!("../../../examples/math/formulas.toml"),
    ),
];

fn check(source: &str, theme: &str, want: Want) -> Outcome {
    let options = Options {
        theme,
        want,
        geometry: false,
    };
    run("figure", source.as_bytes(), None, &options)
}

fn report(source: &str) -> Outcome {
    check(source, "light", Want::ReportOnly)
}

fn codes(outcome: &Outcome) -> Vec<String> {
    let found = outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| !d.code().is_reading_rule());
    found.map(|d| d.code().to_string()).collect()
}

/// The text each fix of the one non-reading diagnostic of `outcome` writes.
fn repairs(outcome: &Outcome) -> Vec<String> {
    let fixes = &outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .find(|d| !d.code().is_reading_rule())
        .expect("a diagnostic")
        .fixes;
    fixes.iter().map(|f| f.edits()[0].text.clone()).collect()
}

fn one_box(label: &str) -> String {
    format!("[figure]\ntitle = \"t\"\nmath = true\nareas = \"a\"\n\n[box.a]\nlabel = {label}\n")
}

#[test]
fn every_math_figure_passes_at_both_widths_in_both_themes() {
    for (name, source) in FIGURES {
        for theme in ["light", "dark"] {
            for width in [830, 1660] {
                let want = Want::Png {
                    width: Some(width),
                    scale: Scale::ONE,
                    upscale: true,
                };
                let outcome = check(source, theme, want);
                assert!(
                    codes(&outcome).is_empty() && outcome.artifact.is_some(),
                    "{name} {theme} {width}: {:?}",
                    outcome.report
                );
            }
        }
    }
}

#[test]
fn what_cannot_be_set_is_refused_and_the_repair_was_tried() {
    for (label, code, repair) in [
        (r"'$\lamda + 1$'", "T002", r"'$\lambda + 1$'"),
        (r#""$\frac{1}{2}$""#, "T006", r"'$\frac{1}{2}$'"),
        ("'costs $5'", "T005", r"'costs \$5'"),
    ] {
        let outcome = report(&one_box(label));
        assert_eq!(codes(&outcome), [code], "{label}");
        assert_eq!(repairs(&outcome), [repair], "{label}");
        assert!(report(&one_box(repair)).report.ok(), "{repair}");
    }
    for (label, code) in [(r"'$x^$'", "T004"), (r"'$\begin{matrix}$'", "T003")] {
        let outcome = report(&one_box(label));
        assert_eq!(codes(&outcome), [code], "{label}");
        assert!(repairs(&outcome).is_empty(), "{label}");
        assert!(
            outcome.report.findings().diagnostics[0]
                .message
                .starts_with("box.a.label: ")
        );
    }
}

#[test]
fn letters_in_a_row_are_a_warning_with_both_readings() {
    let outcome = report(&one_box("'$rate = 5$'"));
    assert_eq!(codes(&outcome), ["W012"]);
    assert!(outcome.report.ok());
    assert_eq!(
        repairs(&outcome),
        [r"'$\mathrm{rate} = 5$'", r"'\$rate = 5\$'"]
    );
    // Two sums of money: the dollars come first.
    let money = report(&one_box("'from $5 and $10'"));
    assert_eq!(repairs(&money)[0], r"'from \$5 and \$10'");
}

#[test]
fn without_the_switch_a_dollar_is_a_dollar() {
    let plain = "[figure]\ntitle = \"t\"\nareas = \"a\"\n\n[box.a]\n";
    assert!(codes(&report(&format!("{plain}label = 'costs $5 and $x_1$'\n"))).is_empty());
    let forgotten = report(&format!("{plain}label = '$\\alpha$ decay'\n"));
    assert_eq!(codes(&forgotten), ["W013"]);
    assert_eq!(repairs(&forgotten), ["\nmath = true"]);
}

/// A formula taller than its line takes its room from the box; one that a fixed size cannot
/// hold is refused.
#[test]
fn a_tall_formula_takes_its_room() {
    let tall = one_box(r"'$\dfrac{1}{1 + \dfrac{1}{1 + \dfrac{1}{x}}}$'");
    assert!(report(&tall).report.ok());
    let held = report(&format!("{tall}height = 40\n"));
    assert!(!held.report.ok(), "{:?}", held.report);
    assert!(
        codes(&held).iter().any(|c| c.starts_with('G')),
        "{:?}",
        codes(&held)
    );
}

#[test]
fn a_character_the_fonts_lack_is_a_missing_glyph() {
    assert_eq!(codes(&report(&one_box("'$x \u{4e2d}$'"))), ["T001"]);
}

/// A formula wider than the width its box is fixed at is refused with the overflow, and the
/// width that holds it is offered.
#[test]
fn a_formula_too_wide_for_its_box_is_refused_with_the_overflow() {
    let wide = one_box(r"'$x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}$'") + "width = 60\n";
    let outcome = report(&wide);
    let first = &outcome.report.findings().diagnostics[0];
    assert_eq!(first.code().to_string(), "G004", "{:?}", outcome.report);
    assert!(
        first.message.contains("units wider than the room"),
        "{}",
        first.message
    );
    let mended = wide.replace(
        "width = 60",
        &format!("width = {}", first.fixes[0].edits()[0].text),
    );
    assert!(report(&mended).report.ok(), "{mended}");
}
