//! `to` or `from` in `[[edge]]` takes a list of box ids (#405).

use tympan_engine::fixes::apply;
use tympan_engine::{
    Before, ChangeOp, Changes, Code, Comparison, Options, Report, Want, run, run_against,
};

const WELL: &str = include_str!("fixtures/edge-list.toml");

fn check(source: &str) -> Report {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    run("well.toml", source.as_bytes(), None, &options).report
}

fn changes(old: &str, new: &str) -> Changes {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    let before = Before {
        name: "old.toml",
        source: Ok(old.as_bytes()),
    };
    let report = run_against("new.toml", new.as_bytes(), before, None, &options).report;
    let Comparison::Made(changes) = &report.edits.changes else {
        panic!("{:?}", report.findings().diagnostics.as_slice());
    };
    (**changes).clone()
}

#[test]
fn well_to_list_is_ok_and_draws_one_stem_parting_in_three() {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: true,
    };
    let report = run("well.toml", WELL.as_bytes(), None, &options).report;
    assert!(report.ok(), "{report:?}");

    let json = serde_json::to_value(&report).unwrap();
    let routes = json["geometry"]["routes"].as_array().unwrap();
    assert_eq!(routes.len(), 3);
    let ids: Vec<&str> = routes.iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["well>barn", "well>house", "well>mill"]);

    let stems: Vec<&str> = routes
        .iter()
        .map(|r| r["stem"].as_str().unwrap_or("-"))
        .collect();
    assert_eq!(stems, ["well>barn", "well>barn", "well>barn"]);

    let start = &routes[0]["points"][0];
    assert_eq!(&routes[1]["points"][0], start);
    assert_eq!(&routes[2]["points"][0], start);
}

#[test]
fn from_list_draws_cleanly() {
    let source = WELL.replace(
        "from = \"well\"\nto = [\"barn\", \"house\", \"mill\"]",
        "from = [\"barn\", \"house\", \"mill\"]\nto = \"well\"",
    );
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: true,
    };
    let report = run("well.toml", source.as_bytes(), None, &options).report;
    assert!(report.ok(), "{report:?}");

    let json = serde_json::to_value(&report).unwrap();
    let ids: Vec<&str> = json["geometry"]["routes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["barn>well", "house>well", "mill>well"]);
}

#[test]
fn label_on_list_edge_offers_tried_fix_that_expands_and_copies_other_keys() {
    let source = format!("{WELL}label = \"water\"\nstyle = \"dashed\"\n");
    let report = check(&source);
    assert!(!report.ok());
    let [diag] = report.findings().diagnostics.as_slice() else {
        panic!("{:?}", report.findings().diagnostics.as_slice());
    };
    assert_eq!(diag.code(), Code::S013);
    assert_eq!(diag.subjects[0].path.as_deref(), Some("edge[0].label"));
    let [fix] = diag.fixes.as_slice() else {
        panic!("expected tried fix: {diag:?}");
    };
    assert!(fix.ok(), "{fix:?}");
    assert_eq!(fix.errors(), 0);
    assert!(fix.canvas().is_some());

    let rewritten = apply(&source, fix.edits()).expect("edits fit");
    assert_eq!(
        rewritten,
        WELL.replace(
            "[[edge]]\nfrom = \"well\"\nto = [\"barn\", \"house\", \"mill\"]",
            "[[edge]]\nfrom = \"well\"\nto = \"barn\"\nlabel = \"water\"\nstyle = \"dashed\"\n\n\
             [[edge]]\nfrom = \"well\"\nto = \"house\"\nlabel = \"water\"\nstyle = \"dashed\"\n\n\
             [[edge]]\nfrom = \"well\"\nto = \"mill\"\nlabel = \"water\"\nstyle = \"dashed\"",
        )
    );
    let after = check(&rewritten);
    assert!(after.ok(), "{after:?}");
}

#[test]
fn label_on_from_list_and_inline_edge_offer_tried_fixes() {
    let from_list = WELL.replace(
        "from = \"well\"\nto = [\"barn\", \"house\", \"mill\"]",
        "from = [\"barn\", \"house\", \"mill\"]\nto = \"well\"\nlabel = \"drain\"",
    );
    let report = check(&from_list);
    let [diag] = report.findings().diagnostics.as_slice() else {
        panic!("{:?}", report.findings().diagnostics.as_slice());
    };
    assert_eq!(diag.code(), Code::S013);
    let [fix] = diag.fixes.as_slice() else {
        panic!("{diag:?}");
    };
    assert!(fix.ok());
    let rewritten = apply(&from_list, fix.edits()).unwrap();
    assert!(check(&rewritten).ok());

    let inline = format!(
        "edge = [{{ from = \"well\", to = [\"barn\", \"house\", \"mill\"], label = \"water\" }}]\n{}",
        WELL.split("[[edge]]").next().unwrap()
    );
    let report = check(&inline);
    let [diag] = report.findings().diagnostics.as_slice() else {
        panic!("{:?}", report.findings().diagnostics.as_slice());
    };
    let [fix] = diag.fixes.as_slice() else {
        panic!("{diag:?}");
    };
    assert!(fix.ok());
    let rewritten = apply(&inline, fix.edits()).unwrap();
    assert!(check(&rewritten).ok());
}

#[test]
fn fix_edits_name_the_list_entry() {
    // Typo in `to[1]` -> S012 fix edit path is `edge[0].to[1]`.
    let typo_to = WELL.replace("\"house\"", "\"hoose\"");
    let report = check(&typo_to);
    let [diag] = report.findings().diagnostics.as_slice() else {
        panic!("{:?}", report.findings().diagnostics.as_slice());
    };
    assert_eq!(diag.code(), Code::S012);
    assert_eq!(diag.subjects[0].path.as_deref(), Some("edge[0].to[1]"));
    let [fix] = diag.fixes.as_slice() else {
        panic!("{diag:?}");
    };
    assert!(fix.ok());
    assert_eq!(fix.edits()[0].path, "edge[0].to[1]");
    assert_eq!(apply(&typo_to, fix.edits()).unwrap(), WELL);

    // Bad id in `from[1]` -> S005 fix edit path is `edge[0].from[1]`.
    let bad_from = WELL.replace(
        "from = \"well\"\nto = [\"barn\", \"house\", \"mill\"]",
        "from = [\"barn\", \"House\", \"mill\"]\nto = \"well\"",
    );
    let report = check(&bad_from);
    let [diag] = report.findings().diagnostics.as_slice() else {
        panic!("{:?}", report.findings().diagnostics.as_slice());
    };
    assert_eq!(diag.code(), Code::S005);
    assert_eq!(diag.subjects[0].path.as_deref(), Some("edge[0].from[1]"));
    let [fix] = diag.fixes.as_slice() else {
        panic!("{diag:?}");
    };
    assert!(fix.ok());
    assert_eq!(fix.edits()[0].path, "edge[0].from[1]");
}

#[test]
fn before_diff_names_list_entries_cleanly() {
    // Adding an entry to `to`.
    let two = WELL.replace("[\"barn\", \"house\", \"mill\"]", "[\"barn\", \"house\"]");
    let added = changes(&two, WELL);
    assert!(!added.same);
    assert_eq!(added.source.len(), 1, "{:?}", added.source);
    assert_eq!(added.source[0].op, ChangeOp::Add);
    assert_eq!(added.source[0].path, "edge[0].to[2]");
    assert_eq!(added.source[0].new.as_deref(), Some("well -> mill"));

    // Removing the middle entry from `to`.
    let without_middle = WELL.replace("[\"barn\", \"house\", \"mill\"]", "[\"barn\", \"mill\"]");
    let removed = changes(WELL, &without_middle);
    assert_eq!(removed.source.len(), 1, "{:?}", removed.source);
    assert_eq!(removed.source[0].op, ChangeOp::Remove);
    assert_eq!(removed.source[0].path, "edge[0].to[1]");
    assert_eq!(removed.source[0].old.as_deref(), Some("well -> house"));

    // Reordering inside `to`.
    let reordered = WELL.replace(
        "[\"barn\", \"house\", \"mill\"]",
        "[\"mill\", \"barn\", \"house\"]",
    );
    let moved = changes(WELL, &reordered);
    assert_eq!(moved.source.len(), 1, "{:?}", moved.source);
    assert_eq!(moved.source[0].op, ChangeOp::Move);
    assert_eq!(moved.source[0].path, "edge[0].to[0]");
    assert_eq!(moved.source[0].old.as_deref(), Some("edge[0].to[2]"));
    assert_eq!(moved.source[0].new.as_deref(), Some("edge[0].to[0]"));

    // Changing a shared table key reports one change, not three.
    let styled = format!("{WELL}style = \"dashed\"\n");
    let changed_key = changes(WELL, &styled);
    assert_eq!(changed_key.source.len(), 1, "{:?}", changed_key.source);
    assert_eq!(changed_key.source[0].op, ChangeOp::Add);
    assert_eq!(changed_key.source[0].path, "edge[0].style");

    // Rewriting three separate `[[edge]]` tables into one list edge is not a difference.
    let apart = WELL.replace(
        "[[edge]]\nfrom = \"well\"\nto = [\"barn\", \"house\", \"mill\"]",
        "[[edge]]\nfrom = \"well\"\nto = \"barn\"\n\n\
         [[edge]]\nfrom = \"well\"\nto = \"house\"\n\n\
         [[edge]]\nfrom = \"well\"\nto = \"mill\"",
    );
    let merged = changes(&apart, WELL);
    assert!(merged.same, "{merged:?}");
    assert!(merged.source.is_empty());

    // An edge written after a list edge keeps its own table index (`edge[1]`, not `edge[3]`).
    let with_second = format!("{WELL}\n[[edge]]\nfrom = \"barn\"\nto = \"mill\"\n");
    let styled_second = format!("{with_second}style = \"dashed\"\n");
    let second = changes(&with_second, &styled_second);
    assert_eq!(second.source.len(), 1, "{:?}", second.source);
    assert_eq!(second.source[0].path, "edge[1].style");

    // Removing the middle entry from `from`.
    let from_three = WELL.replace(
        "from = \"well\"\nto = [\"barn\", \"house\", \"mill\"]",
        "from = [\"barn\", \"house\", \"mill\"]\nto = \"well\"",
    );
    let from_two = from_three.replace("[\"barn\", \"house\", \"mill\"]", "[\"barn\", \"mill\"]");
    let removed_from = changes(&from_three, &from_two);
    assert_eq!(removed_from.source.len(), 1, "{:?}", removed_from.source);
    assert_eq!(removed_from.source[0].op, ChangeOp::Remove);
    assert_eq!(removed_from.source[0].path, "edge[0].from[1]");
    assert_eq!(removed_from.source[0].old.as_deref(), Some("house -> well"));
}

#[test]
fn reveal_repair_on_list_edge_emits_one_valid_edit() {
    let source =
        WELL.replace(
            "house = { label = \"House\" }",
            "house = { label = \"House\", reveal = 2 }",
        )
        .replace(
            "mill = { label = \"Mill\" }",
            "mill = { label = \"Mill\", reveal = 3 }",
        ) + "reveal = 1\n";
    let report = check(&source);
    assert!(!report.ok());
    let d = report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code() == Code::S030)
        .expect("S030");
    let [fix] = d.fixes.as_slice() else {
        panic!("expected tried fix: {d:?}");
    };
    assert!(fix.ok(), "{fix:?}");
    assert_eq!(fix.edits().len(), 1);
    let after = apply(&source, fix.edits()).unwrap();
    assert!(check(&after).ok(), "{after}");
}
