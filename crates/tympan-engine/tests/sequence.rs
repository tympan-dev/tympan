//! A sequence through the whole pipeline: read, its fixes tried, and not yet drawn.

use tympan_engine::{Options, Outcome, Want, run};

fn checked(source: &str) -> Outcome {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    run("f.toml", source.as_bytes(), None, &options)
}

const HEAD: &str = "[figure]\ntitle = \"t\"\nalt = \"a\"\n[sequence]\nlifelines = [\"a\", \"b\"]\n";

#[test]
fn a_sequence_that_reads_is_still_not_ok_and_gives_no_picture() {
    let outcome = checked(&format!("{HEAD}steps = '''\na -> b: x\n'''\n"));
    assert!(!outcome.report.ok() && outcome.artifact.is_none());
    let found = outcome.report.diagnostics();
    assert_eq!(found.len(), 1);
    assert!(
        found[0].message.contains("does not draw it yet"),
        "{found:?}"
    );
}

#[test]
fn each_refused_spelling_has_one_tried_fix_that_rewrites_all_its_lines() {
    let source = format!("{HEAD}steps = '''\na->>b: x\nb-->>a: y\na ->> b: z\nloop l\n'''\n");
    let outcome = checked(&source);
    let found = outcome.report.diagnostics();
    let fixed: Vec<(String, usize)> = found
        .iter()
        .flat_map(|d| {
            d.fixes
                .iter()
                .map(move |f| (d.code().to_string(), f.edits().len()))
        })
        .collect();
    let edits = |code: &str, n| (code.to_owned(), n);
    assert_eq!(
        fixed,
        [edits("S025", 2), edits("S025", 1), edits("S026", 1)],
        "{found:?}"
    );
}
