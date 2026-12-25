//! Every example of `docs/guide.md` and of its topics is run with the real binary, so the guide
//! cannot go stale.
//!
//! The fenced blocks of each file, in order, are one session in an empty directory:
//!
//! * ` ```toml NAME ` and ` ```markdown NAME ` write a file.
//! * ` ```toml into NAME ` changes a figure: each key replaces that key of the same table, or is
//!   added to it; an `[[edge]]` is the one with the same `from` and `to`.
//! * ` ```console ` runs each `$` line. What follows a command is its whole output; a command
//!   with none shown must succeed.
//! * ` ```json NAME ` is part of the report of `check NAME`.
//!
//! Any other kind of block is an error. The directory holds one file more, `board/Board.ttf`, a
//! font.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

const GUIDE: &str = include_str!("../../../docs/guide.md");

/// The main guide and each topic: the name that prints it, its text and the most lines it has.
const PARTS: [(&str, &str, usize); 10] = [
    ("", GUIDE, 270),
    ("charts", include_str!("../../../docs/guide/charts.md"), 150),
    ("frames", include_str!("../../../docs/guide/frames.md"), 150),
    ("kit", include_str!("../../../docs/guide/kit.md"), 150),
    ("math", include_str!("../../../docs/guide/math.md"), 150),
    ("plan", include_str!("../../../docs/guide/plan.md"), 150),
    (
        "recipes",
        include_str!("../../../docs/guide/recipes.md"),
        150,
    ),
    (
        "sequence",
        include_str!("../../../docs/guide/sequence.md"),
        150,
    ),
    (
        "timelines",
        include_str!("../../../docs/guide/timelines.md"),
        150,
    ),
    ("trees", include_str!("../../../docs/guide/trees.md"), 150),
];

struct Block {
    info: &'static str,
    body: String,
    line: usize,
}

fn blocks(text: &'static str) -> Vec<Block> {
    let mut found = Vec::new();
    let mut open: Option<Block> = None;
    for (n, line) in text.lines().enumerate() {
        match (&mut open, line.strip_prefix("```")) {
            (None, Some(info)) => {
                open = Some(Block {
                    info,
                    body: String::new(),
                    line: n + 1,
                });
            }
            (Some(_), Some("")) => found.extend(open.take()),
            (Some(block), _) => {
                block.body.push_str(line);
                block.body.push('\n');
            }
            (None, None) => {}
        }
    }
    assert!(open.is_none(), "an unclosed block");
    found
}

/// The tables of a figure as written: each its header and its entries, an entry with all its
/// lines.
fn tables(text: &str) -> Vec<(String, Vec<String>)> {
    let mut found = vec![(String::new(), Vec::<String>::new())];
    let mut quoted = false;
    for line in text.lines().filter(|l| !l.is_empty()) {
        let entries = &mut found.last_mut().unwrap().1;
        if quoted {
            let entry = entries.last_mut().unwrap();
            entry.push('\n');
            entry.push_str(line);
        } else if line.starts_with('[') {
            found.push((line.to_owned(), Vec::new()));
            continue;
        } else {
            entries.push(line.to_owned());
        }
        quoted ^= line.matches("\"\"\"").count() % 2 == 1;
    }
    found
}

fn key(entry: &str) -> &str {
    entry.split('=').next().unwrap().trim()
}

fn merged(figure: &str, change: &str) -> String {
    let mut whole = tables(figure);
    for (header, entries) in tables(change) {
        if header.is_empty() {
            assert!(entries.is_empty(), "keys need a table");
            continue;
        }
        let ends = |all: &[String]| -> Vec<String> {
            all.iter()
                .filter(|e| matches!(key(e), "from" | "to"))
                .cloned()
                .collect()
        };
        let at = whole
            .iter()
            .position(|(h, e)| *h == header && (header != "[[edge]]" || ends(e) == ends(&entries)));
        let Some(at) = at else {
            whole.push((header, entries));
            continue;
        };
        let into = &mut whole[at].1;
        for entry in entries {
            match into.iter_mut().find(|e| key(e) == key(&entry)) {
                Some(old) => *old = entry,
                None => into.push(entry),
            }
        }
    }
    whole
        .into_iter()
        .map(|(header, entries)| format!("{header}\n{}\n\n", entries.join("\n")))
        .collect()
}

/// Whether everything of `part` is in `whole`; an array's entries are matched in order.
fn within(part: &Value, whole: &Value) -> bool {
    match (part, whole) {
        (Value::Object(part), Value::Object(whole)) => part
            .iter()
            .all(|(k, v)| whole.get(k).is_some_and(|w| within(v, w))),
        (Value::Array(part), Value::Array(whole)) => {
            part.len() <= whole.len() && part.iter().zip(whole).all(|(p, w)| within(p, w))
        }
        _ => part == whole,
    }
}

fn tympan(dir: &Path, arguments: &[&str], input: Option<&str>) -> (bool, String) {
    let stdin = input.map_or_else(Stdio::null, |file| {
        Stdio::from(fs::File::open(dir.join(file)).unwrap())
    });
    let output = Command::new(env!("CARGO_BIN_EXE_tympan"))
        .args(arguments)
        .current_dir(dir)
        .stdin(stdin)
        .output()
        .unwrap();
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
    )
}

/// Runs one `$` line and compares what it printed with `shown`.
fn run(dir: &Path, command: &str, shown: &str, line: usize) {
    let (command, input) = match command.split_once(" < ") {
        Some((command, file)) => (command, Some(file)),
        None => (command, None),
    };
    let words: Vec<&str> = command.split_whitespace().collect();
    match words.split_first() {
        Some((&"cp", [from, to])) => {
            fs::copy(dir.join(from), dir.join(to)).unwrap();
        }
        Some((&"tympan", arguments)) => {
            let (succeeded, printed) = tympan(dir, arguments, input);
            if shown.is_empty() {
                assert!(succeeded, "line {line}: {command}\n{printed}");
            } else {
                assert_eq!(
                    printed.trim_end(),
                    shown.trim_end(),
                    "line {line}: {command}"
                );
            }
        }
        _ => panic!("line {line}: the test cannot run {command}"),
    }
}

#[test]
fn every_example_of_the_guide_is_as_it_says() {
    for (topic, text, _) in PARTS {
        session(&format!("guide-{topic}"), text);
    }
}

/// Runs the blocks of one file.
fn session(name: &str, text: &'static str) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(dir.join("board")).unwrap();
    // The font of the app that the topic on plans speaks of.
    let font = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../kits/tympan/fonts/SpaceGrotesk-Variable.ttf");
    fs::copy(font, dir.join("board/Board.ttf")).unwrap();
    let found = blocks(text);
    assert!(!found.is_empty(), "{name} has no example");
    for block in found {
        let Block { info, body, line } = block;
        let words: Vec<&str> = info.split(' ').collect();
        match words.as_slice() {
            ["toml", "into", name] => {
                let path = dir.join(name);
                let changed = merged(&fs::read_to_string(&path).unwrap(), &body);
                fs::write(path, changed).unwrap();
            }
            ["toml" | "markdown", name] => {
                let path = dir.join(name);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, &body).unwrap();
            }
            ["console"] => {
                let mut commands: Vec<(&str, String)> = Vec::new();
                for text in body.lines() {
                    if let Some(command) = text.strip_prefix("$ ") {
                        commands.push((command, String::new()));
                    } else {
                        let shown = &mut commands.last_mut().expect("output of no command").1;
                        shown.push_str(text);
                        shown.push('\n');
                    }
                }
                for (command, shown) in commands {
                    run(&dir, command, &shown, line);
                }
            }
            ["json", name] => {
                let (_, printed) = tympan(&dir, &["check", name], None);
                let report: Value = serde_json::from_str(&printed).unwrap();
                let part: Value = serde_json::from_str(&body).unwrap();
                assert!(within(&part, &report), "line {line}:\n{printed}");
            }
            _ => panic!("line {line}: a block the test cannot run: ```{info}"),
        }
    }
}

/// Each part is loaded whole into an agent's context, so it stays short.
#[test]
fn every_part_of_the_guide_is_short_enough_to_load_whole() {
    for (topic, text, most) in PARTS {
        let lines = text.lines().count();
        assert!(lines <= most, "{topic}: {lines} lines");
    }
}

/// The keys an unknown key is answered with are all in the guide.
#[test]
fn the_guide_names_every_key() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("guide-keys");
    fs::create_dir_all(&dir).unwrap();
    let figure = "[figure]\nareas = \"a b\"\nzz = 1\n[box.a]\nlabel = \"A\"\nzz = 1\n\
                  [box.b]\nlabel = \"B\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\nzz = 1\n";
    fs::write(dir.join("keys.toml"), figure).unwrap();
    let (_, printed) = tympan(&dir, &["check", "keys.toml"], None);
    let report: Value = serde_json::from_str(&printed).unwrap();
    let mut asked = 0;
    for diagnostic in report["diagnostics"].as_array().unwrap() {
        let message = diagnostic["message"].as_str().unwrap();
        let (_, valid) = message.split_once("Valid keys: ").unwrap();
        for key in valid.split('`').skip(1).step_by(2) {
            assert!(GUIDE.contains(&format!("`{key}`")), "{key}");
            asked += 1;
        }
    }
    assert!(asked > 30, "{asked}");
}

#[test]
fn the_binary_prints_each_part_and_the_main_guide_names_the_topics() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    for (topic, text, _) in PARTS {
        let command = format!("guide {topic}");
        let arguments: Vec<&str> = command.split_whitespace().collect();
        let (succeeded, printed) = tympan(here, &arguments, None);
        assert!(succeeded && printed == text, "{topic}");
        assert!(GUIDE.contains(&format!("`tympan {}`", command.trim_end())) || topic.is_empty());
    }
    let (succeeded, printed) = tympan(here, &["guide", "nothing"], None);
    assert!(
        !succeeded
            && printed.contains(
                "Topics: charts, frames, kit, math, plan, recipes, sequence, timelines, trees."
            ),
        "{printed}"
    );
}

/// What a plan claims is said in the same words wherever it is said.
#[test]
fn the_topic_on_plans_repeats_the_claims_of_the_rfc() {
    let rfc = include_str!("../../../docs/rfcs/2026-12-24-drawing-plan.md");
    let guide = include_str!("../../../docs/guide/plan.md");
    let quoted = |text: &str| -> Vec<String> {
        let lines = text.lines().filter(|l| l.starts_with('>'));
        lines.map(str::to_owned).collect()
    };
    let claims = quoted(rfc);
    assert!(claims.len() > 10 && claims == quoted(guide));
}
