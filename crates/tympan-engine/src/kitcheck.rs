//! `kit check`: a kit read alone. Every theme is resolved, every colour is measured against what
//! it is painted on, and a specimen figure that uses everything the kit has is drawn and checked
//! like any figure ([kit format, "`tympan kit check DIR`"]).
//!
//! [kit format, "`tympan kit check DIR`"]: https://github.com/tympan-dev/tympan/blob/main/docs/spec/kit.md#tympan-kit-check-dir

use std::collections::BTreeSet;

use tympan_model::chart::DataFiles;
use tympan_model::diag::{Code, Diagnostic, Report, RunInfo, Subject};
use tympan_model::kit::{ColorRole, Kit, Rgb8};

use crate::contrast::{
    APCA_BODY, APCA_NON_TEXT, GRIDLINES, apca_threshold, format_lc, hex, lc, solid_ink,
};
use crate::embed::{Embedded, embed};
use crate::{KitFiles, VERSION, Want, catalogue};

/// The name of the specimen where no other is given.
pub const SPECIMEN: &str = "specimen.toml";

/// The most boxes of the specimen in one row.
const COLUMNS: usize = 4;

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
        // A report of their own names them from the catalogue.
        let run = RunInfo {
            tympan: VERSION.to_owned(),
            figure: name.to_owned(),
            kit: None,
            canvas: None,
        };
        let named = Report::new(run, found, |code| catalogue::slug(code).to_owned());
        drawn
            .report
            .amend(|found| found.add_warnings(&named.findings().diagnostics, &kit.identity.theme));
    }
    // The specimen's own W002 and W026 say again, of a box or edge, what was said of the kit,
    // and reading rules do not apply to the synthetic kit showcase.
    drawn.report.amend(|found| {
        found.retain_warnings(|d| {
            !d.code().is_reading_rule()
                && (!matches!(d.code(), Code::W002 | Code::W026)
                    || d.subjects.iter().any(|s| s.id.is_none())
                    || !pairs.iter().any(|pair| d.message.contains(pair.as_str())))
        })
    });
    Checked { source, drawn }
}

/// W002 and W026 for every colour of one theme that reads too faintly on what it is painted on.
/// The pairs that are reported are added to `pairs`, as `#rrggbb on #rrggbb`.
fn colours(kit: &Kit, file: &str, pairs: &mut BTreeSet<String>) -> Vec<Diagnostic> {
    let theme = kit.identity.theme.as_str();
    let label_least = apca_threshold(
        kit.typography.text.label.size,
        kit.typography.text.label.weight,
    );
    let note_least = apca_threshold(
        kit.typography.text.note.size,
        kit.typography.text.note.weight,
    );
    let edge_least = apca_threshold(
        kit.typography.text.edge.size,
        kit.typography.text.edge.weight,
    );
    let solid_least = label_least.max(APCA_BODY);
    let paper = kit.palette.paper;
    let mut found = Vec::new();
    let mut measure =
        |code: Code, path: String, ground: String, what: &str, on: (Rgb8, Rgb8), least: u32| {
            let have = lc(on.0, on.1);
            if have >= least {
                return;
            }
            let pair = format!("{} on {}", hex(on.0), hex(on.1));
            let message = format!(
                "{what} is {pair}, a contrast of Lc {} in the {theme} theme; it needs Lc {}.",
                format_lc(have),
                format_lc(least),
            );
            pairs.insert(pair);
            let mut diagnostic = Diagnostic::new(code, message);
            diagnostic.subjects = [path, ground]
                .into_iter()
                .map(|path| Subject {
                    id: None,
                    path: Some(path),
                    file: file.to_owned(),
                    location: None,
                })
                .collect();
            found.push(diagnostic);
        };
    let base = format!("theme.{theme}");
    let sheet = format!("{base}.paper");
    for (key, colour, least) in [
        ("ink", kit.palette.ink, label_least),
        ("muted", kit.palette.muted, note_least),
    ] {
        let what = format!("`{key}` on paper");
        measure(
            Code::W002,
            format!("{base}.{key}"),
            sheet.clone(),
            &what,
            (colour, paper),
            least,
        );
    }
    for (name, role) in &kit.palette.colors {
        let name = name.as_str();
        let path = format!("{base}.color.{name}");
        let ColorRole {
            fill,
            line,
            border,
            text,
            solid,
        } = *role;
        measure(
            Code::W002,
            format!("{path}.text"),
            format!("{path}.fill"),
            &format!("The text of `{name}` on its fill"),
            (text, fill),
            label_least,
        );
        measure(
            Code::W002,
            format!("{path}.text"),
            sheet.clone(),
            &format!("The text of `{name}` on paper"),
            (text, paper),
            edge_least,
        );
        let on_solid = solid_ink(paper, kit.palette.ink, solid);
        let (solid_ground, solid_what) = if on_solid == paper {
            (sheet.clone(), format!("Paper on the solid of `{name}`"))
        } else {
            (
                format!("{base}.ink"),
                format!("Ink on the solid of `{name}`"),
            )
        };
        measure(
            Code::W002,
            format!("{path}.solid"),
            solid_ground,
            &solid_what,
            (on_solid, solid),
            solid_least,
        );
        if name != GRIDLINES {
            measure(
                Code::W026,
                format!("{path}.line"),
                sheet.clone(),
                &format!("The line of `{name}` on paper"),
                (line, paper),
                APCA_NON_TEXT,
            );
            if border != line {
                measure(
                    Code::W026,
                    format!("{path}.border"),
                    sheet.clone(),
                    &format!("The border of `{name}` on paper"),
                    (border, paper),
                    APCA_NON_TEXT,
                );
            }
        }
    }
    found
}

/// One row of the specimen's grid, cells left empty on the right.
fn row(areas: &mut String, cells: &[String]) {
    let mut all: Vec<&str> = cells.iter().map(String::as_str).collect();
    all.resize(COLUMNS, ".");
    areas.push_str(&all.join(" "));
    areas.push('\n');
}

/// A figure that uses every colour, box style, border, text role, symbol and edge style of the kit.
fn specimen(kit: &Kit) -> String {
    // Each box: its id and its keys.
    let mut boxes: Vec<(String, String)> = Vec::new();
    let mut add = |kind: &str, at: usize, keys: String| {
        boxes.push((format!("{kind}{at}"), keys));
    };
    for (n, name) in kit.palette.colors.keys().enumerate() {
        add(
            "c",
            n,
            format!("label = \"{name}\"\nnote = \"a note\"\ncolor = \"{name}\"\n"),
        );
    }
    let styles = kit
        .boxes
        .named
        .keys()
        .filter(|n| !matches!(n.as_str(), "plain" | "container"));
    for (n, name) in styles.enumerate() {
        add("s", n, format!("label = \"{name}\"\nstyle = \"{name}\"\n"));
    }
    for (n, name) in kit.border_names().enumerate() {
        let keys = format!("label = \"{name}\"\nborder = \"{name}\"\n");
        add("d", n, keys);
    }
    for (n, name) in kit.typography.text_styles.keys().enumerate() {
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
    row(&mut areas, &["rows".to_owned(), "rows".to_owned()]);
    // One pair of boxes to each edge style.
    let edges: Vec<&str> = std::iter::once("default")
        .chain(kit.edges.named.keys().map(|n| n.as_str()))
        .collect();
    let mut arrows = String::new();
    for (n, style) in edges.iter().enumerate() {
        row(&mut areas, &[format!("from{n}"), format!("to{n}")]);
        boxes.push((format!("from{n}"), "label = \"from\"\n".to_owned()));
        boxes.push((format!("to{n}"), "label = \"to\"\n".to_owned()));
        arrows.push_str(&format!(
            "\n[[edge]]\nfrom = \"from{n}\"\nto = \"to{n}\"\nlabel = \"{style}\"\n"
        ));
        if *style != "default" {
            arrows.push_str(&format!("style = \"{style}\"\n"));
        }
    }

    let mut source = format!(
        "[figure]\ntitle = \"Specimen of {}\"\nareas = \"\"\"\n{areas}\"\"\"\n",
        kit.identity.name
    );
    source.push_str("\n[box.group]\nlabel = \"a container\"\nareas = \"g0 g1\"\n");
    boxes.push(("g0".to_owned(), "label = \"one\"\n".to_owned()));
    boxes.push(("g1".to_owned(), "label = \"two\"\n".to_owned()));
    let rows = "id: integer PK\nname: text unique\n... 2 more columns";
    boxes.push((
        "rows".to_owned(),
        format!("label = \"a table\"\ntable = '''\n{rows}\n'''\n"),
    ));
    for (id, keys) in &boxes {
        source.push_str(&format!("\n[box.{id}]\n{keys}"));
    }
    source.push_str(&arrows);
    source
}
