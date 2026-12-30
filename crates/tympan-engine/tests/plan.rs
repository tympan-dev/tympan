//! The drawing plan ([plan RFC]): what is refused, what is never left out, the schema, the
//! committed plans, and the numbers that are not painted, held to the scene that was checked.
//! That the painted ones are right is tested in `tests/audit`.
//!
//! [plan RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-drawing-plan.md

use std::path::{Path, PathBuf};

use serde_json::Value;
use tympan_engine::{Options, Outcome, Want, report, run, run_with};
use tympan_model::chart::DataFiles;

#[path = "report_schema_support/mod.rs"]
mod support;
use support::{validate, validate_with};

const SCHEMA: &str = include_str!("../../../schema/plan-v1-draft.json");

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The files beside a figure.
struct Beside(PathBuf);

impl DataFiles for Beside {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(path)).ok()
    }

    fn kit(&self, directory: &str) -> Result<(), String> {
        let found = self.0.join(directory).is_dir();
        found.then_some(()).ok_or_else(|| "no such kit".to_owned())
    }

    fn kit_file(&self, directory: &str, path: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(directory).join(path)).ok()
    }
}

/// Every figure under a directory of the repository.
fn figures(under: &Path, found: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(under)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            figures(&path, found);
        } else if path.extension().is_some_and(|e| e == "toml") {
            found.push(path);
        }
    }
}

fn planned(path: &Path, theme: &str) -> Outcome {
    let source = std::fs::read(path).unwrap();
    let name = path.strip_prefix(root()).unwrap().display().to_string();
    let options = Options {
        theme,
        want: Want::Plan,
        geometry: true,
    };
    let data = Beside(path.parent().unwrap().to_path_buf());
    run_with(&name, &source, None, &data, &options)
}

fn of(source: &str) -> (Outcome, Value) {
    let options = Options {
        theme: "",
        want: Want::Plan,
        geometry: false,
    };
    let outcome = run("figure.toml", source.as_bytes(), None, &options);
    let printed = report::encode(&outcome.report);
    let mut value: Value = serde_json::from_slice(&printed).unwrap();
    (outcome, value["plan"].take())
}

fn number(at: &Value, key: &str) -> f64 {
    at[key].as_f64().unwrap()
}

fn sides(r: &Value) -> [f64; 4] {
    let (x, y) = (number(r, "x"), number(r, "y"));
    [x, y, x + number(r, "width"), y + number(r, "height")]
}

/// Whether the first holds the second, by less than an eighth of a unit on each side.
fn just_holds(outer: [f64; 4], inner: [f64; 4]) -> bool {
    let over = [
        inner[0] - outer[0],
        inner[1] - outer[1],
        outer[2] - inner[2],
        outer[3] - inner[3],
    ];
    over.iter().all(|o| (0.0..0.125).contains(o))
}

/// Rooms and ink against the items the checker judged, and everything it judged in a step.
fn is_of_the_scene(printed: &Value) {
    let plan = &printed["plan"];
    let items = printed["geometry"]["items"].as_array().unwrap();
    let mut told: Vec<&str> = Vec::new();
    for step in plan["steps"].as_array().unwrap() {
        told.push(step["id"].as_str().unwrap());
        let rows = step["rows"].as_array().into_iter().flatten();
        let of = std::iter::once(step).chain(rows);
        for text in of.flat_map(|of| of["text"].as_array().into_iter().flatten()) {
            let id = text["id"].as_str().unwrap();
            told.push(id);
            let item = items.iter().find(|i| i["id"] == id).unwrap();
            let (ink, slot) = (sides(&item["rect"]), sides(&item["slot"]));
            let room = [
                ink[0].min(slot[0]),
                ink[1].min(slot[1]),
                ink[2].max(slot[2]),
                ink[3].max(slot[3]),
            ];
            assert!(just_holds(sides(&text["ink"]), ink), "{id}");
            assert!(just_holds(room, sides(&text["room"])), "{id}");
        }
        for end in ["from", "to"] {
            if !step[end]["head"].is_null() {
                told.push(step["id"].as_str().unwrap());
            }
        }
        // An edge that is named by its ends is named by their rows, one that a row states by that.
        let id = step["id"].as_str().unwrap();
        let mut named = Vec::new();
        if let Some((from, to)) = id.split_once('>') {
            named = vec![("from", from), ("to", to.split('~').next().unwrap())];
        } else if let (true, Some(from)) = (step["draw"] == "line", id.strip_suffix(".line")) {
            named.push(("from", from));
        }
        for (end, named) in named {
            let (of, row) = (step[end]["id"].as_str().unwrap(), step[end]["row"].as_str());
            let row = row.map_or(String::new(), |row| format!(".{row}"));
            assert_eq!(named.replace('"', ""), format!("{of}{row}"), "{id}");
        }
    }
    let chart_steps: Vec<&str> = plan["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["draw"] == "chart")
        .filter_map(|s| s["id"].as_str())
        .collect();
    for item in items {
        let id = item["id"].as_str().unwrap();
        let id = id.strip_suffix(".mark").unwrap_or(id);
        let in_chart = chart_steps
            .iter()
            .any(|c| id.starts_with(c) && id.as_bytes().get(c.len()) == Some(&b'.'));
        // A text of nothing but spaces is not painted.
        let drawn = item["role"] != "label" || number(&item["rect"], "width") > 0.0;
        assert!(
            told.contains(&id) || in_chart || !drawn,
            "{id} is in no step"
        );
    }
}

#[test]
fn every_figure_has_a_plan_or_is_refused_by_name() {
    let mut paths = Vec::new();
    for dir in [
        "gallery/tympan",
        "gallery/showcase",
        "examples",
        "crates/tympan-engine/tests/fixtures",
        "crates/tympan-engine/tests/pinned_figures",
    ] {
        figures(&root().join(dir), &mut paths);
    }
    let (mut plans, mut charts, mut tables) = (0, 0, 0);
    for path in &paths {
        // Pictures are built from the plans of both themes in tests/audit.
        let dark = path.starts_with(root().join("gallery/tympan"));
        for theme in ["light", "dark"].into_iter().take(1 + usize::from(dark)) {
            let name = path.display();
            let outcome = planned(path, theme);
            let text = String::from_utf8(report::encode(&outcome.report)).unwrap();
            validate(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            let printed: Value = serde_json::from_str(&text).unwrap();
            let plan = &printed["plan"];
            assert_eq!(outcome.report.ok(), !plan.is_null(), "{name}");
            if outcome.report.ok() {
                validate_with(SCHEMA, &plan.to_string()).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!(plan["kit"]["theme"], theme);
                is_of_the_scene(&printed);
                plans += 1;
                let steps = plan["steps"].as_array().unwrap();
                tables += usize::from(steps.iter().any(|step| step["draw"] == "table"));
                continue;
            }
            // It has no plan because it did not pass, or it passed and the plan is refused.
            let source = std::fs::read(path).unwrap();
            let options = Options {
                theme,
                want: Want::ReportOnly,
                geometry: false,
            };
            let data = Beside(path.parent().unwrap().to_path_buf());
            let plain = run_with("f.toml", &source, None, &data, &options).report;
            let refused: Vec<_> = outcome
                .report
                .findings()
                .diagnostics
                .iter()
                .filter(|d| d.code().to_string() == "X004")
                .collect();
            assert_eq!(refused.len(), usize::from(plain.ok()), "{name}");
            if let Some(refused) = refused.first() {
                let known = [
                    "is a chart",
                    "is a timeline",
                    "a sequence is",
                    "an editorial figure",
                ];
                let of = known.iter().position(|k| refused.message.contains(k));
                assert!(of.is_some(), "{name}: {}", refused.message);
                charts += usize::from(of == Some(0));
            }
        }
    }
    println!("{plans} plans, {tables} with a table, {charts} charts refused");
    assert!(
        plans >= 60 && tables >= 6 && charts >= 6,
        "{plans}, {tables}, {charts}"
    );
}

/// Plans as they are printed. To write them anew after a change that was meant:
/// `UPDATE_PLANS=1 cargo test -p tympan-engine --test plan`.
#[test]
fn the_committed_plans_are_what_is_printed() {
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/plan_golden");
    for (figure, theme) in [
        ("gallery/tympan/02-library-return", "light"),
        ("gallery/tympan/03-museum-ticket", "dark"),
        ("gallery/tympan/07-book-loan-states", "light"),
        ("gallery/tympan/10-ferry-terminal", "light"),
        ("gallery/tympan/11-kayak-out", "light"),
        ("crates/tympan-engine/tests/fixtures/rows-library", "light"),
        ("examples/vocabulary/borders", "dark"),
    ] {
        let outcome = planned(&root().join(format!("{figure}.toml")), theme);
        let text = String::from_utf8(report::encode(&outcome.report)).unwrap();
        let (_, plan) = text.split_once("\n  \"plan\": ").unwrap();
        let name = Path::new(figure).file_name().unwrap().to_string_lossy();
        let file = golden.join(format!("{name}-{theme}.json"));
        let plan = plan.strip_suffix("\n}\n").unwrap();
        if std::env::var_os("UPDATE_PLANS").is_some() {
            std::fs::create_dir_all(&golden).unwrap();
            std::fs::write(&file, format!("{plan}\n")).unwrap();
        }
        let committed = std::fs::read_to_string(&file).unwrap();
        assert!(committed.trim_end() == plan, "{name} in {theme} differs");
    }
}

const LOAN: &str = r#"[figure]
title = "A loan"
areas = "desk shelf"
[box.desk]
label = "Desk"
[box.shelf]
label = "Shelf"
[[edge]]
from = "desk"
to = "shelf"
label = "sends back"
"#;

#[test]
fn a_plan_is_there_only_when_asked_for_and_only_when_ok() {
    let (outcome, plan) = of(LOAN);
    assert!(outcome.report.ok() && plan["steps"].as_array().unwrap().len() == 4);
    assert!(outcome.artifact.is_none());

    // One that fails its checks, one that does not parse, and one of another kit.
    for broken in [
        LOAN.replace("label = \"Desk\"", "label = \"Desk\"\nwidth = 20"),
        LOAN.replace("[figure]", "[figure"),
        LOAN.replace("areas =", "kit = \"none\"\nareas ="),
    ] {
        let (outcome, plan) = of(&broken);
        assert!(!outcome.report.ok() && plan.is_null());
        assert_eq!(outcome.report.plan(), Some(None));
        let codes = outcome
            .report
            .findings()
            .diagnostics
            .iter()
            .map(|d| d.code());
        assert!(!codes.map(|c| c.to_string()).any(|c| c == "X004"));
    }

    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    let report = run("figure.toml", LOAN.as_bytes(), None, &options).report;
    assert_eq!(report.plan(), None);
    let text = String::from_utf8(report::encode(&report)).unwrap();
    assert!(!text.contains("\"plan\""));
}

#[test]
fn a_chart_is_refused_and_the_message_says_first_that_the_figure_passed() {
    let source = std::fs::read_to_string(root().join("examples/bars.toml")).unwrap();
    refused_by_name(&source, "visits", "'visits' is a chart");
}

#[test]
fn a_timeline_is_refused_by_name() {
    let source = r#"[figure]
alt = "A loaf is mixed and then baked."
[chart.loaf]
kind = "timeline"
lanes = ["Bakers"]
spans = [
  { id = "mix", lane = "Bakers", label = "Mix", from = 2027-03-01, to = 2027-03-09 },
  { id = "bake", lane = "Bakers", label = "Bake", from = 2027-03-10, to = 2027-03-20 },
]
"#;
    refused_by_name(source, "loaf", "'loaf' is a timeline");
}

/// The figure passes, and a plan of it is X004 and nothing else.
fn refused_by_name(source: &str, id: &str, said: &str) {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    let plain = run("figure.toml", source.as_bytes(), None, &options).report;
    assert!(plain.ok(), "{:?}", plain.findings().diagnostics.as_slice());
    let (outcome, plan) = of(source);
    assert!(plan.is_null() && !outcome.report.ok());
    let errors: Vec<_> = outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| d.code().to_string() == "X004")
        .collect();
    let [refused] = errors.as_slice() else {
        panic!("{errors:?}")
    };
    assert!(refused.message.starts_with("The figure passed its checks"));
    assert!(refused.message.contains(said), "{}", refused.message);
    assert_eq!(refused.subjects[0].id.as_deref(), Some(id));
}

const MEMBERS: &str = r#"[figure]
math = true
areas = "member loan"
[box.member]
label = "Members $x$"
color = "iris"
table = """
id: integer PK
name: text unique
label: text
... 2 more columns
"""
[box.loan]
border = "dashed"
table = """
id: integer PK
member_id: integer PK -> member.id
fee: $5
"""
[[edge]]
from = "loan"
to = "member"
"#;

#[test]
fn a_table_is_one_step_with_its_head_and_its_rows() {
    let (outcome, plan) = of(MEMBERS);
    assert!(
        outcome.report.ok(),
        "{:?}",
        outcome.report.findings().diagnostics.as_slice()
    );
    validate_with(SCHEMA, &plan.to_string()).unwrap();
    let drawn: Vec<&str> = plan["must_know"]["draw"]
        .as_array()
        .unwrap()
        .iter()
        .map(|draw| draw.as_str().unwrap())
        .collect();
    assert_eq!(drawn, ["line", "table"]);

    let step = |id: &str| {
        let steps = plan["steps"].as_array().unwrap();
        steps.iter().find(|step| step["id"] == id).unwrap()
    };
    let member = step("member");
    assert_eq!(member["color"], "iris");
    assert_eq!(member["border"].get("dash"), None);
    assert_eq!(member["border"].get("solid_to"), None);
    // The words of the head may hold a formula, and are drawn then; those of a row are data.
    assert_eq!(member["text"][0]["role"], "heading");
    assert_eq!(member["text"][0]["type"], "table.head");
    assert!(member["text"][0]["svg"].is_string());

    let words = |row: &Value| -> Vec<[String; 4]> {
        let texts = row["text"].as_array().unwrap().iter();
        let word = |text: &Value, key: &str| text[key].as_str().unwrap().to_owned();
        texts
            .map(|text| ["id", "role", "type", "text"].map(|key| word(text, key)))
            .collect()
    };
    let all = |texts: &[[&str; 4]]| {
        texts
            .iter()
            .map(|t| t.map(str::to_owned))
            .collect::<Vec<_>>()
    };
    let rows = member["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(
        words(&rows[1]),
        all(&[
            ["member.name", "name", "table.name", "name"],
            ["member.name.type", "type", "table.type", "text"],
            ["member.name.keys", "keys", "table.key", "UQ"],
        ])
    );
    // A row that is called as a box's own text keeps its name, and its id tells them apart.
    assert_eq!(rows[2]["row"], "label");
    assert_eq!(rows[2]["id"], "member.\"label\"");
    assert_eq!(rows[2]["keys"], Value::Array(Vec::new()));
    // Words that say what is left out are a row without a name.
    assert!(rows[3]["row"].is_null());
    let rest = "member.\"... 2 more columns\"";
    assert_eq!(
        words(&rows[3]),
        all(&[[rest, "rest", "table.type", "… 2 more columns"]])
    );

    let loan = step("loan");
    let foot = number(&loan["head"]["rect"], "y") + number(&loan["head"]["rect"], "height");
    assert_eq!(loan["border"]["solid_to"].as_f64(), Some(foot));
    assert_eq!(loan["rows"][1]["keys"], serde_json::json!(["PK", "FK"]));
    let fee = &loan["rows"][2]["text"][1];
    assert_eq!(
        (&fee["text"], &fee["written"]),
        (&"$5".into(), &Value::Null)
    );
    assert!(fee["svg"].is_null());

    // A line names the row it ends at, and one that joins the tables themselves names none.
    let line = step("loan.member_id.line");
    assert_eq!(
        (&line["from"]["id"], &line["from"]["row"]),
        (&"loan".into(), &"member_id".into())
    );
    assert_eq!(
        (&line["to"]["id"], &line["to"]["row"]),
        (&"member".into(), &"id".into())
    );
    let line = step("loan>member");
    assert!(line["from"]["row"].is_null() && line["to"]["row"].is_null());
}

/// One of everything whose place in a plan is a rule of its own.
#[test]
fn what_a_step_says_of_its_line_and_its_text() {
    let (_, plan) = of(r#"[figure]
math = true
areas = """
.    copy
desk .
.    loan
"""
[box.desk]
label = "Front \"desk\"\n\nopen"
note = "costs \\$5"
symbol = "document"
[box.copy]
label = "Copy $x_1$"
[box.loan]
label = "Loan"
[[edge]]
id = "one"
from = "desk"
to = "copy"
trunk = "out"
from_port = "e"
color = "jade"
[[edge]]
from = "desk"
to = "loan"
trunk = "out"
from_port = "e"
to_head = "none"
color = "iris"
"#);
    let steps = plan["steps"].as_array().unwrap();
    let step = |id: &str| steps.iter().find(|s| s["id"] == id).unwrap();
    let desk = step("desk");
    let label = &desk["text"][0];
    assert_eq!(label["text"], "Front \u{201c}desk\u{201d}\n\nopen");
    assert_eq!(label["written"], "Front \"desk\"\n\nopen");
    assert_eq!(label["lines"].as_array().unwrap().len(), 2);
    assert_eq!(label["align"], "start");
    assert_eq!(desk["text"][1]["text"], "costs $5");
    assert!(desk["text"][1]["svg"].is_null());
    assert_eq!(step("desk.symbol")["parent"], "desk");

    let formula = &step("copy")["text"][0];
    assert_eq!(formula["text"], "Copy $x_1$");
    assert!(formula["written"].is_null() && formula["svg"].is_string());

    let (one, two) = (step("one"), step("desk>loan"));
    assert_eq!(
        (&one["positional"], &two["positional"]),
        (&false.into(), &false.into())
    );
    assert_eq!(one["from"]["side"], "e");
    assert_eq!(one["from"]["fraction"], serde_json::json!([1, 2]));
    let shared = &one["shared"][0];
    assert_eq!(shared["end"], "from");
    assert_eq!(shared["with"], serde_json::json!(["desk>loan"]));
    // The two colours part, so the stretch before has one of its own.
    assert!(shared["until"].is_array() && shared["color"].is_string());
    assert!(two["to"]["head"].is_null() && one["to"]["head"].is_object());
    assert_eq!(plan["must_know"]["head"], serde_json::json!(["triangle"]));
}

/// Lines that leave one box as one share it without a `trunk` in the source.
#[test]
fn a_fork_is_shared_like_a_trunk() {
    let (outcome, plan) = of(r#"[figure]
areas = """
.     desk   .
shelf repair sale
"""
[box]
desk = { label = "Desk" }
shelf = { label = "Shelf" }
repair = { label = "Repair", color = "jade" }
sale = { label = "Sale" }
[[edge]]
from = "desk"
to = "shelf"
[[edge]]
from = "desk"
to = "repair"
color = "jade"
[[edge]]
from = "desk"
to = "sale"
"#);
    assert!(outcome.report.ok());
    let steps = plan["steps"].as_array().unwrap();
    let lines: Vec<_> = steps.iter().filter(|s| s["draw"] == "line").collect();
    assert_eq!(lines.len(), 3);
    for line in lines {
        let shared = line["shared"].as_array().unwrap();
        assert_eq!(shared.len(), 1);
        assert_eq!(shared[0]["end"], "from");
        assert_eq!(shared[0]["with"].as_array().unwrap().len(), 2);
        assert!(shared[0]["until"].is_array() && shared[0]["color"].is_string());
    }
}

#[test]
fn exceptions_and_crossings_are_named() {
    let (outcome, plan) = of(r#"[figure]
areas = """
a b
c d
"""
[box]
a = { label = "Ash" }
b = { label = "Birch" }
c = { label = "Cedar" }
d = { label = "Dogwood", offset = [-22, 0] }
[[edge]]
from = "a"
to = "b"
[[allow]]
code = "G003"
items = ["c", "d"]
reason = "they stand together"
"#);
    let codes: Vec<_> = outcome.report.findings().diagnostics.iter().collect();
    assert!(outcome.report.ok(), "{codes:?}");
    assert_eq!(
        plan["checked"]["allowed"],
        serde_json::json!([{ "rule": "G003", "ids": ["c", "d"], "reason": "they stand together" }])
    );
    let crossing = std::fs::read_to_string(root().join("gallery/tympan/10-ferry-terminal.toml"));
    let (outcome, plan) = of(&crossing.unwrap());
    let warned = outcome.report.findings().diagnostics.iter();
    let warned = warned.filter(|d| d.code().to_string() == "W001").count();
    let crossings = plan["checked"]["crossings"].as_array().unwrap();
    assert_eq!(crossings.is_empty(), warned == 0);
    for crossing in crossings {
        assert!(!crossing["at"].as_array().unwrap().is_empty());
    }
}

/// An id another edge can shift is that of a second edge with the same ends, and no other.
#[test]
fn only_a_twins_id_is_positional() {
    let source = "[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"A\"\n[box.b]\nlabel = \"B\"\n\
                  [[edge]]\nfrom = \"a\"\nto = \"b\"\n\
                  [[edge]]\nfrom = \"a\"\nto = \"b\"\nstyle = \"dashed\"\n";
    let options = Options {
        theme: "light",
        want: Want::Plan,
        geometry: false,
    };
    let report = tympan_engine::run("f.toml", source.as_bytes(), None, &options).report;
    let printed: Value = serde_json::from_slice(&report::encode(&report)).unwrap();
    let lines: Vec<_> = printed["plan"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|step| !step["positional"].is_null())
        .map(|step| (step["id"].as_str(), step["positional"].as_bool()))
        .collect();
    assert_eq!(
        lines,
        [(Some("a>b"), Some(false)), (Some("a>b~2"), Some(true))]
    );
}
