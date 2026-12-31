//! A box's `border` ([borders RFC, "`border`"]): the words, the room under it, what a report and a
//! plan say of it, and that it is painted inside its box. That no line ends in a gap is tested on
//! the picture, in `tests/audit`.
//!
//! [borders RFC, "`border`"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-borders-and-words.md#border

use serde_json::Value;
use tympan_engine::{Options, Outcome, Want, report, run};
use tympan_model::drawing::OpKind;
use tympan_model::scale::Scale;

fn drawn(source: &str, want: Want) -> (Outcome, Value) {
    let options = Options {
        theme: "light",
        want,
        geometry: true,
    };
    let outcome = run("figure.toml", source.as_bytes(), None, &options);
    let written = serde_json::from_slice(&report::encode(&outcome.report)).expect("JSON");
    (outcome, written)
}

fn one(keys: &str) -> String {
    format!("[figure]\nalt = \"One jar.\"\nareas = \"jar\"\n[box.jar]\nlabel = \"Quince\"\n{keys}")
}

fn item<'a>(report: &'a Value, id: &str) -> &'a Value {
    let items = report["geometry"]["items"].as_array().expect("items");
    items.iter().find(|i| i["id"] == id).expect("the item")
}

fn size(report: &Value, id: &str) -> (f64, f64) {
    let rect = &item(report, id)["rect"];
    let side = |key: &str| rect[key].as_f64().expect("a number");
    (side("width"), side("height"))
}

fn codes(report: &Value) -> Vec<(&str, &str)> {
    let found = report["diagnostics"].as_array().expect("diagnostics");
    found
        .iter()
        .map(|d| {
            (
                d["code"].as_str().expect("a code"),
                d["message"].as_str().expect("a message"),
            )
        })
        .collect()
}

#[test]
fn a_word_the_kit_lacks_is_k003_with_the_nearest() {
    let (_, report) = drawn(&one("border = \"dased\"\n"), Want::ReportOnly);
    let found = codes(&report);
    assert_eq!(found.len(), 1, "{report}");
    assert_eq!(found[0].0, "K003");
    assert!(found[0].1.contains("no border 'dased'"), "{report}");
    assert!(found[0].1.contains("dashed"), "{report}");
    assert_eq!(
        report["diagnostics"][0]["subjects"][0]["path"],
        "box.jar.border"
    );
}

/// The words are judged against the room inside the border the box has, not the plain one.
#[test]
fn a_label_that_fits_a_plain_box_may_not_fit_under_a_thick_border() {
    let (_, natural) = drawn(&one(""), Want::ReportOnly);
    let label = size(&natural, "jar.label").0;
    // Room for the label, the padding of 14 and a border of 1.5 at each side.
    let width = label.ceil() + 32.0;
    let narrow = |keys: &str| {
        let source = one(&format!("wrap = false\nwidth = {width}\n{keys}"));
        let (outcome, report) = drawn(&source, Want::ReportOnly);
        (outcome.report.ok(), report)
    };
    assert!(narrow("").0, "{}", narrow("").1);
    assert!(narrow("border = \"dashed\"\n").0);
    let (ok, report) = narrow("border = \"thick\"\n");
    assert!(!ok);
    assert!(codes(&report).iter().any(|c| c.0 == "G004"), "{report}");
}

/// A thick border is wider inwards: the box grows by what it takes, in whole units a side.
#[test]
fn a_thick_border_is_inside_a_box_that_grew_for_it() {
    // Long enough to sit above the built-in width scale so both width and height reflect border growth.
    let long = |keys: &str| {
        format!(
            "[figure]\nalt = \"One jar.\"\nwrap = false\nareas = \"jar\"\n[box.jar]\n\
             label = \"Quince and ginger marmalade in a glass jar\"\n{keys}"
        )
    };
    let (_, plain) = drawn(&long(""), Want::ReportOnly);
    let (outcome, thick) = drawn(&long("border = \"thick\"\n"), Want::Svg);
    let (was, is) = (size(&plain, "jar"), size(&thick, "jar"));
    assert_eq!((is.0 - was.0, is.1 - was.1), (2.0, 2.0));
    let rect = &item(&thick, "jar")["rect"];
    let file = String::from_utf8(outcome.artifact.expect("an SVG")).expect("UTF-8");
    let frames: Vec<[f64; 4]> = file
        .lines()
        .filter(|l| l.starts_with("<rect x="))
        .map(|l| {
            let mut numbers = l.split('"').skip(1).step_by(2);
            std::array::from_fn(|_| numbers.next().unwrap().parse().unwrap())
        })
        .collect();
    let of = |key: &str| rect[key].as_f64().unwrap();
    let outer = [of("x"), of("y"), of("width"), of("height")];
    let inner = [
        outer[0] + 2.5,
        outer[1] + 2.5,
        outer[2] - 5.0,
        outer[3] - 5.0,
    ];
    assert_eq!(frames, [outer, inner]);
}

#[test]
fn the_geometry_and_the_plan_give_the_border() {
    let border = |keys: &str| {
        let (_, report) = drawn(&one(keys), Want::Plan);
        let step = report["plan"]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["draw"] == "box")
            .unwrap()["border"]
            .clone();
        (item(&report, "jar").get("border").cloned(), step)
    };
    let (none, plain) = border("");
    assert_eq!(none, None);
    assert_eq!((&plain["width"], plain.get("dash")), (&1.5.into(), None));
    for (keys, stroke, dash) in [
        ("border = \"dashed\"\n", 1.5, Some([6, 4])),
        ("border = \"dotted\"\nshape = \"oval\"\n", 1.5, Some([2, 3])),
        ("border = \"thick\"\nshape = \"cylinder\"\n", 2.5, None),
    ] {
        let (placed, step) = border(keys);
        let placed = placed.expect("a border");
        let dash = dash.map_or(Value::Null, |d| serde_json::json!(d));
        assert_eq!(placed["stroke"].as_f64(), Some(stroke), "{keys}");
        assert_eq!(placed["dash"], dash, "{keys}");
        assert_eq!(step["width"].as_f64(), Some(stroke), "{keys}");
        assert_eq!(
            step.get("dash").cloned().unwrap_or_default(),
            dash,
            "{keys}"
        );
    }
}

/// A round corner is judged under the border the box has (K009). With no padding a held box is 1
/// unit in under a plain border, where its corner crosses the crate's; under a thick one it is 3 in
/// and clears it.
#[test]
fn a_round_corner_is_judged_under_the_border() {
    let held = |border: &str, want| {
        let source = format!(
            "[figure]\nalt = \"A crate of jars.\"\nareas = \"crate\"\n[box.crate]\nlabel = \"\"\n\
             areas = \"jar\"\npadding = 0\n{border}[box.jar]\nlabel = \"Quince\"\n\
             style = \"cylinder\"\n"
        );
        drawn(&source, want).1
    };
    let enlarged = |width| Want::Check {
        width,
        scale: Scale::ONE,
        upscale: true,
        plan: false,
    };
    let border = "border = \"thick\"\n";
    let (plain, thick) = (held("", enlarged(None)), held(border, enlarged(None)));
    let found = codes(&plain);
    assert_eq!(found.len(), 1, "{plain}");
    assert_eq!(found[0].0, "K009", "{plain}");
    assert_eq!(codes(&thick), [], "{thick}");
    // A sound scene at 830 can still cross the corner when snapped narrower.
    let narrow = held(
        border,
        Want::Check {
            width: Some(110),
            scale: Scale::ONE,
            upscale: false,
            plan: false,
        },
    );
    assert_eq!(narrow["judged"][0]["width_px"], 110);
    let found = codes(&narrow);
    assert_eq!(found.len(), 1, "{narrow}");
    assert_eq!(found[0].0, "X002");
    assert!(found[0].1.contains("It passes 123 pixels wide."));
    assert_eq!(codes(&held(border, enlarged(Some(123)))), []);
}

/// A participant of a sequence takes no border; it is refused by name.
#[test]
fn a_participant_takes_no_border() {
    let source = "[figure]\nalt = \"a\"\n[sequence]\nlifelines = [\"a\", \"b\"]\nsteps = '''\na -> b: hi\n'''\n[box.a]\nborder = \"dashed\"\n";
    let (_, report) = drawn(source, Want::ReportOnly);
    assert!(
        codes(&report).iter().any(|c| c.1.contains("border")),
        "{report}"
    );
}

/// The labels over the boxes need room at the top, for which all that was drawn is moved down.
#[test]
fn a_dashed_table_is_solid_round_its_head_when_the_drawing_is_moved() {
    let source = include_str!("fixtures/tables-moved.toml");
    let (outcome, report) = drawn(source, Want::Svg);
    assert!(outcome.report.ok(), "{report}");
    let figure = tympan_source::parse("figure.toml", source.as_bytes()).expect("a figure");
    let kit = tympan_kit::builtin("light").expect("the kit");
    let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
    let placed = tympan_layout::layout(&figure, &kit, &fonts).expect("placed");
    let mut seen = 0;
    for op in &placed.drawing().ops {
        let OpKind::Rect {
            rect,
            dash: Some(dash),
            ..
        } = &op.kind
        else {
            continue;
        };
        assert!(rect.y0 > kit.spacing.margin.top, "nothing was moved");
        assert_eq!(dash.solid_to, Some(rect.y0 + kit.boxes.table.head));
        seen += 1;
    }
    assert_eq!(seen, 2);
}
