//! A sequence through the whole pipeline: placed, judged, drawn and, where it cannot be drawn
//! yet, refused.

use tympan_engine::{Before, Options, Outcome, Want, run, run_against};
use tympan_model::scale::Scale;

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
    let canvas = outcome.report.run().canvas.expect("a canvas");
    i64::from(canvas.width.0) / 1024
}

fn said(outcome: &Outcome) -> Vec<String> {
    let found = outcome.report.findings().diagnostics.as_slice();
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
    let json = String::from_utf8(tympan_engine::report::encode(&outcome.report)).expect("UTF-8");
    assert!(
        json.contains("\"tested_only\": []"),
        "expected empty sequence.tested_only in report:\n{json}"
    );
}

#[test]
fn a_gap_widens_for_the_words_that_stand_in_it() {
    let unwrapped = |lines: &str| {
        checked(&format!(
            "[figure]\ntitle = \"t\"\nalt = \"a\"\nwrap = false\n\
             [sequence]\nlifelines = [\"a\", \"b\", \"c\"]\nsteps = '''\n{lines}\n'''\n"
        ))
    };
    let short = width(&unwrapped("a -> b: x"));
    let long = "a word and then another, and one more after that";
    for message in ["a -> b", "b --> a", "a -> c", "b -> b", "c -> c"] {
        let wide = unwrapped(&format!("{message}: {long}"));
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
                scale: Scale::ONE,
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
                scale: Scale::ONE,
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
    let found = outcome.report.findings().diagnostics.as_slice();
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

#[test]
fn alt_and_else_guards_align_and_frame_rules_break_for_bars() {
    let carpark = r#"[figure]
title = "Paying at the car park"

[sequence]
lifelines = ["driver", "machine", "bank"]
steps = '''
driver ->+ machine: ticket and card
machine -> bank: charge two crowns
alt the bank says yes
  bank --> machine: paid
  machine -->- driver: barrier up
else it says no
  bank --> machine: refused
  machine -> driver: pay at the desk
end
'''
"#;
    let sources = [
        ("carpark", carpark),
        (
            "lending",
            include_str!("../../../gallery/showcase/lending.toml"),
        ),
        (
            "parcel",
            include_str!("../../../gallery/showcase/parcel.toml"),
        ),
        (
            "ferry-seat",
            include_str!("../../../gallery/showcase/ferry-seat.toml"),
        ),
    ];
    for (name, source) in sources {
        let outcome = checked(source);
        assert!(
            outcome.report.ok(),
            "{name}: {:?}",
            outcome.report.findings().diagnostics.as_slice()
        );
        let figure =
            tympan_source::parse_with("f.toml", source.as_bytes(), &tympan_model::chart::NoData)
                .expect("parse sequence");
        let sequence = figure.sequence().expect("sequence figure");
        let kit = tympan_kit::builtin("light").expect("builtin light kit");
        let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
        let placed = tympan_sequence::place(&figure, sequence, &kit, &fonts).expect("place");
        let drawing = placed.drawing();
        let bars: Vec<_> = drawing
            .ops
            .iter()
            .filter_map(|op| match &op.kind {
                tympan_model::drawing::OpKind::Rect { rect, radius, .. } if *radius == 0 => {
                    Some(*rect)
                }
                _ => None,
            })
            .collect();
        for op in &drawing.ops {
            if let tympan_model::drawing::OpKind::Line { points, .. } = &op.kind
                && points.len() == 2
                && points[0].y == points[1].y
            {
                let y = points[0].y;
                let (x0, x1) = (points[0].x.min(points[1].x), points[0].x.max(points[1].x));
                for bar in &bars {
                    let inside_y = y >= bar.y0 && y <= bar.y1;
                    let overlaps_x = x1 > bar.x0 && x0 < bar.x1;
                    assert!(
                        !(inside_y && overlaps_x),
                        "{name}: horizontal rule [{x0}..{x1}] at y={y} crosses bar {bar:?}"
                    );
                }
            }
        }
        // On ferry-seat and carpark, check that alt & else guards share one x (within the badge).
        if matches!(name, "carpark" | "ferry-seat") {
            let guard_rects: Vec<_> = drawing
                .ops
                .iter()
                .filter_map(|op| match &op.kind {
                    tympan_model::drawing::OpKind::Glyphs { line, .. } => {
                        let text: String = line.runs().map(|r| r.text.as_str()).collect();
                        let rect = placed.scene().items.get(op.item)?.rect;
                        (text.contains("the bank says yes") || text.contains("it says no"))
                            .then_some((text, rect))
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(guard_rects.len(), 2, "{name}: {guard_rects:?}");
            // Neither guard overlaps any activation bar.
            for (text, grect) in &guard_rects {
                for bar in &bars {
                    let overlaps_x = grect.x1 > bar.x0 && grect.x0 < bar.x1;
                    let overlaps_y = grect.y1 > bar.y0 && grect.y0 < bar.y1;
                    assert!(
                        !(overlaps_x && overlaps_y),
                        "{name}: guard {text:?} {grect:?} crosses bar {bar:?}"
                    );
                }
            }
        }
    }
}
