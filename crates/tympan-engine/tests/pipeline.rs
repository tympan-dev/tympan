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
    let found = outcome.report.findings().diagnostics.as_slice();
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
        // A stated type size that is not met.
        (
            "[figure]\nareas = \"a\"\n[figure.target]\nwidth_mm = 10\nmin_pt = 7\n[box.a]\n\
             label = \"A\"\n",
            "G011",
        ),
        (
            "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"A\"\noffset = [-40, 0]\n",
            "G001",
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

/// A kit that names a font without its digest is told it, the role that uses the font follows
/// from that, and the tried edit gives a kit that passes.
#[test]
fn a_font_without_its_digest_is_offered_it() {
    const FONT: &[u8] = include_bytes!("../../../kits/tympan/fonts/Inter-Variable.ttf");
    struct House(String);
    impl KitFiles for House {
        fn read(&self, path: &str) -> Option<Vec<u8>> {
            match path {
                "kit.toml" => Some(self.0.clone().into_bytes()),
                "fonts/My.ttf" => Some(FONT.to_vec()),
                _ => None,
            }
        }
    }
    let kit = "kit = 1\nname = \"house\"\nextends = \"tympan\"\n\n[font.mine]\n\
               file = \"fonts/My.ttf\"\n\n[text.box]\nfont = \"mine\"\nsize = 17\nweight = 600\n\
               optical_size = 14\ntracking = 0\nline_height = 22\nfeatures = [\"kern\"]\n";
    let check = |kit: &str| {
        run(
            "f.toml",
            EXAMPLE.as_bytes(),
            Some(&House(kit.to_owned())),
            &options(Want::Svg),
        )
    };
    let outcome = check(kit);
    assert_eq!(codes(&outcome), ["K005", "K003"]);
    let found = outcome.report.findings().diagnostics.as_slice();
    assert!(outcome.artifact.is_none());
    assert_eq!(found[1].cause, Some(0));
    let fix = &found[0].fixes[0];
    assert!(
        fix.title().starts_with("Add font.mine.sha256 = \""),
        "{}",
        fix.title()
    );
    let fixed = tympan_engine::fixes::apply(kit, fix.edits()).expect("applies");
    let outcome = check(&fixed);
    assert!(outcome.report.ok(), "{:?}", codes(&outcome));
}
