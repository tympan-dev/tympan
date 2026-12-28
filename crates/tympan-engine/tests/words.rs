//! `shape = "text"`: words without a box ([borders RFC, "`shape = "text"`"]). What it takes and
//! refuses, how large it is and where, which side its lines are flush with, its colours, and its
//! step in a plan.
//!
//! [borders RFC, "`shape = "text"`"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-borders-and-words.md#shape--text

use serde_json::Value;
use tympan_engine::{KitFiles, Options, Outcome, Want, report, run};

fn drawn(source: &str, theme: &str, want: Want) -> (Outcome, Value) {
    let options = Options {
        theme,
        want,
        geometry: true,
    };
    let outcome = run("figure.toml", source.as_bytes(), None, &options);
    let written = serde_json::from_slice(&report::encode(&outcome.report)).expect("JSON");
    (outcome, written)
}

fn checked(source: &str) -> Value {
    drawn(source, "light", Want::ReportOnly).1
}

/// A remark in the cell under a wide box and beside a tall one.
fn beside(keys: &str) -> String {
    format!(
        "[figure]\nalt = \"A remark by two boxes.\"\nareas = \"\"\"\nwide .\nsaid tall\n\"\"\"\n\
         [box.wide]\nlabel = \"Wide\"\nwidth = 400\n[box.tall]\nlabel = \"Tall\"\nmin_height = 120\n\
         [box.said]\nshape = \"text\"\n{keys}"
    )
}

const LINES: &str = "label = \"One long line of words\\nshort\"\n";

fn rect(report: &Value, id: &str) -> [f64; 4] {
    let items = report["geometry"]["items"].as_array().expect("items");
    let item = items.iter().find(|i| i["id"] == id).expect("the item");
    ["x", "y", "width", "height"].map(|key| item["rect"][key].as_f64().expect("a number"))
}

fn codes(report: &Value) -> Vec<(&str, &str)> {
    let found = report["diagnostics"].as_array().expect("diagnostics");
    found
        .iter()
        .map(|d| {
            let path = d["subjects"][0]["path"].as_str().unwrap_or_default();
            (d["code"].as_str().expect("a code"), path)
        })
        .collect()
}

/// The step of `said` in the plan.
fn step(source: &str, theme: &str) -> Value {
    let (_, report) = drawn(source, theme, Want::Plan);
    let steps = report["plan"]["steps"].as_array();
    let steps = steps.unwrap_or_else(|| panic!("no plan: {report}"));
    steps.iter().find(|s| s["id"] == "said").unwrap().clone()
}

#[test]
fn it_is_as_large_as_its_words_and_stands_where_align_says() {
    let size = |report: &Value| {
        let [.., width, height] = rect(report, "said");
        (width, height)
    };
    let natural = size(&checked(&beside(LINES)));
    assert!(natural.0 < 200.0 && natural.1 < 60.0, "{natural:?}");
    for (align, left, hang) in [
        ("start", 0.0, -4.0),
        ("center", 0.5, 0.0),
        ("end", 1.0, 4.0),
        ("stretch", 0.5, 0.0),
    ] {
        let report = checked(&beside(&format!("{LINES}align = \"{align}\"\n")));
        assert_eq!(report["ok"], true, "{report}");
        // Neither the width of its column nor the height of its row.
        assert_eq!(size(&report), natural, "{align}");
        let (cell, own) = (rect(&report, "wide"), rect(&report, "said"));
        let at = cell[0] + left * (cell[2] - own[2]) + hang;
        assert!((own[0] - at).abs() <= 1.0, "{align}: {own:?} in {cell:?}");
    }
    // A box beside words is no taller for them either.
    let report = checked(
        "[figure]\nalt = \"x\"\nareas = \"said low\"\n[box.low]\nlabel = \"Low\"\n[box.said]\n\
         shape = \"text\"\nlabel = \"a\\nb\\nc\\nd\\ne\\nf\"\n",
    );
    assert!(
        rect(&report, "low")[3] < rect(&report, "said")[3],
        "{report}"
    );
}

#[test]
fn its_lines_are_flush_with_the_side_it_is_aligned_to() {
    let edges = |keys: &str| {
        let step = step(
            &beside(&format!("{LINES}note = \"mid length\"\n{keys}")),
            "light",
        );
        assert_eq!(step["draw"], "text");
        let texts = step["text"].as_array().unwrap().clone();
        assert_eq!(texts.len(), 2);
        // The two lines of the label start and the note's ink, against the longest line.
        let ink = |t: &Value| {
            let (x, w) = (t["ink"]["x"].as_f64(), t["ink"]["width"].as_f64());
            (x.unwrap(), x.unwrap() + w.unwrap())
        };
        let starts: Vec<f64> = texts[0]["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["x"].as_f64().unwrap())
            .collect();
        let align = texts[1]["align"].as_str().unwrap().to_owned();
        (starts[1] - starts[0], ink(&texts[0]), ink(&texts[1]), align)
    };
    // Two units: what a letter keeps clear at its sides.
    let near = |a: f64, b: f64| (a - b).abs() < 2.0;
    let (indent, label, note, align) = edges("align = \"start\"\n");
    assert!(
        near(indent, 0.0) && near(label.0, note.0),
        "{label:?} {note:?}"
    );
    assert_eq!(align, "start");
    let (indent, label, note, align) = edges("align = \"end\"\n");
    assert!(indent > 50.0 && near(label.1, note.1), "{label:?} {note:?}");
    assert_eq!(align, "end");
    let centred = edges("");
    assert_eq!(centred, edges("align = \"center\"\n"));
    let (indent, label, note, align) = centred;
    assert!(indent > 25.0 && near(label.0 + label.1, note.0 + note.1));
    assert_eq!(align, "center");
}

#[test]
fn it_is_in_ink_and_muted_or_in_its_colour() {
    for (theme, ink, muted) in [("light", "#171e35", "#2b3343"), ("dark", "#", "#")] {
        let colors = |keys: &str| {
            let step = step(&beside(&format!("{LINES}note = \"b\"\n{keys}")), theme);
            let color = |n: usize| step["text"][n]["color"].as_str().unwrap().to_owned();
            (color(0), color(1))
        };
        let (label, note) = colors("");
        assert!(
            label.starts_with(ink) && note.starts_with(muted),
            "{label} {note}"
        );
        assert_ne!(label, note);
        assert_eq!(colors("text = \"note\"\n"), (note.clone(), note.clone()));
        let (own, its) = colors("color = \"jade\"\n");
        assert_eq!(own, its);
        assert!(own != label && own != note);
    }
}

/// Nothing is painted but the words, in every format's drawing.
#[test]
fn nothing_is_drawn_round_it() {
    let source = "[figure]\nalt = \"x\"\nareas = \"said\"\n[box.said]\nshape = \"text\"\nlabel = \"Only this\"\n";
    let (outcome, _) = drawn(source, "light", Want::Svg);
    let file = String::from_utf8(outcome.artifact.expect("an SVG")).expect("UTF-8");
    // The paper is the one rectangle.
    assert_eq!(file.matches("<rect").count(), 1, "{file}");
    assert!(!file.contains("stroke"), "{file}");
}

#[test]
fn a_line_ends_at_its_side_and_the_plan_has_it() {
    let source = beside(LINES) + "[[edge]]\nfrom = \"said\"\nto = \"tall\"\n";
    let (_, report) = drawn(&source, "light", Want::Plan);
    assert_eq!(report["ok"], true, "{report}");
    let steps = report["plan"]["steps"].as_array().unwrap();
    let line = steps.iter().find(|s| s["draw"] == "line").unwrap();
    let own = rect(&report, "said");
    assert_eq!(line["from"]["id"], "said");
    assert_eq!(line["from"]["side"], "e");
    assert_eq!(line["from"]["point"][0].as_f64(), Some(own[0] + own[2]));
}

#[test]
fn a_symbol_stands_before_its_words_or_alone() {
    for (label, texts) in [("\"Kept here\"", 1), ("\"\"", 0)] {
        let source = beside(&format!("label = {label}\nsymbol = \"store\"\n"));
        let (_, report) = drawn(&source, "dark", Want::Plan);
        let steps = report["plan"]["steps"].as_array().expect("a plan");
        let at = steps.iter().position(|s| s["id"] == "said").unwrap();
        assert_eq!(steps[at]["text"].as_array().unwrap().len(), texts);
        assert_eq!(steps[at + 1]["draw"], "symbol");
        assert_eq!(steps[at + 1]["parent"], "said");
    }
}

#[test]
fn what_it_does_not_take_is_refused_by_name() {
    for (keys, code, path) in [
        (
            "label = \"a\"\nborder = \"dashed\"\n",
            "S013",
            "box.said.border",
        ),
        (
            "label = \"a\"\nstyle = \"plain\"\n",
            "S013",
            "box.said.shape",
        ),
        ("table = \"id: integer\"\n", "S003", "box.said.shape"),
        ("label = \"\"\n", "S013", "box.said.label"),
        ("label = \"\\n\"\nnote = \" \"\n", "S013", "box.said.label"),
        (
            "label = \"a\"\nheading = \"n\"\n",
            "S003",
            "box.said.heading",
        ),
    ] {
        let report = checked(&beside(keys));
        assert_eq!(codes(&report), [(code, path)], "{keys}{report}");
    }
    let inside = beside("label = \"a\"\nareas = \"b\"\n") + "[box.b]\nlabel = \"B\"\n";
    let report = checked(&inside);
    assert_eq!(codes(&report)[0].0, "S013", "{report}");
    let sequence = "[figure]\nalt = \"x\"\n[sequence]\nlifelines = [\"a\", \"b\"]\nsteps = \"a -> b: go\"\n\
                    [box.a]\nlabel = \"A\"\nshape = \"text\"\n[box.b]\nlabel = \"B\"\n";
    let report = checked(sequence);
    assert_eq!(codes(&report), [("S013", "box.a.shape")], "{report}");
}

/// It is judged as a box: what comes too near it, or leaves its container, is refused.
#[test]
fn a_text_over_its_neighbour_is_g003() {
    let report = checked(&beside(&format!(
        "{LINES}align = \"end\"\noffset = [110, 0]\n"
    )));
    assert_eq!(report["ok"], false);
    assert!(codes(&report).iter().any(|c| c.0 == "G003"), "{report}");
    let held = "[figure]\nalt = \"x\"\nareas = \"g\"\n[box.g]\nlabel = \"\"\nareas = \"said\"\n\
                [box.said]\nshape = \"text\"\nlabel = \"held\"\n";
    assert_eq!(checked(held)["ok"], true);
    let out = checked(&format!("{held}offset = [0, 60]\n"));
    assert_eq!(out["ok"], false, "{out}");
}

/// A kit of the repository.
struct Shelf(&'static str);

impl KitFiles for Shelf {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let kits = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kits");
        std::fs::read(format!("{kits}/{}/{path}", self.0)).ok()
    }
}

/// The words line up with the boxes of their column, not the air round them: under a box, their
/// ink starts or ends where it does, also in a container, whose heading and rows are above.
#[test]
fn flush_words_line_up_with_the_box_above_them() {
    let figure = |align: &str| {
        let pair = |id: &str| {
            format!(
                "[box.{id}]\nlabel = \"Wide enough\"\nwidth = 300\n[box.{id}-said]\nshape = \"text\"\n\
                 label = \"Just words\\nand more words\"\nnote = \"Oven, jar, wall\"\nalign = \"{align}\"\n"
            )
        };
        format!(
            "[figure]\nalt = \"x\"\nareas = \"\"\"\nouter group\nouter-said group\n\"\"\"\n\
             [box.group]\nlabel = \"Held\"\nareas = \"\"\"\ninner\ninner-said\n\"\"\"\n{}{}",
            pair("outer"),
            pair("inner")
        )
    };
    for kit in ["tympan", "drafting", "arimo"] {
        for theme in ["light", "dark"] {
            for (align, side) in [("start", 0.0), ("end", 1.0)] {
                let options = Options {
                    theme,
                    want: Want::ReportOnly,
                    geometry: true,
                };
                let source = figure(align);
                let outcome = run("f.toml", source.as_bytes(), Some(&Shelf(kit)), &options);
                let report: Value =
                    serde_json::from_slice(&report::encode(&outcome.report)).expect("JSON");
                assert_eq!(report["ok"], true, "{kit} {theme} {align}: {report}");
                for id in ["outer", "inner"] {
                    let edge = |id: &str| {
                        let [x, _, width, _] = rect(&report, id);
                        x + side * width
                    };
                    let above = edge(id);
                    for part in ["label", "note"] {
                        let ink = edge(&format!("{id}-said.{part}"));
                        assert!(
                            (ink - above).abs() <= 0.125,
                            "{kit} {theme} {align}: {part} of {id} at {ink}, not {above}"
                        );
                    }
                }
            }
        }
    }
}

/// A line that arrives at the flush side ends the padding away from the words.
#[test]
fn a_line_at_the_flush_side_keeps_its_air() {
    for (areas, align, side, sign) in [
        ("jar said", "start", "w", 1.0),
        ("said jar", "end", "e", -1.0),
    ] {
        let source = format!(
            "[figure]\nalt = \"x\"\nareas = \"{areas}\"\n[box.jar]\nlabel = \"Jar\"\n[box.said]\n\
             shape = \"text\"\nlabel = \"Hhh\"\nalign = \"{align}\"\n[[edge]]\nfrom = \"jar\"\n\
             to = \"said\"\nstyle = \"dotted\"\n"
        );
        let (_, report) = drawn(&source, "light", Want::Plan);
        assert_eq!(report["ok"], true, "{report}");
        let steps = report["plan"]["steps"].as_array().unwrap();
        let line = steps.iter().find(|s| s["draw"] == "line").unwrap();
        assert_eq!(line["to"]["side"], side);
        let at = line["to"]["point"][0].as_f64().unwrap();
        let [x, _, width, _] = rect(&report, "said.label");
        let ink = if side == "w" { x } else { x + width };
        assert!(
            ((ink - at) * sign - 4.0).abs() <= 0.125,
            "{side}: {at} and {ink}"
        );
    }
}

/// The part that hangs out of the cell is judged as the rest is: against the canvas, the border
/// of its container and its neighbour.
#[test]
fn what_hangs_out_of_the_cell_is_judged() {
    let said = "shape = \"text\"\nlabel = \"held\"\n";
    let ok = |source: &str| checked(source)["ok"] == true;
    for place in ["center", "start", "end"] {
        let fits = place == "center";
        // As far as the margin of 20 lets the cell itself go.
        let out = if place == "end" { 20 } else { -20 };
        let canvas = format!(
            "[figure]\nalt = \"x\"\nareas = \"said\"\n[box.said]\n{said}offset = [{out}, 0]\nalign = \"{place}\"\n"
        );
        assert_eq!(ok(&canvas), fits, "{place} {}", checked(&canvas));
        let container = format!(
            "[figure]\nalt = \"x\"\nareas = \"g\"\n[box.g]\nlabel = \"\"\nareas = \"said\"\npadding = 3\n\
             [box.said]\n{said}align = \"{place}\"\n"
        );
        assert_eq!(ok(&container), fits, "{place} {}", checked(&container));
    }
    // The clearance is 10 (plus 4 units of box.text side padding = 14).
    let beside = |gap: u32| {
        checked(&format!(
            "[figure]\nalt = \"x\"\nareas = \"jar said\"\ncolumn_gap = {gap}\n[box.jar]\nlabel = \"Jar\"\n\
             [box.said]\n{said}align = \"start\"\n"
        ))
    };
    assert_eq!(beside(14)["ok"], true, "{}", beside(14));
    let near = beside(13);
    assert!(codes(&near).iter().any(|c| c.0 == "G003"), "{near}");
}
