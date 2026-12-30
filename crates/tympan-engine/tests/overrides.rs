//! One figure per override under `examples/overrides` that passes, and one beside it that the
//! checker refuses, naming what was set.

use std::path::Path;

use tympan_engine::{Options, Outcome, Want, run};

/// The override, the code its refused figure must report, and words its message must hold.
const CASES: [(&str, &str, &str); 23] = [
    ("columns", "G010", "(set here: figure.columns[0] = 30)"),
    ("rows", "G010", "(set here: figure.rows[0] = 20)"),
    ("gap", "G010", "5 units short"),
    ("column_gap", "G004", "(set here: figure.column_gap = 20)"),
    ("padding", "G010", "box.floor.padding"),
    ("width", "G004", "width = 30 on 'till'"),
    ("height", "G004", "height = 20 on 'till'"),
    ("min_width", "G010", "40 units short"),
    ("min_height", "G010", "20 units short"),
    ("align", "S013", "box.till.align"),
    ("offset", "G003", "offset = [-70, 0] on 'kitchen'"),
    (
        "from_port",
        "G009",
        "edge[0].from_port = \"e:+40\" puts the port 27 units",
    ),
    ("to_port", "G009", "edge[0].to_port"),
    ("lane", "S014", "edge[0].lane"),
    ("trunk", "S005", "edge[0].trunk"),
    ("via", "S017", "off by 20 units"),
    ("label_at", "S013", "edge[0].label_at is 3"),
    (
        "label_offset",
        "G008",
        "label_offset = [0, 8] on edge 'till>kitchen'",
    ),
    ("color", "K003", "'puce'"),
    ("style", "K003", "'shouting'"),
    ("text", "K003", "'huge'"),
    ("heading", "S013", "box.floor.heading"),
    ("theme", "K006", "`sepia`"),
];

fn outcome(name: &str) -> Outcome {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/overrides")
        .join(format!("{name}.toml"));
    let source = std::fs::read(&path).expect("a fixture");
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    run(&format!("{name}.toml"), &source, None, &options)
}

fn said(outcome: &Outcome) -> Vec<(String, String)> {
    outcome
        .report
        .findings()
        .diagnostics
        .iter()
        .map(|d| (d.code().to_string(), d.message.clone()))
        .collect()
}

fn passes(name: &str) {
    let found = outcome(name);
    assert!(found.report.ok(), "{name}: {:?}", said(&found));
    assert!(found.artifact.is_some(), "{name} drew nothing");
}

fn refused(name: &str, code: &str, words: &str) {
    let found = outcome(name);
    assert!(!found.report.ok(), "{name} passed");
    assert!(found.artifact.is_none(), "{name} drew something");
    let said = said(&found);
    assert!(
        said.iter().any(|(c, m)| c == code && m.contains(words)),
        "{name} wants {code} with {words:?}: {said:?}"
    );
}

#[test]
fn every_override_has_a_figure_that_passes_and_one_that_is_refused() {
    for (name, code, words) in CASES {
        passes(name);
        refused(&format!("{name}-refused"), code, words);
    }
}

#[test]
fn many_overrides_stand_together() {
    passes("together");
}

#[test]
fn an_exception_excuses_its_finding_and_nothing_else() {
    passes("allow");
    refused("allow-refused", "A001", "excuses nothing");
}

#[test]
fn an_overlap_names_the_gap_the_figure_fixed() {
    let source = "[figure]\nareas = \"a b\"\ngap = 4\n[box.a]\nlabel = \"A\"\n\
                  [box.b]\nlabel = \"B\"\n";
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    let found = run("f.toml", source.as_bytes(), None, &options);
    let said = said(&found);
    assert!(
        said.iter()
            .any(|(c, m)| c == "G003" && m.contains("figure.gap = 4")),
        "{said:?}"
    );
}
