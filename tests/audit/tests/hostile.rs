//! Hostile input to the real binary, with a limit on time and on memory: it exits 0, 1 or 2,
//! prints one JSON report, writes no file when it fails and never panics.
//!
//! `AUDIT_SEED` and `AUDIT_MUTANTS` start a longer run by hand; `AUDIT_KEEP` names a directory
//! that receives each input with a fault.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::support::run::{Ran, Scratch, tympan};
use crate::support::{Rng, corpus, generate, parallel, setting};

/// The longest one run may take. The mutants are small; the large inputs below have their own.
const LIMIT: Duration = Duration::from_secs(20);

const TOKENS: &[&str] = &[
    "\"",
    "'",
    "\"\"\"",
    "[",
    "]",
    "[[",
    "]]",
    "{",
    "}",
    "=",
    ".",
    ",",
    "\n",
    "#",
    "\\",
    "\\u0000",
    "\\n",
    "\r",
    "\t",
    "\u{0}",
    "\u{1b}[2J",
    "\u{7f}",
    "\u{feff}",
    "\u{202e}",
    "\u{200d}",
    "e",
    "🦀",
    "漢字",
    "Ω",
    "a\u{301}\u{301}\u{301}",
    "-1",
    "0",
    "1e308",
    "-1e308",
    "nan",
    "inf",
    "9223372036854775807",
    "-9223372036854775808",
    "18446744073709551616",
    "65536",
    "65537",
    "2097151.999",
    "0.0001",
    "0x7fffffff",
    "1_000_000",
    "true",
    "1979-05-27",
    "[[edge]]\n",
    "[[allow]]\n",
    "[figure.target]\nwidth_mm = 1\nmin_pt = 99\n",
    "[box.a]\n",
    "areas = \"a\"\n",
    "from = \"a\"\n",
    "to = \"a\"\n",
    "lane = \"row:999999\"\n",
    "trunk = \"t\"\n",
    "via = [[0, 0], [0, 9]]\n",
    "label_at = 99999999\n",
    "label_offset = [65000, -65000]\n",
    "offset = [-65000, 65000]\n",
    "width = 65536\n",
    "height = 0\n",
    "width = 0\n",
    "gap = 65536\n",
    "padding = 65536\n",
    "from_port = \"e:65535/65535\"\n",
    "to_port = \"n:+65536\"\n",
    "symbol = \"store\"\n",
    "table = '''\nid: integer PK\n... 2 more\n'''\n",
    "id integer PRIMARY KEY\n",
    "code = \"G001\"\nitems = [\"a\"]\nreason = \"x\"\n",
    "kit = \"../..\"\n",
    "theme = \"\"\n",
    ".\n",
    "a a a\n",
];

/// Text to put in a quoted string: valid TOML, awkward to measure or to draw.
const STRINGS: &[&str] = &[
    "",
    " ",
    "\\n",
    "\\n\\n\\n",
    "a\\nb",
    "\\u0000",
    "\\u001b",
    "\\t",
    "\\r",
    "\\\\",
    "\\\"",
    "<svg/onload=x>&amp;]]>",
    "-->",
    "\u{feff}",
    "\u{202e}abc",
    "\u{200b}\u{200b}",
    "\u{a0}",
    "🦀",
    "漢字",
    "Ω",
    "a\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}",
    "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW",
    "figure",
    "edge[0]",
    "../../x",
    "e:1/0",
    "row:0",
    "column:18446744073709551615",
];

/// Keys that make sense under a box or an edge, with extreme values.
const BOX_KEYS: &[&str] = &[
    "width = 65536",
    "height = 0",
    "width = 0",
    "min_width = 30000",
    "min_height = 65535.999",
    "align = \"stretch\"",
    "offset = [-65000, 65000]",
    "symbol = \"screen\"",
    "note = \"n\\nn\"",
];
const EDGE_KEYS: &[&str] = &[
    "lane = \"above\"",
    "lane = \"left\"",
    "lane = \"row:1\"",
    "trunk = \"t\"",
    "from_port = \"e:0/1\"",
    "to_port = \"n:+65536\"",
    "from_port = \"s:-0.001\"",
    "label = \"WWWWWWWWWWWWWWWWWWWWWWWWWWWW\"",
    "label_at = 4096",
    "label_offset = [65000, -65000]",
    "id = \"a\"",
];

/// A change that leaves the file TOML, so that the later stages see it.
fn reshape(rng: &mut Rng, source: &[u8]) -> Vec<u8> {
    let mut lines: Vec<String> = String::from_utf8_lossy(source)
        .lines()
        .map(str::to_owned)
        .collect();
    for _ in 0..1 + rng.below(3) {
        let n = rng.below(lines.len());
        let line = lines[n].clone();
        if line.starts_with("[box.") {
            lines.insert(n + 1, (*rng.pick(BOX_KEYS)).to_owned());
        } else if line == "[[edge]]" {
            lines.insert(n + 1, (*rng.pick(EDGE_KEYS)).to_owned());
        } else if let Some((key, value)) = line.split_once(" = \"")
            && value.ends_with('"')
            && !value.starts_with('"')
        {
            lines[n] = format!("{key} = \"{}\"", rng.pick(STRINGS));
        } else if rng.chance(30) {
            lines.insert(n, line);
        } else {
            lines.remove(n);
        }
        if lines.is_empty() {
            break;
        }
    }
    (lines.join("\n") + "\n").into_bytes()
}

fn mutate(rng: &mut Rng, source: &[u8]) -> Vec<u8> {
    if rng.chance(55) {
        return reshape(rng, source);
    }
    let mut bytes = source.to_vec();
    let most = if rng.chance(60) { 2 } else { 12 };
    for _ in 0..1 + rng.below(most) {
        let at = rng.below(bytes.len() + 1);
        // Line starts are where a whole key or table lands.
        let line = bytes[..at]
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |i| i + 1);
        let end = (at + 1 + rng.below(40)).min(bytes.len());
        match rng.below(8) {
            0 => drop(bytes.drain(at..end.max(at))),
            1 | 2 => drop(bytes.splice(line..line, rng.pick(TOKENS).bytes())),
            3 => drop(bytes.splice(at..at, rng.pick(TOKENS).bytes())),
            4 => {
                let piece = bytes[at..end.max(at)].to_vec();
                let times = if rng.chance(10) {
                    2000
                } else {
                    1 + rng.below(4)
                };
                drop(bytes.splice(at..at, piece.repeat(times)));
            }
            5 => bytes.insert(at, rng.word() as u8),
            6 => {
                // A number becomes another.
                if let Some(start) = (at..bytes.len()).find(|&i| bytes[i].is_ascii_digit()) {
                    drop(bytes.splice(start..start + 1, rng.pick(TOKENS).bytes()));
                }
            }
            _ => {
                if rng.chance(30) {
                    bytes.truncate(at);
                } else {
                    let deep = "[".repeat(1 + rng.below(5000));
                    drop(bytes.splice(at..at, deep.bytes()));
                }
            }
        }
        if bytes.len() > 200_000 {
            bytes.truncate(200_000);
        }
    }
    bytes
}

/// What is wrong with how a run went, or nothing.
fn judge(
    ran: &Ran,
    dir: &Scratch,
    out: Option<&str>,
    kept: Option<&[u8]>,
    deny: bool,
) -> Vec<String> {
    let mut faults = Vec::new();
    if ran.timed_out {
        return vec![format!("ran past {:?}", ran.took)];
    }
    let Some(status @ (0..=2)) = ran.status else {
        let said = String::from_utf8_lossy(&ran.stderr);
        return vec![format!("ended with {:?}: {said}", ran.status)];
    };
    if !ran.stderr.is_empty() {
        faults.push(format!("stderr: {}", String::from_utf8_lossy(&ran.stderr)));
    }
    let report: serde_json::Value = match serde_json::from_slice(&ran.stdout) {
        Ok(report) => report,
        Err(error) => {
            faults.push(format!("stdout is not one JSON value: {error}"));
            return faults;
        }
    };
    if report["schema"] != "tympan.report/v1" {
        faults.push("not a report".to_owned());
    }
    // A figure that passed with warnings still fails a run that denies them.
    let warned = report["counts"]["warning"].as_u64().is_some_and(|n| n > 0);
    let denied = deny && warned && status == 1;
    if report["ok"].as_bool() != Some(status == 0 || denied) {
        faults.push(format!("exit {status} with ok = {}", report["ok"]));
    }
    // A panic is caught and reported; it is still a panic.
    if let Some(found) = report["diagnostics"].as_array() {
        for d in found {
            let message = d["message"].as_str().unwrap_or_default();
            if message.contains("internal error, which is a bug") {
                faults.push(format!("panic: {message}"));
            }
        }
    }
    let mut expected = vec!["figure.toml".to_owned()];
    if let Some(out) = out {
        let written = std::fs::read(dir.0.join(out)).ok();
        if status == 0 {
            expected.push(out.to_owned());
        } else if written.as_deref() != kept {
            faults.push("a failed run changed the output".to_owned());
        } else if kept.is_some() {
            expected.push(out.to_owned());
        }
    }
    expected.sort();
    if dir.files() != expected {
        faults.push(format!(
            "files left: {:?}, expected {expected:?}",
            dir.files()
        ));
    }
    faults
}

/// Runs one input, returning its status and what was wrong.
fn feed(
    name: &str,
    source: &[u8],
    out: Option<&str>,
    options: &[&str],
    there: bool,
    limit: Duration,
) -> (Option<i32>, Vec<String>) {
    let dir = Scratch::new(name);
    std::fs::write(dir.0.join("figure.toml"), source).expect("the input");
    let kept: Option<&[u8]> = (there && out.is_some()).then_some(b"as it was");
    if let (Some(out), Some(kept)) = (out, kept) {
        std::fs::write(dir.0.join(out), kept).expect("the old output");
    }
    let mut arguments = match out {
        Some(out) => vec!["render", "figure.toml", "-o", out],
        None => vec!["check", "figure.toml"],
    };
    arguments.extend_from_slice(options);
    let ran = tympan(&dir.0, &arguments, limit, &[]);
    let faults = judge(
        &ran,
        &dir,
        out,
        kept,
        arguments.contains(&"--deny-warnings"),
    );
    (ran.status, faults)
}

const FORMS: &[(Option<&str>, &[&str])] = &[
    (None, &[]),
    (None, &["--geometry"]),
    (Some("o.svg"), &[]),
    (Some("o.svg"), &["--snap-width", "300"]),
    (Some("o.svg"), &["--snap-width", "1"]),
    (Some("o.svg"), &["--deny-warnings"]),
    (Some("o.png"), &[]),
    (Some("o.png"), &["--width", "200", "--scale", "3"]),
    (
        Some("o.png"),
        &["--width", "4294967295", "--scale", "4294967295"],
    ),
    (Some("o.png"), &["--width", "0"]),
    (Some("o.gif"), &["--width", "160"]),
];

#[test]
fn mutated_figures_are_reported_and_nothing_else() {
    let seed = setting("AUDIT_SEED", 28);
    let count = setting("AUDIT_MUTANTS", 6000) as usize;
    let mut sources: Vec<Vec<u8>> = corpus().into_iter().map(|(_, s)| s).collect();
    sources.extend((0..40).map(|i| generate::numbered(seed, i).into_bytes()));
    sources.extend((0..20).map(|i| generate::tabled(seed, i).into_bytes()));
    let ran = parallel(count, |i| {
        let rng = &mut Rng(Rng(seed ^ 0x686f_7374).word().wrapping_add(i as u64));
        let from = rng.below(sources.len());
        let source = mutate(rng, &sources[from]);
        // Mostly the cheap forms; a picture now and then.
        let form = if rng.chance(85) {
            rng.below(4)
        } else {
            rng.below(FORMS.len())
        };
        let (out, options) = FORMS[form];
        let there = rng.chance(30);
        let (status, faults) = feed(&format!("mutant-{i}"), &source, out, options, there, LIMIT);
        if !faults.is_empty()
            && let Some(keep) = std::env::var_os("AUDIT_KEEP")
        {
            let file = std::path::Path::new(&keep).join(format!("mutant-{seed}-{i}.toml"));
            std::fs::write(file, &source).expect("a kept input");
        }
        (status, faults)
    });
    let mut statuses: BTreeMap<Option<i32>, usize> = BTreeMap::new();
    let mut report = String::new();
    for (i, (status, faults)) in ran.iter().enumerate() {
        *statuses.entry(*status).or_default() += 1;
        for fault in faults {
            report.push_str(&format!("mutant {i}: {fault}\n"));
        }
    }
    println!("seed {seed}: {count} mutants, exits {statuses:?}");
    assert!(
        report.is_empty(),
        "seed {seed}\n{}",
        &report[..report.len().min(4000)]
    );
    assert!(
        statuses.len() == 3,
        "the mutants no longer reach every exit: {statuses:?}"
    );
}

const MARKDOWN: &[&str] = &[
    "<!-- tympan: figure.toml -->",
    "<!-- /tympan -->",
    "<!-- tympan: figure.toml format=png width=200 -->",
    "<!-- tympan: figure.toml format=png width=4294967295 scale=4294967295 -->",
    "<!-- tympan: ../figure.toml -->",
    "<!-- tympan: /etc/passwd -->",
    "<!-- tympan: figure.toml kit=.. -->",
    "<!-- tympan: missing.toml -->",
    "<!-- tympan:",
    "-->",
    "```",
    "~~~",
    "<picture>",
    "</picture>",
    "text",
    "",
    "    ",
    "> ",
    "<!--",
    "\u{feff}",
    "\u{0}",
    "\r",
];

/// `md check` and `md render` on Markdown of random lines: one report, and a run that fails
/// writes nothing.
#[test]
fn hostile_markdown_is_reported_and_nothing_else() {
    let seed = setting("AUDIT_SEED", 28);
    let count = setting("AUDIT_MARKDOWN", 300) as usize;
    let sources = corpus();
    let ran = parallel(count, |i| {
        let rng = &mut Rng(Rng(seed ^ 0x6d64).word().wrapping_add(i as u64));
        let mut page = String::new();
        for _ in 0..1 + rng.below(9) {
            page.push_str(rng.pick(MARKDOWN));
            page.push_str(if rng.chance(85) { "\n" } else { " " });
        }
        let from = rng.below(sources.len());
        let mut source = sources[from].1.clone();
        if rng.chance(30) {
            source = mutate(rng, &source);
        }
        let dir = Scratch::new(&format!("md-{i}"));
        std::fs::write(dir.0.join("figure.toml"), &source).expect("a figure");
        std::fs::write(dir.0.join("page.md"), &page).expect("a page");
        let command = if rng.chance(70) { "render" } else { "check" };
        let ran = tympan(&dir.0, &["md", command, "page.md"], LIMIT, &[]);
        let mut faults = Vec::new();
        if ran.timed_out || !matches!(ran.status, Some(0..=2)) || !ran.stderr.is_empty() {
            faults.push(format!(
                "ended {:?} after {:?}: {}",
                ran.status,
                ran.took,
                String::from_utf8_lossy(&ran.stderr)
            ));
        }
        match serde_json::from_slice::<serde_json::Value>(&ran.stdout) {
            Ok(report) => {
                if report["ok"].as_bool() != Some(ran.status == Some(0)) {
                    faults.push(format!("exit {:?} with ok = {}", ran.status, report["ok"]));
                }
                if report.to_string().contains("which is a bug") {
                    faults.push(format!("panic: {report}"));
                }
            }
            Err(error) => faults.push(format!("stdout is not one JSON value: {error}")),
        }
        // A page with one marker at most, whose figure did not pass, is left as it was. (A
        // figure that passes is written even beside a fault of the page: export RFC.)
        let passed = serde_json::from_slice::<serde_json::Value>(&ran.stdout)
            .is_ok_and(|r| r["files"][0]["figures"][0]["report"]["ok"] == true);
        if page.matches("<!-- tympan:").count() <= 1 && !passed {
            let kept = std::fs::read(dir.0.join("page.md")).expect("the page");
            if kept != page.as_bytes() || dir.files() != ["figure.toml", "page.md"] {
                faults.push(format!(
                    "a failed figure wrote: {:?} for {page:?}",
                    dir.files()
                ));
            }
        }
        if dir.files().iter().any(|f| f.ends_with(".tmp")) {
            faults.push(format!("files left: {:?}", dir.files()));
        }
        (ran.status, faults)
    });
    let mut statuses: BTreeMap<Option<i32>, usize> = BTreeMap::new();
    let mut report = String::new();
    for (i, (status, faults)) in ran.iter().enumerate() {
        *statuses.entry(*status).or_default() += 1;
        for fault in faults {
            report.push_str(&format!("page {i}: {fault}\n"));
        }
    }
    println!("seed {seed}: {count} Markdown pages, exits {statuses:?}");
    assert!(
        report.is_empty(),
        "seed {seed}\n{}",
        &report[..report.len().min(4000)]
    );
}

/// A grid of `boxes`, eight to a row, with `edges` between random pairs.
fn crowded(boxes: usize, edges: usize) -> String {
    let mut out = String::from("[figure]\nareas = \"\"\"\n");
    for row in 0..boxes.div_ceil(8) {
        let cells: Vec<String> = (row * 8..row * 8 + 8)
            .map(|i| {
                if i < boxes {
                    format!("b{i}")
                } else {
                    ".".to_owned()
                }
            })
            .collect();
        out.push_str(&(cells.join(" ") + "\n"));
    }
    out.push_str("\"\"\"\n");
    for i in 0..boxes {
        out.push_str(&format!("[box.b{i}]\nlabel = \"x\"\n"));
    }
    let rng = &mut Rng(1);
    for _ in 0..edges {
        out.push_str(&format!(
            "[[edge]]\nfrom = \"b{}\"\nto = \"b{}\"\n",
            rng.below(boxes),
            rng.below(boxes)
        ));
    }
    out
}

fn nested(depth: usize) -> String {
    let mut out = String::from("[figure]\nareas = \"b0\"\n");
    for i in 0..depth {
        out.push_str(&format!(
            "[box.b{i}]\nlabel = \"x\"\nareas = \"b{}\"\n",
            i + 1
        ));
    }
    out.push_str(&format!("[box.b{depth}]\nlabel = \"x\"\n"));
    out
}

fn one_box(line: &str) -> String {
    format!("[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"x\"\n{line}\n[box.b]\nlabel = \"y\"\n")
}

/// Inputs built to be large or deep, each of which has to end well.
#[test]
fn large_and_deep_inputs_end_within_limits() {
    let label = |text: String| format!("[figure]\nareas = \"a\"\n[box.a]\nlabel = \"{text}\"\n");
    let mut inputs: Vec<(String, Vec<u8>)> = vec![
        ("empty".into(), Vec::new()),
        ("not UTF-8".into(), vec![0xff, 0xfe, 0x00, 0x80]),
        ("two megabytes".into(), vec![b'#'; 2 << 20]),
        ("brackets".into(), "[".repeat(1 << 20).into_bytes()),
        (
            "braces".into(),
            format!("a = {}", "{a=".repeat(100_000)).into_bytes(),
        ),
        (
            "dots".into(),
            format!("{}a = 1", "a.".repeat(100_000)).into_bytes(),
        ),
        ("nesting 4000".into(), nested(4000).into_bytes()),
        ("nesting 32".into(), nested(32).into_bytes()),
        ("boxes past the most".into(), crowded(4200, 0).into_bytes()),
        ("boxes 2000".into(), crowded(2000, 0).into_bytes()),
        ("edges past the most".into(), crowded(2, 3000).into_bytes()),
        ("edges 30".into(), crowded(16, 30).into_bytes()),
        ("long label".into(), label("W".repeat(900_000)).into_bytes()),
        (
            "many lines".into(),
            label("W\\n".repeat(200_000)).into_bytes(),
        ),
        (
            "stacked marks".into(),
            label(format!("a{}", "\u{301}".repeat(100_000))).into_bytes(),
        ),
        (
            "wide areas".into(),
            format!(
                "[figure]\nareas = \"{}\"\n[box.a]\nlabel = \"x\"\n",
                "a ".repeat(100_000)
            )
            .into_bytes(),
        ),
    ];
    for key in ["width", "height", "min_width"] {
        for value in ["65536", "65535.999", "2097151.999", "1e300", "-1", "0"] {
            inputs.push((
                format!("{key} {value}"),
                one_box(&format!("{key} = {value}")).into_bytes(),
            ));
        }
    }
    let ran = parallel(inputs.len(), |i| {
        let (name, source) = &inputs[i];
        let mut faults = Vec::new();
        for (form, (out, options)) in [(None, &[][..]), (Some("o.png"), &[][..])]
            .into_iter()
            .enumerate()
        {
            let limit = Duration::from_secs(60);
            let (_, found) = feed(
                &format!("large-{i}-{form}"),
                source,
                out,
                options,
                false,
                limit,
            );
            faults.extend(found.into_iter().map(|f| format!("{name}: {f}")));
        }
        faults
    });
    let faults: Vec<String> = ran.into_iter().flatten().collect();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// Many long labels that a fix might break into lines (#329): 400 boxes, so that each run costs
/// much. Choosing what to break has to cost little, whether the figure fails, with one label in
/// a box too narrow for it, or passes and is only warned of small type. The limit is far under
/// what breaking every label took, and far over what it takes.
#[test]
fn many_long_labels_are_answered_soon() {
    let boxes = |words: usize| {
        let label = format!("label = \"{}x\"", "lorem ".repeat(words));
        crowded(400, 0).replace("label = \"x\"", &label)
    };
    let narrow = |words| boxes(words).replacen("[box.b1]", "width = 120\n[box.b1]", 1);
    // Sixty spaces are past what is broken, forty within it.
    let inputs = [
        ("one too narrow", narrow(60)),
        ("one too narrow, shorter", narrow(40)),
        ("small on a page", boxes(60)),
        ("small on a page, shorter", boxes(40)),
        ("small on a page, within reach", boxes(8)),
    ];
    for (i, (name, source)) in inputs.iter().enumerate() {
        let limit = Duration::from_secs(20);
        let (_, faults) = feed(
            &format!("labels-{i}"),
            source.as_bytes(),
            None,
            &[],
            false,
            limit,
        );
        assert!(faults.is_empty(), "{name}: {}", faults.join("\n"));
    }
}

/// A plan with the most arrows there may be (#326), far too tangled to draw: 400 items in 24
/// lanes, each after two that ended long ago. All the searching of a figure comes out of one
/// budget, so the answer is a refusal in a bounded time.
#[test]
fn a_tangled_timeline_of_400_arrows_is_answered() {
    let rng = &mut Rng(1);
    let day = |n: usize| format!("2027-{:02}-{:02}", 1 + n / 28, 1 + n % 28);
    let mut spans = String::new();
    let (mut free, mut ends) = ([0_usize; 24], Vec::new());
    let mut arrows = 0;
    for i in 0..400 {
        let from = free[i % 24] + rng.below(3);
        let to = from + 1 + rng.below(3);
        let before: Vec<String> = (0..2)
            .map(|_| rng.below(ends.len().max(1)))
            .filter(|&e| arrows < 400 && ends.get(e).is_some_and(|&end| end <= from))
            .map(|e| format!("\"i{e}\""))
            .collect();
        let before = if before.len() == 2 && before[0] == before[1] {
            &before[..1]
        } else {
            &before[..]
        };
        arrows += before.len();
        spans.push_str(&format!(
            "  {{ id = \"i{i}\", lane = \"lane {}\", label = \"x\", from = \"{}\", to = \"{}\", \
             after = [{}] }},\n",
            i % 24,
            day(from),
            day(to - 1),
            before.join(", ")
        ));
        free[i % 24] = to;
        ends.push(to);
    }
    let lanes: Vec<String> = (0..24).map(|n| format!("\"lane {n}\"")).collect();
    let source = format!(
        "[figure]\ntitle = \"Plan\"\nalt = \"a\"\n[chart.c]\nkind = \"timeline\"\n\
         lanes = [{}]\nsize = [2000, 8000]\nspans = [\n{spans}]\n",
        lanes.join(", ")
    );
    let limit = Duration::from_secs(120);
    let (_, faults) = feed(
        "tangled-timeline",
        source.as_bytes(),
        None,
        &[],
        false,
        limit,
    );
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// Paths that are not a figure or a place to write one.
#[test]
fn odd_paths_and_arguments_are_reported() {
    let dir = Scratch::new("paths");
    std::fs::write(dir.0.join("figure.toml"), one_box("")).expect("a figure");
    std::fs::create_dir(dir.0.join("d.svg")).expect("a directory");
    let cases: &[&[&str]] = &[
        &[],
        &["render"],
        &["check", "missing.toml"],
        &["check", "d.svg"],
        &["check", "/dev/zero"],
        &["check", "figure.toml", "extra"],
        &["render", "figure.toml", "-o", "d.svg"],
        &["render", "figure.toml", "-o", "no/such/o.svg"],
        &["render", "figure.toml", "-o", "figure.toml"],
        &["render", "figure.toml", "-o", "o.jpg"],
        &["render", "figure.toml", "-o", ""],
        &["render", "figure.toml", "-o", "o.svg", "--theme", "../x"],
        &[
            "render",
            "figure.toml",
            "-o",
            "o.svg",
            "--kit",
            "figure.toml",
        ],
        &["render", "figure.toml", "-o", "o.svg", "--kit", "."],
        &["render", "figure.toml", "-o", "o.png", "--width", "-1"],
        &["check", "figure.toml", "--format", "yaml"],
        &["explain", "Z999"],
    ];
    for arguments in cases {
        let ran = tympan(&dir.0, arguments, LIMIT, &[]);
        assert!(!ran.timed_out, "{arguments:?}");
        assert_eq!(ran.status, Some(2), "{arguments:?}");
        let report: serde_json::Value =
            serde_json::from_slice(&ran.stdout).unwrap_or_else(|e| panic!("{arguments:?}: {e}"));
        assert_eq!(report["ok"], false, "{arguments:?}");
        assert_eq!(dir.files(), ["d.svg", "figure.toml"], "{arguments:?}");
    }
    assert_eq!(
        std::fs::read(dir.0.join("figure.toml")).expect("kept"),
        one_box("").into_bytes()
    );
}
