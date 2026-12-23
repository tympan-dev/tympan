//! One fixture for every source code: the code, the TOML path, the line and the column.

use tympan_model::diag::Diagnostic;
use tympan_source::{MAX_BYTES, MAX_DEPTH, MAX_DIAGNOSTICS, MAX_ITEMS, parse};

fn errors(text: &[u8]) -> Vec<Diagnostic> {
    match parse("figure.toml", text) {
        Ok(_) => panic!("accepted: {}", String::from_utf8_lossy(text)),
        Err(errors) => errors,
    }
}

/// `CODE path line:column` of each diagnostic.
fn places(errors: &[Diagnostic]) -> Vec<String> {
    errors
        .iter()
        .map(|d| {
            let subject = d.subjects.first().expect("a subject");
            let place = subject.location.map_or_else(
                || "-".to_owned(),
                |l| format!("{}:{}", l.line(), l.column()),
            );
            let path = subject.path.as_deref().unwrap_or("-");
            format!("{} {path} {place}", d.code())
        })
        .collect()
}

macro_rules! fixture {
    ($test:ident, $file:literal, $expected:expr, $message:literal) => {
        #[test]
        fn $test() {
            let found = errors(include_bytes!(concat!("fixtures/invalid/", $file)));
            assert_eq!(places(&found), $expected, "{found:?}");
            let message = &found.first().expect("one").message;
            assert!(message.contains($message), "{message}");
        }
    };
}

fixture!(s001, "s001-utf8.toml", ["S001 - 5:11"], "not UTF-8");
fixture!(s002, "s002-syntax.toml", ["S002 - 4:7"], "expected `]`");
fixture!(
    s003,
    "s003-unknown-key.toml",
    ["S003 box.b.colour 9:1"],
    "did you mean `color`?"
);
fixture!(
    s004,
    "s004-wrong-type.toml",
    ["S004 box.b.label 8:9"],
    "must be a string, not an integer"
);
fixture!(
    s005,
    "s005-bad-id.toml",
    ["S005 figure.areas 2:12"],
    "write `gate`"
);
fixture!(
    s006,
    "s006-duplicate-id.toml",
    ["S006 box.a 10:6"],
    "declared twice"
);
fixture!(
    s007,
    "s007-rows.toml",
    ["S007 figure.areas 4:1"],
    "Row 2 of figure.areas has 1 cell but row 1 has 2"
);
fixture!(
    s008,
    "s008-not-rectangle.toml",
    ["S008 figure.areas 3:1", "S008 figure.areas 3:3"],
    "is not a rectangle"
);
fixture!(
    s009,
    "s009-undeclared.toml",
    ["S009 figure.areas 2:14"],
    "there is no [box.ingset]. The boxes are `a`, `b`."
);
fixture!(
    s010,
    "s010-never-placed.toml",
    ["S010 box.c 10:1"],
    "declared but never placed"
);
fixture!(
    s011,
    "s011-placed-twice.toml",
    ["S011 box.a.areas 6:10"],
    "in figure.areas and in box.a.areas"
);
fixture!(
    s012,
    "s012-unknown-endpoint.toml",
    ["S012 edge[0].from 11:8"],
    "did you mean `ingest`?"
);
fixture!(
    s013,
    "s013-value.toml",
    ["S013 box.b.width 9:9"],
    "use a multiple of 0.125, such as 0 or 0.125"
);
fixture!(
    s013_shape,
    "s013-shape.toml",
    ["S013 box.b.shape 8:9"],
    "write rectangle, cylinder, document, hexagon, queue"
);
fixture!(
    s014,
    "s014-port.toml",
    ["S014 edge[0].from_port 13:13"],
    "a side n, e, s or w"
);
fixture!(
    s014_head,
    "s014-head.toml",
    ["S014 edge[0].to_head 13:11"],
    "write none, triangle, open, hollow-triangle"
);
fixture!(
    s015,
    "s015-allow.toml",
    ["S015 allow[0].reason 10:1"],
    "needs `reason`"
);
fixture!(
    s016,
    "s016-nesting.toml",
    ["S016 - 13:23"],
    "nests too deeply"
);
fixture!(
    s017,
    "s017-via.toml",
    ["S017 edge[0].via[1] 13:18"],
    "both x and y"
);

#[test]
fn a_file_over_one_mebibyte_is_refused() {
    let found = errors(&vec![b'#'; MAX_BYTES + 1]);
    assert_eq!(places(&found), ["S016 - -"]);
}

#[test]
fn more_than_4096_items_are_refused() {
    let text = format!(
        "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"A\"\n{}",
        "[[edge]]\nfrom = \"a\"\nto = \"a\"\n".repeat(MAX_ITEMS)
    );
    let found = errors(text.as_bytes());
    assert_eq!(places(&found), ["S016 - -"]);
}

#[test]
fn too_many_cells_are_refused() {
    let text = format!(
        "[figure]\nareas = \"{}\"\n[box.a]\nlabel = \"A\"\n",
        "a ".repeat(100_000)
    );
    let found = errors(text.as_bytes());
    assert!(
        places(&found).contains(&"S016 figure.areas 2:9".to_owned()),
        "{found:?}"
    );
}

#[test]
fn long_keys_and_deep_tables_are_refused_before_a_tree_is_built() {
    let dotted = format!("{}= 1", "a.".repeat(100_000));
    let tables = format!("x = {}1{}", "{a.b.c.d = ".repeat(5000), "}".repeat(5000));
    let header = format!("[{}]", vec!["a"; 1000].join("."));
    for text in [dotted, tables, header, "x = [".repeat(100_000)] {
        let found = errors(text.as_bytes());
        assert_eq!(found.first().expect("one").code().to_string(), "S016");
    }
    // Stray closers do not hide nesting.
    let stray = "x = {a = ] [".repeat(2000);
    assert_eq!(errors(stray.as_bytes())[0].code().to_string(), "S016");
}

#[test]
fn a_flood_of_errors_is_capped_and_counted() {
    let text = "=\n".repeat(400_000);
    let found = errors(text.as_bytes());
    assert_eq!(found.len(), MAX_DIAGNOSTICS);
    assert!(
        found[MAX_DIAGNOSTICS - 1]
            .message
            .contains("more errors not shown")
    );
}

#[test]
fn every_fault_of_a_file_is_reported_at_once_in_source_order() {
    let text = r#"
[figure]
areas = "a b missing"
gaps = 3

[box.a]
label = "A"
width = -1

[box.b]
label = "B"
align = "middle"

[box.lost]
label = "L"

[[edge]]
from = "a"
to = "c"
lane = "sideways"

[[edge]]
from = "a"

[[allow]]
code = "S001"
items = []
reason = " "
"#;
    let found = errors(text.as_bytes());
    assert_eq!(
        places(&found),
        [
            "S009 figure.areas 3:14",
            "S003 figure.gaps 4:1",
            "S013 box.a.width 8:9",
            "S013 box.b.align 12:9",
            "S010 box.lost 14:1",
            "S012 edge[0].to 19:6",
            "S014 edge[0].lane 20:8",
            "S004 edge[1].to 22:1",
            "S015 allow[0].code 26:8",
            "S013 allow[0].items 27:9",
            "S015 allow[0].reason 28:10",
        ],
        "{found:#?}"
    );
}

#[test]
fn an_edge_keeps_its_source_number_and_its_id() {
    let text = "[figure]\nareas = \"a b\"\n[box.a]\nlabel=\"A\"\n[box.b]\nlabel=\"B\"\n\
                [[edge]]\nfrom = 1\nto = \"b\"\n[[edge]]\nid = \"back\"\nfrom = \"b\"\nto = \"z\"\n\
                [[edge]]\nfrom = \"b\"\nto = \"y\"\n";
    let found = errors(text.as_bytes());
    let ids: Vec<_> = found.iter().map(|d| d.subjects[0].id.as_deref()).collect();
    assert_eq!(ids, [Some("edge[0]"), Some("back"), Some("edge[2]")]);
}

#[test]
fn containers_nest_to_a_bound() {
    let nested = |containers: usize| {
        let mut text = "[figure]\nareas = \"c0\"\n".to_owned();
        for n in 0..containers {
            let inner = n + 1;
            text.push_str(&format!(
                "[box.c{n}]\nlabel = \"x\"\nareas = \"c{inner}\"\n"
            ));
        }
        text.push_str(&format!("[box.c{containers}]\nlabel = \"x\"\n"));
        parse("figure.toml", text.as_bytes())
    };
    assert!(nested(MAX_DEPTH).is_ok());
    let found = nested(MAX_DEPTH + 40).expect_err("too deep");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].code().to_string(), "S016");
}

#[test]
fn a_box_section_of_the_wrong_shape_is_one_fault_each() {
    let found = errors(b"[[box]]\nlabel = \"A\"\n[figure]\nareas = \"a\"\n");
    assert_eq!(places(&found), ["S004 box 1:1"]);
}
