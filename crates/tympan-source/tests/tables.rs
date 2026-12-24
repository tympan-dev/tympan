//! `table` of a box: the rows of its lines and what is refused ([tables RFC, "Tables"]).
//!
//! [tables RFC, "Tables"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-tables-and-classes.md#tables

use std::collections::BTreeSet;

use tympan_model::diag::Diagnostic;
use tympan_model::id::{ItemRef, RowPart};
use tympan_model::table::{Table, TableLine};
use tympan_source::{parse, repairs};

/// A figure of one table with these lines, the first of them on line 6.
fn figure(lines: &str) -> String {
    keyed(&format!("table = '''\n{lines}\n'''"))
}

/// A figure of one box with these keys, the first of them on line 5.
fn keyed(keys: &str) -> String {
    format!("[figure]\nareas = \"loan\"\n\n[box.loan]\n{keys}\n")
}

fn table(source: &str) -> Table {
    let figure = parse("figure.toml", source.as_bytes()).expect("a figure");
    figure.boxes[0].table.clone().expect("a table")
}

fn errors(source: &str) -> Vec<Diagnostic> {
    match parse("figure.toml", source.as_bytes()) {
        Ok(_) => panic!("accepted: {source}"),
        Err(errors) => errors,
    }
}

/// `CODE line:column` of each finding.
fn places(errors: &[Diagnostic]) -> Vec<String> {
    errors
        .iter()
        .map(|d| {
            let at = d.subjects[0].location.expect("a place");
            format!("{} {}:{}", d.code(), at.line(), at.column())
        })
        .collect()
}

/// The source with every repair of its report made at once.
fn repaired(source: &str) -> String {
    let mut edits: Vec<_> = repairs("figure.toml", source.as_bytes())
        .into_iter()
        .flat_map(|r| r.edits)
        .collect();
    edits.sort_by_key(|(span, _)| *span);
    let mut out = String::new();
    let mut at = 0;
    for (span, text) in edits {
        out.push_str(&source[at..span.start()]);
        out.push_str(&text);
        at = span.end();
    }
    out + &source[at..]
}

/// Each line as `name|type|keys`, or the words of a line without a name.
fn said(table: &Table) -> Vec<String> {
    let line = |line: &TableLine| match line {
        TableLine::Row(row) => format!("{}|{}|{}", row.name.value, row.kind.value, row.keys()),
        TableLine::Rest(said) => said.value.clone(),
    };
    table.lines.iter().map(line).collect()
}

#[test]
fn a_line_is_a_name_a_type_and_its_keys() {
    let source = figure(
        "# the loans\n  id: integer PK\n\ncode:text unique\nboth: uuid PK unique\n\
         taken:   timestamp  with time zone\nprice: numeric(8, 2)\nback: date?\n... 12 more columns",
    );
    let table = table(&source);
    assert_eq!(
        said(&table),
        [
            "id|integer|PK",
            "code|text|UQ",
            "both|uuid|PK UQ",
            "taken|timestamp with time zone|",
            "price|numeric(8, 2)|",
            "back|date?|",
            "... 12 more columns",
        ]
    );
    // Each word is found in the file where it stands.
    let TableLine::Row(taken) = &table.lines[3] else {
        panic!("a row");
    };
    let of = |span: tympan_model::span::Span| &source[span.start()..span.end()];
    assert_eq!(of(taken.name.span), "taken");
    assert_eq!(of(taken.kind.span), "timestamp  with time zone");
}

#[test]
fn a_string_between_double_quotes_holds_rows_too() {
    let source = keyed(r#"table = "id: integer PK\nname: text""#);
    assert_eq!(said(&table(&source)), ["id|integer|PK", "name|text|"]);
}

/// A table is headed by its id where it has no label.
#[test]
fn a_table_needs_no_label() {
    let read = |keys: &str| parse("f.toml", keyed(keys).as_bytes()).expect("a figure");
    let rows = "table = 'id: integer'";
    assert_eq!(read(rows).boxes[0].label.value, "loan");
    let named = read(&format!("label = \"Loans\"\n{rows}"));
    assert_eq!(named.boxes[0].label.value, "Loans");
    assert_eq!(places(&errors(&keyed("color = \"blue\""))), ["S004 4:1"]);
}

/// Each spelling an author brings: one finding, which gives the line to write, and the repair
/// that writes it.
#[test]
fn a_spelling_of_another_language_is_answered_with_the_line_to_write() {
    let cases = [
        ("id integer", "id: integer"),
        ("id integer PK", "id: integer PK"),
        ("int id PK", "id: int PK"),
        ("int id", "id: int"),
        ("id: int {constraint: primary_key}", "id: int PK"),
        (
            "id: int {constraint: [primary_key; unique]}",
            "id: int PK unique",
        ),
        ("id: integer PRIMARY KEY", "id: integer PK"),
        ("id: integer primary key,", "id: integer PK"),
        ("code: text UNIQUE", "code: text unique"),
        ("code: text UK", "code: text unique"),
        ("due: date NOT NULL", "due: date"),
        ("id: integer pk", "id: integer PK"),
        ("id: PK integer", "id: integer PK"),
        ("id: integer unique PK", "id: integer PK unique"),
        ("due: date,", "due: date"),
        ("due: date;", "due: date"),
        ("due date: date", "due_date: date"),
        ("due.type: date", "due_type: date"),
        ("due.type date", "due_type: date"),
        ("\"due\" date", "due: date"),
        ("\"due\": date", "due: date"),
    ];
    for (written, meant) in cases {
        let source = figure(&format!("name: text\n{written}"));
        let found = errors(&source);
        assert_eq!(places(&found), ["S027 7:1"], "{written}: {found:?}");
        let message = &found[0].message;
        assert!(message.contains(&format!("`{meant}`")), "{message}");
        let right = figure(&format!("name: text\n{meant}"));
        assert_eq!(repaired(&source), right, "{written}");
        assert!(parse("figure.toml", right.as_bytes()).is_ok(), "{meant}");
    }
}

/// What no line can be written for is refused with what to do, and no repair is offered.
#[test]
fn a_line_that_has_no_answer_says_what_is_missing() {
    let cases = [
        ("...", "does not say what is left out"),
        ("...  ", "does not say what is left out"),
        ("member_id: integer -> member.id", "[[edge]] to `member`"),
        ("member_id: integer -> member.id", "is not drawn yet"),
        ("member_id: integer FK", "[[edge]] to the other box"),
        ("int member_id FK", "[[edge]] to the other box"),
        (
            "member_id: int {constraint: foreign_key}",
            "[[edge]] to the other box",
        ),
        (
            "member_id: integer REFERENCES member(id)",
            "is not drawn yet",
        ),
        ("due", "`due` has no type"),
        ("due:", "`due` has no type"),
        ("id PK", "`id: text PK`"),
        ("due: date \"when it is back\"", "`due: date`"),
        (": date", "is not a row"),
        ("}", "is not a row"),
        ("loan {", "is not a row"),
    ];
    for (written, says) in cases {
        let source = figure(&format!("name: text\n{written}"));
        let found = errors(&source);
        assert_eq!(places(&found), ["S027 7:1"], "{written}: {found:?}");
        assert!(found[0].message.contains(says), "{}", found[0].message);
        assert_eq!(repaired(&source), source, "{written}");
    }
}

/// A dot in a name is refused with the reason, not only the line.
#[test]
fn a_dotted_name_is_told_why() {
    let found = errors(&figure("due: date\ndue.type: text"));
    assert!(found[0].message.contains("`box.row.type`"), "{found:?}");
}

#[test]
fn one_finding_is_made_of_all_the_lines_of_a_spelling() {
    let source = figure("id integer PK\nname text\ndue: date,\ntaken date");
    assert_eq!(places(&errors(&source)), ["S027 6:1", "S027 8:1"]);
    assert_eq!(
        repaired(&source),
        figure("id: integer PK\nname: text\ndue: date\ntaken: date")
    );
}

#[test]
fn a_table_without_rows_is_refused() {
    for lines in ["", "# nothing yet"] {
        let found = errors(&figure(lines));
        assert_eq!(places(&found), ["S027 5:9"]);
        assert!(found[0].message.contains("has no rows"), "{found:?}");
    }
}

#[test]
fn a_row_named_twice_is_refused_and_the_second_taken_out() {
    let source = figure("id: integer\ndue: date\n  id: text\nname: text");
    let found = errors(&source);
    assert_eq!(places(&found), ["S011 8:3"]);
    assert!(found[0].message.contains("`id` twice"), "{found:?}");
    assert_eq!(
        repaired(&source),
        figure("id: integer\ndue: date\nname: text")
    );
}

#[test]
fn a_box_holds_sixty_lines() {
    let rows = |n: usize| {
        let rows: Vec<String> = (0..n).map(|i| format!("c{i}: text")).collect();
        rows.join("\n")
    };
    // Comments and blank lines are not among the sixty; a line `...` is.
    let full = format!("# one\n\n{}\n... 3 more columns", rows(59));
    assert_eq!(table(&figure(&full)).lines.len(), 60);
    let found = errors(&figure(&rows(61)));
    assert_eq!(places(&found), ["S016 66:1"]);
    assert!(found[0].message.contains("60 lines"), "{found:?}");
}

/// The keys of a plain box or of a container that say nothing of a table.
#[test]
fn a_key_that_a_table_does_not_take_is_refused() {
    let look = "[table] of the kit";
    let cases = [
        ("areas = \"a\"", "areas"),
        ("note = \"n\"", "note"),
        ("symbol = \"store\"", "symbol"),
        ("shape = \"pill\"", "shape"),
        ("style = \"plain\"", look),
        ("text = \"note\"", look),
    ];
    for (key, says) in cases {
        let source = keyed(&format!("table = 'id: integer'\n{key}"));
        let found = errors(&source);
        assert!(places(&found)[0].starts_with("S003 6:"), "{key}: {found:?}");
        assert!(found[0].message.contains(says), "{}", found[0].message);
    }
}

#[test]
fn the_head_is_one_line() {
    let found = errors(&keyed("label = \"Tool\\nloans\"\ntable = 'id: integer'"));
    assert_eq!(places(&found), ["S013 5:9"], "{found:?}");
}

/// `rows` is the row sizes of a container: rows written there are pointed to `table`.
#[test]
fn rows_written_under_the_wrong_key_are_told_the_right_one() {
    let found = errors(&keyed("label = \"Loan\"\nrows = '''\nid: integer\n'''"));
    assert!(found[0].message.contains("box.loan.table"), "{found:?}");
}

#[test]
fn a_line_that_ends_at_a_row_is_not_there_yet() {
    let source = "[figure]\nareas = \"loan member\"\n\n[box.loan]\ntable = 'due: date'\n\n\
                  [box.member]\ntable = 'id: integer'\n\n[[edge]]\nfrom = \"loan.due\"\n\
                  to = \"member\"\n";
    let found = errors(source);
    assert_eq!(places(&found), ["S005 11:8"], "{found:?}");
    let message = &found[0].message;
    assert!(message.contains("not drawn yet") && message.contains("`loan`"));
}

/// No two words of a figure of tables have one id, whatever the rows are called.
#[test]
fn every_word_of_a_table_has_an_id_of_its_own() {
    let source = figure(
        "label: text\nnote: text PK\ntype: text\nkeys: text unique\nhead: text\nname: text\n\
         due: date PK\ndue_type: date\n... label\n... 2 more",
    );
    let figure = parse("figure.toml", source.as_bytes()).expect("a figure");
    let name = figure.boxes[0].name.value.clone();
    let mut items = vec![
        ItemRef::Figure,
        ItemRef::Box(name.clone()),
        ItemRef::BoxLabel(name.clone()),
        ItemRef::BoxNote(name.clone()),
    ];
    for line in &table(&source).lines {
        let parts = match line {
            TableLine::Row(_) => vec![RowPart::Name, RowPart::Kind, RowPart::Keys],
            TableLine::Rest(_) => vec![RowPart::Name],
        };
        let of = line.name().value.clone();
        items.extend(
            parts
                .into_iter()
                .map(|p| ItemRef::Row(name.clone(), of.clone(), p)),
        );
    }
    let ids: BTreeSet<String> = items.iter().map(|i| figure.report_id(i)).collect();
    assert_eq!(ids.len(), items.len(), "{ids:?}");
}
