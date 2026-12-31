//! Frames (#89): what `reveal` says, what follows from it, what is refused, and that every frame
//! is checked.

use tympan_engine::fixes::apply;
use tympan_engine::{
    Before, DataFiles, Options, Report, Want, report, run, run_against, run_frames,
};
use tympan_model::scale::Scale;

/// The figures here have their data in them.
struct Alone;

impl DataFiles for Alone {
    fn read(&self, _path: &str) -> Option<Vec<u8>> {
        None
    }
}

const LOAF: &str = include_str!("../../../examples/frames.toml");

fn checked(source: &str) -> Report {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    run("f.toml", source.as_bytes(), None, &options).report
}

fn codes(report: &Report) -> Vec<String> {
    let found = report.findings().diagnostics.iter();
    found.map(|d| d.code().to_string()).collect()
}

fn adds(source: &str) -> Vec<(u8, Vec<String>)> {
    let report = checked(source);
    assert!(report.ok(), "{report:?}");
    let frames = report.content.frames.as_deref().expect("frames");
    frames.iter().map(|f| (f.frame, f.new.clone())).collect()
}

fn ids(of: &[&str]) -> Vec<String> {
    of.iter().map(|&id| id.to_owned()).collect()
}

/// The one refusal of a source, and the source its tried fix gives.
fn refused(source: &str, said: &str) -> String {
    let report = checked(source);
    assert_eq!(codes(&report), ["S030"], "{report:?}");
    let found = &report.findings().diagnostics[0];
    assert!(found.message.contains(said), "{}", found.message);
    assert_eq!(found.fixes.len(), 1, "{found:?}");
    let fixed = apply(source, found.fixes[0].edits()).expect("applies");
    let after = checked(&fixed);
    assert!(after.ok(), "{fixed}: {after:?}");
    assert!(
        after
            .findings()
            .diagnostics
            .iter()
            .all(|d| d.code().is_reading_rule()),
        "{fixed}: {after:?}"
    );
    fixed
}

#[test]
fn what_states_nothing_appears_with_what_it_joins() {
    assert_eq!(
        adds(LOAF),
        [
            (1, ids(&["mix"])),
            (2, ids(&["prove", "mix>prove"])),
            (3, ids(&["bake", "prove>bake"])),
            (4, ids(&["shop", "bake>shop"])),
            (5, ids(&["shop>mix"])),
        ]
    );
}

/// A container's boxes wait for it, and an edge for the later of its ends.
#[test]
fn what_a_container_holds_appears_no_earlier_than_it() {
    let source = "[figure]\nalt = \"Two rooms.\"\nareas = \"desk store\"\n[box.desk]\n\
                  label = \"Desk\"\n[box.store]\nlabel = \"Store\"\nareas = \"shelf\"\n\
                  reveal = 2\n[box.shelf]\nlabel = \"Shelf\"\n[[edge]]\nfrom = \"desk\"\n\
                  to = \"shelf\"\n";
    assert_eq!(
        adds(source),
        [
            (1, ids(&["desk"])),
            (2, ids(&["store", "shelf", "desk>shelf"]))
        ]
    );
    let early = source.replace("label = \"Shelf\"\n", "label = \"Shelf\"\nreveal = 1\n");
    let fixed = refused(
        &early,
        "what a container holds appears no earlier than the container",
    );
    assert!(fixed.contains("label = \"Shelf\"\nreveal = 2\n"), "{fixed}");
}

#[test]
fn an_edge_before_one_of_its_ends_is_refused_with_the_least_number_that_holds() {
    let early = LOAF.replace("reveal = 5", "reveal = 2");
    let fixed = refused(&early, "`shop>mix` is before `shop` appears, in frame 4");
    assert!(fixed.contains("lane = \"below\"\nreveal = 4\n"), "{fixed}");
}

/// The fix renumbers, so that the order stays and no frame is empty.
#[test]
fn a_frame_in_which_nothing_new_appears_is_refused() {
    let gap = LOAF.replace("reveal = 3", "reveal = 7");
    let fixed = refused(
        &gap,
        "Nothing new appears in frame 3: the next thing is in frame 4",
    );
    assert_eq!(adds(&fixed).len(), 5, "{fixed}");
    // The title is in every frame and is nothing new: the first frame shows a box.
    let late = "[figure]\nalt = \"One.\"\ntitle = \"One\"\nareas = \"a\"\n[box.a]\n\
                label = \"A\"\nreveal = 2\n";
    refused(late, "Nothing new appears in frame 1");
}

/// Several faults at once have one fix, which answers all of them.
#[test]
fn one_fix_answers_every_number() {
    let wrong = LOAF
        .replace("reveal = 5", "reveal = 1")
        .replace("to = \"prove\"\n", "to = \"prove\"\nreveal = 1\n");
    let report = checked(&wrong);
    assert_eq!(codes(&report), ["S030", "S030"], "{report:?}");
    for found in report.findings().diagnostics.as_slice() {
        let fixed = apply(&wrong, found.fixes[0].edits()).expect("applies");
        let after = checked(&fixed);
        assert!(after.ok(), "{fixed}: {after:?}");
        assert!(
            after
                .findings()
                .diagnostics
                .iter()
                .all(|d| d.code().is_reading_rule()),
            "{fixed}: {after:?}"
        );
    }
}

#[test]
fn a_reveal_is_a_whole_number_from_1_to_64() {
    for (written, code) in [
        ("0", "S013"),
        ("65", "S013"),
        ("\"2\"", "S004"),
        ("2.0", "S004"),
    ] {
        let report = checked(&LOAF.replace("reveal = 5", &format!("reveal = {written}")));
        assert_eq!(codes(&report), [code], "{written}: {report:?}");
    }
}

/// An exception is judged on the whole figure: in a frame that has not all it is about, it is
/// not called unused.
#[test]
fn an_exception_waits_for_what_it_is_about() {
    let source = "[figure]\nalt = \"Two.\"\nareas = \"till kitchen\"\ncolumn_gap = 16\n\
                  [box.till]\nlabel = \"Till\"\n[box.kitchen]\nlabel = \"Kitchen\"\n\
                  offset = [-8, 0]\nreveal = 2\n[[allow]]\ncode = \"G003\"\n\
                  items = [\"till\", \"kitchen\"]\nreason = \"meant\"\n";
    let report = checked(source);
    assert!(report.ok(), "{report:?}");
    assert_eq!(report.findings().excused.len(), 1);
    assert_eq!(adds(source).len(), 2);
}

/// A figure that states no `reveal` is one picture and says nothing of frames.
#[test]
fn a_figure_without_reveal_has_no_frames_in_its_report() {
    let plain: String = LOAF
        .lines()
        .filter(|line| !line.starts_with("reveal"))
        .map(|line| format!("{line}\n"))
        .collect();
    let report = checked(&plain);
    assert!(
        report.ok() && report.content.frames.as_deref().is_none(),
        "{report:?}"
    );
}

/// Frames are a matter of when a thing is seen, never of where it is.
#[test]
fn a_reveal_moves_nothing_and_a_comparison_says_it_changed() {
    let options = Options {
        theme: "",
        want: Want::Png {
            width: None,
            scale: Scale::ONE,
            upscale: false,
        },
        geometry: false,
    };
    let plain: String = LOAF
        .lines()
        .filter(|line| !line.starts_with("reveal"))
        .map(|line| format!("{line}\n"))
        .collect();
    let stepped = run("f.toml", LOAF.as_bytes(), None, &options);
    let whole = run("f.toml", plain.as_bytes(), None, &options);
    assert!(stepped.artifact.is_some() && stepped.artifact == whole.artifact);

    let later = LOAF.replace("reveal = 5", "reveal = 4");
    let before = Before {
        name: "f.toml",
        source: Ok(LOAF.as_bytes()),
    };
    let compared = run_against("f.toml", later.as_bytes(), before, None, &options);
    let json = String::from_utf8(tympan_engine::report::encode(&compared.report)).unwrap();
    assert!(
        json.contains("edge[3].reveal") || json.contains("shop>mix.reveal"),
        "{json}"
    );
}

/// In a plan each step says from which frame it is drawn; a figure without `reveal` says nothing.
#[test]
fn a_plan_says_in_which_frame_each_step_is_drawn() {
    let steps = |source: &str| -> Vec<(String, Option<u64>)> {
        let options = Options {
            theme: "",
            want: Want::Plan,
            geometry: false,
        };
        let report = run("f.toml", source.as_bytes(), None, &options).report;
        let text = String::from_utf8(report::encode(&report)).unwrap();
        let whole: serde_json::Value = serde_json::from_str(&text).unwrap();
        let steps = whole["plan"]["steps"].as_array().expect("steps").iter();
        steps
            .map(|s| (s["id"].as_str().unwrap().to_owned(), s["reveal"].as_u64()))
            .collect()
    };
    let shown: Vec<(String, u64)> = steps(LOAF)
        .into_iter()
        .map(|(id, frame)| (id, frame.expect("a frame")))
        .collect();
    let of = |id: &str| shown.iter().find(|(name, _)| name == id).map(|s| s.1);
    assert_eq!(of("mix"), Some(1), "{shown:?}");
    assert_eq!(of("bake"), Some(3), "{shown:?}");
    assert_eq!(of("shop>mix"), Some(5), "{shown:?}");
    assert_eq!(shown[0].1, 1, "the title: {shown:?}");
    let plain: String = LOAF
        .lines()
        .filter(|line| !line.starts_with("reveal"))
        .map(|line| format!("{line}\n"))
        .collect();
    assert!(steps(&plain).iter().all(|(_, frame)| frame.is_none()));
}

/// Words without a box are a box to `reveal`: in the frames, and in the plan, whose step for
/// them is made when their symbol or first line comes.
#[test]
fn words_without_a_box_appear_in_their_frame() {
    let source = r#"[figure]
title = "Filling a jug"
alt = "A tap fills a jug; a remark says the water is cold."
areas = """
tap    jug
.      remark
"""
[box.tap]
label = "Tap"
[box.jug]
label = "Jug"
[box.remark]
shape = "text"
symbol = "store"
label = "Cold water"
note = "from the well"
reveal = 2
[[edge]]
from = "tap"
to = "jug"
[[edge]]
from = "remark"
to = "jug"
"#;
    assert_eq!(
        adds(source),
        [
            (1, ids(&["tap", "jug", "tap>jug"])),
            (2, ids(&["remark", "remark>jug"])),
        ]
    );
    let options = Options {
        theme: "",
        want: Want::Plan,
        geometry: false,
    };
    let report = run("f.toml", source.as_bytes(), None, &options).report;
    let text = String::from_utf8(report::encode(&report)).unwrap();
    let whole: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut late = Vec::new();
    for step in whole["plan"]["steps"].as_array().expect("steps") {
        let id = step["id"].as_str().unwrap();
        let frame = if id.starts_with("remark") { 2 } else { 1 };
        assert_eq!(step["reveal"].as_u64(), Some(frame), "{step}");
        if frame == 2 {
            late.push((step["draw"].as_str().unwrap(), id));
        }
    }
    assert!(late.contains(&("text", "remark")), "{late:?}");
}

/// A table that comes later: its step in the plan and the line to its row say so, and the frames
/// before have no word of it.
#[test]
fn a_table_appears_whole_in_its_frame() {
    let source = r#"[figure]
alt = "A loan belongs to a member."
areas = "member loan"
[box.member]
table = """
id: integer PK
name: text
"""
[box.loan]
border = "dashed"
reveal = 2
table = """
id: integer PK
member_id: integer -> member.id
"""
"#;
    assert_eq!(
        adds(source),
        [
            (1, ids(&["member"])),
            (2, ids(&["loan", "loan.member_id.line"])),
        ]
    );
    let options = |want| Options {
        theme: "",
        want,
        geometry: false,
    };
    let report = run("f.toml", source.as_bytes(), None, &options(Want::Plan)).report;
    let text = String::from_utf8(report::encode(&report)).unwrap();
    let whole: serde_json::Value = serde_json::from_str(&text).unwrap();
    let steps = whole["plan"]["steps"].as_array().expect("steps").iter();
    let shown: Vec<(&str, &str, u64)> = steps
        .map(|s| {
            let word = |key: &str| s[key].as_str().unwrap();
            (word("draw"), word("id"), s["reveal"].as_u64().unwrap())
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("table", "member", 1),
            ("table", "loan", 2),
            ("line", "loan.member_id.line", 2),
        ]
    );
    // The picture of frame 1 is the other table and nothing of this one.
    let run = run_frames(
        "f.toml",
        source.as_bytes(),
        None,
        &Alone,
        &options(Want::Svg),
    );
    let svg = |file: &[u8]| String::from_utf8(file.to_vec()).unwrap();
    let (first, last) = (&run.earlier[0], run.artifact.as_ref().unwrap());
    assert_eq!(run.earlier.len(), 1);
    let (first, last) = (svg(first), svg(last));
    let heads = |file: &str| file.matches("height=\"34\"").count();
    assert_eq!((heads(&first), heads(&last)), (1, 2));
}
