//! `[colors]` in a figure: what it draws in both themes, what is refused and what is said, with
//! every fix applied and run again.

use tympan_engine::{Options, Outcome, Want, run};
use tympan_model::diag::{Code, Diagnostic};

fn check(source: &str, theme: &str) -> Outcome {
    let options = Options {
        theme,
        want: Want::Svg,
        geometry: false,
    };
    run("figure.toml", source.as_bytes(), None, &options)
}

fn codes(outcome: &Outcome) -> Vec<Code> {
    let found = outcome.report.findings().diagnostics.as_slice();
    found.iter().map(Diagnostic::code).collect()
}

fn svg(outcome: &Outcome) -> String {
    let bytes = outcome.artifact.clone().expect("a drawing");
    String::from_utf8(bytes).expect("UTF-8").to_uppercase()
}

/// The source with the first fix of its `n`th diagnostic made.
fn fixed(source: &str, outcome: &Outcome, n: usize) -> String {
    let diagnostic = &outcome.report.findings().diagnostics[n];
    let fix = diagnostic.fixes.first().expect("a fix");
    tympan_engine::fixes::apply(source, fix.edits()).expect("the edits apply")
}

const OWN: &str = r##"[figure]
alt = "A service writes to its store."
areas = "api store"

[colors]
brand = "#B4530F"

[box]
api = { label = "Service", color = "brand" }
store = { label = "Store" }

[[edge]]
from = "api"
to = "store"
color = "brand"
"##;

#[test]
fn a_stated_colour_is_drawn_in_both_themes() {
    for theme in ["light", "dark"] {
        let outcome = check(OWN, theme);
        assert!(outcome.report.ok(), "{theme}: {:?}", outcome.report);
        let slate = OWN.replace("color = \"brand\"", "color = \"slate\"");
        assert_ne!(svg(&outcome), svg(&check(&slate, theme)), "{theme}");
    }
    // As written on light paper; on dark, lifted to the floor the theme states, and said.
    let light = check(OWN, "light");
    assert_eq!(codes(&light), []);
    assert!(svg(&light).contains("#B4530F"));
    assert_eq!(light.report.looks.colors, []);
    let dark = check(OWN, "dark");
    assert!(!svg(&dark).contains("#B4530F"));
    // A shade brighter is still the colour: stated, and nothing to warn about.
    assert_eq!(codes(&dark), []);
    let [ref moved] = dark.report.looks.colors[..] else {
        panic!("one colour moved: {:?}", dark.report);
    };
    assert_eq!(
        (
            moved.name.as_str(),
            moved.written.as_str(),
            moved.theme.as_str()
        ),
        ("brand", "#B4530F", "dark")
    );
    assert!(svg(&dark).contains(&moved.drawn));
}

/// A colour that reads as written is drawn as written, whichever the theme.
#[test]
fn a_bright_colour_stays_as_written_on_dark_paper() {
    let neon = OWN.replace("#B4530F", "#39FF14");
    assert!(svg(&check(&neon, "dark")).contains("#39FF14"));
}

#[test]
fn a_chart_takes_a_stated_colour_only_where_it_is_named() {
    let chart = r##"[figure]
title = "Visits"
alt = "Visits rise."

[colors]
brand = "#B4530F"

[chart.visits]
x = "month"
series = [{ column = "a", color = "brand" }, { column = "b" }]

[chart.visits.data]
month = [1, 2, 3]
a = [1, 2, 3]
b = [3, 4, 5]
"##;
    let outcome = check(chart, "light");
    assert_eq!(codes(&outcome), [], "{:?}", outcome.report);
    let drawn = svg(&outcome);
    assert!(drawn.contains("#B4530F") && drawn.contains("#1E79FF"));
}

/// A value drawn as another colour than it was written, to be seen on the paper, is warned about
/// for the theme drawn. Writing the drawn shade would change the theme that kept the value, so
/// no fix does, and the warning says it may stay.
#[test]
fn a_line_that_would_not_be_seen_is_moved_and_said() {
    for (value, theme, other, end) in [
        ("#FFD500", "light", "dark", "too pale"),
        ("#0A0A0C", "dark", "light", "too dark"),
    ] {
        let source = OWN.replace("#B4530F", value);
        assert_eq!(codes(&check(&source, other)), [], "{value} {other}");
        let outcome = check(&source, theme);
        assert_eq!(codes(&outcome), [Code::W011], "{value} {theme}");
        let found = &outcome.report.findings().diagnostics[0];
        assert!(found.message.contains(end), "{}", found.message);
        let kept =
            format!("may be left as it is: the value is kept where it reads, as in the {other}");
        assert!(found.message.contains(&kept), "{}", found.message);
        assert_eq!(found.fixes, []);
    }
}

/// What only one theme draws amiss is warned of when both are drawn.
#[test]
fn a_figure_drawn_in_both_themes_warns_of_what_either_hides() {
    let source = OWN.replace("#B4530F", "#0A0A0C");
    assert_eq!(codes(&check(&source, "light")), []);
    for themes in [["light", "dark"], ["dark", "light"]] {
        let drawn = tympan_engine::embed::embed(
            "figure.toml",
            source.as_bytes(),
            None,
            &tympan_model::chart::NoData,
            &themes,
            Want::Svg,
            false,
        );
        let found = drawn.report.findings().diagnostics.as_slice();
        let codes: Vec<Code> = found.iter().map(Diagnostic::code).collect();
        assert_eq!(codes, [Code::W011], "{themes:?}");
        assert_eq!(drawn.report.findings().counts.warning, 1);
        assert!(found[0].message.contains("dark theme"));
    }
}

#[test]
fn a_figure_drawn_in_both_themes_states_the_moves_of_both() {
    let source = OWN
        .replace("#B4530F", "#B4530F\"\nsun = \"#FFD500")
        .replace(
            "store = { label = \"Store\" }",
            "store = { label = \"Store\", color = \"sun\" }",
        );
    let drawn = tympan_engine::embed::embed(
        "figure.toml",
        source.as_bytes(),
        None,
        &tympan_model::chart::NoData,
        &["light", "dark"],
        Want::Svg,
        false,
    );
    let moves: Vec<(&str, &str)> = drawn
        .report
        .looks
        .colors
        .iter()
        .map(|c| (c.name.as_str(), c.theme.as_str()))
        .collect();
    assert_eq!(moves, [("sun", "light"), ("brand", "dark")]);
}

#[test]
fn two_values_alike_in_one_theme_only_are_told_apart_there() {
    // Both are lifted to the floor on dark paper, to one grey.
    let chart = r##"[figure]
title = "Visits"
alt = "Visits rise."

[colors]
night = "#0A0A0C"
coal = "#222224"

[chart.visits]
x = "month"
series = [{ column = "a", color = "night" }, { column = "b", color = "coal" }]

[chart.visits.data]
month = [1, 2, 3]
a = [1, 2, 3]
b = [3, 4, 5]
"##;
    let outcome = check(chart, "dark");
    assert!(
        codes(&outcome).contains(&Code::W008),
        "{:?}",
        outcome.report
    );
    let apart = chart.replace("#222224", "#D0D0D4");
    assert!(!codes(&check(&apart, "light")).contains(&Code::W008));
}

#[test]
fn a_value_where_a_name_goes_is_put_under_colors() {
    let source = r##"[figure]
alt = "Two services."
areas = "a b"

[box]
a = { label = "A", color = "#F60" }
b = { label = "B", color = "#ff6600" }
"##;
    let outcome = check(source, "light");
    assert_eq!(codes(&outcome), [Code::S005, Code::S005]);
    let once = fixed(source, &outcome, 0);
    assert!(once.contains("[colors]\ncustom = \"#FF6600\"\n"), "{once}");
    // The second takes the name the first made.
    let outcome = check(&once, "light");
    assert_eq!(codes(&outcome), [Code::S005]);
    let twice = fixed(&once, &outcome, 0);
    assert_eq!(twice.matches("custom = ").count(), 1, "{twice}");
    let outcome = check(&twice, "light");
    assert!(outcome.report.ok(), "{twice}: {:?}", outcome.report);
}

#[test]
fn a_name_the_kit_has_and_values_that_are_not_colours_are_refused() {
    let source = r##"[figure]
alt = "A box."
areas = "a"

[colors]
blue = "#123456"
short = "#F60"
clear = "#B4530FFF"

[box]
a = { label = "A" }
"##;
    let outcome = check(source, "light");
    assert_eq!(codes(&outcome), [Code::S024, Code::K004, Code::K004]);
    assert!(outcome.artifact.is_none());
    let found = outcome.report.findings().diagnostics.as_slice();
    assert!(found[2].message.contains("opaque"), "{}", found[2].message);
    assert!(fixed(source, &outcome, 1).contains("short = \"#FF6600\""));

    let themed = source.replace("\"#123456\"", "{ light = \"#123456\" }");
    let outcome = check(&themed, "light");
    assert_eq!(codes(&outcome), [Code::S004]);
    let message = &outcome.report.findings().diagnostics[0].message;
    assert!(message.contains("[theme.<name>.color.blue]"), "{message}");
}

/// The parser takes TOML 1.1, as the kit format says.
#[test]
fn a_figure_may_break_an_inline_table_over_lines() {
    let source = "[figure]\nalt = \"A box.\"\nareas = \"a\"\n\n[box]\na = {\n  label = \"A\",\n}\n";
    assert!(check(source, "light").report.ok());
}
