//! A figure's subtitle takes its room from the canvas, however the boxes are placed (#447).

use tympan_engine::{Bare, Options, Want, run};
use tympan_model::diag::Report;

fn check(header: &str, body: &str) -> Report {
    run(
        "subtitle.toml",
        format!("[figure]\nalt = \"Two steps.\"\n{header}\n{body}").as_bytes(),
        None,
        &Options {
            theme: "light",
            want: Want::Bare(Bare::Svg),
            geometry: true,
        },
    )
    .report
}

/// The canvas, the end of the lowest title and the top and bottom of the boxes, in units.
fn measured(report: &Report) -> [f64; 5] {
    let json: serde_json::Value = serde_json::to_value(report).unwrap();
    let items = json["geometry"]["items"].as_array().unwrap();
    let ends = |role: &str, id: &str| {
        let found = items
            .iter()
            .filter(|i| i["role"] == role && (id.is_empty() || i["id"] == id))
            .map(|i| {
                let (y, h) = (&i["rect"]["y"], &i["rect"]["height"]);
                (
                    y.as_f64().unwrap(),
                    y.as_f64().unwrap() + h.as_f64().unwrap(),
                )
            });
        found.fold((f64::MAX, 0.0_f64), |(a, b), (y, e)| (a.min(y), b.max(e)))
    };
    let (top, bottom) = ends("box", "");
    let size = |side: &str| json["canvas"][side].as_f64().unwrap();
    let header = ends("label", "figure.title").1;
    [size("width"), size("height"), header, top, bottom]
}

const PLAIN: &str = "areas = \"\"\"\ntill\nkitchen\n\"\"\"
[box.till]\nlabel = \"Till\"\n[box.kitchen]\nlabel = \"Kitchen\"
[[edge]]\nfrom = \"till\"\nto = \"kitchen\"\n";

/// Two containers whose boxes are brought into line with each other.
const ALIGNED: &str = "areas = \"shop back\"
[box.shop]\nlabel = \"Shop\"\nareas = \"\"\"\ntill\nshelf\n\"\"\"
[box.back]\nlabel = \"Back\"\nareas = \"kitchen\"
[box.till]\nlabel = \"Till\"\n[box.shelf]\nlabel = \"Shelf\"
[box.kitchen]\nlabel = \"Kitchen\"\nalign_with = { y = \"shelf\" }
[[edge]]\nfrom = \"shelf\"\nto = \"kitchen\"\n";

#[test]
fn a_subtitle_moves_the_boxes_and_the_canvas_alike() {
    for body in [PLAIN, ALIGNED] {
        let without = check("title = \"Orders\"", body);
        let with = check("title = \"Orders\"\nsubtitle = \"Short\"", body);
        assert!(
            without.ok() && with.ok(),
            "{:#?}",
            with.findings().diagnostics.as_slice()
        );
        let [_, height, _, top, bottom] = measured(&without);
        let [_, taller, header, lower, end] = measured(&with);
        assert!(lower > top && lower > header, "{lower} under {header}");
        assert_eq!(taller - end, height - bottom, "the bottom margin");
        assert_eq!(lower - top, taller - height);
    }
}

#[test]
fn a_subtitle_wider_than_the_grid_widens_the_canvas() {
    let long = "What happens between the till and the kitchen";
    for title in ["title = \"Orders\"\n", ""] {
        let report = check(&format!("{title}subtitle = \"{long}\""), PLAIN);
        assert!(
            report.ok(),
            "{:#?}",
            report.findings().diagnostics.as_slice()
        );
        assert!(measured(&report)[0] > 300.0);
    }
}

/// Each text of the figure itself is told under its own name, with its own words (#528).
#[test]
fn a_subtitle_and_the_key_s_title_are_told_as_themselves() {
    let header = "title = \"Orders\"\nsubtitle = \"From the till\"";
    let keyed = format!(
        "{}[key]\ntitle = \"What moves\"\nentries = [{{ label = \"An order\", color = \"blue\" }}]\n",
        PLAIN.replace("\"Till\"", "\"Till\"\ncolor = \"blue\"")
    );
    let report = check(header, &keyed);
    let json: serde_json::Value = serde_json::to_value(&report).unwrap();
    assert!(report.ok(), "{:#}", json["diagnostics"]);
    let items = json["geometry"]["items"].as_array().unwrap();
    for id in ["figure.title", "figure.subtitle", "key", "key.label"] {
        assert_eq!(items.iter().filter(|i| i["id"] == id).count(), 1, "{id}");
    }

    let source = format!("[figure]\nalt = \"Two steps.\"\n{header}\n{PLAIN}");
    let options = Options {
        theme: "light",
        want: Want::Plan,
        geometry: false,
    };
    let report = run("told.toml", source.as_bytes(), None, &options).report;
    let json: serde_json::Value = serde_json::to_value(&report).unwrap();
    assert!(report.ok(), "{:#}", json["diagnostics"]);
    let steps = json["plan"]["steps"].as_array().unwrap().iter();
    let told: Vec<_> = steps
        .filter(|s| s["draw"] == "text")
        .flat_map(|s| s["text"].as_array().unwrap())
        .map(|t| ["id", "role", "type", "text"].map(|k| t[k].as_str().unwrap()))
        .collect();
    assert_eq!(
        told,
        [
            ["figure.title", "title", "title", "Orders"],
            ["figure.subtitle", "subtitle", "note", "From the till"],
        ]
    );
}
