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
        let snapped = detect_snapped(source.as_bytes(), width);
        all.extend(snapped.unwrap_or_else(|| panic!("{name} does not snap to {width}:\n{source}")));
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

/// A plan that reads: lanes, spans and milestones over some weeks or some years.
fn written(seed: u64, index: u64) -> String {
    let mut rng = Rng(seed ^ index.wrapping_mul(0x2545_f491_4f6c_dd1d));
    let lanes = 1 + rng.below(5);
    let reach = *rng.pick(&[14, 90, 250]);
    let day = |n: usize| format!("2027-{:02}-{:02}", 1 + n / 28, 1 + n % 28);
    let (mut spans, mut points) = (String::new(), String::new());
    for n in 0..1 + rng.below(16) {
        let lane = rng.below(lanes);
        let words = rng.pick(WORDS);
        let from = rng.below(reach);
        let at = format!("id = \"i{n}\", lane = \"lane {lane}\", label = \"{words}\"");
        if rng.chance(25) {
            points.push_str(&format!("  {{ {at}, at = \"{}\" }},\n", day(from)));
        } else {
            let to = from + rng.below(reach / 2);
            let dates = format!("from = \"{}\", to = \"{}\"", day(from), day(to));
            spans.push_str(&format!("  {{ {at}, {dates} }},\n"));
        }
    }
    let names: Vec<String> = (0..lanes).map(|n| format!("\"lane {n}\"")).collect();
    format!(
        "[figure]\ntitle = \"Plan\"\nalt = \"a\"\n[chart.c]\nkind = \"timeline\"\n\
         lanes = [{}]\nspans = [\n{spans}]\npoints = [\n{points}]\n",
        names.join(", ")
    )
}

#[test]
fn nothing_is_found_in_timelines_written_at_random() {
    let count = usize::try_from(setting("AUDIT_TIMELINES", 300)).unwrap();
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
    assert!(drawn * 10 > count * 7, "only {drawn} of {count} are drawn");
}
