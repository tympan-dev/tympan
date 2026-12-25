//! `[[allow]]` on a hand-built scene: one exception named by the author covers every item of
//! the thing it names, and is unused only when it names no violation at all.

use tympan_engine::fixes::apply;
use tympan_engine::{Diagnostic, Options, Want, judge, run};
use tympan_kernel::{Edge, Item, Rect, Role, Scene};
use tympan_model::diag::Severity;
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
        strokes: Vec::new(),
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
fn one_exception_covers_a_whole_route_by_id_in_either_order() {
    for items in [r#""wire", "b""#, r#""b", "wire""#] {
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

/// Two routes of `first` and `second` legs, every leg painted on the same spot, so each leg of
/// one overlaps each leg of the other; one exception names the pair of routes.
fn piled_routes(first: usize, second: usize) -> Vec<Diagnostic> {
    let source = "[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"A\"\n[box.b]\nlabel = \"B\"\n\
                  [[edge]]\nid = \"one\"\nfrom = \"a\"\nto = \"b\"\n\
                  [[edge]]\nid = \"two\"\nfrom = \"a\"\nto = \"b\"\n\
                  [[allow]]\ncode = \"G007\"\nitems = [\"one\", \"two\"]\nreason = \"Meant.\"\n";
    let figure = tympan_source::parse("f.toml", source.as_bytes()).unwrap();
    let name = |text| Name::new(text).unwrap();
    let mut items = Vec::new();
    let mut table = ItemTable::default();
    for (id, at) in [("a", rect(0, 0, 20, 20)), ("b", rect(100, 0, 120, 20))] {
        items.push(Item {
            role: Role::Box,
            rect: at,
            slot: at,
            parent: None,
            edge: None,
        });
        table.push(ItemRef::Box(name(id)));
    }
    let mut edges = Vec::new();
    for (edge, legs) in [first, second].into_iter().enumerate() {
        edges.push(Edge {
            from: 0,
            to: 1,
            first: items.len(),
            count: legs,
            trunk: None,
        });
        for _ in 0..legs {
            let leg = rect(20, 9, 100, 11);
            items.push(Item {
                role: Role::Segment,
                rect: leg,
                slot: leg,
                parent: None,
                edge: Some(edge),
            });
            table.push(ItemRef::Edge(edge));
        }
    }
    let scene = Scene {
        canvas: rect(0, 0, 130, 90),
        clearance: 0,
        items,
        edges,
        allows: Vec::new(),
        strokes: Vec::new(),
    };
    judge(&figure, &scene, &table)
}

#[test]
fn more_exceptions_than_the_kernel_admits_leave_every_violation_standing() {
    let crossed = |found: &[Diagnostic]| codes(found).iter().any(|code| code == "G007");
    // A few legs: the one exception covers every overlap.
    assert!(!crossed(&piled_routes(3, 3)));
    // 257 by 256 overlaps are more exceptions than `ALLOW_LIMIT`: nothing is excused and the
    // figure does not pass. (At the limit itself `check` compares 2^33 pairs, too slow for a
    // test; the kernel's admission test covers the boundary.)
    let found = piled_routes(257, 256);
    assert!(crossed(&found));
    assert!(found.iter().any(|d| d.severity() == Severity::Error));
}

/// S029: an exception that names an edge by its place is refused, and the fix that writes the id
/// was tried.
#[test]
fn an_edge_named_by_its_place_is_refused_with_its_id() {
    let source = include_str!("fixtures/s029-edge-by-position.toml");
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    let check = |source: &str| run("f.toml", source.as_bytes(), None, &options).report;
    let report = check(source);
    let first = &report.diagnostics()[0];
    assert_eq!(first.code().to_string(), "S029", "{report:?}");
    assert!(first.message.contains("'desk>shelf'"), "{}", first.message);
    let [fix] = first.fixes.as_slice() else {
        panic!("one fix: {first:?}");
    };
    let fixed = apply(source, fix.edits()).expect("applied");
    assert!(fixed.contains(r#"items = ["desk>shelf", "repair"]"#));
    assert!(check(&fixed).ok(), "{:?}", check(&fixed));
}

/// Reports name an edge without an `id` by its ends, and a second with the same ends by its
/// order; an edge written above renames neither.
#[test]
fn an_edge_is_named_by_its_ends() {
    let source = "[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"A\"\n[box.b]\nlabel = \"B\"\n\
                  [[edge]]\nfrom = \"a\"\nto = \"b\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\n";
    let figure = |source: &str| tympan_source::parse("f.toml", source.as_bytes()).expect("read");
    let ids = |f: &Figure| {
        (0..f.edges.len())
            .map(|n| f.report_id(&ItemRef::Edge(n)))
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&figure(source)), ["a>b", "a>b~2"]);
    let above = source.replacen(
        "[[edge]]",
        "[[edge]]\nfrom = \"b\"\nto = \"a\"\n[[edge]]",
        1,
    );
    assert_eq!(ids(&figure(&above)), ["b>a", "a>b", "a>b~2"]);
}
