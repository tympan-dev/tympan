//! Ink that is apart in a figure and would meet in the file snapped to a width: the lines of one
//! text are kept apart (#77); an arrowhead over its own route's bend (#78) and a symbol on its
//! box's border (#104) are X002.

use tympan_engine::{Options, Outcome, Want, run};

fn snapped(source: &str, width: u32) -> Outcome {
    let options = Options {
        theme: "",
        want: Want::SnappedSvg { width },
        geometry: false,
    };
    run("figure.toml", source.as_bytes(), None, &options)
}

/// The one message of a refusal, which must be X002, and the width it names.
fn refusal(source: &str, width: u32) -> (String, u32) {
    let outcome = snapped(source, width);
    assert!(outcome.artifact.is_none());
    let [diagnostic] = outcome.report.diagnostics() else {
        panic!("{:?}", outcome.report);
    };
    assert_eq!(diagnostic.code().to_string(), "X002");
    let named = diagnostic
        .message
        .split_once("It passes ")
        .and_then(|(_, rest)| rest.split(' ').next())
        .and_then(|n| n.parse().ok())
        .expect("a width that works");
    assert!(snapped(source, named).artifact.is_some(), "{named}");
    (diagnostic.message.clone(), named)
}

#[test]
fn lines_that_rounding_would_join_are_kept_apart() {
    let source = "[figure]\nareas = \"a\"\n\n[box.a]\nlabel = \"gjpqy\\nÅÉÎ Ž\"\n";
    assert!(snapped(source, 51).artifact.is_some());
}

#[test]
fn a_head_over_its_own_bend_is_x002() {
    let source = r#"[figure]
title = "x"
areas = """
b0 . b2
. . b4
"""

[box.b0]
label = "Überprüfung Internationalisation Internationalisation — Queue Internationalisation Ledger Store Internationalisation"
note = "a"
symbol = "queue"

[box.b2]
label = "Store gjpqy"
symbol = "service"

[box.b4]
label = "x"

[[edge]]
from = "b2"
to = "b4"
lane = "above"
"#;
    let (message, _) = refusal(source, 207);
    assert!(message.contains("onto a bend of its own line"), "{message}");
}

#[test]
fn a_symbol_on_its_border_is_x002() {
    let source = r#"[figure]
areas = "a b"

[box.a]
label = "x"
symbol = "document"

[box.b]
label = "extraordinarily Internationalisation extraordinarily Internationalisation extraordinarily"
"#;
    let (message, _) = refusal(source, 100);
    assert!(message.contains("the symbol of box 'a'"), "{message}");
}
