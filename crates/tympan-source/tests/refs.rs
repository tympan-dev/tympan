//! Lines that end at a row: `->` of a row, `box.row` as the end of an edge, and what is refused
//! of them ([tables RFC, "Tables"]).
//!
//! [tables RFC, "Tables"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-tables-and-classes.md#tables

use std::collections::BTreeSet;

use tympan_model::diag::Diagnostic;
use tympan_model::figure::{EdgeDecl, Figure};
use tympan_model::head::HeadKind;
use tympan_model::id::{ItemRef, RowPart};
use tympan_source::{parse, repairs};

const MEMBER: &str = "id: integer PK\nname: text\nmoney: numeric";

/// Loans and members side by side with a plain box `day`; `loan` has these rows, the first on
/// line 6.
fn figure(rows: &str, more: &str) -> String {
    format!(
        "[figure]\nareas = \"loan member day\"\n\n[box.loan]\ntable = '''\n{rows}\n'''\n\n\
         [box.member]\ntable = '''\n{MEMBER}\n'''\n\n[box.day]\nlabel = \"Day\"\n{more}"
    )
}

fn read(source: &str) -> Figure {
    parse("figure.toml", source.as_bytes()).unwrap_or_else(|e| panic!("{e:?}\n{source}"))
}

fn errors(source: &str) -> Vec<Diagnostic> {
    match parse("figure.toml", source.as_bytes()) {
        Ok(_) => panic!("accepted: {source}"),
        Err(errors) => errors,
    }
}

fn codes(errors: &[Diagnostic]) -> Vec<String> {
    errors.iter().map(|d| d.code().to_string()).collect()
}

/// The source with every repair of its report made at once.
fn repaired(source: &str) -> String {
    let mut out = source.to_owned();
    let mut edits: Vec<_> = repairs("figure.toml", source.as_bytes())
        .into_iter()
        .flat_map(|r| r.edits)
        .collect();
    edits.sort_by_key(|(span, _)| std::cmp::Reverse(*span));
    for (span, text) in edits {
        out.replace_range(span.start()..span.end(), &text);
    }
    out
}

/// `from.row>to.row` with the heads.
fn said(edge: &EdgeDecl) -> (String, Option<HeadKind>, Option<HeadKind>) {
    let end = |name: &str, row: Option<&str>| match row {
        Some(row) => format!("{name}.{row}"),
        None => name.to_owned(),
    };
    let ends = format!(
        "{}>{}",
        end(edge.from.value.as_str(), edge.row(false)),
        end(edge.to.value.as_str(), edge.row(true))
    );
    let head = |h: &Option<tympan_model::span::Located<Option<HeadKind>>>| {
        h.as_ref().and_then(|h| h.value)
    };
    (ends, head(&edge.from_end.head), head(&edge.to_end.head))
}

/// The crow's feet follow from the row: one where it is `unique` or the only `PK`, and at the
/// other end none allowed where the type ends in `?`.
#[test]
fn a_row_that_refers_states_an_edge_with_its_crows_feet() {
    use HeadKind::{Many, One, OneRequired};
    let cases = [
        ("m: integer -> member.id", "FK", Many, OneRequired),
        ("m: integer? -> member.id", "FK", Many, One),
        ("m: integer unique -> member.id", "FK UQ", One, OneRequired),
        ("m: integer PK -> member.id", "PK FK", One, OneRequired),
        (
            "x: integer PK\nm: integer PK -> member.id",
            "PK FK",
            Many,
            OneRequired,
        ),
        (
            "x: integer PK\nm: integer PK unique -> member.id",
            "PK FK UQ",
            One,
            OneRequired,
        ),
    ];
    for (rows, keys, tail, head) in cases {
        let source = figure(rows, "");
        let figure = read(&source);
        assert_eq!(figure.edges.len(), 1, "{rows}");
        let edge = &figure.edges[0];
        assert!(edge.by_row);
        let ends = "loan.m>member.id".to_owned();
        assert_eq!(said(edge), (ends, Some(tail), Some(head)), "{rows}");
        let table = figure.boxes[0].inside.table.as_ref().expect("a table");
        assert_eq!(table.row("m").expect("the row").keys(), keys, "{rows}");
        // Each part is found in the file where it stands.
        let of = |span: tympan_model::span::Span| &source[span.start()..span.end()];
        assert_eq!(of(edge.to.span), "member");
        assert_eq!(of(edge.to_end.row.as_ref().expect("a row").span), "id");
        assert_eq!(figure.edge_path(0), "box.loan.table");
    }
}

/// Edges of rows come after the `[[edge]]`s, in the order of the boxes and of their rows.
#[test]
fn the_edges_of_rows_follow_the_others_in_the_order_of_the_file() {
    let source = figure(
        "a: integer -> member.id\nb: integer -> member.name",
        "\n[[edge]]\nfrom = \"loan\"\nto = \"day\"\n\n[box.extra]\ntable = 'c: integer -> loan.a'\n",
    )
    .replace("member day", "member day extra");
    let figure = read(&source);
    let ends: Vec<String> = figure.edges.iter().map(|e| said(e).0).collect();
    assert_eq!(
        ends,
        [
            "loan>day",
            "loan.a>member.id",
            "loan.b>member.name",
            "extra.c>loan.a"
        ]
    );
}

#[test]
fn an_edge_may_end_at_a_row() {
    let more = "\n[[edge]]\nfrom = \"loan.due\"\nto = \"day\"\nfrom_port = \"e\"\nlabel = \"on\"\n\n\
                [[edge]]\nid = \"back\"\nfrom = \"day\"\nto = \"member.id\"\n";
    let figure = read(&figure("due: date", more));
    let ends: Vec<_> = figure.edges.iter().map(said).collect();
    assert_eq!(ends[0], ("loan.due>day".to_owned(), None, None));
    assert_eq!(ends[1], ("day>member.id".to_owned(), None, None));
    assert_eq!(figure.edge_path(0), "edge[0]");
    assert_eq!(figure.report_id(&ItemRef::Edge(1)), "back");
}

/// What other languages write for a reference, and an arrow out of its place: the line to write.
#[test]
fn a_reference_of_another_language_is_answered_with_the_line_to_write() {
    let right = "m: integer -> member.id";
    for written in [
        "m: integer REFERENCES member(id)",
        "m integer references member (id),",
        "m: integer FK -> member.id",
        "m: integer->member.id",
        "m: integer -> member.id;",
        "integer m -> member.id",
    ] {
        let source = figure(written, "");
        let found = errors(&source);
        assert_eq!(codes(&found), ["S027"], "{written}: {found:?}");
        assert!(found[0].message.contains(right), "{}", found[0].message);
        assert_eq!(repaired(&source), figure(right, ""), "{written}");
    }
    let source = figure("m: integer -> member.id PK", "");
    let right = figure("m: integer PK -> member.id", "");
    assert_eq!(repaired(&source), right);
}

/// S028: the rows there are, and the nearest as the repair.
#[test]
fn a_row_that_is_not_there_is_refused_with_the_rows_there_are() {
    let edge = |to: &str| format!("\n[[edge]]\nfrom = \"loan\"\nto = \"{to}\"\n");
    let cases = [
        (figure("a: date", &edge("member.nmae")), edge("member.name")),
        (figure("a: date", &edge("day.week")), edge("day")),
    ];
    for (source, meant) in cases {
        let found = errors(&source);
        assert_eq!(codes(&found), ["S028"], "{found:?}");
        let subject = &found[0].subjects[0];
        assert_eq!(subject.path.as_deref(), Some("edge[0].to"));
        assert_eq!(repaired(&source), figure("a: date", &meant));
    }
    let source = figure("m: integer -> member.mony", "");
    let found = errors(&source);
    assert_eq!(codes(&found), ["S028"]);
    let message = &found[0].message;
    assert!(message.contains("`id`, `name`, `money`"), "{message}");
    let subject = &found[0].subjects[0];
    assert_eq!(subject.id.as_deref(), Some("loan.m.line"));
    assert_eq!(repaired(&source), figure("m: integer -> member.money", ""));

    // Nothing near, and a box without rows: no repair is offered for a row.
    for to in ["member.zebra", "day.week"] {
        let source = figure(&format!("m: integer -> {to}"), "");
        assert_eq!(codes(&errors(&source)), ["S028"], "{to}");
        assert_eq!(repaired(&source), source, "{to}");
    }
}

/// Of a table that is refused nothing is known, and a box that is not there is one finding.
#[test]
fn nothing_follows_from_what_is_refused_already() {
    let source = figure("m: integer -> member.mony", "").replace("money: numeric", "money numeric");
    assert_eq!(codes(&errors(&source)), ["S027"]);
    let source = figure("m: integer -> membr.id", "");
    let found = errors(&source);
    assert_eq!(codes(&found), ["S012"]);
    assert!(found[0].message.contains("The row `m` refers to `membr`"));
}

/// S011: a reference is stated once.
#[test]
fn a_reference_stated_by_its_row_and_by_an_edge_is_refused() {
    let again = "\n[[edge]]\nfrom = \"loan.m\"\nto = \"member.id\"\nstyle = \"dashed\"\n";
    let after = "\n[[edge]]\nfrom = \"day\"\nto = \"member\"\n";
    let source = figure("m: integer -> member.id", &format!("{again}{after}"));
    let found = errors(&source);
    assert_eq!(codes(&found), ["S011"], "{found:?}");
    let left = figure("m: integer -> member.id", &format!("\n{}", &after[1..]));
    assert_eq!(repaired(&source), left);
}

#[test]
fn a_row_joined_to_itself_is_refused() {
    assert_eq!(
        codes(&errors(&figure("m: integer -> loan.m", ""))),
        ["S013"]
    );
}

/// A line meets a row at its left or right side, at the middle.
#[test]
fn a_port_of_a_row_is_a_side_alone() {
    for port in ["n", "s:1/2", "e:1/3", "w:+4"] {
        let edge =
            format!("\n[[edge]]\nfrom = \"loan.due\"\nto = \"day\"\nfrom_port = \"{port}\"\n");
        let found = errors(&figure("due: date", &edge));
        assert_eq!(codes(&found), ["S014"], "{port}");
    }
    let loop_above = "\n[[edge]]\nfrom = \"loan.a\"\nto = \"loan.b\"\nlane = \"above\"\n";
    let found = errors(&figure("a: date\nb: date", loop_above));
    assert_eq!(codes(&found), ["S014"]);
}

/// The line of a row, its head and its words have ids that differ, whatever the row is called,
/// and an exception may name them.
#[test]
fn the_line_of_a_row_has_an_id_of_its_own() {
    let names = ["line", "type", "keys", "label", "note", "mark"];
    let rows: Vec<String> = names
        .iter()
        .map(|n| format!("{n}: integer -> member.id"))
        .collect();
    let allow = "\n[[allow]]\ncode = \"G007\"\nitems = [\"loan.line.line\", \"loan.type.line.mark\"]\n\
                 reason = \"r\"\n";
    let figure = read(&figure(&rows.join("\n"), allow));
    let mut items = Vec::new();
    for (n, edge) in figure.edges.iter().enumerate() {
        items.extend([ItemRef::Edge(n), ItemRef::EdgeMark(n)]);
        let (owner, row) = (&edge.from.value, edge.row(false).expect("a row"));
        items.extend(
            [RowPart::Name, RowPart::Kind, RowPart::Keys]
                .map(|part| ItemRef::Row(owner.clone(), row.to_owned(), part)),
        );
    }
    let ids: BTreeSet<String> = items.iter().map(|i| figure.report_id(i)).collect();
    assert_eq!(ids.len(), items.len(), "{ids:?}");
    assert!(ids.contains("loan.type.line"), "{ids:?}");
    assert_eq!(figure.allows.geometry[0].first.value, ItemRef::Edge(0));
}
