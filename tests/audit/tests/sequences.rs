//! Sequence diagrams with bars, groups, notes and gaps, read back from their files: written by
//! hand for each way they are known to go wrong, and written at random.

use crate::support::overlap::{Subject, detect, detect_snapped, render};
use crate::support::{Rng, parallel, setting};
use tympan_engine::Want;

/// What the detector finds in a figure at its own size and snapped to two widths.
fn found(name: &str, source: &str) -> Vec<String> {
    let outcome = render(source.as_bytes(), Want::Svg);
    assert!(outcome.report.ok(), "{name}: {:?}", outcome.report);
    let file = outcome.artifact.expect("a picture");
    let subject = Subject::new(source.as_bytes()).expect("placed");
    let mut all = detect(&subject, &file);
    let own = u32::try_from(subject.placed.drawing().width / 1024).expect("a width");
    for width in [own * 4 / 5, own, own * 37 / 27, own * 2] {
        let snapped = detect_snapped(source.as_bytes(), width);
        all.extend(snapped.unwrap_or_else(|| panic!("{name} does not snap to {width}:\n{source}")));
    }
    all
}

fn figure(lifelines: &str, steps: &str) -> String {
    format!(
        "[figure]\nalt = \"a\"\n[sequence]\nlifelines = [{lifelines}]\nsteps = '''\n{steps}'''\n"
    )
}

#[test]
fn what_has_gone_wrong_or_would_is_not_found() {
    let cases = [
        (
            "nested calls, and messages to oneself on a bar",
            figure(
                r#""a", "b", "c""#,
                "a -> b: call\nb -> b: think\nb -> c: ask\nc --> b: told\nb ->+ b: again\n\
                 b -->- b: done\nb --> a: answer\n",
            ),
        ),
        (
            // A frame whose words end where the next lifeline is.
            "a frame's side by a lifeline it does not hold",
            figure(
                r#""a", "b", "c", "d""#,
                "a -> c: check\nloop until in tune\n  c -> c: tune the strings\n  \
                 c -> c: rest overnight\nend\na -> d: insure it\n",
            ),
        ),
        (
            "a note across a running bar",
            figure(
                r#""a", "b", "c""#,
                "a -> b: hold it\nnote over b: a day at most\nnote over a, c: a long \
                 remark that reaches over all three of them\nb --> a: held\n",
            ),
        ),
        (
            "an arrow past two bars",
            figure(
                r#""a", "b", "c""#,
                "a -> b: start\nb -> b: wait\na -> c: meanwhile\nc --> a: fine\nb --> a: ready\n",
            ),
        ),
        (
            "groups in groups",
            figure(
                r#""a", "b", "c""#,
                "a -> b: book\nloop each date\n  opt more than four\n    alt paid\n      \
                 b -> c: hold\n      c --> b: held\n    else not paid\n      \
                 note over c: nothing\n    end\n  end\n  gap a week\nend\nb --> a: yes\n\
                 gap: later\n",
            )
            .replace("gap a week", "gap: a week"),
        ),
        (
            "long words before anything has widened the gaps",
            figure(
                r#""a", "b""#,
                "a -> b: may the whole of the second year borrow the big telescope on Friday?\n",
            ),
        ),
        (
            "long words over two gaps before anything has widened them",
            figure(
                r#""a", "b", "c""#,
                "a -> c: may the whole of the second year borrow the big telescope on Friday \
                 and keep it over the weekend if the sky is clear?\n",
            ),
        ),
        (
            "one lifeline",
            figure(
                r#""a""#,
                "loop every hour for as long as the tower stands and is wound\n  \
                 a -> a: strike\nend\ngap: night\nnote over a: wound on Sundays\nopt\n  \
                 a -> a: chime\nend\n",
            ),
        ),
    ];
    for (name, source) in cases {
        let found = found(name, &source);
        assert!(found.is_empty(), "{name}: {found:#?}");
    }
}

/// The words at the top of a frame push its right side on: at some length just past the next
/// lifeline, which the frame does not hold.
#[test]
fn a_frame_widened_by_its_words_stops_clear_of_lifelines() {
    let mut wrong = Vec::new();
    for length in 1..60 {
        let words = "i".repeat(length);
        let source = figure(
            r#""a", "b""#,
            &format!("loop {words}\n  a -> a: x\nend\na -> b: y\n"),
        );
        let found = found(&words, &source);
        if !found.is_empty() {
            wrong.push((length, found));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

const WORDS: &[&str] = &[
    "ok",
    "which are free?",
    "the answer",
    "check number seven against the ledger",
    "ask",
    "hold a deposit until Monday",
];

/// A sequence that reads: every group is closed and holds something, and a reply is only
/// written where there is something to say.
fn written(seed: u64, index: u64) -> String {
    let mut rng = Rng(seed ^ index.wrapping_mul(0x2545_f491_4f6c_dd1d));
    let names = ["a", "b", "c", "d", "e", "f"];
    let count = 1 + rng.below(names.len());
    let mut steps = String::new();
    let mut open: Vec<bool> = Vec::new();
    for _ in 0..3 + rng.below(22) {
        let one = *rng.pick(&names[..count]);
        let other = *rng.pick(&names[..count]);
        let words = rng.pick(WORDS);
        match rng.below(12) {
            0 if open.len() < 3 => {
                let group = *rng.pick(&["loop", "opt", "alt"]);
                open.push(group == "alt");
                steps.push_str(&format!("{group} {words}\n{one} -> {other}: {words}\n"));
            }
            1 if !open.is_empty() => {
                open.pop();
                steps.push_str("end\n");
            }
            2 if open.last() == Some(&true) => {
                steps.push_str(&format!("else {words}\n{one} -> {other}: {words}\n"));
            }
            3 => steps.push_str(&format!("note over {one}: {words}\n")),
            4 if one < other => steps.push_str(&format!("note over {one}, {other}: {words}\n")),
            5 => steps.push_str(&format!("gap: {words}\n")),
            6 => steps.push_str(&format!(
                "{one} ->+ {one}: {words}\n{one} -->- {one}: {words}\n"
            )),
            7 | 8 => steps.push_str(&format!("{one} --> {other}: {words}\n")),
            _ => steps.push_str(&format!("{one} -> {other}: {words}\n")),
        }
    }
    for _ in open {
        steps.push_str("end\n");
    }
    let lifelines: Vec<String> = names[..count].iter().map(|n| format!("\"{n}\"")).collect();
    figure(&lifelines.join(", "), &steps)
}

#[test]
fn nothing_is_found_in_sequences_written_at_random() {
    let count = usize::try_from(setting("AUDIT_SEQUENCES", 300)).unwrap();
    let seed = setting("AUDIT_SEED", 40);
    let looked = parallel(count, |i| {
        let source = written(seed, i as u64);
        if !render(source.as_bytes(), Want::ReportOnly).report.ok() {
            return None;
        }
        Some(found(&format!("figure {i}"), &source))
    });
    let drawn = looked.iter().flatten().count();
    let wrong: Vec<(usize, &Vec<String>)> = looked
        .iter()
        .enumerate()
        .filter_map(|(i, f)| f.as_ref().filter(|f| !f.is_empty()).map(|f| (i, f)))
        .collect();
    println!(
        "{drawn} of {count} drawn; something found in {}",
        wrong.len()
    );
    if let Some((i, _)) = wrong.first() {
        println!("{}", written(seed, *i as u64));
    }
    assert!(wrong.is_empty(), "{:#?}", &wrong[..wrong.len().min(5)]);
    assert!(drawn * 10 > count * 8, "only {drawn} of {count} are drawn");
}
