//! `to` or `from` in `[[edge]]` takes a list of box ids (#405).

use tympan_model::diag::Code;
use tympan_model::figure::{Lane, Port, PortAt, Side};
use tympan_model::head::HeadKind;
use tympan_model::id::ItemRef;
use tympan_source::parse;

const BOXES: &str = r#"[figure]
areas = """
.     well  .
barn  house mill
"""

[box]
well = { label = "Well" }
barn = { label = "Barn" }
house = { label = "House" }
mill = { label = "Mill" }
"#;

#[test]
fn to_list_expands_in_order_and_copies_every_key() {
    let source = format!(
        r#"{BOXES}
[[edge]]
from = "well"
to = ["barn", "house", "mill"]
from_label = "out"
to_label = "in"
color = "blue"
style = "dashed"
text = "note"
from_port = "s"
to_port = "n"
from_head = "open"
to_head = "diamond"
lane = "below"
trunk = "water"
via = [[10, 20], [10, 40]]
reveal = 2

[[edge]]
from = "barn"
to = "mill"
"#
    );
    let figure = parse("well.toml", source.as_bytes()).expect("valid");
    assert_eq!(figure.edges.len(), 4);

    let names: Vec<String> = (0..4)
        .map(|n| figure.report_id(&ItemRef::Edge(n)))
        .collect();
    assert_eq!(names, ["well>barn", "well>house", "well>mill", "barn>mill"]);

    let paths: Vec<String> = (0..4).map(|n| figure.edge_path(n)).collect();
    assert_eq!(
        paths,
        ["edge[0].to[0]", "edge[0].to[1]", "edge[0].to[2]", "edge[1]"]
    );

    for (i, target) in ["barn", "house", "mill"].into_iter().enumerate() {
        let edge = &figure.edges[i];
        assert_eq!(edge.from.value.as_str(), "well");
        assert_eq!(edge.from.path, "edge[0].from");
        assert_eq!(edge.to.value.as_str(), target);
        assert_eq!(edge.to.path, format!("edge[0].to[{i}]"));
        assert_eq!(edge.table_path(), Some("edge[0]"));
        assert_eq!(edge.id, None);
        assert_eq!(edge.labels.main, None);
        assert_eq!(
            edge.labels.from.as_ref().map(|v| v.value.as_str()),
            Some("out")
        );
        assert_eq!(
            edge.labels.to.as_ref().map(|v| v.value.as_str()),
            Some("in")
        );
        assert_eq!(
            edge.look.color.as_ref().map(|v| v.value.as_str()),
            Some("blue")
        );
        assert_eq!(
            edge.look.style.as_ref().map(|v| v.value.as_str()),
            Some("dashed")
        );
        assert_eq!(
            edge.labels.role.as_ref().map(|v| v.value.as_str()),
            Some("note")
        );
        assert_eq!(
            edge.from_end.port.as_ref().map(|v| v.value),
            Some(Port {
                side: Side::S,
                at: PortAt::Auto
            })
        );
        assert_eq!(
            edge.to_end.port.as_ref().map(|v| v.value),
            Some(Port {
                side: Side::N,
                at: PortAt::Auto
            })
        );
        assert_eq!(
            edge.from_end.head.as_ref().map(|v| v.value),
            Some(Some(HeadKind::Open))
        );
        assert_eq!(
            edge.to_end.head.as_ref().map(|v| v.value),
            Some(Some(HeadKind::Diamond))
        );
        assert_eq!(
            edge.routing.lane.as_ref().map(|v| v.value),
            Some(Lane::Below)
        );
        assert_eq!(
            edge.routing.trunk.as_ref().map(|v| v.value.as_str()),
            Some("water")
        );
        assert_eq!(edge.routing.via.as_ref().map(|v| v.value.len()), Some(2));
        assert_eq!(edge.reveal.as_ref().map(|v| v.value), Some(2));
    }
    assert_eq!(figure.edges[3].table_path(), Some("edge[1]"));
    assert_eq!(figure.edges[3].list_entry(), None);
}

#[test]
fn from_list_expands_in_order() {
    let source = format!(
        r#"{BOXES}
[[edge]]
from = ["barn", "house", "mill"]
to = "well"
style = "dotted"
"#
    );
    let figure = parse("well.toml", source.as_bytes()).expect("valid");
    assert_eq!(figure.edges.len(), 3);
    let names: Vec<String> = (0..3)
        .map(|n| figure.report_id(&ItemRef::Edge(n)))
        .collect();
    assert_eq!(names, ["barn>well", "house>well", "mill>well"]);
    let paths: Vec<String> = (0..3).map(|n| figure.edge_path(n)).collect();
    assert_eq!(
        paths,
        ["edge[0].from[0]", "edge[0].from[1]", "edge[0].from[2]"]
    );
    for edge in &figure.edges {
        assert_eq!(
            edge.look.style.as_ref().map(|v| v.value.as_str()),
            Some("dotted")
        );
    }
}

#[test]
fn duplicate_target_in_list_gets_twin_names() {
    let source = format!(
        r#"{BOXES}
[[edge]]
from = "well"
to = ["barn", "barn"]
"#
    );
    let figure = parse("well.toml", source.as_bytes()).expect("valid");
    assert_eq!(figure.report_id(&ItemRef::Edge(0)), "well>barn");
    assert_eq!(figure.report_id(&ItemRef::Edge(1)), "well>barn~2");
}

#[test]
fn refuses_both_ends_as_arrays() {
    let source = format!(
        r#"{BOXES}
[[edge]]
from = ["well", "barn"]
to = ["house", "mill"]
"#
    );
    let errors = parse("well.toml", source.as_bytes()).unwrap_err();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code(), Code::S013);
    assert_eq!(errors[0].subjects[0].path.as_deref(), Some("edge[0].to"));
    assert!(
        errors[0].message.contains("cannot both be arrays"),
        "{}",
        errors[0].message
    );
}

#[test]
fn refuses_empty_list() {
    for (edge, path) in [
        ("from = \"well\"\nto = []", "edge[0].to"),
        ("from = []\nto = \"well\"", "edge[0].from"),
    ] {
        let source = format!("{BOXES}\n[[edge]]\n{edge}\n");
        let errors = parse("well.toml", source.as_bytes()).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].code(), Code::S013);
        assert_eq!(errors[0].subjects[0].path.as_deref(), Some(path));
        assert!(errors[0].message.contains("empty"), "{}", errors[0].message);
    }
}

#[test]
fn refuses_id_and_label_on_list_edge() {
    let source = format!(
        r#"{BOXES}
[[edge]]
id = "pipes"
from = "well"
to = ["barn", "house", "mill"]
label = "water"
"#
    );
    let errors = parse("well.toml", source.as_bytes()).unwrap_err();
    let codes: Vec<(Code, Option<&str>)> = errors
        .iter()
        .map(|d| (d.code(), d.subjects[0].path.as_deref()))
        .collect();
    assert_eq!(
        codes,
        [
            (Code::S013, Some("edge[0].id")),
            (Code::S013, Some("edge[0].label")),
        ]
    );
}

#[test]
fn refuses_rows_and_wrong_types_in_list() {
    let source = r#"[figure]
areas = "well loan barn"
[box.well]
[box.barn]
[box.loan]
table = "id: int PK"

[[edge]]
from = "well"
to = ["barn", "loan.id", 7]
"#;
    let errors = parse("well.toml", source.as_bytes()).unwrap_err();
    let codes: Vec<(Code, Option<&str>)> = errors
        .iter()
        .map(|d| (d.code(), d.subjects[0].path.as_deref()))
        .collect();
    assert_eq!(
        codes,
        [
            (Code::S013, Some("edge[0].to[1]")),
            (Code::S004, Some("edge[0].to[2]")),
        ]
    );
    assert!(
        errors[0].message.contains("row of a table"),
        "{}",
        errors[0].message
    );
}

#[test]
fn reports_unknown_endpoint_with_list_entry_path_and_deduplicates_scalar_end() {
    let bad_entry = format!(
        r#"{BOXES}
[[edge]]
from = "well"
to = ["barn", "hoose", "mill"]
"#
    );
    let errors = parse("well.toml", bad_entry.as_bytes()).unwrap_err();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code(), Code::S012);
    assert_eq!(errors[0].subjects[0].path.as_deref(), Some("edge[0].to[1]"));
    assert_eq!(errors[0].subjects[0].id.as_deref(), Some("well>hoose"));
    assert!(errors[0].message.contains("did you mean `house`"));

    let bad_scalar = format!(
        r#"{BOXES}
[[edge]]
from = "wll"
to = ["barn", "house", "mill"]
"#
    );
    let errors = parse("well.toml", bad_scalar.as_bytes()).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code(), Code::S012);
    assert_eq!(errors[0].subjects[0].path.as_deref(), Some("edge[0].from"));
}

#[test]
fn s029_knows_edge_after_list_and_does_not_guess_list_edge_id() {
    let source = format!(
        r#"{BOXES}
[[edge]]
from = "well"
to = ["barn", "house", "mill"]

[[edge]]
from = "barn"
to = "mill"

[[allow]]
code = "G007"
items = ["edge[0]", "edge[1]"]
reason = "test"
"#
    );
    let errors = parse("well.toml", source.as_bytes()).unwrap_err();
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert_eq!(errors[0].code(), Code::S029);
    assert!(
        !errors[0].message.contains("this edge is"),
        "{}",
        errors[0].message
    );
    assert_eq!(errors[1].code(), Code::S029);
    assert!(
        errors[1].message.contains("this edge is 'barn>mill'"),
        "{}",
        errors[1].message
    );
}
