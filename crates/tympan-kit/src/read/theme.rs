//! `[theme.*]` and `[colors]`: every colour a figure can take.

use super::boxes::BoxSpec;
use super::faults::{Faults, join};
use super::node::Node;
use super::roles::panel_depths;
use crate::color;
use crate::color::{Color, Rule};
use std::collections::{BTreeMap, BTreeSet};
use toml::{Table, Value};
use tympan_model::diag::Code;
use tympan_model::id::Name;
use tympan_model::kit::{BoxStyle, ColorRole, Moved, Rgb8};

/// The colours of one theme.
pub(super) struct Theme {
    pub(super) paper: Rgb8,
    pub(super) ink: Rgb8,
    pub(super) muted: Rgb8,
    pub(super) neutral: ColorRole,
    pub(super) panel_depths: [ColorRole; 3],
    pub(super) colors: BTreeMap<Name, ColorRole>,
    pub(super) moved: BTreeMap<Name, Moved>,
}

/// A `[colors]` entry that was read.
pub(super) struct Extra {
    pub(super) name: Name,
    pub(super) value: Color,
}

/// Why a figure's `[colors]` entry is not used ([kit format, "[colors]"]).
///
/// [kit format, "[colors]"]: https://github.com/tympan-dev/tympan/blob/main/docs/spec/kit.md#colors
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Refused {
    /// The value is not a colour; the message says why.
    NotAColor(String),
    /// The kit already has a colour of that name.
    Taken,
}

/// The most entries of a kit's `[colors]`.
pub(super) const MOST_COLORS: usize = 64;

/// The colour roles of every theme, so that a `[colors]` name is refused in all or none.
pub(super) fn role_names(root: &Table) -> BTreeSet<&str> {
    let themes = root.get("theme").and_then(Value::as_table);
    themes
        .into_iter()
        .flat_map(Table::values)
        .filter_map(|theme| theme.get("color").and_then(Value::as_table))
        .flat_map(Table::keys)
        .map(String::as_str)
        .collect()
}

/// The kit's `[colors]`.
pub(super) fn kit_colors(
    faults: &mut Faults,
    root: Node<'_>,
    roles: &BTreeSet<&str>,
) -> Vec<Extra> {
    let mut out = Vec::new();
    let table = match root.table.get("colors") {
        None => return out,
        Some(Value::Table(table)) => table,
        Some(other) => {
            root.wrong(faults, "colors", other, "a table");
            return out;
        }
    };
    if table.len() > MOST_COLORS {
        faults.shape(
            "colors",
            format!("`colors` has at most {MOST_COLORS} entries"),
        );
        return out;
    }
    let node = Node {
        table,
        path: "colors",
    };
    for (key, value) in table {
        let path = node.path_of(key);
        let Some(name) = Name::new(key) else {
            faults.shape(&path, format!("`{key}` is not a name ([a-z][a-z0-9_-]*)"));
            continue;
        };
        if value.is_table() {
            faults.shape(
                &path,
                format!(
                    "`{key}` is one colour, a string; for a colour of its own in each theme, \
                     write [theme.<name>.color.{key}]"
                ),
            );
            continue;
        }
        if roles.contains(key.as_str()) {
            faults.add(
                Code::K003,
                &path,
                format!("the kit already has a colour `{key}`; give this one another name"),
            );
            continue;
        }
        if let Some(value) = colour(faults, node, key) {
            out.push(Extra { name, value });
        }
    }
    out
}

pub(super) fn theme(faults: &mut Faults, node: Node<'_>, extra: &[Extra]) -> Option<Theme> {
    node.only(
        faults,
        &[
            "paper",
            "ink",
            "muted",
            "neutral",
            "derive",
            "color",
            "line_contrast",
            "panel_depth",
        ],
    );
    let floor = match node.table.get("line_contrast") {
        None => Some(color::LINE_CONTRAST),
        Some(value) => {
            let whole = || value.as_integer().and_then(|w| i32::try_from(w).ok());
            let number = value
                .as_float()
                .or_else(|| whole().map(f64::from))
                .filter(|n| (1.0..=7.0).contains(n));
            if number.is_none() {
                faults.shape(
                    &node.path_of("line_contrast"),
                    "`line_contrast` must be a number from 1 to 7".to_owned(),
                );
            }
            number
        }
    };
    let paper = colour(faults, node, "paper");
    let ink = colour(faults, node, "ink");
    let muted = colour(faults, node, "muted");
    let derive_path = node.path_of("derive");
    let derive = match node.table.get("derive") {
        None => Some(None),
        Some(Value::Table(table)) => {
            let derive = Node {
                table,
                path: &derive_path,
            };
            derive.only(faults, &["fill", "line", "text", "border"]);
            Some(Some(derive))
        }
        Some(other) => {
            node.wrong(faults, "derive", other, "a table");
            None
        }
    };
    let rules = derive.map(|derive| {
        [
            rule(faults, derive, "fill"),
            rule(faults, derive, "line"),
            rule(faults, derive, "text"),
            rule(faults, derive, "border"),
        ]
    });
    let dark = paper.zip(ink).is_some_and(|(p, i)| p.lch.l < i.lch.l);
    let paper_rgb = paper.map_or(
        Rgb8 {
            r: 255,
            g: 255,
            b: 255,
        },
        |p| p.rgb,
    );
    let ink_rgb = ink.map_or(Rgb8 { r: 0, g: 0, b: 0 }, |i| i.rgb);
    let mut colors = BTreeMap::new();
    let mut colors_ok = true;
    for (name, table) in node.children(faults, "color") {
        let path = join(&node.path_of("color"), name);
        let role = Node { table, path: &path };
        role.only(faults, &["base", "fill", "line", "text", "solid", "border"]);
        let Some(key) = Name::new(name) else {
            colors_ok = false;
            faults.shape(&path, format!("`{name}` is not a name ([a-z][a-z0-9_-]*)"));
            continue;
        };
        let base = match role.table.get("base") {
            None => Some(None),
            Some(_) => colour(faults, role, "base").map(Some),
        };
        let tint = |faults: &mut Faults, key: &str, at: usize| {
            if role.table.contains_key(key) {
                return colour(faults, role, key).map(|c| c.rgb);
            }
            let rule = rules.and_then(|rules| rules.get(at).copied()).flatten()?;
            match base? {
                Some(base) => Some(color::derive_on(base, rule, paper_rgb, dark)),
                None => {
                    faults.add(
                        Code::K004,
                        &role.path_of(key),
                        format!("colour role `{name}` has neither `{key}` nor a `base` to derive it from"),
                    );
                    None
                }
            }
        };
        let fill = tint(faults, "fill", 0);
        let line = tint(faults, "line", 1);
        let text = tint(faults, "text", 2);
        let border = if role.table.contains_key("border") {
            colour(faults, role, "border").map(|c| c.rgb)
        } else {
            let border_rule = rules
                .and_then(|rules| rules.get(3).copied())
                .flatten()
                .flatten();
            match (border_rule, base) {
                (Some(rule), Some(Some(base))) => {
                    Some(color::derive_on(base, Some(rule), paper_rgb, dark))
                }
                _ => line,
            }
        };
        match (fill, line, border, text) {
            (Some(fill), Some(line), Some(border), Some(text)) => {
                // Stated only where the derived tone would be taken for another hue's.
                let solid = if role.table.contains_key("solid") {
                    colour(faults, role, "solid").map_or(line, |c| c.rgb)
                } else {
                    color::solid_apca(line, paper_rgb, ink_rgb)
                };
                colors.insert(
                    key,
                    ColorRole {
                        fill,
                        line,
                        border,
                        text,
                        solid,
                    },
                );
            }
            _ => colors_ok = false,
        }
    }
    let mut moved = BTreeMap::new();
    if let (Some(paper), Some(rules), Some(floor)) = (paper, rules, floor) {
        let rule_at = |at: usize| rules.get(at).copied().flatten().flatten();
        for Extra { name, value } in extra {
            let (role, line) = color::extra_role(
                *value,
                rule_at(0),
                rule_at(2),
                rule_at(3),
                paper.rgb,
                ink_rgb,
                dark,
                floor,
            );
            if line != value.rgb {
                moved.insert(
                    name.clone(),
                    Moved {
                        from: value.rgb,
                        to: line,
                    },
                );
            }
            colors.insert(name.clone(), role);
        }
    }
    let neutral = node.text(faults, "neutral").and_then(|name| {
        let role = Name::new(name).and_then(|n| colors.get(&n)).copied();
        if role.is_none() && colors_ok {
            faults.add(
                Code::K003,
                &node.path_of("neutral"),
                format!("the theme has no colour role `{name}`"),
            );
        }
        role
    });
    let panel_base = Name::new("panel")
        .and_then(|n| colors.get(&n).copied())
        .or(neutral);
    let panel_depths = match (panel_base, paper, ink) {
        (Some(base), Some(p), Some(i)) => panel_depths(faults, node, base, p.rgb, i.rgb),
        _ => None,
    };
    Some(Theme {
        paper: paper?.rgb,
        ink: ink?.rgb,
        muted: muted?.rgb,
        neutral: neutral?,
        panel_depths: panel_depths?,
        colors: colors_ok.then_some(colors)?,
        moved,
    })
}

/// `[color_words]`: under each colour role, the words people write for it.
pub(super) fn color_words(
    faults: &mut Faults,
    root: Node<'_>,
    theme: &Theme,
) -> Option<BTreeMap<String, Name>> {
    let mut out = BTreeMap::new();
    if !root.table.contains_key("color_words") {
        return Some(out);
    }
    let table = root.child(faults, "color_words")?;
    let node = Node {
        table,
        path: "color_words",
    };
    let mut ok = true;
    for (role, value) in table {
        let path = node.path_of(role);
        let Some(role) = Name::new(role).filter(|n| theme.colors.contains_key(n)) else {
            faults.add(
                Code::K003,
                &path,
                format!("the theme has no colour role `{role}`"),
            );
            ok = false;
            continue;
        };
        let words = value
            .as_array()
            .and_then(|all| all.iter().map(Value::as_str).collect::<Option<Vec<_>>>());
        let Some(words) = words else {
            faults.shape(&path, "a colour's words are an array of strings".to_owned());
            ok = false;
            continue;
        };
        for word in words {
            if out
                .insert(word.to_ascii_lowercase(), role.clone())
                .is_some()
            {
                faults.shape(&path, format!("the word `{word}` is listed twice"));
                ok = false;
            }
        }
    }
    ok.then_some(out)
}

/// A box style in one theme: its colour name looked up there.
pub(super) fn themed(
    faults: &mut Faults,
    spec: &BoxSpec,
    name: &str,
    theme: &Theme,
) -> Option<BoxStyle> {
    let color = match &spec.color {
        None => None,
        Some(role) => {
            let found = Name::new(role).and_then(|n| theme.colors.get(&n)).copied();
            if found.is_none() {
                faults.add(
                    Code::K003,
                    &join(&spec.path, "color"),
                    format!("theme `{name}` has no colour role `{role}`"),
                );
            }
            Some(found?)
        }
    };
    Some(BoxStyle {
        color,
        ..spec.style.clone()
    })
}

pub(super) fn colour(faults: &mut Faults, node: Node<'_>, key: &str) -> Option<Color> {
    let text = node.text(faults, key)?;
    let parsed = color::parse(text);
    if parsed.is_none() {
        faults.add(Code::K004, &node.path_of(key), color::why_not(text));
    }
    parsed
}

pub(super) fn rule(
    faults: &mut Faults,
    derive: Option<Node<'_>>,
    key: &str,
) -> Option<Option<Rule>> {
    let Some(derive) = derive else {
        return Some(None);
    };
    let table = match derive.table.get(key) {
        None => return Some(None),
        Some(Value::Table(table)) => table,
        Some(other) => {
            derive.wrong(faults, key, other, "a table");
            return None;
        }
    };
    let path = derive.path_of(key);
    let node = Node { table, path: &path };
    node.only(faults, &["lightness", "chroma", "mix", "hue_shift"]);
    let mut part = |key: &str, most: f64| match node.table.get(key) {
        None => Some(None),
        Some(value) => {
            let whole = || value.as_integer().and_then(|w| i32::try_from(w).ok());
            let number = value
                .as_float()
                .or_else(|| whole().map(f64::from))
                .filter(|n| (0.0..=most).contains(n));
            if number.is_none() {
                faults.shape(
                    &node.path_of(key),
                    format!("`{key}` must be a number from 0 to {most}"),
                );
            }
            number.map(Some)
        }
    };
    let lightness = part("lightness", 1.0);
    let chroma = part("chroma", 4.0);
    let mix = part("mix", 1.0);
    let hue_shift = node.flag(faults, "hue_shift");
    Some(Some(Rule {
        lightness: lightness?,
        chroma: chroma?,
        mix: mix?,
        hue_shift,
    }))
}
