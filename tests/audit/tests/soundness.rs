//! Whenever the report says `ok`, the detector of `tympan_audit::overlap`, which shares nothing
//! with the checker, finds nothing wrong in the file: over the corpus and over generated figures,
//! for the plain SVG and for an SVG snapped to a width.
//!
//! `AUDIT_SEED` and `AUDIT_FIGURES` start a longer run by hand; `AUDIT_KEEP` names a directory
//! that receives each figure with a finding.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::support::overlap::{Subject, detect, detect_snapped, render};
use crate::support::{Rng, corpus, generate, parallel, root, setting};
use tympan_engine::{Options, Want, run};
use tympan_kernel::Role;

/// Bugs not fixed here, each with its issue and the smallest figure that shows it. The test fails
/// when one of them stops showing, so that it is taken off the list.
const KNOWN: &[Known] = &[];

/// A generated figure has at most twelve edges and a few dozen boxes.
const MOST_FINDINGS: usize = 100;

/// The smallest figures of bugs that were fixed: none may be `ok` and drawn wrong again. Each
/// drew with a finding when its issue was opened, the plain file or, where a width is given, the
/// one snapped to it.
const FIXED: &[(u32, Option<u32>, &str)] = &[
    (
        287,
        None,
        r#"[figure]
areas = "a b"

[box.a]
label = "a"

[box.b]
label = "b"

[[edge]]
from = "a"
to = "b"
label = "/\nǺ́"
"#,
    ),
    (
        278,
        None,
        r#"[figure]
areas = """
b0
b1
"""

[box.b0]
label = "Rise Ship"

[box.b1]
label = "Sort a Pack"

[[edge]]
from = "b1"
to = "b1"
lane = "below"
trunk = "u"

[[edge]]
from = "b1"
to = "b0"
lane = "right"
trunk = "u"
"#,
    ),
    (
        278,
        None,
        r#"[figure]
areas = """
b0 b1 b2 b3
"""

[box.b0]
label = "extraordinarily Bake\nQueue"

[box.b1]
label = "W W W gjpqy Rise"

[box.b2]
label = "Internationalisation Queue"

[box.b3]
label = "Pack"

[[edge]]
from = "b3"
to = "b3"
trunk = "t"

[[edge]]
from = "b1"
to = "b3"
lane = "above"
trunk = "t"

[[edge]]
from = "b2"
to = "b1"

[[edge]]
from = "b2"
to = "b0"
lane = "column:1"
trunk = "t"

[[edge]]
from = "b1"
to = "b1"
label = "of Ship W W W"

[[edge]]
from = "b2"
to = "b1"
trunk = "t"
"#,
    ),
    (
        76,
        None,
        r#"[figure]
areas = """
. b0 b1
b2 b0 b3
"""

[box.b0]
label = "x"
note = "x"

[box.b1]
label = "x"

[box.b2]
label = "x"

[box.b3]
label = "x"

[[edge]]
from = "b1"
to = "b2"

[[edge]]
from = "b1"
to = "b0"
label = "Queue"
"#,
    ),
    (
        76,
        None,
        r#"[figure]
areas = """
b1
"""

[box.b1]
label = "Bake Store"

[[edge]]
from = "b1"
to = "b1"
label = "Pack Gauge"
lane = "left"

[[edge]]
from = "b1"
to = "b1"
label = "Žluťoučký"
"#,
    ),
    (
        76,
        None,
        r#"[figure]
areas = """
b0
"""

[box.b0]
label = "x"

[[edge]]
from = "b0"
to = "b0"

[[edge]]
from = "b0"
to = "b0"
lane = "below"
"#,
    ),
    (
        76,
        None,
        r#"[figure]
areas = """
b1 .
. b4
"""

[box.b1]
label = "x"

[box.b4]
label = "(draft)"

[[edge]]
from = "b4"
to = "b1"

[[edge]]
from = "b4"
to = "b4"
label = "  Ledger"

[[edge]]
from = "b1"
to = "b4"

[[edge]]
from = "b1"
to = "b4"
"#,
    ),
    (
        82,
        None,
        r#"[figure]
areas = """
b0
"""

[box.b0]
label = "x"
note = "x"
areas = """
b0-0
"""

[box.b0-0]
label = "x"
offset = [-16, 22]
"#,
    ),
    (
        82,
        None,
        r#"[figure]
areas = """
b0 b1
"""

[box.b0]
label = "x"
areas = """
.
"""

[box.b1]
label = "x"
areas = """
. b1-0
"""

[box.b1-0]
label = "x"

[[edge]]
from = "b0"
to = "b1-0"
label = "of"
label_offset = [-17, -9]
"#,
    ),
    (
        82,
        None,
        r#"[figure]
areas = """
b0 b0
. b1
b2 .
"""
column_gap = 90

[box.b0]
label = "x"
areas = """
b0-0 b0-0 .
. . b0-3
"""
heading = "sw"
columns = ["fit", "fit", 215]
padding = 3

[box.b0-0]
label = "gjpqy Internationalisation"

[box.b0-3]
label = "x"
offset = [16, 30]

[box.b1]
label = "x"
areas = """
b1-0
"""

[box.b1-0]
label = "(draft) (draft) Harbour"

[box.b2]
label = "W W W Kiosk Harbour"

[[edge]]
from = "b0-3"
to = "b0-3"
"#,
    ),
    (
        77,
        Some(51),
        "[figure]\nareas = \"a\"\n\n[box.a]\nlabel = \"gjpqy\\nÅÉÎ Ž\"\n",
    ),
    (
        78,
        Some(207),
        r#"[figure]
title = "x"
areas = """
b0 . b2
. . b4
"""

[box.b0]
label = "Überprüfung Internationalisation Internationalisation — Queue Internationalisation Ledger Store Internationalisation"
note = "a"
symbol = "queue"

[box.b2]
label = "Store gjpqy"
symbol = "service"

[box.b4]
label = "x"

[[edge]]
from = "b2"
to = "b4"
lane = "above"
"#,
    ),
    (
        104,
        Some(100),
        r#"[figure]
areas = "a b"

[box.a]
label = "x"
symbol = "document"

[box.b]
label = "extraordinarily Internationalisation extraordinarily Internationalisation extraordinarily"
"#,
    ),
    (
        303,
        None,
        r#"[figure]
areas = """
b0 .
b2 .
b3 .
"""

[box.b0]
label = "a"
areas = """
b0-0
"""

[box.b0-0]
table = '''
—_ÅÉÎ_Feed1: numeric(8, 2)
'''
[box.b2]
table = '''
extraordinarily_Ship_Übe0: text PK
'''
[box.b3]
label = "a"

[[edge]]
from = "b2"
to = "b0"
trunk = "t"

[[edge]]
from = "b2"
to = "b0-0"
trunk = "t"
"#,
    ),
];

struct Known {
    issue: u32,
    /// The kind of finding the figure gives.
    kind: &'static str,
    /// The width to snap for, when only a snapped file shows it.
    width: Option<u32>,
    source: &'static str,
    /// Whether a finding of a generated figure is this bug.
    matches: fn(source: &str, finding: &str) -> bool,
}

#[derive(Default)]
struct Looked {
    ok: bool,
    snapped: bool,
    faults: Vec<String>,
    /// The codes of a report that is not `ok`.
    codes: Vec<String>,
}

/// Renders a figure and, when the report says `ok`, looks at what was drawn.
fn look(source: &[u8], width: Option<u32>) -> Looked {
    let mut looked = Looked::default();
    let caught =
        catch_unwind(AssertUnwindSafe(|| {
            let plain = render(source, Want::Svg);
            let Some(file) = &plain.artifact else {
                assert!(!plain.report.ok(), "ok without a file");
                looked.codes = plain
                    .report
                    .findings()
                    .diagnostics
                    .iter()
                    .map(|d| d.code().to_string())
                    .collect();
                if std::env::var_os("AUDIT_WHY").is_some() {
                    for d in plain.report.findings().diagnostics.as_slice() {
                        eprintln!("why {} {}", d.code(), d.message);
                    }
                }
                looked.codes.sort();
                looked.codes.dedup();
                let internal =
                    plain.report.findings().diagnostics.iter().find(|d| {
                        d.code().to_string() == "I001" && !d.message.contains("does not")
                    });
                if let Some(internal) = internal {
                    looked
                        .faults
                        .push(format!("internal: {}", internal.message));
                }
                return;
            };
            looked.ok = true;
            let subject = Subject::new(source).expect("an ok figure is placed");
            looked.faults = detect(&subject, file);
            let Some(width) = width else { return };
            if let Some(found) = detect_snapped(source, width) {
                looked.snapped = true;
                looked.faults.extend(found);
            }
        }));
    if let Err(panic) = caught {
        let what = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or("");
        looked.faults.push(format!("panic: {what}"));
    }
    looked
}

fn kind(finding: &str) -> &str {
    finding.split(':').next().unwrap_or(finding)
}

#[test]
fn the_corpus_has_no_overlap() {
    // A declared exception allows what the detector would name.
    let mut corpus = corpus();
    corpus.retain(|(_, source)| !String::from_utf8_lossy(source).contains("[[allow]]"));
    let looked = parallel(corpus.len(), |i| {
        [None, Some(600), Some(830), Some(1660)].map(|width| look(&corpus[i].1, width))
    });
    let mut faults = Vec::new();
    for ((name, _), looked) in corpus.iter().zip(looked) {
        let refused = name.ends_with("-refused.toml");
        assert!(looked[0].ok != refused, "{name}: ok is {}", looked[0].ok);
        for one in looked {
            faults.extend(one.faults.iter().map(|f| format!("{name}: {f}")));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn generated_figures_that_pass_have_no_overlap() {
    generated(generate::numbered, setting("AUDIT_FIGURES", 4000), 8);
}

#[test]
fn generated_figures_with_tables_that_pass_have_no_overlap() {
    generated(generate::tabled, setting("AUDIT_FIGURES", 4000) / 2, 8);
}

#[test]
fn generated_figures_with_words_without_a_box_that_pass_have_no_overlap() {
    generated(generate::worded, setting("AUDIT_FIGURES", 4000) / 2, 8);
}

/// Looks at `count` figures of `write`, of which at least one in `share` passes.
fn generated(write: generate::Figures, count: u64, share: u64) {
    let seed = setting("AUDIT_SEED", 28);
    let looked = parallel(count as usize, |i| {
        let source = write(seed, i as u64);
        let width = Rng(i as u64)
            .chance(35)
            .then(|| 200 + Rng(!(i as u64)).below(1400) as u32);
        look(source.as_bytes(), width)
    });
    let (mut ok, mut small) = (0, 0);
    let mut known: BTreeMap<u32, usize> = BTreeMap::new();
    let mut new: BTreeMap<String, Vec<(u64, String)>> = BTreeMap::new();
    let mut codes: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, one) in looked.iter().enumerate() {
        for code in &one.codes {
            *codes.entry(code).or_default() += 1;
        }
        ok += u64::from(one.ok);
        small += u64::from(one.snapped);
        for fault in &one.faults {
            if std::env::var_os("AUDIT_ALL").is_some() {
                eprintln!("fault {seed} {i} {fault}");
            }
            let source = write(seed, i as u64);
            match KNOWN.iter().find(|k| (k.matches)(&source, fault)) {
                Some(k) => *known.entry(k.issue).or_default() += 1,
                None => {
                    if let Some(keep) = std::env::var_os("AUDIT_KEEP") {
                        let file = std::path::Path::new(&keep).join(format!("{seed}-{i}.toml"));
                        std::fs::write(file, &source).expect("a kept figure");
                    }
                    new.entry(kind(fault).to_owned())
                        .or_default()
                        .push((i as u64, fault.clone()));
                }
            }
        }
    }
    println!(
        "seed {seed}: {count} figures, {ok} ok, {small} also snapped, known {known:?}\nfigures with each code: {codes:?}"
    );
    let mut report = String::new();
    for (kind, faults) in &new {
        report.push_str(&format!("{kind}: {} findings, such as\n", faults.len()));
        for (i, fault) in faults.iter().take(4) {
            report.push_str(&format!("  figure {i}: {fault}\n"));
        }
    }
    assert!(new.is_empty(), "seed {seed}\n{report}");
    assert!(
        ok * share > count,
        "only {ok} of {count} figures pass: the test has gone blind"
    );
}

/// A desk with two places to its right, each line labelled.
const FORK: &str = r#"[figure]
title = "t"
alt = "t"
areas = """
a b
. c
"""
[box.a]
label = "Desk"
[box.b]
label = "Shelf"
[box.c]
label = "Bin"
[[edge]]
from = "a"
to = "b"
label = "one"
[[edge]]
from = "a"
to = "c"
label = "two"
"#;

/// The detector's findings of two edges that meet.
fn meeting(subject: &Subject, file: &[u8]) -> Vec<String> {
    let mut found = detect(subject, file);
    found.retain(|f| matches!(kind(f), "edge-edge" | "flush-edge" | "flush-crossing"));
    found
}

#[test]
fn a_fork_is_excused_only_until_it_parts() {
    let subject = Subject::new(FORK.as_bytes()).expect("an ok figure");
    let file = render(FORK.as_bytes(), Want::Svg).artifact.expect("a file");
    assert_eq!(meeting(&subject, &file), Vec::<String>::new());

    // The second branch turns off the first and comes back onto it.
    let text = String::from_utf8(file).expect("text");
    let line = text
        .split("<path d=\"")
        .filter(|part| part.contains("stroke-width"))
        .nth(1)
        .and_then(|part| part.split('"').next())
        .expect("a second line");
    let numbers: Vec<&str> = line.split(['M', 'L', 'A', ' ']).collect();
    let (x, y) = (
        numbers[1].parse::<f64>().expect("x"),
        numbers[2].parse::<f64>().expect("y"),
    );
    let again = format!(
        "M{x} {y}L{} {y}L{} {}L{} {}L{} {y}L{} {y}",
        x + 10.0,
        x + 10.0,
        y + 30.0,
        x + 30.0,
        y + 30.0,
        x + 30.0,
        x + 40.0,
    );
    let bent = text.replacen(line, &again, 1);
    let found = meeting(&subject, bent.as_bytes());
    assert!(!found.is_empty(), "{again}");
}

#[test]
fn lines_of_different_styles_may_not_start_as_one_but_different_colours_may() {
    let file = render(FORK.as_bytes(), Want::Svg).artifact.expect("a file");
    let mut subject = Subject::new(FORK.as_bytes()).expect("an ok figure");
    // Labelled branches of different colours still fork uniformly from any shape.
    let coloured = FORK.replacen("to = \"c\"\n", "to = \"c\"\ncolor = \"pink\"\n", 1);
    subject.figure = Subject::new(coloured.as_bytes())
        .expect("an ok figure")
        .figure;
    assert!(meeting(&subject, &file).is_empty());
    // Different styles do not share a fork stem.
    let styled = FORK.replacen("to = \"c\"\n", "to = \"c\"\nstyle = \"dashed\"\n", 1);
    subject.figure = Subject::new(styled.as_bytes())
        .expect("an ok figure")
        .figure;
    assert!(!meeting(&subject, &file).is_empty());
}

#[test]
fn one_head_of_a_trunk_drawn_twice_is_excused_and_no_other() {
    // Two boxes to the left of a third, both told to arrive in the middle of its left side.
    let source = FORK
        .replace("a b\n. c\n", "a b\nc b\n")
        .replace("label = \"one\"\n", "to_port = \"w\"\ntrunk = \"t\"\n")
        .replace("label = \"two\"\n", "to_port = \"w\"\ntrunk = \"t\"\n")
        .replace("from = \"a\"\nto = \"c\"", "from = \"c\"\nto = \"b\"");
    let subject = Subject::new(source.as_bytes()).expect("an ok figure");
    let file = render(source.as_bytes(), Want::Svg)
        .artifact
        .expect("a file");
    assert_eq!(detect(&subject, &file), Vec::<String>::new());
    // The same drawing of a source with no trunk: two heads on one another are a fault.
    let mut told = Subject::new(source.as_bytes()).expect("an ok figure");
    told.figure = Subject::new(source.replace("trunk = \"t\"\n", "").as_bytes())
        .expect("an ok figure")
        .figure;
    let found = detect(&told, &file);
    assert!(found.iter().any(|f| kind(f) == "edge-head"), "{found:?}");
}

#[test]
fn the_neutral_colour_by_name_is_no_second_colour() {
    let named = FORK.replacen("to = \"c\"\n", "to = \"c\"\ncolor = \"slate\"\n", 1);
    let subject = Subject::new(named.as_bytes()).expect("an ok figure");
    let file = render(named.as_bytes(), Want::Svg)
        .artifact
        .expect("a file");
    assert_eq!(meeting(&subject, &file), Vec::<String>::new());
}

#[test]
fn the_known_bugs_still_show() {
    for known in KNOWN {
        let source = known.source.as_bytes();
        let faults = match known.width {
            None => look(source, None).faults,
            Some(width) => detect_snapped(source, width).unwrap_or_default(),
        };
        assert!(
            faults
                .iter()
                .any(|f| kind(f) == known.kind && (known.matches)(known.source, f)),
            "#{} ({}) no longer shows ({faults:?}): take it off the list",
            known.issue,
            known.kind
        );
    }
}

#[test]
fn the_fixed_bugs_stay_fixed() {
    for (issue, width, source) in FIXED {
        let looked = look(source.as_bytes(), *width);
        assert!(
            looked.faults.is_empty(),
            "#{issue} shows again: {:?}\n{source}",
            looked.faults
        );
    }
}

/// No figure answers with a flood: a line is given up at most once, so each edge has one G012 at
/// most, and the findings stay in proportion to the figure.
#[test]
fn a_report_gives_each_line_up_once() {
    let seed = setting("AUDIT_SEED", 28);
    let count = setting("AUDIT_FIGURES", 600);
    // The figures of seed 28 that repeated one G012 without end (#145).
    let pinned = [4823, 12437].map(|i| generate::numbered(28, i));
    let count = usize::try_from(count).unwrap_or(usize::MAX);
    let found = parallel(count.saturating_add(pinned.len()), |i| {
        let source = match pinned.get(i) {
            Some(source) => source.clone(),
            None => generate::numbered(seed, (i - pinned.len()) as u64),
        };
        let options = Options {
            theme: "light",
            want: Want::ReportOnly,
            geometry: false,
        };
        let report = run("figure", source.as_bytes(), None, &options).report;
        let mut given_up = BTreeSet::new();
        let twice = report
            .findings()
            .diagnostics
            .iter()
            .filter(|d| d.code().to_string() == "G012")
            .any(|d| !given_up.insert(d.subjects.first().and_then(|s| s.path.clone())));
        (twice || report.findings().diagnostics.len() > MOST_FINDINGS).then_some(source)
    });
    let found: Vec<String> = found.into_iter().flatten().collect();
    assert!(found.is_empty(), "{}", found.join("\n\n"));
}

/// The labels and lines of a figure that stand in its margin and padding, where the author did
/// not put them there with an offset or a waypoint. `None` when the figure has no drawing.
fn in_padding(source: &[u8]) -> Option<Vec<String>> {
    if !render(source, Want::Svg).report.ok() {
        return None;
    }
    let subject = Subject::new(source)?;
    let figure = &subject.figure;
    if figure.charts().standalone().is_some()
        || figure.boxes.iter().any(|b| b.geometry.offset.is_some())
    {
        return None;
    }
    let theme = figure
        .style
        .theme
        .as_ref()
        .map_or("light", |t| t.value.as_str());
    let kit = tympan_kit::builtin(theme).ok()?;
    let margin = kit.spacing.margin;
    let padding = figure.grid.padding.as_ref().map(|p| p.value);
    let padding = padding.unwrap_or_default();
    let canvas = subject.placed.scene().canvas;
    let left = margin.left + padding.left;
    let top = margin.top;
    let right = canvas.x1 - margin.right - padding.right;
    let bottom = canvas.y1 - margin.bottom - padding.bottom;
    let authored = |edge: usize| {
        figure
            .edges
            .get(edge)
            .is_some_and(|e| e.labels.offset.is_some() || e.routing.via.is_some())
    };
    let scene = subject.placed.scene();
    let found = scene
        .items
        .iter()
        .filter(|item| item.role != Role::Box)
        .filter(|item| item.edge.is_some_and(|edge| !authored(edge)))
        .filter(|item| {
            // A line is placed by its middle: half its width may reach past.
            let slack = if item.role == Role::Label { 0 } else { 1536 };
            let r = item.rect;
            r.x0 < left - slack
                || r.y0 < top - slack
                || r.x1 > right + slack
                || r.y1 > bottom + slack
        })
        .map(|item| format!("{:?} of edge {:?} at {:?}", item.role, item.edge, item.rect))
        .collect();
    Some(found)
}

/// Layout promises that the label of an edge keeps out of the padding wherever a placement that
/// keeps it there passes the checker, and that a line round the outside keeps the margin (#196).
/// The promise excuses a label that has no such placement, but no committed and no generated
/// figure needs that excuse, so neither may show one.
#[test]
fn labels_and_lines_keep_out_of_the_padding() {
    let mut committed = corpus();
    for entry in std::fs::read_dir(root().join("gallery/showcase")).expect("the showcase") {
        let path = entry.expect("a directory entry").path();
        if path.extension().is_some_and(|e| e == "toml") {
            let source = std::fs::read(&path).expect("a figure");
            committed.push((path.display().to_string(), source));
        }
    }
    let looked = parallel(committed.len(), |i| in_padding(&committed[i].1));
    for ((name, _), found) in committed.iter().zip(looked) {
        let found = found.unwrap_or_default();
        assert!(found.is_empty(), "{name}: {found:?}");
    }
    let looked = parallel(4000, |i| {
        in_padding(generate::numbered(28, i as u64).as_bytes())
    });
    let drawn = looked.iter().flatten().count();
    let with = |label: bool| -> Vec<usize> {
        looked
            .iter()
            .enumerate()
            .filter(|(_, found)| {
                found
                    .iter()
                    .flatten()
                    .any(|f| f.starts_with("Label") == label)
            })
            .map(|(i, _)| i)
            .collect()
    };
    let (labels, lines) = (with(true), with(false));
    println!(
        "{drawn} figures drawn; in the padding: a label in {} {labels:?}, a line in {}",
        labels.len(),
        lines.len()
    );
    assert!(labels.is_empty(), "{labels:?}");
    assert!(lines.is_empty(), "{lines:?}");
}
