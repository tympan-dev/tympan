//! `kit check`: a kit read alone. Every theme is resolved, every colour is measured against what
//! it is painted on, and a specimen figure that uses everything the kit has is drawn and checked
//! like any figure ([kit format, "`tympan kit check DIR`"]).
//!
//! [kit format, "`tympan kit check DIR`"]: https://github.com/tympan-dev/tympan/blob/main/docs/spec/kit.md#tympan-kit-check-dir

use std::collections::BTreeSet;
use std::fmt::Write as _;

use tympan_model::chart::DataFiles;
use tympan_model::diag::{Code, Diagnostic, Subject};
use tympan_model::kit::{ColorRole, Kit, Rgb8};

use crate::contrast::{LARGE, hex, ratio};
use crate::embed::{Embedded, embed};
use crate::{KitFiles, Want};

/// The name of the specimen where no other is given.
pub const SPECIMEN: &str = "specimen.toml";

/// The most boxes of the specimen in one row.
const COLUMNS: usize = 4;

/// The role that charts draw gridlines from: its line is meant to be faint.
const GRIDLINES: &str = "panel";

/// The specimen's source, and what it draws.
pub struct Checked {
    /// The specimen figure, which the report's lines point into.
    pub source: String,
    /// The report of every theme, and the specimen drawn in each.
    pub drawn: Embedded,
}

/// A specimen reads nothing beside itself.
struct Alone;

impl DataFiles for Alone {
    fn read(&self, _path: &str) -> Option<Vec<u8>> {
        None
    }
}

/// Reads the kit of `files` alone and draws its specimen, named `name`, in every theme.
#[must_use]
pub fn check(name: &str, files: &dyn KitFiles, want: Want) -> Checked {
    let mut themes = tympan_kit::themes(files);
    if themes.is_empty() {
        themes.push("light".to_owned());
    }
    let kits: Vec<Kit> = themes
        .iter()
        .filter_map(|theme| tympan_kit::resolve(files, theme).ok())
        .collect();
    // A kit with a fault is drawn on the least figure, which reports every fault of it.
    let source = kits.first().map_or_else(
        || "[figure]\nareas = \"a\"\n\n[box.a]\nlabel = \"specimen\"\n".to_owned(),
        specimen,
    );
    let wanted: Vec<&str> = themes.iter().map(String::as_str).collect();
    let mut drawn = embed(
        name,
        source.as_bytes(),
        Some(files),
        &Alone,
        &wanted,
        want,
        false,
    );
    let mut pairs = BTreeSet::new();
    for kit in &kits {
        let found = colours(kit, &files.name_of(tympan_kit::KIT_FILE), &mut pairs);
        drawn.report.add_warnings(&found, &kit.theme);
    }
    // The specimen's own W002 says again, of a box, what was said of the kit.
    drawn.report.retain_warnings(|d| {
        d.code() != Code::W002
            || d.subjects.iter().any(|s| s.id.is_none())
            || !pairs.iter().any(|pair| d.message.contains(pair.as_str()))
    });
    Checked { source, drawn }
}

/// W002 for every colour of one theme that reads too faintly on what it is painted on. The
/// pairs that are reported are added to `pairs`, as `#rrggbb on #rrggbb`.
fn colours(kit: &Kit, file: &str, pairs: &mut BTreeSet<String>) -> Vec<Diagnostic> {
    let theme = kit.theme.as_str();
    let text_least = if kit.text.label.size >= LARGE {
        300
    } else {
        450
    };
    let paper = kit.paper;
    let mut found = Vec::new();
    let mut measure = |path: String, what: &str, on: (Rgb8, Rgb8), least: u64| {
        let have = ratio(on.0, on.1);
        if have >= least {
            return;
        }
        let pair = format!("{} on {}", hex(on.0), hex(on.1));
        let message = format!(
            "{what} is {pair}, a contrast of {}.{:02} to 1 in the {theme} theme; it needs {}.{}.",
            have.saturating_div(100),
            have.checked_rem(100).unwrap_or_default(),
            least.saturating_div(100),
            least.checked_rem(100).unwrap_or_default() / 10,
        );
        pairs.insert(pair);
        let mut diagnostic = Diagnostic::new(Code::W002, message);
        diagnostic.subjects.push(Subject {
            id: None,
            path: Some(path),
            file: file.to_owned(),
            location: None,
        });
        found.push(diagnostic);
    };
    let base = format!("theme.{theme}");
    measure(
        format!("{base}.ink"),
        "`ink` on paper",
        (kit.ink, paper),
        text_least,
    );
    measure(
        format!("{base}.muted"),
        "`muted` on paper",
        (kit.muted, paper),
        450,
    );
    for (name, role) in &kit.colors {
        let name = name.as_str();
        let path = format!("{base}.color.{name}");
        let ColorRole {
            fill,
            line,
            text,
            solid,
        } = *role;
        measure(
            format!("{path}.text"),
            &format!("The text of `{name}` on its fill"),
            (text, fill),
            text_least,
        );
        measure(
            format!("{path}.text"),
            &format!("The text of `{name}` on paper"),
            (text, paper),
            text_least,
        );
        measure(
            format!("{path}.solid"),
            &format!("Paper on the solid of `{name}`"),
            (paper, solid),
            text_least,
        );
        if name != GRIDLINES {
            measure(
                format!("{path}.line"),
                &format!("The line of `{name}` on paper"),
                (line, paper),
                300,
            );
        }
    }
    found
}

/// One row of the specimen's grid, cells left empty on the right.
fn row(areas: &mut String, cells: &[String]) {
    let mut all: Vec<&str> = cells.iter().map(String::as_str).collect();
    all.resize(COLUMNS, ".");
    let _ = writeln!(areas, "{}", all.join(" "));
}

/// A figure that uses every colour, box style, text role, symbol and edge style of the kit.
fn specimen(kit: &Kit) -> String {
    // Each box: its id and its keys.
    let mut boxes: Vec<(String, String)> = Vec::new();
    let mut add = |kind: &str, at: usize, keys: String| {
        boxes.push((format!("{kind}{at}"), keys));
    };
    for (n, name) in kit.colors.keys().enumerate() {
        add(
            "c",
            n,
            format!("label = \"{name}\"\nnote = \"a note\"\ncolor = \"{name}\"\n"),
        );
    }
    let styles = kit
        .box_styles
        .keys()
        .filter(|n| !matches!(n.as_str(), "plain" | "container"));
    for (n, name) in styles.enumerate() {
        add("s", n, format!("label = \"{name}\"\nstyle = \"{name}\"\n"));
    }
    for (n, name) in kit.text_styles.keys().enumerate() {
        add("t", n, format!("label = \"{name}\"\ntext = \"{name}\"\n"));
    }
    for (n, name) in kit.symbols.keys().enumerate() {
        add("y", n, format!("label = \"{name}\"\nsymbol = \"{name}\"\n"));
    }

    let mut areas = String::new();
    for cells in boxes.chunks(COLUMNS) {
        let ids: Vec<String> = cells.iter().map(|(id, _)| id.clone()).collect();
        row(&mut areas, &ids);
    }
    row(&mut areas, &["group".to_owned(), "group".to_owned()]);
    // One pair of boxes to each edge style.
    let edges: Vec<&str> = std::iter::once("default")
        .chain(kit.edge_styles.keys().map(|n| n.as_str()))
        .collect();
    let mut arrows = String::new();
    for (n, style) in edges.iter().enumerate() {
        row(&mut areas, &[format!("from{n}"), format!("to{n}")]);
        boxes.push((format!("from{n}"), "label = \"from\"\n".to_owned()));
        boxes.push((format!("to{n}"), "label = \"to\"\n".to_owned()));
        let _ = write!(
            arrows,
            "\n[[edge]]\nfrom = \"from{n}\"\nto = \"to{n}\"\nlabel = \"{style}\"\n"
        );
        if *style != "default" {
            let _ = writeln!(arrows, "style = \"{style}\"");
        }
    }

    let mut source = format!(
        "[figure]\ntitle = \"Specimen of {}\"\nareas = \"\"\"\n{areas}\"\"\"\n",
        kit.name
    );
    source.push_str("\n[box.group]\nlabel = \"a container\"\nareas = \"g0 g1\"\n");
    boxes.push(("g0".to_owned(), "label = \"one\"\n".to_owned()));
    boxes.push(("g1".to_owned(), "label = \"two\"\n".to_owned()));
    for (id, keys) in &boxes {
        let _ = write!(source, "\n[box.{id}]\n{keys}");
    }
    source.push_str(&arrows);
    source
}
