//! Whole data gets whole ticks, on every number axis of every kind of chart (#490).

use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::placed::Placed;

fn placed(source: &str) -> Placed {
    let figure = tympan_source::parse("t.toml", source.as_bytes()).expect("parses");
    let kit = tympan_kit::builtin("light").expect("a kit");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    if let Some(timeline) = figure.timeline() {
        return tympan_chart::place_timeline(&figure, timeline, &kit, &fonts).expect("placed");
    }
    let chart = figure.charts().standalone().expect("a chart");
    tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed")
}

fn count(placed: &Placed, part: impl Fn(ChartPart) -> bool) -> usize {
    let parts = placed.items().iter();
    parts
        .filter(|item| matches!(item, ItemRef::Chart(_, p) if part(*p)))
        .count()
}

fn chart(keys: &str, x: &str, v: &str) -> String {
    format!(
        "[figure]\ntitle = \"Loans\"\nalt = \"Loans.\"\n\n[chart.c]\nx = \"t\"\n{keys}\n\
         series = [{{ column = \"v\" }}]\n[chart.c.data]\nt = [{x}]\nv = [{v}]\n"
    )
}

#[test]
fn a_value_axis_of_whole_numbers_has_whole_ticks() {
    // From 0 to 2 the step was 0.5.
    for kind in [
        "",
        "kind = \"bar\"\nvalues = false",
        "kind = \"area\"",
        "kind = \"scatter\"",
    ] {
        let drawn = placed(&chart(kind, "1, 2, 3", "0, 2, 1"));
        assert_eq!(drawn.axis(), ["0", "1", "2"], "{kind}");
    }
    let lying = placed(&chart(
        "kind = \"bar\"\nhorizontal = true\nvalues = false",
        "1, 2, 3",
        "0, 2, 1",
    ));
    assert_eq!(lying.axis(), ["0", "1", "2"]);
    let panels = placed(&chart("panels = true", "1, 2, 3", "0, 2, 1"));
    assert_eq!(panels.axis(), ["0", "1", "2"]);
}

#[test]
fn a_value_that_is_not_whole_keeps_the_finer_ticks() {
    let drawn = placed(&chart("", "1, 2, 3", "1, 2, 1.5"));
    assert_eq!(drawn.axis(), ["1.0", "1.2", "1.4", "1.6", "1.8", "2.0"]);
    let lined = placed(&chart("lines = [{ y = 0.5 }]", "1, 2, 3", "1, 2, 1"));
    assert_eq!(lined.axis().first().map(String::as_str), Some("0.50"));
}

#[test]
fn an_x_axis_of_whole_numbers_has_whole_ticks() {
    // Over 0 to 2 the step was 0.5, five ticks.
    for kind in ["", "kind = \"area\"", "kind = \"scatter\""] {
        let drawn = placed(&chart(kind, "0, 1, 2", "1, 2, 1"));
        let ticks = count(&drawn, |p| matches!(p, ChartPart::XTick(_)));
        assert_eq!(ticks, 3, "{kind}");
    }
}

#[test]
fn a_timeline_of_rounds_is_marked_at_whole_rounds() {
    let source = "[figure]\ntitle = \"Rounds\"\nalt = \"Two rounds.\"\n\n[chart.t]\n\
                  kind = \"timeline\"\nlanes = [\"Play\"]\nspans = [{ lane = \"Play\", \
                  label = \"Draw\", from = 0, to = 2 }]\n";
    let ticks = count(&placed(source), |p| matches!(p, ChartPart::XTick(_)));
    assert_eq!(ticks, 3);
}
