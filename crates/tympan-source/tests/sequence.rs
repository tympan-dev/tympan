//! `[sequence]`: the lines of `steps`, the bars they give and what is refused ([sequence RFC]).
//!
//! [sequence RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-sequence.md

use tympan_model::diag::Diagnostic;
use tympan_model::sequence::{Sequence, StepKind};
use tympan_model::span::Span;
use tympan_source::{parse, repairs};

/// A figure of three participants with these steps.
fn figure(steps: &str) -> String {
    format!(
        "[figure]\ntitle = \"t\"\nalt = \"a\"\n\n[sequence]\nlifelines = [\"a\", \"b\", \"c\"]\n\
         steps = '''\n{steps}\n'''\n"
    )
}

fn sequence(source: &str) -> Sequence {
    let figure = parse("figure.toml", source.as_bytes()).expect("a figure");
    figure.sequence().expect("a sequence").clone()
}

fn errors(source: &str) -> Vec<Diagnostic> {
    match parse("figure.toml", source.as_bytes()) {
        Ok(_) => panic!("accepted: {source}"),
        Err(errors) => errors,
    }
}

/// `CODE line:column` of each finding.
fn places(errors: &[Diagnostic]) -> Vec<String> {
    errors
        .iter()
        .map(|d| {
            let at = d
                .subjects
                .first()
                .and_then(|s| s.location)
                .expect("a place");
            format!("{} {}:{}", d.code(), at.line(), at.column())
        })
        .collect()
}

fn applied(source: &str, edits: &[(Span, String)]) -> String {
    let mut ordered: Vec<_> = edits.iter().collect();
    ordered.sort_by_key(|(span, _)| *span);
    let mut out = String::new();
    let mut at = 0;
    for (span, text) in ordered {
        out.push_str(&source[at..span.start()]);
        out.push_str(text);
        at = span.end();
    }
    out + &source[at..]
}

/// The source with every repair of its report made at once.
fn repaired(source: &str) -> String {
    let edits: Vec<_> = repairs("figure.toml", source.as_bytes())
        .into_iter()
        .flat_map(|r| r.edits)
        .collect();
    applied(source, &edits)
}

/// Each bar as `who: id of its first step .. id of its last, level`.
fn bars(sequence: &Sequence) -> Vec<String> {
    sequence
        .bars
        .iter()
        .map(|b| {
            let who = sequence.participants[b.who].name.value.as_str();
            let id = |n: usize| sequence.steps[n].id.as_str();
            format!("{who}: {} .. {} {}", id(b.from), id(b.to), b.level)
        })
        .collect()
}

#[test]
fn a_reply_closes_a_bar_and_a_call_with_no_reply_gives_none() {
    let short = sequence(include_str!("fixtures/sequence/short.toml"));
    assert_eq!(
        bars(&short),
        [
            "app: guest>app.pay-by-card .. app>guest.booked-for-friday 0",
            "room: app>room.hold-table-12 .. room>app.held-for-ten-minutes 0",
        ]
    );
    assert_eq!(short.participants.len(), 4);
    assert_eq!(
        short.participants[2].note.as_ref().expect("a note").value,
        "the table plan"
    );
}

#[test]
fn a_mark_holds_over_the_pairing_and_each_branch_has_its_own_bar() {
    let lending = sequence(include_str!("fixtures/sequence/lending.toml"));
    let bars = bars(&lending);
    assert_eq!(
        bars[0],
        "desk: member>desk.may-i-borrow-a-cello .. desk>member.enjoy-your-playing 0"
    );
    let cover: Vec<&String> = bars.iter().filter(|b| b.starts_with("cover")).collect();
    assert_eq!(
        cover,
        [
            "cover: desk>cover.insure-it-for-one-term .. cover>desk.certificate 0",
            "cover: else.it-asks-for-a-deposit .. cover>desk.deposit-needed 0",
        ]
    );
}

#[test]
fn a_nested_call_to_the_same_participant_sits_beside_the_outer_bar() {
    let s = sequence(&figure(
        "a -> b: one\na -> b: two\nb --> a: two\nb --> a: one",
    ));
    assert_eq!(
        bars(&s),
        ["b: a>b.one .. b>a.one 0", "b: a>b.two .. b>a.two 1"]
    );
}

#[test]
fn participants_need_no_table_and_words_break_and_hold_colons() {
    let s = sequence(&figure(
        "a->b: at 10:30\\nsharp\nb --> a:\nnote over c, a: n",
    ));
    let labels: Vec<&str> = s
        .participants
        .iter()
        .map(|p| p.label.value.as_str())
        .collect();
    assert_eq!(labels, ["a", "b", "c"]);
    let StepKind::Message(m) = &s.steps[0].kind else {
        panic!("a message");
    };
    assert_eq!(m.words, "at 10:30\nsharp");
    assert!(matches!(
        s.steps[2].kind,
        StepKind::Note {
            first: 0,
            last: 2,
            ..
        }
    ));
}

#[test]
fn a_step_keeps_its_id_when_one_is_put_above_it() {
    let before = sequence(&figure("a -> b: hold\na -> b: hold"));
    let after = sequence(&figure("c -> a: first\na -> b: hold\na -> b: hold"));
    let ids = |s: &Sequence| s.steps.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&before), ["a>b.hold", "a>b.hold~2"]);
    assert_eq!(ids(&after)[1..], ids(&before)[..]);
}

#[test]
fn a_finding_is_at_the_line_and_column_of_its_step_through_the_strings_own_quoting() {
    let found = errors(&figure("a -> b: x\n  a -> bee: y"));
    assert_eq!(places(&found), ["S012 9:8"]);
    // Escapes before the name move its column in the file, not in the string.
    let source = figure("").replace("steps = '''\n\n'''", "steps = \"a\\u0020->\\u0020bee: y\"");
    assert_eq!(places(&errors(&source)), ["S012 7:25"]);
    let source = figure("").replace(
        "steps = '''\n\n'''",
        "steps = \"\"\"\n# \\u00e9\\\"\nzz\n\"\"\"",
    );
    assert_eq!(places(&errors(&source)), ["S025 9:1"]);
}

#[test]
fn a_misspelt_participant_is_offered_its_name() {
    let source = figure("a -> rooom: x\nrooom --> a: y").replace("\"c\"", "\"room\"");
    assert_eq!(places(&errors(&source)), ["S012 8:6", "S012 9:1"]);
    assert!(parse("figure.toml", repaired(&source).as_bytes()).is_ok());
}

#[test]
fn each_mermaid_spelling_is_one_finding_and_all_fixes_together_give_a_sequence() {
    let source = include_str!("fixtures/sequence/mermaid.toml");
    let found = errors(source);
    assert_eq!(
        places(&found),
        [
            "S025 8:1",
            "S025 9:1",
            "S025 11:1",
            "S025 12:1",
            "S025 12:1",
            "S025 13:1",
            "S025 14:1",
            "S025 17:1",
            "S025 19:1",
        ],
        "{found:#?}"
    );
    let ids: std::collections::BTreeSet<_> =
        found.iter().map(|d| d.subjects[0].id.clone()).collect();
    assert_eq!(ids.len(), found.len(), "a kind each");
    let fixed = repaired(source);
    let s = sequence(&fixed);
    assert_eq!(s.participants[0].label.value, "Alice");
    assert_eq!(bars(&s).len(), 1, "{fixed}");
    assert!(
        fixed.contains("a->+b: one\\ntwo") && fixed.contains("b-->-a: back"),
        "{fixed}"
    );
}

#[test]
fn an_escape_that_would_split_a_step_is_refused_with_the_other_quotes() {
    let source = figure("").replace(
        "steps = '''\n\n'''",
        "steps = \"\"\"\na -> b: one\\ntwo\n\"\"\"",
    );
    let found = errors(&source);
    assert_eq!(places(&found), ["S025 8:12"]);
    let fixed = repaired(&source);
    assert!(
        fixed.contains("steps = '''\na -> b: one\\ntwo\n'''"),
        "{fixed}"
    );
    assert!(parse("figure.toml", fixed.as_bytes()).is_ok());
}

/// Every way of not balancing: where it is said, and that the repair, where there is one, leaves
/// a sequence.
#[test]
fn what_does_not_balance_is_said_at_its_line() {
    let cases = [
        ("a -> b: x\nend", "9:1", true),
        ("loop l\na -> b: x", "8:1", true),
        ("a -> b: x\nelse y", "9:1", false),
        ("a ->+ b: x\nb --> a: y", "8:1", true),
        ("a -> b: x\nb -->- a: y", "9:1", true),
        ("a ->+ b: x", "8:1", true),
        ("loop l\na ->+ b: x\nend\nb -->- a: y", "9:1", false),
        ("a -> b: x\nb -->- c: y", "9:1", false),
    ];
    for (steps, at, repairable) in cases {
        let source = figure(steps);
        let found = errors(&source);
        assert_eq!(
            places(&found)[0],
            format!("S026 {at}"),
            "{steps}: {found:?}"
        );
        if repairable {
            let fixed = repaired(&source);
            assert!(parse("figure.toml", fixed.as_bytes()).is_ok(), "{fixed}");
        }
    }
}

#[test]
fn the_limits_and_the_keys_a_sequence_does_not_take() {
    let many = "a -> b: x\n".repeat(401);
    assert_eq!(places(&errors(&figure(many.trim_end()))), ["S016 408:1"]);
    let deep = format!("{}{}", "loop x\n".repeat(5), "end\n".repeat(5));
    assert_eq!(places(&errors(&figure(deep.trim_end()))), ["S016 12:1"]);
    let source = figure("a -> b: x") + "\n[[edge]]\nfrom = \"a\"\nto = \"b\"\n";
    assert_eq!(places(&errors(&source)), ["S003 11:3"]);
    let source = figure("a -> b: x") + "\n[box.d]\nlabel = \"D\"\n";
    assert_eq!(places(&errors(&source)), ["S010 11:6"]);
    let source = figure("a -> b: x") + "\n[box.a]\nwidth = 4\n";
    assert_eq!(places(&errors(&source)), ["S003 12:1"]);
}

/// Sources made to cost: each is read in the time of any other.
#[test]
fn a_source_made_to_cost_is_read_and_refused() {
    let declared = "participant a as A\n".repeat(20_000);
    let found = errors(&figure(declared.trim_end()));
    assert_eq!(places(&found), ["S025 8:1"]);
    // One branch answers a hundred calls and a hundred and ninety answer none.
    let calls = "a -> b: x\n".repeat(100);
    let replies = "b --> a: y\n".repeat(100);
    let others = "else e\n".repeat(190);
    let source = figure(&format!("{calls}alt y\n{replies}{others}end"));
    assert_eq!(places(&errors(&source)), ["S016 399:1"]);
}

#[test]
fn a_bar_opened_in_a_branch_closes_in_it_whichever_branch_it_is() {
    let open = "a ->+ b: hold".to_owned();
    let branch = |marked: usize| {
        let body: Vec<String> = (0..3)
            .map(|n| {
                if n == marked {
                    open.clone()
                } else {
                    "a -> b: wait".to_owned()
                }
            })
            .collect();
        format!(
            "alt x\n{}\nelse y\n{}\nelse z\n{}\nend",
            body[0], body[1], body[2]
        )
    };
    // The first, a middle and the last branch, and the same inside a loop.
    for (marked, line) in [(0, 9), (1, 11), (2, 13)] {
        for (steps, line) in [
            (branch(marked), line),
            (format!("loop l\n{}\nend", branch(marked)), line + 1),
        ] {
            let source = figure(&steps);
            assert_eq!(
                places(&errors(&source)),
                [format!("S026 {line}:1")],
                "{steps}"
            );
            let fixed = repaired(&source);
            assert!(parse("figure.toml", fixed.as_bytes()).is_ok(), "{fixed}");
        }
    }
    // A reply of its own branch takes the mark, and not one of the next.
    let source = figure("alt x\na ->+ b: hold\nb --> a: held\nelse y\nb --> a: no\nend");
    let fixed = repaired(&source);
    assert!(fixed.contains("b -->- a: held"), "{fixed}");
    assert!(parse("figure.toml", fixed.as_bytes()).is_ok(), "{fixed}");
}

#[test]
fn a_bar_opened_before_an_alt_may_close_in_one_branch_only() {
    for steps in [
        "a ->+ b: go\nalt x\nb -->- a: done\nelse y\na -> b: wait\nend",
        "a ->+ b: go\nalt x\na -> b: wait\nelse y\nb -->- a: done\nend",
        "loop l\na ->+ b: go\nalt x\nb -->- a: done\nelse y\nend\nend",
    ] {
        let s = sequence(&figure(steps));
        assert!(!s.bars.is_empty(), "{steps}");
    }
}

/// Well-formed lines in any order: a sequence that is accepted has a bar from every `+` and a bar
/// to every `-`, so none is dropped in silence.
#[test]
fn no_mark_is_dropped_in_silence() {
    const LINES: [&str; 11] = [
        "a ->+ b: x",
        "b -->- a: y",
        "b ->+ c: x",
        "c -->- b: y",
        "a -> b: x",
        "b --> a: y",
        "alt p",
        "else q",
        "loop r",
        "opt s",
        "end",
    ];
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % below as u64).unwrap_or(0)
    };
    let mut accepted = 0;
    for _ in 0..60_000 {
        let lines: Vec<&str> = (0..1 + next(10))
            .map(|_| LINES[next(LINES.len())])
            .collect();
        let steps = lines.join("\n");
        let Ok(parsed) = parse("figure.toml", figure(&steps).as_bytes()) else {
            continue;
        };
        accepted += 1;
        let s = parsed.sequence().expect("a sequence");
        for (at, line) in lines.iter().enumerate() {
            if line.contains("->+") {
                assert!(s.bars.iter().any(|b| b.from == at), "+ of {at}: {steps}");
            }
            if line.contains(">-") {
                assert!(s.bars.iter().any(|b| b.to == at), "- of {at}: {steps}");
            }
        }
    }
    assert!(accepted > 1_500, "{accepted} accepted");
}
