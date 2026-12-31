//! `[[allow]]` on a hand-built scene: one exception named by the author covers every item of
//! the thing it names, and is unused only when it names no violation at all.

use tympan_engine::fixes::apply;
use tympan_engine::{Diagnostic, Options, Want, judge, judge_excusing, run};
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
        groups: Vec::new(),
        curved: tympan_kernel::Curved::default(),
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
        groups: Vec::new(),
        curved: tympan_kernel::Curved::default(),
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
    let first = &report.findings().diagnostics[0];
    assert_eq!(first.code().to_string(), "S029", "{report:?}");
    assert!(first.message.contains("'desk>shelf'"), "{}", first.message);
    let [fix] = first.fixes.as_slice() else {
        panic!("one fix: {first:?}");
    };
    let fixed = apply(source, fix.edits()).expect("applied");
    assert!(fixed.contains(r#"items = ["desk>shelf", "repair"]"#));
    assert!(check(&fixed).ok(), "{:?}", check(&fixed));
}

/// S029 gives an edge's id only where it is certain. A table above that was not read shifts the
/// places of the edges read, and may be a twin of one of them.
#[test]
fn a_table_that_was_not_read_never_names_the_wrong_edge() {
    let source = |broken: usize, stated: &str| {
        let mut text = "[figure]\nareas = \"a b c d\"\n[box.a]\nlabel = \"A\"\n[box.b]\n\
                        label = \"B\"\n[box.c]\nlabel = \"C\"\n[box.d]\nlabel = \"D\"\n"
            .to_owned();
        for (n, (from, to)) in [("a", "b"), ("b", "c"), ("c", "d"), ("d", "a")]
            .iter()
            .enumerate()
        {
            let from = if n == broken {
                "1".to_owned()
            } else {
                format!("\"{from}\"")
            };
            let id = if n == 2 { stated } else { "" };
            text.push_str(&format!("[[edge]]\n{id}from = {from}\nto = \"{to}\"\n"));
        }
        text.push_str("[[allow]]\ncode = \"G007\"\nitems = [\"edge[2].label\"]\nreason = \"r\"\n");
        text
    };
    let s029 = |text: String| {
        let options = Options {
            theme: "",
            want: Want::Svg,
            geometry: false,
        };
        let report = run("f.toml", text.as_bytes(), None, &options).report;
        let found = report
            .findings()
            .diagnostics
            .iter()
            .find(|d| d.code().to_string() == "S029");
        let found = found.expect("S029").clone();
        let fixes: Vec<_> = found.fixes.iter().map(|f| f.title().to_owned()).collect();
        (found.message, found.subjects[0].id.clone(), fixes)
    };
    // The table above, or the one named, was not read: nothing says which edge it is.
    for broken in [0, 1, 2] {
        let (message, id, fixes) = s029(source(broken, ""));
        assert_eq!(
            message,
            "`edge[2].label` names an edge by its place in the file: name it by its id, or by \
             its ends as `from>to`."
        );
        assert_eq!((id, fixes), (None, Vec::new()), "broken {broken}");
    }
    // A broken table below changes nothing, and nor does one above an edge that states its id.
    for (text, id) in [
        (source(3, ""), "c>d.label"),
        (source(0, "id = \"last\"\n"), "last.label"),
    ] {
        let (message, subject, fixes) = s029(text);
        assert!(
            message.ends_with(&format!("this edge is '{id}'.")),
            "{message}"
        );
        assert_eq!(subject.as_deref(), Some(id));
        assert!(
            fixes.iter().all(|f| f.ends_with(&format!("to \"{id}\""))),
            "{fixes:?}"
        );
        assert_eq!(fixes.len(), 1);
    }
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

fn report_of(name: &str, text: &str) -> tympan_engine::Report {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    run(name, text.as_bytes(), None, &options).report
}

/// What an exception excuses is listed with what the report would have held, and the exception.
#[test]
fn an_excused_finding_is_listed_as_it_would_have_been_reported() {
    let source = include_str!("../../../examples/overrides/allow.toml");
    let (without, table) = source.split_once("[[allow]]").expect("its exception");
    let had = report_of("f.toml", without);
    let [refused] = had.findings().diagnostics.as_slice() else {
        panic!("one finding: {had:?}");
    };

    let report = report_of("f.toml", source);
    let non_reading: Vec<_> = report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| !d.code().is_reading_rule())
        .collect();
    assert!(report.ok() && non_reading.is_empty(), "{report:?}");
    let counts = report.findings().counts;
    assert_eq!((counts.error, counts.excused), (0, 1));
    let [entry] = report.findings().excused.as_slice() else {
        panic!("one excused: {report:?}");
    };
    assert_eq!(entry.finding.code().to_string(), "G003");
    assert_eq!(entry.finding.slug(), refused.slug());
    assert_eq!(entry.finding.message, refused.message);
    assert_eq!(entry.finding.subjects, refused.subjects);
    assert_eq!(entry.finding.measurements, refused.measurements);
    assert!(entry.finding.fixes.is_empty() && entry.finding.cause.is_none());
    assert_eq!((entry.allow.index, entry.allow.line), (0, 17));
    assert!(
        table.contains(&entry.allow.reason),
        "{}",
        entry.allow.reason
    );

    // Without an exception there is nothing to list, and a second one is A001 and excuses
    // nothing more.
    assert!(had.findings().excused.is_empty() && had.findings().counts.excused == 0);
    let twice = format!("{source}\n[[allow]]{table}");
    let report = report_of("f.toml", &twice);
    let [entry] = report.findings().excused.as_slice() else {
        panic!("one excused: {report:?}");
    };
    assert_eq!(entry.allow.index, 0, "the first that names it");
}

/// One exception covers every finding about its items, here five of a route, and each is listed
/// with its amounts, as the report would have held it.
#[test]
fn every_finding_an_exception_covers_is_listed() {
    let (scene, table) = scene();
    let (found, excused) = judge_excusing(&figure(&[("G006", r#""wire", "b""#)]), &scene, &table);
    assert!(found.is_empty(), "{found:?}");
    let listed: Vec<_> = excused.iter().map(|entry| entry.finding.clone()).collect();
    assert_eq!(listed, judged(&[]));
    assert_eq!(listed.len(), 5);
}
