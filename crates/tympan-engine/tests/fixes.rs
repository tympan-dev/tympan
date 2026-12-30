//! Tried fixes: every offered edit, made to the source text and run through the real pipeline,
//! does what the report says; errors of one cause are grouped under it (diagnostics RFC,
//! "Tried fixes").
//!
//! `measure_seeded_faults` is not part of the gate: it breaks the gallery and example figures
//! in seeded ways and prints how often the offered fixes repair them. Run it with
//! `cargo test --release -p tympan-engine --test fixes -- --ignored --nocapture`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use tympan_engine::fixes::apply;
use tympan_engine::report::encode;
use tympan_engine::{Diagnostic, EditOp, Fix, Options, Report, Severity, Want, run};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn check(source: &str) -> Report {
    let options = Options {
        theme: "",
        want: Want::ReportOnly,
        geometry: false,
    };
    run("f.toml", source.as_bytes(), None, &options).report
}

fn figures(dir: &str, keep: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = std::fs::read_dir(root().join(dir))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(p).unwrap())
        })
        .filter(|(name, _)| keep(name))
        .collect();
    out.sort();
    out
}

fn errors(report: &Report) -> impl Iterator<Item = &Diagnostic> {
    report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| d.severity() == Severity::Error)
}

fn about(diagnostic: &Diagnostic) -> (String, Vec<String>) {
    let ids = diagnostic
        .subjects
        .iter()
        .filter_map(|s| s.id.clone())
        .collect();
    (diagnostic.code().to_string(), ids)
}

/// Makes the fix in the text, runs it and holds the report to what was promised.
fn keeps_its_promise(source: &str, diagnostic: &Diagnostic, fix: &Fix) -> String {
    let changed = apply(source, fix.edits()).unwrap();
    for edit in fix.edits() {
        let replaced = &source[edit.span.start()..edit.span.end()];
        if let Some(old) = &edit.old {
            assert!(replaced.contains(old.as_str()), "{replaced} {old}");
        }
    }
    let after = check(&changed);
    let context = format!("{}: {}\n{changed}", diagnostic.code(), fix.title());
    assert_eq!(after.ok(), fix.ok(), "{context}");
    assert_eq!(after.findings().counts.error, fix.errors(), "{context}");
    assert_eq!(after.run().canvas, fix.canvas(), "{context}");
    let gone = about(diagnostic);
    // A renamed key or a removed subject keeps the id, so the pair is enough.
    if !diagnostic.code().to_string().starts_with('S') {
        assert!(errors(&after).all(|d| about(d) != gone), "{context}");
    }
    changed
}

#[test]
fn every_fix_of_the_refused_examples_keeps_its_promise() {
    let mut offered = BTreeMap::new();
    for (name, source) in figures("examples/overrides", |n| n.ends_with("-refused.toml")) {
        let report = check(&source);
        for diagnostic in errors(&report) {
            for fix in &diagnostic.fixes {
                keeps_its_promise(&source, diagnostic, fix);
                offered
                    .entry(name.clone())
                    .or_insert_with(|| fix.title().to_owned());
            }
        }
    }
    let first = |name: &str| offered.get(name).map(String::as_str);
    assert_eq!(
        first("offset-refused.toml"),
        Some("Set box.kitchen.offset from [-70, 0] to [-18, 0]")
    );
    assert_eq!(
        first("gap-refused.toml"),
        Some("Set figure.gap from 4 to 10")
    );
    assert_eq!(
        first("width-refused.toml"),
        Some("Set box.till.width from 30 to 53")
    );
    for name in [
        "column_gap",
        "columns",
        "from_port",
        "height",
        "label_offset",
        "min_height",
        "min_width",
        "padding",
        "rows",
        "to_port",
        "via",
    ] {
        let name = format!("{name}-refused.toml");
        assert!(offered.contains_key(&name), "no fix for {name}");
    }
}

const ORDERS: &str = "[figure]
title = \"Orders\"
alt = \"Orders go from the till to the kitchen.\"
areas = \"till kitchen\"
gap = 20   # tight on purpose

[box.till]
label = \"Till\"
[box.kitchen]
label = \"Kitchen\"

[[edge]]
from = \"till\"
to = \"kitchen\"
label = \"order\"
";

#[test]
fn one_cause_is_one_thing_to_fix_and_nothing_is_hidden() {
    let report = check(ORDERS);
    let found: Vec<&Diagnostic> = errors(&report).collect();
    assert!(found.len() > 1);
    assert_eq!(report.findings().counts.error, found.len());
    assert!(!report.ok());
    assert_eq!(found[0].cause, None);
    assert!(!found[0].fixes.is_empty());
    for consequence in &found[1..] {
        assert_eq!(consequence.cause, Some(0));
        assert!(consequence.fixes.is_empty());
    }
    let changed = keeps_its_promise(ORDERS, found[0], &found[0].fixes[0]);
    assert!(check(&changed).ok());
    // Only the value changed: the comment and the layout of the file stay.
    assert!(changed.contains("   # tight on purpose"));
    assert_eq!(changed.lines().count(), ORDERS.lines().count());
}

#[test]
fn a_removed_key_leaves_its_comment_and_an_added_one_keeps_the_line_endings() {
    let report = check(ORDERS);
    let removal = &errors(&report).next().unwrap().fixes[1];
    let changed = apply(ORDERS, removal.edits()).unwrap();
    assert!(changed.contains("\n# tight on purpose\n"), "{changed}");

    // No override is at fault here: with two boxes swapped in the areas, an edge needs a lane.
    let gallery = std::fs::read_to_string(root().join("gallery/tympan/08-bike-hub.toml")).unwrap();
    let (head, areas) = gallery.split_once("areas = \"\"\"").unwrap();
    let (areas, tail) = areas.split_once("\"\"\"").unwrap();
    let areas = areas
        .replace("control", "@")
        .replace("app", "control")
        .replace('@', "app");
    let source = format!("{head}areas = \"\"\"{areas}\"\"\"{tail}");
    for source in [source.to_owned(), source.replace('\n', "\r\n")] {
        let report = check(&source);
        let diagnostic = errors(&report).next().unwrap();
        let fix = &diagnostic.fixes[0];
        assert!(
            fix.title().starts_with("Add edge[4].lane = "),
            "{}",
            fix.title()
        );
        let changed = keeps_its_promise(&source, diagnostic, fix);
        assert_eq!(
            changed.matches("\r\n").count(),
            if source.contains('\r') {
                changed.matches('\n').count()
            } else {
                0
            }
        );
    }
}

#[test]
fn a_misspelt_name_is_renamed_and_what_it_caused_follows_it() {
    let source = ORDERS
        .replace("gap = 20   # tight on purpose\n", "")
        .replace("from = \"till\"", "form = \"till\"");
    let report = check(&source);
    let found: Vec<&Diagnostic> = errors(&report).collect();
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].cause, Some(0));
    assert_eq!(found[0].fixes[0].title(), "Rename edge[0].form to from");
    let changed = keeps_its_promise(&source, found[0], &found[0].fixes[0]);
    assert!(check(&changed).ok());
}

#[test]
fn a_misspelt_label_is_still_offered_its_spelling_but_is_not_required() {
    let source = ORDERS
        .replace("gap = 20   # tight on purpose\n", "")
        .replace("label = \"Till\"", "lable = \"Till\"");
    let report = check(&source);
    let found: Vec<&Diagnostic> = errors(&report).collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].fixes[0].title(), "Rename box.till.lable to label");
    let changed = keeps_its_promise(&source, found[0], &found[0].fixes[0]);
    assert!(check(&changed).ok());
}

#[test]
fn a_fix_for_a_narrow_box_leaves_its_default_label_alone() {
    let source = "[figure]\nwrap = false\nareas = 'front_desk_of_the_library'\n\
                  [box.front_desk_of_the_library] # keep\nwidth = 120\n";
    let report = check(source);
    let first = errors(&report).next().expect("an overflow");
    assert_eq!(first.code().to_string(), "G004");
    assert!(!first.fixes.is_empty());
    for fix in &first.fixes {
        let changed = keeps_its_promise(source, first, fix);
        assert!(check(&changed).ok(), "{changed}");
        assert!(changed.contains("[box.front_desk_of_the_library] # keep\n"));
        assert!(
            fix.edits()
                .iter()
                .all(|e| e.path == "box.front_desk_of_the_library.width")
        );
    }
}

#[test]
fn a_tried_align_with_goes_after_the_header_of_an_empty_box() {
    let source = "[figure]\nareas = 'camera frames'\n[box.camera]\noffset = [0, 8]\n\
                  [box.frames] # keep\n[[edge]]\nfrom = 'camera'\nto = 'frames'\n";
    let report = check(source);
    let warning = report
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code().to_string() == "W017")
        .unwrap_or_else(|| panic!("expected W017: {report:?}"));
    let changed = keeps_its_promise(source, warning, &warning.fixes[0]);
    assert_eq!(
        changed,
        source.replace("offset = [0, 8]", "align_with = { y = \"frames\" }")
    );
    assert!(
        check(&changed)
            .findings()
            .diagnostics
            .iter()
            .all(|d| d.code().is_reading_rule())
    );

    // Inserting align_with into an empty box table keeps its trailing comment on the header line.
    let empty_box = "[figure]\nareas = 'camera frames tall'\n\
                     [box.tall]\nlabel = \"One\\nTwo\\nThree\\nFour\\nFive\"\n\
                     [box.camera]\nalign = ['center', 'start']\n\
                     [box.frames] # keep\nalign = ['center', 'end']\n\
                     [[edge]]\nfrom = 'camera'\nto = 'frames'\n";
    let report2 = check(empty_box);
    let w028 = report2
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code().to_string() == "W028")
        .expect("W028");
    let changed2 = keeps_its_promise(empty_box, w028, &w028.fixes[0]);
    assert!(changed2.contains("[box.frames] # keep\n"), "{changed2}");
    assert!(changed2.contains("align_with = { y ="), "{changed2}");
}

#[test]
fn a_report_with_fixes_is_the_same_bytes_twice() {
    assert_eq!(encode(&check(ORDERS)), encode(&check(ORDERS)));
}

/// A linear congruential generator: the faults are the same on every run.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n.max(1)
    }

    fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len())]
    }
}

struct Sample {
    source: String,
    boxes: Vec<String>,
    edges: usize,
    /// The placed size of each box.
    sizes: BTreeMap<String, (u64, u64)>,
}

impl Sample {
    fn new(source: &str) -> Sample {
        let options = Options {
            theme: "",
            want: Want::ReportOnly,
            geometry: true,
        };
        let bytes = encode(&run("f.toml", source.as_bytes(), None, &options).report);
        let report: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let boxes: Vec<String> = source
            .lines()
            .filter_map(|l| {
                l.strip_prefix("[box.")?
                    .strip_suffix(']')
                    .map(str::to_owned)
            })
            .collect();
        let sizes = report["geometry"]["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| i["role"] == "box")
            .map(|i| {
                let side = |k: &str| i["rect"][k].as_f64().unwrap().ceil() as u64;
                (
                    i["id"].as_str().unwrap().to_owned(),
                    (side("width"), side("height")),
                )
            })
            .collect();
        Sample {
            source: source.to_owned(),
            boxes,
            edges: source.matches("[[edge]]").count(),
            sizes,
        }
    }
}

/// `source` with `key = value` in the table that starts at the `n`th line `header`, replacing
/// the key if the table has it.
fn with_key(source: &str, header: &str, n: usize, key: &str, value: &str) -> Option<String> {
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let at = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.trim() == header)
        .nth(n)?
        .0;
    let end = lines[at + 1..]
        .iter()
        .position(|l| l.starts_with('['))
        .map_or(lines.len(), |i| at + 1 + i);
    let existing = lines[at + 1..end]
        .iter()
        .position(|l| l.split('=').next().is_some_and(|k| k.trim() == key));
    let line = format!("{key} = {value}");
    match existing {
        Some(i) => lines[at + 1 + i] = line,
        None => lines.insert(at + 1, line),
    }
    Some(lines.join("\n") + "\n")
}

/// `source` with more words on the `n`th line that sets a `label` under `header`.
fn longer_label(source: &str, header: &str, n: usize) -> Option<String> {
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let at = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.trim() == header)
        .nth(n)?
        .0;
    let label = lines[at + 1..]
        .iter_mut()
        .take_while(|l| !l.starts_with('['))
        .find(|l| l.starts_with("label = \""))?;
    label.pop();
    label.push_str(" for every weekday order\"");
    Some(lines.join("\n") + "\n")
}

const KINDS: [&str; 9] = [
    "longer box label (width written)",
    "longer edge label (gap written)",
    "narrower fixed size",
    "smaller gap",
    "bad offset",
    "wrong port",
    "wrong lane",
    "two of the above",
    "two boxes swapped in areas",
];

fn fault(kind: usize, sample: &Sample, random: &mut Seeded) -> Option<String> {
    let source = &sample.source;
    let id = random.pick(&sample.boxes).clone();
    let header = format!("[box.{id}]");
    let edge = random.below(sample.edges);
    let sides = ["\"n\"", "\"e\"", "\"s\"", "\"w\""];
    match kind {
        0 => {
            let width = sample.sizes.get(&id)?.0;
            let pinned = with_key(source, &header, 0, "width", &width.to_string())?;
            longer_label(&pinned, &header, 0)
        }
        1 => {
            // The smallest written gap that still passes.
            let pinned = [24, 40, 56, 72, 96, 128]
                .iter()
                .filter_map(|g| with_key(source, "[figure]", 0, "gap", &g.to_string()))
                .find(|s| check(s).ok())?;
            longer_label(&pinned, "[[edge]]", edge)
        }
        2 => {
            let (width, height) = *sample.sizes.get(&id)?;
            let (key, size) =
                *random.pick(&[("width", width), ("width", width), ("height", height)]);
            let narrower = size * (3 + random.below(5) as u64) / 10;
            with_key(source, &header, 0, key, &narrower.to_string())
        }
        3 => {
            let key = *random.pick(&["gap", "column_gap", "row_gap"]);
            let gap = 4 + random.below(28);
            with_key(source, "[figure]", 0, key, &gap.to_string())
        }
        4 => {
            let by = |random: &mut Seeded| {
                let size = 30 + random.below(270) as i64;
                if random.below(2) == 0 { size } else { -size }
            };
            let (x, y) = match random.below(3) {
                0 => (by(random), 0),
                1 => (0, by(random)),
                _ => (by(random), by(random)),
            };
            with_key(source, &header, 0, "offset", &format!("[{x}, {y}]"))
        }
        5 => {
            let key = *random.pick(&["from_port", "to_port"]);
            let side = *random.pick(&sides);
            with_key(source, "[[edge]]", edge, key, side)
        }
        7 => {
            let kinds = [0, 2, 3, 4, 5, 6];
            let (first, second) = (*random.pick(&kinds), *random.pick(&kinds));
            let once = fault(first, sample, random)?;
            let again = Sample {
                source: once,
                boxes: sample.boxes.clone(),
                edges: sample.edges,
                sizes: sample.sizes.clone(),
            };
            fault(second, &again, random)
        }
        8 => {
            let other = random.pick(&sample.boxes).clone();
            swapped(source, &id, &other)
        }
        _ => {
            let lanes = [
                "\"above\"",
                "\"below\"",
                "\"left\"",
                "\"right\"",
                "\"row:1\"",
                "\"column:1\"",
                "\"under\"",
            ];
            let lane = *random.pick(&lanes);
            with_key(source, "[[edge]]", edge, "lane", lane)
        }
    }
}

/// `source` with the names `a` and `b` changing places in every `areas`.
fn swapped(source: &str, a: &str, b: &str) -> Option<String> {
    let start = source.find("areas = ")?;
    let quote = if source[start..].starts_with("areas = \"\"\"") {
        "\"\"\""
    } else {
        "\""
    };
    let from = start + "areas = ".len() + quote.len();
    let to = from + source[from..].find(quote)?;
    let rows: Vec<String> = source[from..to]
        .split('\n')
        .map(|row| {
            let words: Vec<&str> = row
                .split_whitespace()
                .map(|w| {
                    if w == a {
                        b
                    } else if w == b {
                        a
                    } else {
                        w
                    }
                })
                .collect();
            words.join(" ")
        })
        .collect();
    let has = |name: &str| source[from..to].split_whitespace().any(|w| w == name);
    (a != b && has(a) && has(b))
        .then(|| format!("{}{}{}", &source[..from], rows.join("\n"), &source[to..]))
}

#[derive(Default)]
struct Tally {
    harmless: usize,
    broken: usize,
    first_ok: usize,
    repeated_ok: usize,
    nothing: usize,
    /// What the first fix did: corrected a value, added a key or removed one.
    by: [usize; 3],
    rounds: usize,
    slowest: Duration,
    unrepaired: BTreeMap<String, usize>,
}

/// The first fix of the first error that has one.
fn first_fix(report: &Report) -> Option<(&Diagnostic, &Fix)> {
    errors(report).find_map(|d| Some((d, d.fixes.first()?)))
}

fn measure(source: &str, tally: &mut Tally) {
    let start = Instant::now();
    let report = check(source);
    tally.slowest = tally.slowest.max(start.elapsed());
    if report.ok() {
        tally.harmless += 1;
        return;
    }
    tally.broken += 1;
    let Some((diagnostic, fix)) = first_fix(&report) else {
        tally.nothing += 1;
        if std::env::var_os("SHOW").is_some() {
            let diff: Vec<&str> = source
                .lines()
                .filter(|l| l.contains(" = ") && !l.starts_with("label") && !l.starts_with("alt"))
                .filter(|l| {
                    !l.starts_with("from =") && !l.starts_with("to =") && !l.starts_with("color")
                })
                .collect();
            println!("=== {diff:?}");
            for d in errors(&report) {
                println!("  {} {}", d.code(), d.message);
            }
        }
        let code = errors(&report).next().unwrap().code().to_string();
        *tally
            .unrepaired
            .entry(format!("{code}: nothing offered"))
            .or_default() += 1;
        return;
    };
    let op = fix.edits()[0].op;
    if std::env::var_os("SHOW").is_some() && matches!(op, EditOp::Remove) {
        println!(">>> {}", fix.title());
        for d in errors(&report) {
            println!("  {} {}", d.code(), d.message);
        }
    }
    tally.by[match op {
        EditOp::Set => 0,
        EditOp::Add => 1,
        EditOp::Remove => 2,
    }] += 1;
    let mut text = keeps_its_promise(source, diagnostic, fix);
    if fix.ok() {
        tally.first_ok += 1;
    }
    for round in 1..=6 {
        let report = check(&text);
        if report.ok() {
            tally.repeated_ok += 1;
            tally.rounds += round;
            return;
        }
        let Some((diagnostic, fix)) = first_fix(&report) else {
            break;
        };
        text = keeps_its_promise(&text, diagnostic, fix);
    }
    let code = errors(&check(&text)).next().unwrap().code().to_string();
    *tally
        .unrepaired
        .entry(format!("{code}: left after fixes"))
        .or_default() += 1;
}

#[test]
#[ignore = "a measurement, not a check: run it in release with --nocapture"]
fn measure_seeded_faults() {
    let mut all = figures("gallery/tympan", |_| true);
    all.extend(figures("examples", |_| true));
    all.extend(figures("examples/markdown", |_| true));
    let samples: Vec<Sample> = all
        .iter()
        .map(|(_, source)| Sample::new(source))
        .filter(|s| !s.boxes.is_empty() && s.edges > 0)
        .collect();
    let mut random = Seeded(34);
    let mut total = Tally::default();
    println!("{} figures", samples.len());
    println!("kind | broke | first fix ok | repeated ok | nothing offered | slowest check");
    for (kind, name) in KINDS.iter().enumerate() {
        let mut tally = Tally::default();
        for sample in &samples {
            for _ in 0..5 {
                if let Some(source) = fault(kind, sample, &mut random) {
                    measure(&source, &mut tally);
                }
            }
        }
        println!(
            "{name} | {} (+{} harmless) | {} | {} | {} | {:?} | set/add/remove {:?}",
            tally.broken,
            tally.harmless,
            tally.first_ok,
            tally.repeated_ok,
            tally.nothing,
            tally.slowest,
            tally.by
        );
        println!("    {:?}", tally.unrepaired);
        total.broken += tally.broken;
        total.first_ok += tally.first_ok;
        total.repeated_ok += tally.repeated_ok;
        total.nothing += tally.nothing;
        total.rounds += tally.rounds;
        for (sum, n) in total.by.iter_mut().zip(tally.by) {
            *sum += n;
        }
        total.slowest = total.slowest.max(tally.slowest);
    }
    println!(
        "all | {} | {} | {} | {} | {:?} | rounds when repaired: {} for {}",
        total.broken,
        total.first_ok,
        total.repeated_ok,
        total.nothing,
        total.slowest,
        total.rounds,
        total.repeated_ok
    );
    println!("first fix set/add/remove {:?}", total.by);
}

#[test]
fn an_offset_that_breaks_a_waypoint_is_named_and_corrected() {
    let source = std::fs::read_to_string(root().join("examples/overrides/via.toml"))
        .unwrap()
        .replace("[box.kitchen]\n", "[box.kitchen]\noffset = [300, 90]\n");
    let report = check(&source);
    let found = errors(&report).next().unwrap();
    assert_eq!(found.code().to_string(), "S017");
    assert!(
        found
            .message
            .ends_with("It goes away without box.kitchen.offset = [300, 90]."),
        "{}",
        found.message
    );
    let changed = keeps_its_promise(&source, found, &found.fixes[0]);
    assert!(check(&changed).ok());
}
