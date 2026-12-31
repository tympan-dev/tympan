//! Small multiples and long-form data: each series in its own plot, all plots alike.

use tympan_engine::{Options, Want, run};
use tympan_model::scale::Scale;

/// Six stations over eighteen months, one reading a row; `south` has no row for one month.
fn source(keys: &str, extra: &str) -> String {
    let names = ["north", "east", "south", "west", "hill", "vale"];
    let (mut t, mut station, mut mm) = (Vec::new(), Vec::new(), Vec::new());
    for (n, name) in names.iter().enumerate() {
        for m in 0..18 {
            if *name == "south" && m == 7 {
                continue;
            }
            t.push(format!("\"{}-{:02}-01\"", 2025 + m / 12, m % 12 + 1));
            station.push(format!("\"{name}\""));
            mm.push((40 + n * 9 + (m * (n + 3)) % 17).to_string());
        }
    }
    format!(
        "[figure]\ntitle = \"T\"\nalt = \"a\"\n[chart.c]\nby = \"station\"\nx = \"t\"\nseries = \
         [{{ column = \"mm\" }}]\ny = {{ from = 0, to = 200 }}\n{keys}\n[chart.c.data]\nt = \
         [{}]\nstation = [{}]\nmm = [{}]\n{extra}",
        t.join(", "),
        station.join(", "),
        mm.join(", ")
    )
}

fn checked(source: &str) -> (bool, serde_json::Value) {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: true,
    };
    let outcome = run("c.toml", source.as_bytes(), None, &options);
    let report = serde_json::to_value(&outcome.report).expect("a report");
    (outcome.report.ok(), report)
}

/// The left edge, the top and the width of the item `id`.
fn item(report: &serde_json::Value, id: &str) -> Option<(f64, f64, f64)> {
    let items = report["geometry"]["items"].as_array()?;
    let rect = &items.iter().find(|i| i["id"] == id)?["rect"];
    let number = |key: &str| rect[key].as_f64().expect("a number");
    Some((number("x"), number("y"), number("width")))
}

/// Every heading and tick label, by id.
fn frame(report: &serde_json::Value) -> Vec<(String, f64, f64)> {
    let items = report["geometry"]["items"].as_array().expect("items");
    items
        .iter()
        .filter_map(|i| {
            let id = i["id"].as_str()?;
            (id.contains(".panel[") || id.contains(".series[")).then(|| {
                (
                    id.to_owned(),
                    i["rect"]["x"].as_f64(),
                    i["rect"]["y"].as_f64(),
                )
            })
        })
        .map(|(id, x, y)| (id, x.expect("x"), y.expect("y")))
        .collect()
}

const PANELS: &str = "panels = true";
const NAMED: &str = "panels = true\nlines = [{ y = 120, label = \"A long name of the line\" }]\n\
                     marks = [{ x = \"max\", series = \"north\", label = \"Most\", note = \"then\" }]";

#[test]
fn every_plot_is_alike_and_no_label_changes_its_size() {
    let (ok, plain) = checked(&source(PANELS, ""));
    assert!(ok, "{plain}");
    let (ok, named) = checked(&source(NAMED, ""));
    assert!(ok, "{named}");
    // What is named moves no heading and no tick label.
    assert_eq!(frame(&plain), frame(&named));
    let left = |n: usize| {
        item(&plain, &format!("c.series[{n}].label"))
            .expect("a heading")
            .0
    };
    let top = |n: usize| {
        item(&plain, &format!("c.series[{n}].label"))
            .expect("a heading")
            .1
    };
    // Three columns and two rows, evenly spaced.
    assert!((left(1) - left(0) - (left(2) - left(1))).abs() < 1.5);
    assert!((left(3) - left(0)).abs() < 1.5 && top(3) > top(0));
    // Each row's y labels stand as far apart as the other's.
    let y = |p: usize, t: usize| {
        item(&plain, &format!("c.panel[{p}].y[{t}]"))
            .expect("a tick")
            .1
    };
    assert!(((y(0, 0) - y(0, 1)) - (y(3, 0) - y(3, 1))).abs() < 0.01);
}

#[test]
fn every_x_label_is_as_far_from_its_tick_in_every_panel() {
    let (ok, report) = checked(&source(PANELS, ""));
    assert!(ok, "{report}");
    let from_the_edge = |panel: usize, tick: usize, part: &str| {
        let heading = item(&report, &format!("c.series[{panel}].label")).expect("a heading");
        let id = format!("c.panel[{panel}].x[{tick}]{part}");
        item(&report, &id).map(|(x, _, width)| x + width / 2.0 - heading.0)
    };
    let mut seen = 0;
    for tick in 0..8 {
        for part in ["", ".period"] {
            let Some(first) = from_the_edge(3, tick, part) else {
                continue;
            };
            seen += 1;
            for panel in [4, 5] {
                let other = from_the_edge(panel, tick, part).expect("the same ticks");
                assert!((other - first).abs() < 1.5, "{tick}{part}: {first} {other}");
            }
            // The first tick is at the plot's left edge, and its label centred on it.
            if tick == 0 {
                assert!(first.abs() < 1.6, "{part}: {first}");
            }
        }
    }
    assert!(seen > 2, "{seen}");
}

#[test]
fn a_line_is_named_once_at_the_end_of_the_first_row() {
    let (ok, report) = checked(&source(
        "panels = true\nlines = [{ y = 120, label = \"Limit\" }]",
        "",
    ));
    assert!(ok, "{report}");
    let name = item(&report, "c.line[0].label").expect("the name");
    let third = item(&report, "c.series[2].label").expect("a heading");
    let fourth = item(&report, "c.series[3].label").expect("a heading");
    assert!(name.0 >= third.0 && name.1 < fourth.1, "{name:?} {third:?}");
}

#[test]
fn a_heading_wider_than_its_plot_is_judged_against_the_next() {
    let long = source("panels = true\ncolumns = 6", "")
        .replace("\"north\"", "\"the station by the northern harbour wall\"");
    let (ok, report) = checked(&long);
    let text = report.to_string();
    assert!(!ok && text.contains("\"G005\""), "{text}");
}

#[test]
fn a_mark_with_no_room_for_its_note_is_offered_without_it() {
    // Plots too low for two lines over the highest point.
    let crowded = source(
        "panels = true\nsize = [774, 180]\nmarks = [{ x = \"max\", series = \"vale\", label = \
         \"The most of all the months\", note = \"and a long note under it\" }]",
        "",
    );
    let (ok, report) = checked(&crowded);
    let text = report.to_string();
    assert!(
        !ok && text.contains("Take out chart.c.marks[0].note"),
        "{text}"
    );
}

#[test]
fn long_form_data_is_gathered_by_its_column() {
    let (ok, report) = checked(&source(PANELS, ""));
    assert!(ok, "{report}");
    let series = &report["charts"][0]["series"];
    assert_eq!(series[2]["column"], "south");
    assert_eq!(series[2]["missing"], 1);
    assert_eq!(series[0]["missing"], 0);
    // Without panels the series are lines of one plot.
    let (_, one) = checked(&source("", ""));
    assert_eq!(one["charts"][0]["series"].as_array().map(Vec::len), Some(6));
}

#[test]
fn what_long_form_and_panels_refuse_is_said() {
    let twice = source(PANELS, "").replacen("\"2025-02-01\"", "\"2025-01-01\"", 1);
    let two = source(PANELS, "").replace(
        "series = [{ column = \"mm\" }]",
        "series = [{ column = \"mm\" }, { column = \"t\" }]",
    );
    let columns = source("columns = 2", "");
    let spaced = source(PANELS, "").replacen("\"east\"", "\"east \"", 1);
    for (source, said) in [
        (twice, "Rows 1 and 2"),
        (two, "one entry of series names"),
        (columns, "is for a chart with panels = true"),
        (spaced, "has a space before or after it"),
    ] {
        let (ok, report) = checked(&source);
        let text = report.to_string();
        assert!(!ok && text.contains(said), "{said}: {text}");
    }
}

#[test]
fn series_are_in_the_order_their_names_first_appear_and_an_empty_value_is_a_gap() {
    let held = source(PANELS, "").replacen("mm = [40, ", "mm = [nan, ", 1);
    let (ok, report) = checked(&held);
    assert!(ok, "{report}");
    let series = report["charts"][0]["series"].as_array().expect("series");
    let names: Vec<_> = series.iter().map(|s| s["column"].as_str()).collect();
    let first = ["north", "east", "south", "west", "hill", "vale"].map(Some);
    assert_eq!(names, first);
    assert_eq!(series[0]["missing"], 1);
}

/// `TYMPAN_BLESS=1 cargo test -p tympan-engine --test panels` rewrites them.
#[test]
#[cfg_attr(
    not(all(target_os = "linux", target_arch = "x86_64")),
    ignore = "PNG bytes are promised on Linux x86_64 only"
)]
fn golden_panels() {
    let png = Want::Png {
        width: None,
        scale: Scale::ONE,
        upscale: true,
    };
    for (name, theme, want) in [
        ("panels.light.svg", "light", Want::Svg),
        ("panels.dark.svg", "dark", Want::Svg),
        ("panels.light.png", "light", png),
        ("panels.dark.png", "dark", png),
    ] {
        let options = Options {
            theme,
            want,
            geometry: false,
        };
        let outcome = run("chart.toml", source(NAMED, "").as_bytes(), None, &options);
        let bytes = outcome.artifact.expect("the example passes");
        let path = format!("{}/tests/chart_golden/{name}", env!("CARGO_MANIFEST_DIR"));
        if std::env::var_os("TYMPAN_BLESS").is_some() {
            std::fs::write(&path, &bytes).expect("written");
        }
        assert_eq!(
            std::fs::read(&path).expect("a golden"),
            bytes,
            "{name} changed"
        );
    }
}

#[test]
fn a_series_that_ends_early_dates_its_last_value() {
    let read = |source: &str| {
        let (ok, report) = checked(source);
        assert!(ok, "{report}");
        let at_end = report["charts"][0]["series"][0]["missing_at_end"].as_u64();
        let value = item(&report, "c.series[0].value").expect("the value");
        (value.2, at_end.expect("a count"))
    };
    let one = |values: &str| {
        format!(
            "[figure]\ntitle = \"T\"\nalt = \"a\"\n[chart.c]\nx = \"t\"\nseries = [{{ column = \
             \"v\" }}]\n[chart.c.data]\nt = [\"2025-08\", \"2025-09\", \"2025-10\", \"2025-11\"]\n\
             v = [{values}]\n"
        )
    };
    let panel = source(PANELS, "");
    for (whole, early) in [
        (one("1, 2, 3, 3"), one("1, 2, 3, nan")),
        (panel.clone(), ends_early(&panel)),
    ] {
        let (short, none) = read(&whole);
        let (long, at_end) = read(&early);
        assert!(none == 0 && at_end > 0, "{none} {at_end}");
        assert!(long > short + 30.0, "{short} {long}");
    }
}

/// `source` with the last two values of its first series left empty.
fn ends_early(source: &str) -> String {
    let (before, values) = source.split_once("mm = [").expect("the values");
    let (values, after) = values.split_once(']').expect("their end");
    let mut all: Vec<&str> = values.split(", ").collect();
    all[16] = "nan";
    all[17] = "nan";
    format!("{before}mm = [{}]{after}", all.join(", "))
}

#[test]
fn a_span_is_tinted_in_every_plot_and_named_once_within_it() {
    let spanned = "panels = true\nbands = [{ x = [\"2025-07-01\", \"2026-02-01\"], label = \"Wet\" }, \
                   { y = [150, 180], label = \"Flood\" }]";
    let (ok, report) = checked(&source(spanned, ""));
    assert!(ok, "{report}");
    let items = report["geometry"]["items"].as_array().expect("items");
    let named = items
        .iter()
        .filter(|i| i["id"] == "c.band[1].label")
        .count();
    assert_eq!(named, 1, "{report}");
    // The frame is the plain chart's: a span takes no room of its own.
    let (_, plain) = checked(&source(PANELS, ""));
    assert_eq!(frame(&plain), frame(&report));
}

#[test]
fn one_series_of_long_form_data_is_labelled_and_coloured_by_its_value() {
    let with = |entry: &str| {
        source(PANELS, "").replacen(
            "series = [{ column = \"mm\" }]",
            &format!("series = [{{ column = \"mm\" }}, {entry}]"),
            1,
        )
    };
    let (ok, plain) = checked(&source(PANELS, ""));
    assert!(ok, "{plain}");
    let (ok, report) = checked(&with(
        "{ value = \"east\", label = \"The eastern fell\", color = \"red\" }",
    ));
    assert!(ok, "{report}");
    let width = |report: &serde_json::Value, n: usize| {
        item(report, &format!("c.series[{n}].label"))
            .expect("a heading")
            .2
    };
    assert!(width(&report, 1) > width(&plain, 1) * 2.0, "{report}");
    assert!((width(&report, 0) - width(&plain, 0)).abs() < f64::EPSILON);
    for (entry, said) in [
        ("{ value = \"eest\" }", "did you mean `east`?"),
        (
            "{ value = \"east\" }, { value = \"east\" }",
            "already has an entry",
        ),
        ("{ value = \"east\", column = \"mm\" }", "not both"),
        ("{ column = \"mm\" }", "one entry of series names"),
    ] {
        let (ok, report) = checked(&with(entry));
        let text = report.to_string();
        assert!(!ok && text.contains(said), "{said}: {text}");
    }
    let without = source("", "")
        .replacen("by = \"station\"\n", "", 1)
        .replacen(
            "series = [{ column = \"mm\" }]",
            "series = [{ value = \"east\" }]",
            1,
        );
    let (ok, report) = checked(&without);
    let text = report.to_string();
    assert!(!ok && text.contains("data with `by`"), "{text}");
}
