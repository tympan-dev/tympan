//! A sequence through the whole pipeline: placed, judged, drawn and, where it cannot be drawn
//! yet, refused.

use tympan_engine::{Before, Options, Outcome, Want, run, run_against};

fn checked(source: &str) -> Outcome {
    let options = Options {
        theme: "",
        want: Want::Svg,
        geometry: false,
    };
    run("f.toml", source.as_bytes(), None, &options)
}

const HEAD: &str = "[figure]\ntitle = \"t\"\nalt = \"a\"\n[sequence]\nlifelines = [\"a\", \"b\"]\n";

/// What `steps` draws, or says, with `lifelines = ["a", "b", "c"]` under a title.
fn steps(steps: &str) -> Outcome {
    checked(&format!(
        "[figure]\ntitle = \"t\"\nalt = \"a\"\n[sequence]\nlifelines = [\"a\", \"b\", \"c\"]\n\
         steps = '''\n{steps}\n'''\n"
    ))
}

fn width(outcome: &Outcome) -> i64 {
    let canvas = outcome.report.canvas().expect("a canvas");
    i64::from(canvas.width.0) / 1024
}

fn said(outcome: &Outcome) -> Vec<String> {
    let found = outcome.report.diagnostics();
    found
        .iter()
        .map(|d| format!("{} {}", d.code(), d.message))
        .collect()
}

#[test]
fn messages_replies_and_loops_are_placed_checked_and_drawn() {
    let outcome = steps("a -> b: one\nb --> c: two\nc -> c: three\nc -> a:");
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    assert!(outcome.artifact.is_some());
    assert!(said(&outcome).is_empty());
}

#[test]
fn a_gap_widens_for_the_words_that_stand_in_it() {
    let short = width(&steps("a -> b: x"));
    let long = "a word and then another, and one more after that";
    for message in ["a -> b", "b --> a", "a -> c", "b -> b", "c -> c"] {
        let wide = steps(&format!("{message}: {long}"));
        assert!(wide.report.ok(), "{message}: {:?}", said(&wide));
        assert!(width(&wide) > short + 100, "{message}: {}", width(&wide));
    }
}

/// Lines of every kind that is drawn, with words of many widths, are never refused: the
/// distances follow from the words.
#[test]
fn any_messages_are_placed_with_nothing_to_report() {
    const WORDS: [&str; 7] = [
        "",
        "go",
        "a few words",
        "gypsy jog, quietly",
        "two\\nlines",
        "a sentence long enough to widen any gap it is set in, and then some",
        "ÀÉÎ",
    ];
    let names = ["a", "b", "c"];
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % below as u64).unwrap_or(0)
    };
    for _ in 0..150 {
        // Calls only: a reply to a call gives a bar, which is not drawn yet.
        let lines: Vec<String> = (0..1 + next(9))
            .map(|_| {
                let (from, to) = (names[next(3)], names[next(3)]);
                let words = WORDS[next(WORDS.len())];
                format!("{from} -> {to}: {words}")
            })
            .collect();
        let source = lines.join("\n");
        let outcome = steps(&source);
        assert!(outcome.report.ok(), "{source}: {:?}", said(&outcome));
    }
}

#[test]
fn a_picture_of_any_width_is_checked_on_its_pixels() {
    let source = format!("{HEAD}steps = '''\na -> b: a few words\nb -> b: more\n'''\n");
    for (theme, asked) in [
        ("light", 400),
        ("light", 830),
        ("dark", 1000),
        ("dark", 2400),
    ] {
        let options = Options {
            theme,
            want: Want::Png {
                width: Some(asked),
                scale: 1,
                upscale: true,
            },
            geometry: false,
        };
        let outcome = run("f.toml", source.as_bytes(), None, &options);
        assert!(outcome.report.ok(), "{theme} {asked}: {:?}", said(&outcome));
    }
}

/// Two pictures that once did not snap: the line over a branch left its frame, and the lines at
/// the foot left their area.
#[test]
fn lines_at_the_sides_and_the_foot_stay_in_on_whole_pixels() {
    let lending = include_str!("../../../gallery/showcase/lending.toml");
    let foot = "[figure]\nalt = \"a\"\n[sequence]\nlifelines = [\"a\", \"b\", \"c\"]\nsteps = '''\n\
                gap: which are free?\nc -> b: which are free?\n\
                b --> c: hold a deposit until Monday\n\
                c -> b: check number seven against the ledger\n\
                gap: check number seven against the ledger\nb -> c: ask\nb --> c: the answer\n\
                a ->+ a: the answer\na -->- a: the answer\n'''\n";
    for (source, asked) in [(lending, 830), (foot, 446)] {
        let options = Options {
            theme: "light",
            want: Want::Png {
                width: Some(asked),
                scale: 1,
                upscale: true,
            },
            geometry: false,
        };
        let outcome = run("f.toml", source.as_bytes(), None, &options);
        assert!(outcome.report.ok(), "{asked}: {:?}", said(&outcome));
    }
}

#[test]
fn a_sequence_has_no_drawing_plan_yet() {
    let source = format!("{HEAD}steps = '''\na -> b: x\n'''\n");
    let options = Options {
        theme: "light",
        want: Want::Plan,
        geometry: false,
    };
    let outcome = run("f.toml", source.as_bytes(), None, &options);
    let said = said(&outcome);
    assert!(said.len() == 1 && said[0].starts_with("X004 "), "{said:?}");
}

#[test]
fn bars_groups_notes_and_gaps_are_drawn() {
    for source in [
        "a -> b: x\nb --> a: y",
        "a ->+ b: x\nb -->- a: y",
        "a -> b: x\nloop l\na -> b: y\nend",
        "alt one\na -> b: y\nelse two\nb -> a: z\nend",
        "note over a: n",
        "note over a, b: n",
        "gap: later",
    ] {
        let outcome = steps(source);
        assert!(outcome.report.ok(), "{source:?}: {:?}", said(&outcome));
        assert!(outcome.artifact.is_some(), "{source:?}");
    }
}

/// The later version of a sequence compared with the earlier one.
fn changed(before: &str, after: &str) -> serde_json::Value {
    let source = |steps: &str| format!("{HEAD}steps = '''\n{steps}\n'''\n");
    let (before, after) = (source(before), source(after));
    let options = Options {
        theme: "light",
        want: Want::ReportOnly,
        geometry: false,
    };
    let earlier = Before {
        name: "old.toml",
        source: Ok(before.as_bytes()),
    };
    let outcome = run_against("f.toml", after.as_bytes(), earlier, None, &options);
    assert!(outcome.report.ok(), "{:?}", said(&outcome));
    serde_json::to_value(&outcome.report).expect("a report")["changes"].clone()
}

#[test]
fn a_sequence_is_compared_step_by_step() {
    let changes = changed(
        "a -> b: one\na -> b: two\nb --> a: three",
        "a -> b: one\nb -> a: new\nb --> a: three",
    );
    assert_eq!(changes["added"], serde_json::json!(["b>a.new"]));
    assert_eq!(changes["removed"], serde_json::json!(["a>b.two"]));
}

#[test]
fn an_arrow_that_only_becomes_a_reply_is_a_difference() {
    let changes = changed("a -> b: x\nb -> a: y", "a -> b: x\nb --> a: y");
    assert_eq!(changes["same"], false);
    let paths: Vec<_> = changes["source"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|c| c["path"].as_str().expect("a path").to_owned())
        .collect();
    assert_eq!(paths, ["sequence.steps[1]", "sequence.steps[1]"]);
    assert_eq!(changed("a -> b: x", "a -> b: x")["same"], true);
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
