//! S003: keys brought from other diagram languages stay errors, with tried rewrites (#406).

use tympan_engine::fixes::apply;
use tympan_engine::{Code, Diagnostic, Options, Report, Want, run};

const FIGURE: &str = r#"[figure]
areas = "desk shelf"
[box]
desk = { label = 'Desk' }
shelf = { label = "Shelf" }
[[edge]]
from = "desk"
to = "shelf"
"#;

fn check(source: &str) -> Report {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    run("f.toml", source.as_bytes(), None, &options).report
}

fn unknown<'a>(report: &'a Report, path: &str) -> &'a Diagnostic {
    assert!(!report.ok());
    report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::S003 && d.subjects[0].path.as_deref() == Some(path))
        .unwrap_or_else(|| panic!("no S003 for {path}: {report:?}"))
}

fn fixed(source: &str, path: &str, hint: &str) -> String {
    let report = check(source);
    let d = unknown(&report, path);
    assert!(d.message.contains(hint), "{d:?}");
    let [fix] = d.fixes.as_slice() else {
        panic!("{d:?}")
    };
    let after = apply(source, fix.edits()).expect("edits fit");
    let checked = check(&after);
    assert_eq!(fix.ok(), checked.ok(), "{after}");
    assert_eq!(fix.errors(), checked.findings().counts.error, "{after}");
    assert_eq!(fix.canvas(), checked.run().canvas, "{after}");
    after
}

#[test]
fn each_of_the_three_keys_gets_its_own_fix() {
    let source = include_str!("fixtures/s003-foreign-keys.toml");
    let report = check(source);
    assert_eq!(report.findings().counts.error, 3);
    for (path, old, new) in [
        ("figure.direction", "direction = \"right\"\n", ""),
        (
            "edge[0].bidirectional",
            "bidirectional = true",
            "from_head = \"triangle\"",
        ),
        ("edge[1].arrow", "arrow = \"none\"", "to_head = \"none\""),
    ] {
        assert_eq!(fixed(source, path, new), source.replace(old, new));
    }
}

#[test]
fn heads_at_either_end() {
    for (key, value, new) in [
        ("bidirectional", "true", "from_head = \"triangle\""),
        ("both", "true", "from_head = \"triangle\""),
        ("dir", "'both'", "from_head = \"triangle\""),
        ("arrow", "\"none\"", "to_head = \"none\""),
        (
            "arrowhead",
            "\"hollow-diamond\"",
            "to_head = \"hollow-diamond\"",
        ),
        ("head", "\"cf-many\"", "to_head = \"cf-many\""),
    ] {
        let source = format!("{FIGURE}{key} = {value} # keep\n");
        let after = fixed(
            &source,
            &format!("edge[0].{key}"),
            &format!("write `{new}`"),
        );
        assert_eq!(after, format!("{FIGURE}{new} # keep\n"));
        assert!(check(&after).ok());
    }
}

#[test]
fn only_the_direction_key_goes() {
    let hint = "the order in `areas` says the direction; remove the key";
    for key in ["direction", "rankdir", "layout"] {
        let source = FIGURE.replace("areas =", &format!("{key} = 'right' # keep\nareas ="));
        assert_eq!(
            fixed(&source, &format!("figure.{key}"), hint),
            FIGURE.replace("areas =", "# keep\nareas =")
        );
    }
    let inline = FIGURE.replace(
        "[figure]\nareas = \"desk shelf\"",
        "figure = { layout = 'right', areas = 'desk shelf' }",
    );
    assert_eq!(
        fixed(&inline, "figure.layout", hint),
        inline.replace("layout = 'right',", "")
    );
}

#[test]
fn two_endpoints_on_one_edge_are_independent() {
    let source = FIGURE
        .replace("from =", "id = 'trip'\nsource =")
        .replace("to =", "target =");
    for (key, to) in [("source", "from"), ("target", "to")] {
        let after = fixed(&source, &format!("edge[0].{key}"), &format!("write `{to}`"));
        assert_eq!(after, source.replace(key, to));
    }
}

#[test]
fn a_box_name_or_title_becomes_its_label() {
    for key in ["name", "title"] {
        let source = FIGURE.replacen("label", key, 1);
        assert_eq!(
            fixed(&source, &format!("box.desk.{key}"), "write `label`"),
            FIGURE
        );
    }
}

#[test]
fn no_arrangement_or_head_is_guessed() {
    for key in ["group", "parent", "children"] {
        let source = FIGURE.replace("'Desk'", &format!("'Desk', {key} = ['shelf']"));
        let report = check(&source);
        let d = unknown(&report, &format!("box.desk.{key}"));
        assert!(
            d.message
                .contains("a container is a box with its own `areas`")
        );
        assert!(d.fixes.is_empty());
    }
    for value in ["'feather'", "false"] {
        let report = check(&format!("{FIGURE}arrow = {value}"));
        let d = unknown(&report, "edge[0].arrow");
        assert!(
            d.message
                .contains("`to_head` takes one of none, triangle, open")
        );
        assert!(d.message.contains("cf-many-required"));
        assert!(d.fixes.is_empty());
    }
}

#[test]
fn no_fix_for_a_different_value_or_an_already_stated_head() {
    for extra in [
        "both = false",
        "dir = 'back'",
        "from_head = 'open'\nboth = true",
        "to_head = 'none'\nhead = 'open'",
    ] {
        let report = check(&format!("{FIGURE}{extra}\n"));
        assert!(!report.ok());
        assert!(
            report
                .findings()
                .diagnostics
                .iter()
                .all(|d| d.fixes.is_empty()),
            "{report:?}"
        );
    }
}

#[test]
fn renaming_a_key_cannot_put_a_number_where_text_goes() {
    for (source, path) in [
        (
            FIGURE.replace("label = 'Desk'", "title = 9"),
            "box.desk.title",
        ),
        (
            FIGURE.replace("from = \"desk\"", "source = 9"),
            "edge[0].source",
        ),
    ] {
        assert!(unknown(&check(&source), path).fixes.is_empty());
    }
}
