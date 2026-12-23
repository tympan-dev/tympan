//! `run`, from bytes to a report and an artifact.

use tympan_engine::report::encode;
use tympan_engine::{KitFiles, Options, Outcome, Want, run};

const EXAMPLE: &str = include_str!("../../../examples/boxes.toml");

fn options(want: Want) -> Options<'static> {
    Options {
        theme: "",
        want,
        geometry: false,
    }
}

fn drawn(source: &str) -> Outcome {
    run("f.toml", source.as_bytes(), None, &options(Want::Svg))
}

fn codes(outcome: &Outcome) -> Vec<String> {
    let found = outcome.report.diagnostics();
    found.iter().map(|d| d.code().to_string()).collect()
}

#[test]
fn a_figure_that_passes_is_drawn_only_when_asked() {
    let first = drawn(EXAMPLE);
    assert!(first.report.ok() && first.artifact.is_some());
    // The caller records the file it writes.
    assert!(first.report.artifacts().is_empty());
    let second = drawn(EXAMPLE);
    assert_eq!(first.artifact, second.artifact);
    assert_eq!(encode(&first.report), encode(&second.report));
    let checked = run(
        "f.toml",
        EXAMPLE.as_bytes(),
        None,
        &options(Want::ReportOnly),
    );
    assert!(checked.report.ok() && checked.artifact.is_none());
}

#[test]
fn nothing_that_is_not_ok_is_drawn() {
    for (source, code) in [
        ("[figure", "S002"),
        (
            "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"Far too long\"\nwidth = 30\n",
            "G004",
        ),
        // Two requirements this version cannot check or apply are not passed over.
        (
            "[figure]\nareas = \"a\"\n[figure.target]\nwidth_mm = 80\nmin_pt = 7\n[box.a]\n\
             label = \"A\"\n",
            "I001",
        ),
        (
            "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"A\"\noffset = [1, 0]\n",
            "I001",
        ),
        (
            "[figure]\nkit = \"elsewhere\"\nareas = \"a\"\n[box.a]\nlabel = \"A\"\n",
            "K001",
        ),
        (
            "[figure]\ntheme = \"sepia\"\nareas = \"a\"\n[box.a]\nlabel = \"A\"\n",
            "K006",
        ),
        (
            "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"A\"\n[[allow]]\ncode = \"G003\"\n\
             items = [\"a\", \"gone\"]\nreason = \"Meant.\"\n",
            "A001",
        ),
    ] {
        let outcome = drawn(source);
        assert!(!outcome.report.ok(), "{source}");
        assert_eq!(outcome.artifact, None, "{source}");
        assert!(
            codes(&outcome).iter().any(|c| c == code),
            "{source}: {:?}",
            codes(&outcome)
        );
    }
}

#[test]
fn a_kit_given_is_the_kit_used() {
    struct Empty;
    impl KitFiles for Empty {
        fn read(&self, _: &str) -> Option<Vec<u8>> {
            None
        }
    }
    let outcome = run(
        "f.toml",
        EXAMPLE.as_bytes(),
        Some(&Empty),
        &options(Want::Svg),
    );
    assert_eq!(codes(&outcome), ["K001"]);
}
