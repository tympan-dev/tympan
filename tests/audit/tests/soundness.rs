//! Whenever the report says `ok`, the detector of `tympan_audit::overlap`, which shares nothing
//! with the checker, finds nothing wrong in the file: over the corpus and over generated figures,
//! for the plain SVG and for an SVG snapped to a width.
//!
//! `AUDIT_SEED` and `AUDIT_FIGURES` start a longer run by hand; `AUDIT_KEEP` names a directory
//! that receives each figure with a finding.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::support::overlap::{Subject, detect, detect_snapped, render};
use crate::support::{Rng, corpus, generate, parallel, setting};
use tympan_engine::Want;

/// Bugs not fixed here, each with its issue and the smallest figure that shows it. The test fails
/// when one of them stops showing, so that it is taken off the list.
const KNOWN: &[Known] = &[
    Known {
        issue: 75,
        kind: "edge-symbol",
        width: None,
        source: r#"[figure]
areas = """
b0
b1
"""

[box.b0]
label = "x"
areas = """
b0-0 .
"""

[box.b0-0]
label = "Harbour"

[box.b1]
label = "(draft) Bake"
symbol = "queue"
areas = """
b1-0
"""
heading = "ne"

[box.b1-0]
label = "x"

[[edge]]
from = "b1-0"
to = "b1-0"
lane = "above"

[[edge]]
from = "b0-0"
to = "b1-0"
"#,
        matches: of_a_container_symbol,
    },
    Known {
        issue: 77,
        kind: "text-lines",
        width: None,
        source: "[figure]\nareas = \"a\"\n\n[box.a]\nlabel = \"gy\\nZ\u{302}\u{301}\u{308}\u{30a}\"\n",
        matches: stacked_marks,
    },
    Known {
        issue: 78,
        kind: "edge-self",
        width: Some(207),
        source: r#"[figure]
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
        matches: at_a_tiny_width,
    },
    Known {
        issue: 104,
        kind: "on-border",
        width: Some(100),
        source: r#"[figure]
areas = "a b"

[box.a]
label = "x"
symbol = "document"

[box.b]
label = "extraordinarily Internationalisation extraordinarily Internationalisation extraordinarily"
"#,
        matches: a_symbol_at_a_tiny_width,
    },
];

/// The smallest figures of bugs that were fixed: none may be `ok` and drawn wrong again. Each
/// drew with a finding when its issue was opened.
const FIXED: &[(u32, &str)] = &[
    (
        76,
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

fn of_a_container_symbol(_: &str, finding: &str) -> bool {
    matches!(kind(finding), "edge-symbol" | "text-symbol")
        && finding.contains("symbol of container")
}

/// Lines of one block, in a figure that stacks marks on a letter, or in a file snapped to under
/// 600 pixels, where each baseline is rounded on its own.
fn stacked_marks(source: &str, finding: &str) -> bool {
    let marks = |c: char| ('\u{300}'..='\u{36f}').contains(&c);
    kind(finding) == "text-lines"
        && (source.chars().any(marks) || snapped_to(finding).is_some_and(|w| w < 600))
}

/// A route that runs over itself in a file snapped to under 600 pixels.
fn at_a_tiny_width(_: &str, finding: &str) -> bool {
    kind(finding) == "edge-self" && snapped_to(finding).is_some_and(|w| w < 600)
}

/// A symbol over its box's border in a file snapped to under 600 pixels.
fn a_symbol_at_a_tiny_width(_: &str, finding: &str) -> bool {
    kind(finding) == "on-border"
        && finding.contains("the symbol of")
        && snapped_to(finding).is_some_and(|w| w < 600)
}

/// The width a finding of a snapped file names.
fn snapped_to(finding: &str) -> Option<u32> {
    let (_, rest) = finding.rsplit_once("(at ")?;
    rest.strip_suffix(" px)")?.parse().ok()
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
    let caught = catch_unwind(AssertUnwindSafe(|| {
        let plain = render(source, Want::Svg);
        let Some(file) = &plain.artifact else {
            assert!(!plain.report.ok(), "ok without a file");
            looked.codes = plain
                .report
                .diagnostics()
                .iter()
                .map(|d| d.code().to_string())
                .collect();
            if std::env::var_os("AUDIT_WHY").is_some() {
                for d in plain.report.diagnostics() {
                    eprintln!("why {} {}", d.code(), d.message);
                }
            }
            looked.codes.sort();
            looked.codes.dedup();
            let internal = plain
                .report
                .diagnostics()
                .iter()
                .find(|d| d.code().to_string() == "I001" && !d.message.contains("does not"));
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
    let seed = setting("AUDIT_SEED", 28);
    let count = setting("AUDIT_FIGURES", 4000);
    let looked = parallel(count as usize, |i| {
        let source = generate::numbered(seed, i as u64);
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
            let source = generate::numbered(seed, i as u64);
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
        ok * 8 > count,
        "only {ok} of {count} figures pass: the test has gone blind"
    );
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
    for (issue, source) in FIXED {
        let looked = look(source.as_bytes(), None);
        assert!(
            looked.faults.is_empty(),
            "#{issue} shows again: {:?}\n{source}",
            looked.faults
        );
    }
}
