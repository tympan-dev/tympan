//! Timelines read back from their files: plans written at random, at their own size and snapped.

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
        match detect_snapped(source.as_bytes(), width) {
            Some(snapped) => all.extend(snapped),
            // Arrows that find their way through a full plan pass close to what they go round,
            // and drawn smaller than it is such a figure may be refused (X002) with the width
            // it needs. At its own size and larger it snaps.
            None => assert!(width < own, "{name} does not snap to {width}:\n{source}"),
        }
    }
    all
}

const WORDS: &[&str] = &[
    "ok",
    "fit the oven",
    "Sell off the old stock",
    "two lines\\nof words",
    "a long enough name that it must stand beside its bar",
    "gypsy jog",
];

/// A plan that reads: lanes, spans and milestones over some hours, weeks or years, or over
/// plain numbers; some with lines and bands, and with their axis, size and colours stated.
fn written(seed: u64, index: u64) -> String {
    let mut rng = Rng(seed ^ index.wrapping_mul(0x2545_f491_4f6c_dd1d));
    let lanes = 1 + rng.below(5);
    // Days, hours or numbers.
    let kind = rng.below(5);
    let reach = *rng.pick(&[14, 90, 180]);
    let when = |n: usize| match kind {
        3 => format!("\"2027-03-{:02}T{:02}:00\"", 1 + n / 24, n % 24),
        4 => format!("{n}"),
        _ => format!("\"2027-{:02}-{:02}\"", 1 + n / 28, 1 + n % 28),
    };
    let colors = ["blue", "red", "jade", "slate", "iris"];
    // Where each item so far ends, for an `after` that the dates agree with.
    let mut ends: Vec<usize> = Vec::new();
    let (mut spans, mut points) = (String::new(), String::new());
    for n in 0..1 + rng.below(16) {
        let lane = rng.below(lanes);
        let words = rng.pick(WORDS);
        let from = rng.below(reach);
        let mut at = format!("id = \"i{n}\", lane = \"lane {lane}\", label = \"{words}\"");
        if rng.chance(15) {
            at.push_str(&format!(", color = \"{}\"", rng.pick(&colors)));
        }
        let before: Vec<String> = (0..ends.len())
            .filter(|&e| ends[e] <= from && rng.chance(10))
            .take(2)
            .map(|e| format!("\"i{e}\""))
            .collect();
        if !before.is_empty() {
            at.push_str(&format!(", after = [{}]", before.join(", ")));
        }
        if rng.chance(25) {
            points.push_str(&format!("  {{ {at}, at = {} }},\n", when(from)));
            ends.push(from + 1);
        } else {
            let to = from + 1 + rng.below(reach / 2);
            let dates = format!("from = {}, to = {}", when(from), when(to));
            spans.push_str(&format!("  {{ {at}, {dates} }},\n"));
            ends.push(to + 1);
        }
    }
    let names: Vec<String> = (0..lanes)
        .map(|n| {
            if rng.chance(20) {
                format!(
                    "{{ name = \"lane {n}\", color = \"{}\" }}",
                    rng.pick(&colors)
                )
            } else {
                format!("\"lane {n}\"")
            }
        })
        .collect();
    let mut keys = String::new();
    if rng.chance(30) {
        // The stated ends hold every item: none goes past one and a half of the reach.
        let (from, to) = (when(0), when(reach + reach / 2 + rng.below(4)));
        keys.push_str(&format!(
            "x = {{ from = {from}, to = {to}, title = \"when\" }}\n"
        ));
    }
    for (key, share) in [("lines", 50), ("bands", 50)] {
        if !rng.chance(share) {
            continue;
        }
        let mut all = String::new();
        for _ in 0..1 + rng.below(5) {
            let from = rng.below(reach);
            let x = if key == "lines" {
                when(from)
            } else {
                format!(
                    "[{}, {}]",
                    when(from),
                    when(from + 1 + rng.below(reach / 3))
                )
            };
            all.push_str(&format!("  {{ x = {x}"));
            if rng.chance(80) {
                all.push_str(&format!(", label = \"{}\"", rng.pick(WORDS)));
            }
            if rng.chance(40) {
                all.push_str(&format!(", color = \"{}\"", rng.pick(&colors)));
            }
            all.push_str(" },\n");
        }
        keys.push_str(&format!("{key} = [\n{all}]\n"));
    }
    if rng.chance(30) {
        let width = *rng.pick(&[420, 600, 774, 1100]);
        keys.push_str(&format!("size = [{width}, 900]\n"));
    }
    format!(
        "[figure]\ntitle = \"Plan\"\nalt = \"a\"\n[chart.c]\nkind = \"timeline\"\n\
         lanes = [{}]\n{keys}spans = [\n{spans}]\npoints = [\n{points}]\n",
        names.join(", ")
    )
}

#[test]
fn nothing_is_found_in_timelines_written_at_random() {
    let count = usize::try_from(setting("AUDIT_TIMELINES", 300)).unwrap();
    let seed = setting("AUDIT_SEED", 40);
    let looked = parallel(count, |i| {
        let source = written(seed, i as u64);
        let report = render(source.as_bytes(), Want::ReportOnly).report;
        if !report.ok() {
            // What is left to refuse is words with no place and arrows with no way.
            let codes = report.diagnostics().iter().map(|d| d.code().to_string());
            let other: Vec<String> = codes
                .filter(|c| !["G004", "G018", "W001", "W007"].contains(&c.as_str()))
                .collect();
            assert!(other.is_empty(), "{other:?}\n{source}");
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
    assert!(drawn * 10 > count * 4, "only {drawn} of {count} are drawn");
}
