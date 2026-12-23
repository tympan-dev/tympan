//! `[[allow]]` on a hand-built scene: one exception named by the author covers every item of
//! the thing it names, and is unused only when it names no violation at all.

use tympan_engine::{Diagnostic, judge};
use tympan_kernel::{Edge, Item, Rect, Role, Scene};
use tympan_model::figure::Figure;
use tympan_model::id::{ItemRef, ItemTable, Name};

/// Three boxes and an edge from `a` to `c`, with the given `[[allow]]` tables.
fn figure(allows: &[(&str, &str)]) -> Figure {
    let mut source = String::from(
        "[figure]\nareas = \"a b c\"\n[box.a]\nlabel = \"A\"\n[box.b]\nlabel = \"B\"\n\
         [box.c]\nlabel = \"C\"\n[[edge]]\nid = \"wire\"\nfrom = \"a\"\nto = \"c\"\n",
    );
    for (code, items) in allows {
        source.push_str(&format!(
            "[[allow]]\ncode = \"{code}\"\nitems = [{items}]\nreason = \"Meant.\"\n"
        ));
    }
    tympan_source::parse("f.toml", source.as_bytes()).unwrap()
}

fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
    Rect {
        x0: x0 * 1024,
        y0: y0 * 1024,
        x1: x1 * 1024,
        y1: y1 * 1024,
    }
}

/// The route leaves `a`, turns twice inside `b` and enters `c`: three legs and two bends, all
/// five of which meet `b`.
fn scene() -> (Scene, ItemTable) {
    let name = |text| Name::new(text).unwrap();
    let mut items = Vec::new();
    let mut table = ItemTable::default();
    let mut push = |role, rect, edge, what| {
        items.push(Item {
            role,
            rect,
            slot: rect,
            parent: None,
            edge,
        });
        table.push(what);
    };
    for (id, at) in [
        ("a", rect(0, 0, 20, 20)),
        ("b", rect(40, 0, 90, 70)),
        ("c", rect(100, 60, 120, 80)),
    ] {
        push(Role::Box, at, None, ItemRef::Box(name(id)));
    }
    for leg in [
        rect(20, 9, 61, 11),
        rect(59, 9, 61, 71),
        rect(59, 69, 100, 71),
    ] {
        push(Role::Segment, leg, Some(0), ItemRef::Edge(0));
    }
    for bend in [rect(55, 9, 61, 15), rect(59, 65, 65, 71)] {
        push(Role::Mark, bend, Some(0), ItemRef::Edge(0));
    }
    let scene = Scene {
        canvas: rect(0, 0, 130, 90),
        clearance: 0,
        items,
        edges: vec![Edge {
            from: 0,
            to: 2,
            first: 3,
            count: 3,
            trunk: None,
        }],
        allows: Vec::new(),
    };
    (scene, table)
}

fn judged(allows: &[(&str, &str)]) -> Vec<Diagnostic> {
    let (scene, table) = scene();
    judge(&figure(allows), &scene, &table)
}

fn codes(found: &[Diagnostic]) -> Vec<String> {
    found.iter().map(|d| d.code().to_string()).collect()
}

#[test]
fn without_an_exception_every_leg_and_bend_is_found() {
    assert_eq!(codes(&judged(&[])), ["G006"; 5]);
}

#[test]
fn one_exception_covers_a_whole_route_by_id_or_number_in_either_order() {
    for items in [r#""wire", "b""#, r#""edge[0]", "b""#, r#""b", "wire""#] {
        assert_eq!(judged(&[("G006", items)]), [], "{items}");
    }
    // Declared twice, both are used.
    let twice = [("G006", r#""wire", "b""#), ("G006", r#""b", "wire""#)];
    assert_eq!(judged(&twice), []);
}

#[test]
fn an_exception_that_names_no_violation_is_a001_and_hides_nothing() {
    // Another box, another rule, one item where the rule has two, and an item that is not
    // in the scene.
    for (code, items) in [
        ("G006", r#""wire", "c""#),
        ("G007", r#""wire", "b""#),
        ("G006", r#""wire""#),
        ("G006", r#""wire.mark", "b""#),
    ] {
        let found = judged(&[(code, items)]);
        assert_eq!(
            codes(&found),
            ["G006", "G006", "G006", "G006", "G006", "A001"],
            "{code} {items}"
        );
    }
}

#[test]
fn each_unused_exception_is_reported_under_its_own_number() {
    let allows = [
        ("G003", r#""a", "b""#),
        ("G006", r#""wire", "b""#),
        ("G003", r#""a", "b""#),
    ];
    let found = judged(&allows);
    assert_eq!(codes(&found), ["A001", "A001"]);
    assert_eq!(
        found[1].message,
        "The exception allow[2] excuses nothing: there is no G003 finding on 'a' and 'b'."
    );
    assert_eq!(found[1].subjects[0].path.as_deref(), Some("allow[2]"));
}

#[test]
fn an_exception_about_a_box_covers_that_box_only() {
    let (mut scene, table) = scene();
    // `a` and `b` overlap, and so do `b` and `c`; the route is left out.
    scene.items.truncate(3);
    scene.items[1].rect = rect(10, 0, 110, 70);
    scene.items[1].slot = scene.items[1].rect;
    scene.edges.clear();
    let mut short = ItemTable::default();
    for what in table.iter().take(3) {
        short.push(what.clone());
    }
    let found = judge(&figure(&[("G003", r#""b", "a""#)]), &scene, &short);
    assert_eq!(codes(&found), ["G003"]);
    assert_eq!(found[0].subjects[1].id.as_deref(), Some("c"));
}
