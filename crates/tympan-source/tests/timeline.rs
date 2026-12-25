//! `[chart.<id>]` with `kind = "timeline"`: what is read, and what is refused ([timelines RFC]).
//!
//! [timelines RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-timelines.md

use tympan_model::diag::Diagnostic;
use tympan_model::timeline::{Extent, Timeline};
use tympan_source::parse;

/// A timeline of two lanes with these keys.
fn figure(keys: &str) -> String {
    format!(
        "[figure]\ntitle = \"t\"\nalt = \"a\"\n\n[chart.plan]\nkind = \"timeline\"\n\
         lanes = [\"Bakers\", \"Shop\"]\n{keys}\n"
    )
}

/// One span of the first lane.
fn span(id: &str, from: &str, to: &str, more: &str) -> String {
    format!(
        "{{ id = \"{id}\", lane = \"Bakers\", label = \"{id}\", from = {from}, to = {to}{more} }}"
    )
}

fn spans(all: &[String]) -> String {
    figure(&format!("spans = [{}]", all.join(", ")))
}

fn timeline(source: &str) -> Timeline {
    let figure = parse("figure.toml", source.as_bytes()).expect("a figure");
    figure.timeline().expect("a timeline").clone()
}

fn errors(source: &str) -> Vec<Diagnostic> {
    match parse("figure.toml", source.as_bytes()) {
        Ok(_) => panic!("accepted: {source}"),
        Err(errors) => errors,
    }
}

fn codes(source: &str) -> Vec<String> {
    errors(source)
        .iter()
        .map(|d| d.code().to_string())
        .collect()
}

/// The days a span holds, counted in whole days.
fn days(source: &str) -> i128 {
    let timeline = timeline(source);
    let item = timeline.items.first().expect("an item");
    (item.ends() - item.begins()) / 86_400_000_000
}

#[test]
fn a_date_names_a_stretch_and_a_span_holds_all_of_it() {
    for (from, to, held) in [
        ("2027-03-01", "2027-03-01", 1),
        ("2027-03", "2027-03", 31),
        ("2028-02", "2028-02", 29),
        ("2027", "2027", 365),
        ("2027-02-27", "2027-03", 33),
    ] {
        let one = span("a", &format!("\"{from}\""), &format!("\"{to}\""), "");
        assert_eq!(days(&spans(&[one])), held, "{from} to {to}");
    }
    // A time of day is an instant, and a date may stand unquoted.
    let hours = span("a", "2027-03-01T09:00:00", "2027-03-01T12:00:00", "");
    let held = timeline(&spans(&[hours]));
    let item = held.items.first().expect("an item");
    assert_eq!(item.ends() - item.begins(), 3 * 3_600_000_000);
    // Numbers are instants too.
    let weeks = timeline(&spans(&[span("a", "3", "5", "")]));
    let item = weeks.items.first().expect("an item");
    assert_eq!(item.ends() - item.begins(), 2_000_000_000_000);
    assert!(!weeks.dated);
}

#[test]
fn items_keep_the_order_of_the_file_and_are_named_for_reports() {
    let source = figure(
        "points = [{ lane = \"Shop\", label = \"First loaves!\", at = \"2027-04-02\" }]\n\
         spans = [\n  { lane = \"Shop\", label = \"Sell off\", from = \"2027-03\", to = \"2027-03\" },\n  \
         { lane = \"Shop\", label = \"Sell off\", from = \"2027-05\", to = \"2027-05\" },\n]",
    );
    let timeline = timeline(&source);
    let ids: Vec<&str> = timeline.items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(
        ids,
        ["shop.first-loaves", "shop.sell-off", "shop.sell-off~2"]
    );
    assert!(matches!(
        timeline.items.first().map(|i| &i.extent),
        Some(Extent::Point { .. })
    ));
}

#[test]
fn an_item_earlier_than_what_it_comes_after_is_refused() {
    let first = span("first", "\"2027-01-18\"", "\"2027-02-12\"", "");
    // The twelfth is held: the next day is the first that is after.
    let next = |from: &str| {
        let after = ", after = \"first\"";
        spans(&[
            first.clone(),
            span("second", &format!("\"{from}\""), "\"2027-03-12\"", after),
        ])
    };
    assert_eq!(timeline(&next("2027-02-13")).items.len(), 2);
    let found = errors(&next("2027-02-12"));
    let said = found.first().expect("a finding");
    assert_eq!(said.code().to_string(), "S030");
    assert_eq!(
        said.message,
        "'second' is said to come after 'first', but it begins on 2027-02-12 and 'first' runs \
         to the end of 2027-02-12. Move a date, or take 'first' out of `after`."
    );
    assert_eq!(codes(&next("2027-02")), ["S030"]);
    // A point may stand on the day of the point it comes after, and not before it.
    let points = |at: &str| {
        figure(&format!(
            "points = [{{ id = \"a\", lane = \"Shop\", label = \"a\", at = \"2027-04-02\" }}, \
             {{ lane = \"Shop\", label = \"b\", at = \"{at}\", after = [\"a\"] }}]"
        ))
    };
    assert_eq!(timeline(&points("2027-04-02")).items.len(), 2);
    assert_eq!(codes(&points("2027-04-01")), ["S030"]);
}

#[test]
fn after_names_items_once_and_in_no_ring() {
    let one = |id: &str, after: &str| {
        let from = "\"2027-01-01\"";
        span(id, from, from, &format!(", after = {after}"))
    };
    let free = span("z", "\"2026-01-01\"", "\"2026-01-01\"", "");
    for (after, code) in [
        ("\"y\"", "S012"),
        ("\"a\"", "S013"),
        ("[\"z\", \"z\"]", "S013"),
        ("3", "S004"),
    ] {
        assert_eq!(
            codes(&spans(&[free.clone(), one("a", after)])),
            [code],
            "{after}"
        );
    }
    let ring = spans(&[one("a", "\"c\""), one("b", "\"a\""), one("c", "\"b\"")]);
    let found = errors(&ring);
    assert_eq!(codes(&ring), ["S013"]);
    assert!(
        found[0].message.contains("in a ring"),
        "{}",
        found[0].message
    );
}

#[test]
fn nothing_is_cut_off_by_a_stated_axis() {
    let within = |x: &str| {
        figure(&format!(
            "x = {x}\nspans = [{}]",
            span("a", "\"2027-02\"", "\"2027-03\"", "")
        ))
    };
    assert!(timeline(&within("{ from = \"2027-02\", to = \"2027-03\" }")).dated);
    assert_eq!(codes(&within("{ from = \"2027-02-02\" }")), ["S013"]);
    assert_eq!(codes(&within("{ to = \"2027-03-30\" }")), ["S013"]);
    let line = figure(
        "x = { to = \"2027-03\" }\nlines = [{ x = \"2027-05\", label = \"Lease\" }]\n\
         points = [{ lane = \"Shop\", label = \"a\", at = \"2027-01\" }]",
    );
    assert_eq!(codes(&line), ["S013"]);
}

#[test]
fn what_a_timeline_does_not_take_is_refused() {
    let one = span("a", "\"2027-01\"", "\"2027-01\"", "");
    let with = |keys: &str| figure(&format!("spans = [{one}]\n{keys}"));
    for (keys, code) in [
        ("series = []", "S003"),
        ("y = \"v\"", "S003"),
        ("nonsense = 1", "S003"),
    ] {
        assert_eq!(codes(&with(keys)), [code], "{keys}");
    }
    assert_eq!(codes(&with("[[allow]]\ncode = \"G001\"")), ["S003"]);
    for (keys, code) in [
        ("", "S004"),
        (
            "spans = [{ lane = \"Bakers\", label = \"a\", from = \"2027\" }]",
            "S004",
        ),
        (
            "spans = [{ lane = \"Baker\", label = \"a\", from = 1, to = 2 }]",
            "S013",
        ),
        (
            "spans = [{ lane = \"Shop\", label = \" \", from = 1, to = 2 }]",
            "S013",
        ),
        (
            "spans = [{ lane = \"Shop\", label = \"a\", from = 2, to = 1 }]",
            "S013",
        ),
        (
            "spans = [{ lane = \"Shop\", label = \"a\", from = \"2027-02-30\", to = \"2027-03\" }]",
            "S013",
        ),
        (
            "spans = [{ lane = \"Shop\", label = \"a\", from = 1, to = \"2027\" }]",
            "S013",
        ),
    ] {
        assert_eq!(codes(&figure(keys)), [code], "{keys}");
    }
    let twice = spans(&[one.clone(), one.clone()]);
    assert_eq!(codes(&twice), ["S006"]);
    let lanes =
        |names: &str| spans(std::slice::from_ref(&one)).replace("[\"Bakers\", \"Shop\"]", names);
    assert_eq!(codes(&lanes("[\"Bakers\", \"Bakers\"]")), ["S006"]);
    let many: Vec<String> = (0..25).map(|n| format!("\"l{n}\"")).collect();
    assert_eq!(codes(&lanes(&format!("[{}]", many.join(", ")))), ["S016"]);
}
