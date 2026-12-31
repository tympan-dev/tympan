//! A place a key is written, the witnesses of its keys, and how one is judged.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use tympan_engine::{ArrangeConfig, DataFiles, Options, Want, arrange, run_frames};

/// The files a figure of these places names.
pub struct Files(pub Option<String>);

impl DataFiles for Files {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        match (&self.0, path) {
            (Some(pack), "pack.toml") => Some(pack.as_bytes().to_vec()),
            _ => super::places::file(path).map(|text| text.as_bytes().to_vec()),
        }
    }
}

/// What one side of a witness is held to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The drawing or the report of `after` is not that of `before`, and neither is refused.
    Changes,
    /// `after` is refused at the key, and `before` is not.
    Refused,
    /// As `Changes`, of what `tympan arrange` answers.
    Arranged,
    /// As `Changes`, but `before` may be refused.
    Differs,
    /// `after` is refused somewhere: the value turns the table into another kind.
    Turned,
}

/// One key's witness: the lines that stand in the place without and with it.
#[derive(Clone)]
pub struct Witness {
    key: &'static str,
    kind: Kind,
    before: Option<String>,
    after: String,
    /// Keys the place writes by itself that go on both sides.
    without: Vec<&'static str>,
    /// Text of the figure changed on both sides.
    swap: Vec<(&'static str, &'static str)>,
}

fn witness(key: &'static str, kind: Kind, after: &str) -> Witness {
    Witness {
        key,
        kind,
        before: None,
        after: after.to_owned(),
        without: Vec::new(),
        swap: Vec::new(),
    }
}

/// `after` changes what comes out, against what the place writes by itself.
pub fn w(key: &'static str, after: &str) -> Witness {
    witness(key, Kind::Changes, after)
}

/// `after` is refused at the key.
pub fn no(key: &'static str, after: &str) -> Witness {
    witness(key, Kind::Refused, after)
}

/// `after` changes what comes out, against lines that may themselves be refused.
pub fn differs(key: &'static str, after: &str) -> Witness {
    witness(key, Kind::Differs, after)
}

/// `after` changes what `tympan arrange` answers.
pub fn arranged(key: &'static str, after: &str) -> Witness {
    witness(key, Kind::Arranged, after)
}

impl Witness {
    /// `after` changes the kind of the table, which the keys it has then refuse.
    pub fn refused_elsewhere(key: &'static str, after: &str) -> Witness {
        witness(key, Kind::Turned, after)
    }

    /// Against these lines instead of those the place writes.
    pub fn from(mut self, before: &str) -> Witness {
        self.before = Some(before.to_owned());
        self
    }

    /// Without the lines the place writes for these keys.
    pub fn without(mut self, keys: &[&'static str]) -> Witness {
        self.without.extend(keys);
        self
    }

    /// With `old` of the figure written as `new`.
    pub fn with(mut self, old: &'static str, new: &'static str) -> Witness {
        self.swap.push((old, new));
        self
    }
}

/// A table that takes keys, in a figure.
pub struct Place {
    pub name: &'static str,
    /// The schema's table, when the schema has one for it.
    pub schema: Option<&'static str>,
    /// The figure, with `@` where the lines of the table stand.
    pub figure: String,
    /// Whether the table is written `{ a = 1, b = 2 }`, or a `[x = 1, y = 2]` of a line.
    pub inline: Option<Inline>,
    /// What the table says by itself, by key.
    pub given: Vec<(&'static str, String)>,
    pub witnesses: BTreeMap<&'static str, Witness>,
    /// The figure that imports `pack.toml`, when `figure` is that pack.
    pub importer: Option<String>,
}

/// How the entries of a table on one line are written.
#[derive(Clone, Copy)]
pub enum Inline {
    /// `{ @ }`.
    Braces,
    /// `[@]` at the end of a line of `edges` or `slots`.
    Brackets,
}

impl Place {
    pub fn new(name: &'static str, schema: Option<&'static str>, figure: &str) -> Place {
        assert_eq!(figure.matches('@').count(), 1, "{name}");
        Place {
            name,
            schema,
            figure: figure.to_owned(),
            inline: None,
            given: Vec::new(),
            witnesses: BTreeMap::new(),
            importer: None,
        }
    }

    pub fn of_pack(mut self, importer: &str) -> Place {
        self.importer = Some(importer.to_owned());
        self
    }

    /// The figure and the files of a run of `source`.
    fn run<'a>(&'a self, source: &'a str) -> (&'a str, Files) {
        match &self.importer {
            Some(figure) => (figure, Files(Some(source.to_owned()))),
            None => (source, Files(None)),
        }
    }

    pub fn inline(mut self, how: Inline) -> Place {
        self.inline = Some(how);
        self
    }

    pub fn given(mut self, key: &'static str, line: &str) -> Place {
        self.given.retain(|(given, _)| *given != key);
        self.given.push((key, line.to_owned()));
        self
    }

    /// Adds the witnesses, a later one of a key taking the place of an earlier.
    pub fn takes(mut self, all: impl IntoIterator<Item = Witness>) -> Place {
        for witness in all {
            self.witnesses.insert(witness.key, witness);
        }
        self
    }

    fn source(&self, lines: &[&str], swap: &[(&str, &str)]) -> String {
        let written = match self.inline {
            None => lines.join("\n"),
            Some(how) => {
                let entries: Vec<&str> = lines
                    .iter()
                    .copied()
                    .filter(|line| !line.is_empty() && !line.starts_with('#'))
                    .collect();
                match how {
                    Inline::Braces => entries.join(", "),
                    Inline::Brackets if entries.is_empty() => String::new(),
                    Inline::Brackets => format!("[{}]", entries.join(", ")),
                }
            }
        };
        let mut figure = self.figure.clone();
        for (old, new) in swap {
            assert!(figure.contains(old), "{}: no {old:?} to swap", self.name);
            figure = figure.replacen(old, new, 1);
        }
        match self.inline {
            Some(Inline::Brackets) => figure.replacen("[@]", &written, 1),
            Some(Inline::Braces) | None => figure.replacen('@', &written, 1),
        }
    }

    /// The keys the parser takes here: those it lists at one it does not know.
    pub fn keys(&self) -> Result<BTreeSet<String>, String> {
        let mut lines: Vec<&str> = self.given.iter().map(|(_, l)| l.as_str()).collect();
        lines.push("zz_unknown = 1");
        let source = self.source(&lines, &[]);
        let (figure, files) = self.run(&source);
        let found = match tympan_source::parse_with("f.toml", figure.as_bytes(), &files) {
            Ok(_) => Vec::new(),
            Err(found) => found,
        };
        let listed = found
            .iter()
            .filter(|d| d.message.contains("zz_unknown"))
            .find_map(|d| d.message.split_once("Valid keys: "));
        let Some((_, list)) = listed else {
            return Err(format!(
                "{}: the parser does not say which keys it takes: {:?}\n{source}",
                self.name,
                found.iter().map(|d| &d.message).collect::<Vec<_>>()
            ));
        };
        assert!(!list.contains(" more"), "the list is cut short: {list}");
        Ok(list
            .split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect())
    }

    /// Both sides of a witness, padded to as many lines, so that no line number moves.
    fn sides(&self, witness: &Witness) -> (String, String) {
        let kept: Vec<(&str, &str)> = self
            .given
            .iter()
            .filter(|(key, _)| *key != witness.key && !witness.without.contains(key))
            .map(|(key, line)| (*key, line.as_str()))
            .collect();
        let own = self.given.iter().find(|(key, _)| *key == witness.key);
        let before = witness
            .before
            .clone()
            .or_else(|| own.map(|(_, line)| line.clone()))
            .unwrap_or_default();
        let height = before.lines().count().max(witness.after.lines().count());
        let side = |text: &str| {
            let mut lines: Vec<&str> = kept.iter().map(|(_, line)| *line).collect();
            lines.extend(text.lines());
            lines.resize(kept.len().saturating_add(height), "#");
            self.source(&lines, &witness.swap)
        };
        (side(&before), side(&witness.after))
    }

    /// A comment changes nothing, so that what differs between the sides of a witness is its key.
    pub fn control(&self) -> Result<(), String> {
        let lines: Vec<&str> = self.given.iter().map(|(_, l)| l.as_str()).collect();
        let source = self.source(&lines, &[]);
        let (figure, files) = self.run(&source);
        let longer = format!("# a comment that moves every byte after it\n{figure}");
        let longer_pack = files.0.as_ref().map(|pack| format!("# a comment\n{pack}"));
        let (a, b) = match longer_pack {
            Some(pack) => (seen(figure, &files), seen(figure, &Files(Some(pack)))),
            None => (seen(figure, &files), seen(&longer, &files)),
        };
        // A line number in a message is all that may move.
        if a.all.1 != b.all.1 {
            return Err(format!(
                "{}: a comment changes the drawing\n{source}",
                self.name
            ));
        }
        Ok(())
    }

    pub fn judge(&self, witness: &Witness) -> Result<(), String> {
        let (before, after) = self.sides(witness);
        let name = format!("{}.{}", self.name, witness.key);
        let (a, b) = match witness.kind {
            Kind::Changes | Kind::Refused | Kind::Differs | Kind::Turned => {
                let seen = |source| {
                    let (figure, files) = self.run(source);
                    seen(figure, &files)
                };
                (seen(&before), seen(&after))
            }
            Kind::Arranged => (answered(&before), answered(&after)),
        };
        match witness.kind {
            Kind::Turned if b.refused.is_empty() => {
                return Err(format!("{name}: not refused\n{after}"));
            }
            Kind::Turned => {}
            Kind::Differs if a.all == b.all || !b.refused.is_empty() => {
                return Err(format!("{name}: {:?}\n{after}", b.refused));
            }
            Kind::Differs => {}
            Kind::Changes | Kind::Arranged => {
                for (side, source) in [(&a, &before), (&b, &after)] {
                    if !side.refused.is_empty() {
                        return Err(format!("{name}: refused {:?}\n{source}", side.refused));
                    }
                }
                if a.all == b.all {
                    return Err(format!("{name}: IGNORED, nothing differs\n{after}"));
                }
            }
            Kind::Refused => {
                let at = |path: &str| {
                    path.split(['.', '['])
                        .any(|part| part.trim_end_matches(']') == witness.key)
                };
                let here = |seen: &Seen| seen.refused.iter().any(|(_, path, _)| at(path));
                if !here(&b) {
                    return Err(format!(
                        "{name}: not refused at the key: {:?}\n{after}",
                        b.refused
                    ));
                }
                if here(&a) {
                    return Err(format!(
                        "{name}: refused without it too: {:?}\n{before}",
                        a.refused
                    ));
                }
            }
        }
        Ok(())
    }
}

/// What a run shows of a source.
struct Seen {
    /// The report without places in the source, and every file drawn.
    all: (Value, Vec<Vec<u8>>),
    /// The findings about the source itself: code, path and message.
    refused: Vec<(String, String, String)>,
}

/// Takes out what only says where in the file a thing is written.
fn unplaced(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            for key in ["location", "line", "column", "offset", "span", "fixes"] {
                fields.remove(key);
            }
            fields.values_mut().for_each(unplaced);
        }
        Value::Array(items) => items.iter_mut().for_each(unplaced),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// An SVG names its glyphs after a digest of the source (`t<16 hex>-g0`), which any byte of the
/// source moves: the digest is taken out, so that only what is drawn can differ.
fn undigested(file: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::with_capacity(file.len());
    let mut rest = file.as_slice();
    while let Some((&first, after)) = rest.split_first() {
        out.push(first);
        rest = match after.split_at_checked(16) {
            Some((digest, tail))
                if first == b't'
                    && tail.first() == Some(&b'-')
                    && digest.iter().all(u8::is_ascii_hexdigit) =>
            {
                tail
            }
            Some(_) | None => after,
        };
    }
    out
}

fn read(report: Value, files: Vec<Vec<u8>>) -> Seen {
    let files = files.into_iter().map(undigested).collect();
    let mut report = report;
    let refused = report["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| {
            d["code"]
                .as_str()
                .is_some_and(|c| c.starts_with('S') || c.starts_with('K') || c.starts_with('I'))
        })
        .map(|d| {
            let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
            (
                text(&d["code"]),
                text(&d["subjects"][0]["path"]),
                text(&d["message"]),
            )
        })
        .collect();
    unplaced(&mut report);
    Seen {
        all: (report, files),
        refused,
    }
}

const CHECK: Options<'static> = Options {
    theme: "",
    want: Want::Svg,
    geometry: true,
};

fn seen(source: &str, files: &Files) -> Seen {
    let outcome = run_frames("f.toml", source.as_bytes(), None, files, &CHECK);
    let mut files = outcome.earlier;
    files.extend(outcome.artifact);
    read(serde_json::to_value(&outcome.report).unwrap(), files)
}

fn answered(source: &str) -> Seen {
    let config = ArrangeConfig {
        check: CHECK,
        keep: false,
        dry_run: false,
    };
    let arranged = arrange("f.toml", source.as_bytes(), None, &Files(None), &config);
    let written = arranged.source.map(|s| {
        // The source that comes back holds the line that differs; only its grids are compared.
        let grids: Vec<&str> = s
            .split("areas")
            .skip(1)
            .filter_map(|rest| {
                rest.split("\"\"\"")
                    .nth(1)
                    .or_else(|| rest.split('"').nth(1))
            })
            .collect();
        grids.join(";").into_bytes()
    });
    read(
        serde_json::to_value(&arranged.report).unwrap(),
        written.into_iter().collect(),
    )
}
