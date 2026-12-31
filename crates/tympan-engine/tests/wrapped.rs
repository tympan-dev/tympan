//! A label too long for its place, or for the page, is offered broken into even lines (#329).

use tympan_engine::fixes::apply;
use tympan_engine::{Options, Report, Want, run};
use tympan_model::scale::Scale;

fn checked(source: &str) -> Report {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    run("figure.toml", source.as_bytes(), None, &options).report
}

/// A desk and a workshop, side by side, with auto-wrapping disabled so the `#329` line-breaking
/// fix offer is exercised.
fn desk(figure: &str, desk: &str, shop: &str) -> String {
    format!(
        "[figure]\nalt = \"The front desk passes a book on.\"\nwrap = false\n{figure}areas = \"desk shop\"\n\n\
         [box.desk]\nlabel = \"{desk}\"\n{shop}\n[[edge]]\nfrom = \"desk\"\nto = \"shop\"\n"
    )
}

const FRONT: &str = "Front desk of the lending library";

fn workshop(label: &str) -> String {
    format!("[box.shop]\nlabel = \"{label}\"\n")
}

/// The paths each fix of `code` that breaks a line edits, in the fix's order, and the figure with
/// that fix made.
fn breaking(source: &str, code: &str) -> Option<(Vec<String>, String)> {
    let report = checked(source);
    let found = report.findings().diagnostics.iter();
    let mut fixes = found
        .filter(|d| d.code().to_string() == code)
        .flat_map(|d| &d.fixes);
    let fix = fixes.find(|fix| fix.edits().iter().all(|e| e.text.contains("\\n")))?;
    let paths = fix.edits().iter().map(|e| e.path.clone()).collect();
    for edit in fix.edits() {
        // Nothing but a space has become a break.
        let old = edit.old.as_deref().unwrap();
        assert_eq!(edit.text.replace("\\n", " "), old.replace("\\n", " "));
        assert_eq!(&source[edit.span.start()..edit.span.end()], old);
    }
    Some((paths, apply(source, fix.edits()).unwrap()))
}

fn has(source: &str, code: &str) -> bool {
    let report = checked(source);
    let mut found = report.findings().diagnostics.iter();
    found.any(|d| d.code().to_string() == code)
}

fn cures(source: &str, code: &str, paths: &[&str]) -> String {
    assert!(has(source, code), "{:?}", checked(source));
    let (edited, fixed) = breaking(source, code).expect("a fix that breaks lines");
    assert_eq!(edited, paths, "{fixed}");
    assert!(!has(&fixed, code), "{fixed}");
    assert!(checked(&fixed).ok(), "{fixed}");
    fixed
}

#[test]
fn a_label_wider_than_its_box_is_broken_after_the_wider_box_is_offered() {
    let source = desk("", FRONT, &format!("width = 120\n{}", workshop("Workshop")));
    let fixed = cures(&source, "G004", &["box.desk.label"]);
    assert!(
        fixed.contains("\"Front desk\\nof the\\nlending\\nlibrary\""),
        "{fixed}"
    );
    let report = checked(&source);
    let found = report.findings().diagnostics.iter();
    let fixes: Vec<&str> = found
        .flat_map(|d| &d.fixes)
        .flat_map(|f| f.edits())
        .map(|e| e.path.as_str())
        .collect();
    // Widening keeps the words' lines and comes first; taking the width out gives way.
    assert_eq!(fixes, ["box.desk.width", "box.desk.label"]);
}

#[test]
fn a_width_asked_of_a_page_breaks_no_more_labels_than_it_needs() {
    let shop = workshop("Workshop for book bindings and repairs");
    let source = desk("target = { width_px = 310 }\n", FRONT, &shop);
    let fixed = cures(&source, "W014", &["box.shop.label"]);
    assert!(
        fixed.contains("\"Workshop for book\\nbindings and repairs\""),
        "{fixed}"
    );
    assert!(fixed.contains(FRONT), "{fixed}");

    // Narrower still, and both are needed, the widest first.
    let source = desk("target = { width_px = 200 }\n", FRONT, &shop);
    cures(&source, "W014", &["box.shop.label", "box.desk.label"]);
}

#[test]
fn type_under_what_a_page_asks_is_an_error_that_breaks_cure() {
    let shop = workshop("Workshop for book bindings and repairs");
    let source = desk("target = { width_px = 310, min_px = 8 }\n", FRONT, &shop);
    cures(&source, "G011", &["box.shop.label"]);
    let source = desk("target = { width_mm = 84, min_pt = 6 }\n", FRONT, &shop);
    cures(&source, "G011", &["box.shop.label"]);
}

#[test]
fn a_canvas_too_wide_for_the_default_page_is_offered_breaks() {
    let long = "The store room under the east stairs where the returned volumes wait to be \
                sorted by hand before they go back up to the reading room shelves on the upper \
                floor of the main north wing";
    let source = desk("", FRONT, &workshop(long));
    cures(&source, "W014", &["box.shop.label"]);
}

#[test]
fn notes_and_the_words_of_lines_are_broken_too() {
    let source = "[figure]\nalt = \"a\"\nwrap = false\ntarget = { width_px = 260 }\nareas = \"\"\"\ndesk\nshop\n\
                  \"\"\"\n\n[box.desk]\nlabel = \"Desk\"\nnote = \"Takes returns, renewals, \
                  requests and every question about the reading room\"\n[box.shop]\nlabel = \
                  \"Workshop\"\n\n[[edge]]\nfrom = \"desk\"\nto = \"shop\"\nlabel = \"damaged \
                  volumes with loose pages or a broken spine\"\n";
    cures(source, "W014", &["box.desk.note", "edge[0].label"]);
}

#[test]
fn the_words_of_a_sequence_are_broken_in_their_line() {
    let source = "[figure]\nalt = \"a\"\nwrap = false\ntarget = { width_px = 260 }\n\n[sequence]\nlifelines = \
                  [\"reader\", \"desk\"]\nsteps = '''\nreader -> desk: ask whether the atlas of \
                  the northern coast can be taken home\ndesk --> reader: it stays here\n'''\n";
    let fixed = cures(source, "W014", &["sequence.steps"]);
    assert!(fixed.contains("atlas of the\\nnorthern coast"), "{fixed}");
}

#[test]
fn a_label_of_one_long_word_is_never_cut() {
    let source = desk(
        "",
        "Antidisestablishmentarianism",
        &format!("width = 80\n{}", workshop("Workshop")),
    );
    assert!(has(&source, "G004"), "{source}");
    assert!(breaking(&source, "G004").is_none());
}

#[test]
fn a_width_asked_on_the_command_line_is_offered_breaks_as_the_figures_own_is() {
    let source = desk("", FRONT, &workshop("Workshop for bindings and repairs"));
    let options = Options {
        theme: "",
        want: Want::Png {
            width: Some(260),
            scale: Scale::ONE,
            upscale: false,
        },
        geometry: false,
    };
    let report = run("figure.toml", source.as_bytes(), None, &options).report;
    let found = report.findings().diagnostics.iter();
    let fix = found
        .filter(|d| d.code().to_string() == "W014")
        .flat_map(|d| &d.fixes)
        .find(|fix| fix.edits().iter().all(|e| e.path.ends_with(".label")));
    let fixed = apply(&source, fix.expect("a fix that breaks lines").edits()).unwrap();
    assert!(
        fixed.contains("\"Workshop for\\nbindings and repairs\""),
        "{fixed}"
    );
}
