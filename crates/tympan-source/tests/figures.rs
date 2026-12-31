//! What a good file becomes.

use tympan_model::figure::{Align, Alignment, Figure, Heading, Lane, PortAt, Side, TrackSpec};
use tympan_model::geom::{Insets, Point};
use tympan_model::id::{FigurePart, ItemRef, Name};
use tympan_source::parse;

const READINGS: &str = include_str!("fixtures/valid/rfc-readings.toml");

fn figure(text: &str) -> Figure {
    parse("figure.toml", text.as_bytes()).unwrap_or_else(|e| panic!("{e:#?}"))
}

fn name(text: &str) -> Name {
    Name::new(text).expect("a name")
}

fn names<'a>(names: impl IntoIterator<Item = &'a Name>) -> Vec<&'a str> {
    names.into_iter().map(Name::as_str).collect()
}

#[test]
fn the_example_of_the_rfc() {
    let f = figure(READINGS);
    assert_eq!(f.source.name, "figure.toml");
    let areas = &f.grid.areas.value;
    assert_eq!((areas.columns(), areas.rows()), (5, 2));
    assert_eq!(areas.cell(2, 1), Some(&name("quarantine")));
    assert_eq!(areas.cell(0, 1), None);
    assert_eq!(
        names(f.boxes.iter().map(|b| &b.name.value)),
        [
            "stations",
            "ingest",
            "validate",
            "archive",
            "quarantine",
            "forecasts",
            "hourly",
            "daily",
            "alerts",
            "map"
        ]
    );
    let edges: Vec<_> = f
        .edges
        .iter()
        .map(|e| format!("{}>{}", e.from.value, e.to.value))
        .collect();
    assert_eq!(
        edges,
        [
            "stations>ingest",
            "ingest>validate",
            "validate>archive",
            "validate>quarantine",
            "quarantine>ingest",
            "archive>forecasts"
        ]
    );
    assert_eq!(
        f.edges[4].routing.lane.as_ref().map(|l| l.value),
        Some(Lane::Below)
    );
    let forecasts = f.box_named(&name("forecasts")).expect("declared");
    let inner = &forecasts
        .inside
        .container
        .as_ref()
        .expect("a container")
        .grid;
    assert_eq!(inner.areas.path, "box.forecasts.areas");
    assert_eq!(inner.areas.value.cell(1, 1), Some(&name("map")));
    assert_eq!(f.parent_of(&name("map")), Some(&name("forecasts")));
    assert_eq!(f.parent_of(&name("archive")), None);

    // Every value points at the text that wrote it.
    let label = &f.edges[0].labels.main.as_ref().expect("a label");
    assert_eq!(label.path, "edge[0].label");
    assert_eq!(
        &READINGS[label.span.start()..label.span.end()],
        "\"readings\""
    );
    let stations = &f.boxes[0].name;
    assert_eq!(stations.path, "box.stations");
    assert_eq!(
        &READINGS[stations.span.start()..stations.span.end()],
        "[box.stations]"
    );
}

#[test]
fn a_box_without_a_label_says_its_id_in_words() {
    let f = figure(include_str!("fixtures/valid/rain-gauge.toml"));
    let gauge = &f.boxes[0];
    assert_eq!(gauge.label.value, "Rain gauge");
    assert_eq!(gauge.label.path, "box.rain_gauge.label");
    assert_eq!(gauge.label.span, gauge.name.span);
    assert_eq!(f.boxes[1].label.value, "Log");
    assert!(f.edges[0].labels.main.is_none());
}

#[test]
fn a_container_takes_the_same_default_but_a_table_keeps_its_id() {
    let f = figure(
        r#"[figure]
areas = "weather-station_2"
[box.weather-station_2]
areas = "rain_log spare"
[box.rain_log]
table = "day: date"
[box.spare]
label = ""
"#,
    );
    assert_eq!(f.boxes[0].label.value, "Weather station 2");
    assert_eq!(f.boxes[1].label.value, "rain_log");
    assert_eq!(f.boxes[2].label.value, "");
}

#[test]
fn every_override_is_held_exactly() {
    let f = figure(
        r#"
[figure]
areas = "a b c"
columns = ["fit", 240, 1.5]
rows = [12.125]
gap = 40
column_gap = ["fit", 0]
padding = [14, 18]
kit = "kits/own"
theme = "dark"

[figure.target]
width_mm = 120.5
min_pt = 7

[box.a]
label = "A\nsecond"
note = "n"
symbol = "store"
color = "jade"
style = "plain"
text = "box"
width = 0x20
min_width = 8
height = 40
min_height = 4_0
align = ["start", "stretch"]
offset = [-3.5, 0.25]

[box.b]
label = "B"
align = "end"
areas = "d"
heading = "se"
padding = 8
gap = "fit"

[box.d]
label = "D"

[box.c]
label = "C"

[[edge]]
id = "back"
from = "c"
to = "a"
label = "l"
color = "orange"
style = "dashed"
text = "edge"
from_port = "s:1/3"
to_port = "n:-12.5"
lane = "column:2"
trunk = "t"
via = [[1, 2], [1, 30], [-4.5, 30]]
label_at = 2
label_offset = [0, -6]

[[edge]]
from = "a"
to = "a"

[[allow]]
code = "G008"
items = ["back.label", "a>a.mark"]
reason = "meant"

[[allow]]
code = "G005"
items = ["figure.title", "a.note"]
reason = "meant"

[[allow]]
code = "G003"
items = ["back", "b.label"]
reason = "meant"
"#,
    );
    let sizes = |list: &Option<Vec<_>>| -> Vec<TrackSpec> {
        let list: &Vec<tympan_model::span::Located<TrackSpec>> = list.as_ref().expect("set");
        list.iter().map(|t| t.value).collect()
    };
    use TrackSpec::{Fit, Fixed};
    assert_eq!(
        sizes(&f.grid.columns),
        [Fit, Fixed(240 * 1024), Fixed(1536)]
    );
    assert_eq!(sizes(&f.grid.rows), [Fixed(12416)]);
    assert_eq!(sizes(&f.grid.column_gaps), [Fit, Fixed(0)]);
    assert_eq!(sizes(&f.grid.row_gaps), []);
    let padding = f.grid.padding.as_ref().expect("set").value;
    let (v, h) = (14 * 1024, 18 * 1024);
    assert_eq!(
        padding,
        Insets {
            top: v,
            right: h,
            bottom: v,
            left: h
        }
    );
    let target = f.settings.target.as_ref().expect("set");
    let print = target.print.as_ref().expect("a printed page");
    assert_eq!((print.width_mm.value, print.min_pt.value), (123_392, 7168));

    let a = f.box_named(&name("a")).expect("a");
    assert_eq!(a.label.value, "A\nsecond");
    assert_eq!(a.geometry.width.as_ref().map(|w| w.value), Some(32 * 1024));
    assert_eq!(
        a.geometry.min_height.as_ref().map(|w| w.value),
        Some(40 * 1024)
    );
    assert_eq!(
        a.geometry.align.as_ref().map(|a| a.value),
        Some(Alignment {
            x: Align::Start,
            y: Align::Stretch
        })
    );
    assert_eq!(
        a.geometry.offset.as_ref().map(|a| a.value),
        Some(Point { x: -3584, y: 256 })
    );
    let b = f.box_named(&name("b")).expect("b");
    let container = b.inside.container.as_ref().expect("a container");
    assert_eq!(
        container.heading.as_ref().map(|h| h.value),
        Some(Heading::Se)
    );

    let edge = &f.edges[0];
    let port = edge.from_end.port.as_ref().expect("set").value;
    assert_eq!(port.side, Side::S);
    assert!(matches!(port.at, PortAt::Fraction(x) if (x.numerator(), x.denominator()) == (1, 3)));
    let port = edge.to_end.port.as_ref().expect("set").value;
    assert_eq!((port.side, port.at), (Side::N, PortAt::Offset(-12800)));
    assert!(
        matches!(edge.routing.lane.as_ref().map(|l| l.value), Some(Lane::Column(n)) if n.get() == 2)
    );
    assert_eq!(edge.routing.via.as_ref().map(|v| v.value.len()), Some(3));
    assert_eq!(edge.labels.at.as_ref().map(|v| v.value.get()), Some(2));

    let items: Vec<_> = f
        .allows
        .geometry
        .iter()
        .flat_map(|a| [Some(&a.first), a.second.as_ref()])
        .flatten()
        .map(|i| i.value.clone())
        .collect();
    assert_eq!(
        items,
        [
            ItemRef::EdgeLabel(0),
            ItemRef::EdgeMark(1),
            ItemRef::Figure(FigurePart::Title),
            ItemRef::BoxNote(name("a")),
            ItemRef::Edge(0),
            ItemRef::BoxLabel(name("b")),
        ]
    );
}

#[test]
fn the_gallery_figures_are_expressible_without_waypoints() {
    for (text, boxes, edges) in [
        (
            include_str!("fixtures/valid/05-school-timetable.toml"),
            9,
            7,
        ),
        (include_str!("fixtures/valid/06-greenhouse.toml"), 8, 5),
        (
            include_str!("fixtures/valid/07-book-loan-states.toml"),
            4,
            7,
        ),
        (
            include_str!("fixtures/valid/10-ferry-terminal.toml"),
            16,
            20,
        ),
    ] {
        let f = figure(text);
        assert_eq!((f.boxes.len(), f.edges.len()), (boxes, edges));
        assert!(
            f.edges
                .iter()
                .all(|e| e.routing.via.is_none() && e.labels.offset.is_none())
        );
        assert!(f.boxes.iter().all(|b| b.geometry.offset.is_none()));
    }
}

#[test]
fn a_lane_names_a_gap_of_the_grid_that_holds_both_ends() {
    let base = "[figure]\nareas = \"a c\"\n[box.a]\nlabel=\"A\"\nareas = \"b\\nd\"\n\
                [box.b]\nlabel=\"B\"\n[box.c]\nlabel=\"C\"\n[box.d]\nlabel=\"D\"\n";
    let edge = |from: &str, to: &str, lane: &str| {
        format!("{base}[[edge]]\nfrom = \"{from}\"\nto = \"{to}\"\nlane = \"{lane}\"\n")
    };
    // Inside `a` there are two rows; between `b` and `c` the figure's two columns.
    figure(&edge("b", "d", "row:1"));
    figure(&edge("b", "c", "column:1"));
    figure(&edge("a", "b", "row:9"));
    for (from, to, lane, valid) in [
        ("b", "c", "row:1", "it has one row, so no gap"),
        ("b", "d", "row:2", "its only such gap is row:1"),
        ("b", "c", "column:2", "its only such gap is column:1"),
    ] {
        let found = parse("f", edge(from, to, lane).as_bytes()).expect_err("out of range");
        assert_eq!(found[0].code().to_string(), "S014");
        assert!(found[0].message.contains(valid), "{}", found[0].message);
    }
}

#[test]
fn containers_that_hold_each_other_are_never_placed() {
    let text = "[figure]\nareas = \"a\"\n[box.a]\nlabel=\"A\"\n\
                [box.b]\nlabel=\"B\"\nareas=\"c\"\n[box.c]\nlabel=\"C\"\nareas=\"b\"\n";
    let found = parse("f", text.as_bytes()).expect_err("a cycle");
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|d| d.code().to_string() == "S010"));
    assert!(
        found[0].message.contains("in a cycle"),
        "{}",
        found[0].message
    );
}

#[test]
fn a_faulty_grid_does_not_hide_an_unplaced_box_or_invent_one() {
    let ragged = "[figure]\nareas = \"a\"\n[box.a]\nlabel=\"A\"\nareas=\"b c\\nb\"\n\
                  [box.b]\nlabel=\"B\"\n[box.c]\nlabel=\"C\"\n";
    let found = parse("f", ragged.as_bytes()).expect_err("ragged");
    assert_eq!(found.len(), 1, "{found:#?}");
    let dots = "[figure]\nareas = \".\"\n[box.a]\nlabel=\"A\"\n";
    let found = parse("f", dots.as_bytes()).expect_err("unplaced");
    assert_eq!(found[0].code().to_string(), "S010");
}

#[test]
fn wrap_flag_is_parsed_on_figure_box_edge_sequence_and_timeline() {
    let f = figure(
        r#"
[figure]
areas = "a b"
wrap = false

[box.a]
label = "A"
wrap = true

[box.b]
label = "B"

[[edge]]
from = "a"
to = "b"
label = "go"
wrap = false
"#,
    );
    assert_eq!(f.settings.wrap.as_ref().map(|w| w.value), Some(false));
    assert!(!f.wraps());
    assert_eq!(f.boxes[0].wrap.as_ref().map(|w| w.value), Some(true));
    assert_eq!(f.boxes[1].wrap, None);
    assert_eq!(
        f.edges[0].labels.wrap.as_ref().map(|w| w.value),
        Some(false)
    );

    // Sequence figure & participant wrap flags.
    let seq = figure(
        r#"
[figure]
title = "Order"
wrap = false

[box.a]
label = "Client desk"
wrap = true

[sequence]
lifelines = ["a", "b"]
steps = "a -> b: hello"
"#,
    );
    assert_eq!(seq.settings.wrap.as_ref().map(|w| w.value), Some(false));
    let participants = &seq.sequence().expect("sequence").participants;
    assert_eq!(participants[0].wrap.as_ref().map(|w| w.value), Some(true));
    assert_eq!(participants[1].wrap, None);

    // Timeline figure wrap flag.
    let tl = figure(
        r#"
[figure]
title = "Schedule"
wrap = false

[chart.plan]
kind = "timeline"
lanes = ["Shop"]
spans = [{ lane = "Shop", label = "Prep", from = "2027-01-01", to = "2027-01-10" }]
"#,
    );
    assert_eq!(tl.settings.wrap.as_ref().map(|w| w.value), Some(false));

    // Wrong type for wrap is S004.
    for bad in [
        "[figure]\nareas = \"a\"\nwrap = \"no\"\n[box.a]\nlabel = \"A\"\n",
        "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"A\"\nwrap = 1\n",
        "[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"A\"\n[box.b]\nlabel = \"B\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\nwrap = \"yes\"\n",
    ] {
        let errs = parse("f", bad.as_bytes()).expect_err("wrong type");
        assert_eq!(errs[0].code().to_string(), "S004", "{errs:#?}");
    }
}
