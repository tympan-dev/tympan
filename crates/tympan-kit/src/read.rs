//! Reading `kit.toml` into the model's kit ([source and kit RFC, "A kit"]). Every fault is
//! collected, so one run reports them all.
//!
//! [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit

mod boxes;
mod document;
mod edges;
mod faults;
mod figures;
mod files;
mod node;
mod number;
mod roles;
mod symbols;
mod theme;
mod type_styles;

use crate::sha256::Sha256;
use crate::{BUILTIN_NAME, Builtin, KitFiles, color};
use boxes::{border_style, box_style};
use document::{Extended, document, merge, own_text_style, version};
use edges::{edge_style, spacing};
use faults::{Faults, join, kind, placed};
use figures::{sequence_style, table_style, timeline_style};
use files::fonts;
use node::Node;
use roles::role_styles;
use std::collections::{BTreeMap, BTreeSet};
use symbols::symbols;
use theme::{Extra, color_words, kit_colors, role_names, theme, themed};
use toml::Value;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::id::Name;
use tympan_model::kit::{
    BoxStyle, BoxStyles, EdgeStyles, Kit, KitIdentity, KitParts, Palette, SequenceStyle,
    TableStyle, TimelineStyle, Typography,
};
use tympan_model::near;
use type_styles::{TEXT_ROLES, math_face, text_roles, text_style};

pub use theme::Refused;

/// The floor of type size of a kit that names none: 8 pixels.
const MIN_PX: i32 = 8 * 1024;

pub(crate) fn themes(files: &dyn KitFiles) -> Vec<String> {
    let mut faults = Faults {
        out: Vec::new(),
        keys: BTreeSet::new(),
    };
    let mut hash = Sha256::new();
    let Some(mut table) = document(&mut faults, files, &mut hash) else {
        return Vec::new();
    };
    if table.get("extends").and_then(Value::as_str) == Some(BUILTIN_NAME)
        && let Some(under) = document(&mut faults, &Builtin, &mut hash)
    {
        table = merge(under, &table);
    }
    let themes = table.get("theme").and_then(Value::as_table);
    themes.map_or_else(Vec::new, |t| t.keys().cloned().collect())
}

pub(crate) fn resolve(
    files: &dyn KitFiles,
    wanted: &str,
    stated: &[(&Name, &str)],
    refused: &mut Vec<(usize, Refused)>,
) -> Result<Kit, Vec<Diagnostic>> {
    let mut faults = Faults {
        out: Vec::new(),
        keys: BTreeSet::new(),
    };
    let parts = parts(&mut faults, files, wanted, stated, refused);
    placed(&mut faults, files);
    match parts {
        Some(parts) if faults.out.is_empty() => Kit::new(parts).map_err(|unknown| {
            vec![Diagnostic::new(
                Code::K003,
                format!(
                    "a text role names font {}, which the kit lacks",
                    unknown.0.0
                ),
            )]
        }),
        _ => {
            if faults.out.is_empty() {
                faults.out.push(Diagnostic::new(
                    Code::I001,
                    "the kit could not be read and no fault was found",
                ));
            }
            Err(faults.out)
        }
    }
}

fn parts(
    faults: &mut Faults,
    files: &dyn KitFiles,
    wanted: &str,
    stated: &[(&Name, &str)],
    refused: &mut Vec<(usize, Refused)>,
) -> Option<KitParts> {
    let mut hash = Sha256::new();
    let mut table = document(faults, files, &mut hash)?;
    version(faults, &table)?;
    let extended = Extended { own: files };
    let mut files = files;
    match table.get("extends") {
        None => {}
        Some(Value::String(base)) if base == BUILTIN_NAME => {
            let under = document(faults, &Builtin, &mut hash)?;
            own_text_style(faults, &mut table);
            table = merge(under, &table);
            files = &extended;
        }
        Some(Value::String(other)) => {
            faults.add(
                Code::K001,
                "extends",
                format!(
                    "there is no kit `{other}` to extend: only the built-in `{BUILTIN_NAME}` can be"
                ),
            );
            return None;
        }
        Some(other) => {
            faults.shape(
                "extends",
                format!("`extends` is {}, expected a string", kind(other)),
            );
            return None;
        }
    }
    let root = Node {
        table: &table,
        path: "",
    };
    root.only(
        faults,
        &[
            "kit",
            "name",
            "extends",
            "font",
            "text",
            "box",
            "role",
            "edge",
            "border",
            "spacing",
            "sequence",
            "timeline",
            "table",
            "theme",
            "symbol",
            "color_words",
            "math",
            "colors",
            "min_px",
        ],
    );
    let name = root.text(faults, "name").and_then(|name| {
        let ok = Name::new(name).is_some();
        if !ok {
            faults.shape("name", format!("`{name}` is not a name ([a-z][a-z0-9_-]*)"));
        }
        ok.then(|| name.to_owned())
    });

    let fonts = fonts(faults, root, files, &mut hash);
    let text = styles(faults, root, "text", &TEXT_ROLES, |faults, node| {
        text_style(faults, node, &fonts)
    });
    let boxes = styles(faults, root, "box", &["plain", "container"], box_style);
    let roles_cfg = role_styles(faults, root);
    let borders = styles(faults, root, "border", &[], border_style);
    let edges = styles(faults, root, "edge", &["default"], edge_style);
    let spacing = root.child(faults, "spacing").and_then(|table| {
        spacing(
            faults,
            Node {
                table,
                path: "spacing",
            },
        )
    });

    let sequence = match root.table.get("sequence") {
        None => Some(SequenceStyle::default()),
        Some(_) => root.child(faults, "sequence").and_then(|table| {
            sequence_style(
                faults,
                Node {
                    table,
                    path: "sequence",
                },
            )
        }),
    };
    let timeline = match root.table.get("timeline") {
        None => Some(TimelineStyle::default()),
        Some(_) => root.child(faults, "timeline").and_then(|table| {
            timeline_style(
                faults,
                Node {
                    table,
                    path: "timeline",
                },
            )
        }),
    };
    let required = text.as_ref().and_then(text_roles);
    let table_look = required.as_ref().zip(spacing).and_then(|(text, spacing)| {
        if root.table.get("table").is_none() {
            return Some(TableStyle::standard(text, spacing.lane_pitch));
        }
        let node = Node {
            table: root.child(faults, "table")?,
            path: "table",
        };
        table_style(faults, node, text, spacing.lane_pitch)
    });

    let symbols = symbols(faults, root, files, &mut hash);
    let math = match root.table.get("math") {
        None => Some(None),
        Some(_) => root.child(faults, "math").and_then(|table| {
            let node = Node {
                table,
                path: "math",
            };
            math_face(faults, node, &fonts).map(Some)
        }),
    };

    let min_px = root.length_or(faults, "min_px", 1, MIN_PX);
    let roles = role_names(&table);
    let mut extra = kit_colors(faults, root, &roles);
    for (at, &(name, value)) in stated.iter().enumerate() {
        let taken = roles.contains(name.as_str()) || extra.iter().any(|e| e.name == *name);
        if taken {
            refused.push((at, Refused::Taken));
            continue;
        }
        match color::parse(value) {
            Some(value) => extra.push(Extra {
                name: name.clone(),
                value,
            }),
            None => refused.push((at, Refused::NotAColor(color::why_not(value)))),
        }
    }

    // Every theme is read, so a fault in the one not asked for is still found.
    let mut chosen = None;
    let mut names = Vec::new();
    for (theme_name, table) in root.children(faults, "theme") {
        names.push(theme_name);
        let path = join("theme", theme_name);
        let read = theme(faults, Node { table, path: &path }, &extra);
        let styles = read
            .as_ref()
            .zip(boxes.as_ref())
            .and_then(|(theme, specs)| {
                let styles: Vec<(String, Option<BoxStyle>)> = specs
                    .iter()
                    .map(|(style, spec)| (style.clone(), themed(faults, spec, theme_name, theme)))
                    .collect();
                styles
                    .into_iter()
                    .map(|(style, themed)| Some((style, themed?)))
                    .collect::<Option<BTreeMap<String, BoxStyle>>>()
            });
        if theme_name == wanted {
            chosen = read.zip(styles);
        }
    }
    if !names.contains(&wanted) {
        let has = if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(", ")
        };
        let meant = near::only(wanted, names.iter().copied())
            .map_or_else(String::new, |n| format!("; did you mean `{n}`?"));
        faults.add(
            Code::K006,
            "theme",
            format!("the kit has no theme `{wanted}`; it has {has}{meant}"),
        );
    }
    let (theme, mut boxes) = chosen?;
    let mut text = text?;
    for name in TEXT_ROLES {
        text.remove(name);
    }
    let mut edges = edges?;
    let plain = boxes.remove("plain")?;
    let container = boxes.remove("container")?;
    let edge = edges.remove("default")?;
    let color_words = color_words(faults, root, &theme)?;
    Some(KitParts {
        identity: KitIdentity {
            name: name?,
            theme: wanted.to_owned(),
            digest: format!("sha256:{}", hash.finish()),
            themes: names.iter().map(|&name| name.to_owned()).collect(),
        },
        palette: Palette {
            paper: theme.paper,
            ink: theme.ink,
            muted: theme.muted,
            neutral: theme.neutral,
            panel_depths: theme.panel_depths,
            colors: theme.colors,
            moved: theme.moved,
            color_words,
        },
        typography: Typography {
            fonts: fonts.data,
            text: required?,
            text_styles: named(text),
            math: math?,
            min_px: min_px?,
        },
        boxes: BoxStyles {
            plain,
            container,
            named: named(boxes),
            borders: named(borders?),
            roles: roles_cfg?,
            table: table_look?,
        },
        edges: EdgeStyles {
            default: edge,
            named: named(edges),
        },
        symbols: symbols?,
        spacing: spacing?,
        sequence: sequence?,
        timeline: timeline?,
    })
}

/// The styles under `key`, the required ones checked for presence.
fn styles<T>(
    faults: &mut Faults,
    root: Node<'_>,
    key: &str,
    required: &[&str],
    mut read: impl FnMut(&mut Faults, Node<'_>) -> Option<T>,
) -> Option<BTreeMap<String, T>> {
    let mut out = BTreeMap::new();
    let mut ok = true;
    for (name, table) in root.children(faults, key) {
        let path = join(key, name);
        if Name::new(name).is_none() && !required.contains(&name) {
            ok = false;
            faults.shape(&path, format!("`{name}` is not a name ([a-z][a-z0-9_-]*)"));
            continue;
        }
        match read(faults, Node { table, path: &path }) {
            Some(style) => {
                out.insert(name.to_owned(), style);
            }
            None => ok = false,
        }
    }
    for name in required {
        if !root
            .table
            .get(key)
            .and_then(Value::as_table)
            .is_some_and(|t| t.contains_key(*name))
        {
            ok = false;
            faults.add(
                Code::K003,
                &join(key, name),
                format!("the kit has no `{key}.{name}`, which every kit must have"),
            );
        }
    }
    ok.then_some(out)
}

/// The rest of a style map as the model keys it, the required names taken out.
fn named<T>(map: BTreeMap<String, T>) -> BTreeMap<Name, T> {
    map.into_iter()
        .filter_map(|(name, style)| Some((Name::new(&name)?, style)))
        .collect()
}
