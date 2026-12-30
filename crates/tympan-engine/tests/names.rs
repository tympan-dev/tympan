//! A misspelt colour, style, text role, theme or shape with one close name gets that name as a tried
//! fix (#81).

use tympan_engine::fixes::apply;
use tympan_engine::report::encode;
use tympan_engine::{Options, Report, Severity, Want, run};

fn check(source: &str) -> Report {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    run("f.toml", source.as_bytes(), None, &options).report
}

const FIGURE: &str = r#"[figure]
title = "Bread"
alt = "The dough is mixed and then baked."
areas = "mix bake"
column_gap = 120

[box.mix]
label = "Mix"

[box.bake]
label = "Bake"

[[edge]]
from = "mix"
to = "bake"
"#;

/// `FIGURE` with `line` after the key `after`.
fn with(after: &str, line: &str) -> String {
    FIGURE.replacen(after, &format!("{after}\n{line}"), 1)
}

/// The one error of the figure, and the source after its first fix, if it has one.
fn said(source: &str) -> (String, String, Option<String>) {
    let report = check(source);
    let mut errors = report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| d.severity() == Severity::Error);
    let first = errors.next().expect("an error");
    assert!(
        errors.next().is_none(),
        "{}",
        String::from_utf8_lossy(&encode(&report))
    );
    let fixed = first
        .fixes
        .first()
        .map(|fix| apply(source, fix.edits()).expect("the edits fit"));
    (first.code().to_string(), first.message.clone(), fixed)
}

#[test]
fn a_misspelt_name_is_put_right() {
    for (after, wrong, meant, code) in [
        (r#"label = "Mix""#, r#"color = "oragne""#, "orange", "K003"),
        (r#"label = "Mix""#, "color = 'jdae'", "jade", "K003"),
        (
            r#"label = "Mix""#,
            r#"shape = "cylnder""#,
            "cylinder",
            "S013",
        ),
        (
            r#"label = "Mix""#,
            r#"style = "contaner""#,
            "container",
            "K003",
        ),
        (r#"label = "Mix""#, r#"text = "nte""#, "note", "K003"),
        (r#"to = "bake""#, r#"style = "dahsed""#, "dashed", "K003"),
        (r#"to = "bake""#, r#"color = "gren""#, "green", "K003"),
        (r#"to = "bake""#, r#"text = "egde""#, "edge", "K003"),
        (r#"title = "Bread""#, r#"theme = "ligth""#, "light", "K006"),
    ] {
        // An edge text role is looked up only for a label.
        let line = if meant == "edge" {
            format!("label = \"then\"\n{wrong}")
        } else {
            wrong.to_owned()
        };
        let (found, message, fixed) = said(&with(after, &line));
        assert_eq!(found, code, "{wrong}");
        assert!(
            message.ends_with(&format!("; did you mean `{meant}`?")),
            "{message}"
        );
        let fixed = fixed.unwrap_or_else(|| panic!("no fix for {wrong}"));
        assert!(fixed.contains(&format!("\"{meant}\"")), "{fixed}");
        let after = check(&fixed);
        assert!(after.ok(), "{}", String::from_utf8_lossy(&encode(&after)));
    }
}

#[test]
fn no_name_is_guessed() {
    // None close. Two close ones are the case of `tympan_model::near`'s own tests: the built-in
    // kit has no two names so alike.
    for (after, wrong) in [
        (r#"label = "Mix""#, r#"color = "puce""#),
        (r#"title = "Bread""#, r#"theme = "sepia""#),
    ] {
        let (_, message, fixed) = said(&with(after, wrong));
        assert!(!message.contains("did you mean"), "{message}");
        assert_eq!(fixed, None, "{wrong}");
    }
}

#[test]
fn a_name_is_offered_though_the_figure_has_another_fault() {
    let source = with(r#"label = "Mix""#, r#"color = "oragne""#).replacen(
        r#"label = "Bake""#,
        "label = \"Bake the long loaves\"\nwidth = 40",
        1,
    );
    let (_, _, fixed) = said(&source);
    let after = check(&fixed.expect("the name is still offered"));
    assert!(
        after
            .findings()
            .diagnostics
            .iter()
            .all(|d| d.code().to_string() != "K003")
    );
    assert!(!after.ok());
}

#[test]
fn a_word_for_a_thing_is_told_its_name() {
    for (after, wrong, word, name) in [
        (r#"label = "Mix""#, r#"color = "purple""#, "purple", "iris"),
        (r#"label = "Mix""#, r#"color = "gray""#, "gray", "slate"),
        (r#"to = "bake""#, r#"color = "teal""#, "teal", "cyan"),
        (
            r#"label = "Mix""#,
            r#"shape = "database""#,
            "database",
            "cylinder",
        ),
        (r#"label = "Mix""#, r#"style = "db""#, "db", "cylinder"),
        (
            r#"label = "Mix""#,
            r#"shape = "rhombus""#,
            "rhombus",
            "diamond",
        ),
        (r#"label = "Mix""#, r#"style = "actor""#, "actor", "person"),
    ] {
        let (_, message, fixed) = said(&with(after, wrong));
        assert!(
            message.ends_with(&format!("; its {word} is `{name}`.")),
            "{message}"
        );
        let fixed = fixed.unwrap_or_else(|| panic!("no fix for {wrong}"));
        assert!(fixed.contains(&format!("\"{name}\"")), "{fixed}");
        let after = check(&fixed);
        assert!(after.ok(), "{}", String::from_utf8_lossy(&encode(&after)));
    }
    // The kit has no hue that is honestly gold.
    let (_, message, fixed) = said(&with(r#"label = "Mix""#, r#"color = "gold""#));
    assert!(!message.contains("; its "), "{message}");
    assert_eq!(fixed, None);
}

/// The fixes of the errors reported, made one after the other until the figure passes.
fn mended(mut source: String) -> (usize, String) {
    for round in 0..6 {
        let report = check(&source);
        if report.ok() {
            return (round, source);
        }
        let fix = report
            .findings()
            .diagnostics
            .iter()
            .find_map(|d| d.fixes.first())
            .unwrap_or_else(|| panic!("no fix: {}", String::from_utf8_lossy(&encode(&report))));
        source = apply(&source, fix.edits()).expect("the edits fit");
    }
    panic!("still refused: {source}");
}

#[test]
fn two_misspelt_names_are_put_right_one_after_the_other() {
    let colour = with(r#"label = "Mix""#, r#"color = "oragne""#);
    // The source's fault hides the kit's, on another box and on the same one.
    for after in [r#"label = "Bake""#, r#"label = "Mix""#] {
        let both = colour.replacen(after, &format!("{after}\nshape = \"cilinder\""), 1);
        let (rounds, fixed) = mended(both);
        assert_eq!(rounds, 2, "{fixed}");
        assert!(fixed.contains(r#"shape = "cylinder""#), "{fixed}");
        assert!(fixed.contains(r#"color = "orange""#), "{fixed}");
    }
    let keys = colour.replacen(r#"label = "Bake""#, "lable = \"Bake\"", 1);
    assert_eq!(mended(keys).0, 2);
}

#[test]
fn a_name_that_would_be_refused_where_it_is_put_is_not_offered() {
    // The shape is spelt right and still cannot stand beside a style.
    let source = with(
        r#"label = "Mix""#,
        "style = \"plain\"\nshape = \"cilinder\"",
    );
    let report = check(&source);
    assert!(
        report
            .findings()
            .diagnostics
            .iter()
            .all(|d| d.fixes.is_empty()),
        "{}",
        String::from_utf8_lossy(&encode(&report))
    );
}
