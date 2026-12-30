//! `[role.*]`: what a box role changes.

use super::faults::Faults;
use super::node::Node;
use crate::color;
use toml::Value;
use tympan_model::diag::Code;
use tympan_model::kit::{BoxRoleStyle, ColorRole, Rgb8, RoleStyles};

/// `[role.primary]` and `[role.quiet]`: optional box emphasis overrides.
pub(super) fn role_styles(faults: &mut Faults, root: Node<'_>) -> Option<RoleStyles> {
    let mut out = RoleStyles::default();
    let Some(value) = root.table.get("role") else {
        return Some(out);
    };
    let Some(table) = value.as_table() else {
        root.wrong(faults, "role", value, "a table");
        return None;
    };
    let node = Node {
        table,
        path: "role",
    };
    node.only(faults, &["primary", "quiet"]);
    let mut ok = true;
    for (name, slot) in [("primary", &mut out.primary), ("quiet", &mut out.quiet)] {
        let Some(entry) = table.get(name) else {
            continue;
        };
        let Some(child) = entry.as_table() else {
            node.wrong(faults, name, entry, "a table");
            ok = false;
            continue;
        };
        let path = node.path_of(name);
        let child_node = Node {
            table: child,
            path: &path,
        };
        match box_role_style(faults, child_node, *slot) {
            Some(style) => *slot = style,
            None => ok = false,
        }
    }
    ok.then_some(out)
}

pub(super) fn box_role_style(
    faults: &mut Faults,
    node: Node<'_>,
    base: BoxRoleStyle,
) -> Option<BoxRoleStyle> {
    node.only(
        faults,
        &[
            "stroke",
            "solid",
            "fill_shift",
            "border_strength",
            "muted_text",
        ],
    );
    let stroke = match node.table.get("stroke") {
        None => Some(base.stroke),
        Some(_) => node.length(faults, "stroke", 0).map(Some),
    };
    let solid = match node.table.get("solid") {
        None => Some(base.solid),
        Some(Value::Boolean(v)) => Some(*v),
        Some(other) => {
            node.wrong(faults, "solid", other, "true or false");
            None
        }
    };
    let fill_shift = match node.table.get("fill_shift") {
        None => Some(base.fill_shift),
        Some(value) => {
            let v = value
                .as_integer()
                .and_then(|n| i8::try_from(n).ok())
                .filter(|n| (-100..=100).contains(n));
            if v.is_none() {
                faults.shape(
                    &node.path_of("fill_shift"),
                    "`fill_shift` must be a whole number from -100 to 100".to_owned(),
                );
            }
            v
        }
    };
    let border_strength = match node.table.get("border_strength") {
        None => Some(base.border_strength),
        Some(value) => {
            let v = value
                .as_integer()
                .and_then(|n| u8::try_from(n).ok())
                .filter(|n| (1..=100).contains(n));
            if v.is_none() {
                faults.shape(
                    &node.path_of("border_strength"),
                    "`border_strength` must be a whole number from 1 to 100".to_owned(),
                );
            }
            v
        }
    };
    let muted_text = match node.table.get("muted_text") {
        None => Some(base.muted_text),
        Some(Value::Boolean(v)) => Some(*v),
        Some(other) => {
            node.wrong(faults, "muted_text", other, "true or false");
            None
        }
    };
    Some(BoxRoleStyle {
        stroke: stroke?,
        solid: solid?,
        fill_shift: fill_shift?,
        border_strength: border_strength?,
        muted_text: muted_text?,
    })
}

/// Optional `[theme.<t>.panel_depth]`: 3 container tones by depth, or `flat = true`.
pub(super) fn panel_depths(
    faults: &mut Faults,
    node: Node<'_>,
    panel: ColorRole,
    paper: Rgb8,
    ink: Rgb8,
) -> Option<[ColorRole; 3]> {
    let Some(value) = node.table.get("panel_depth") else {
        return Some(color::default_panel_depths(panel, paper, ink));
    };
    let Some(table) = value.as_table() else {
        node.wrong(faults, "panel_depth", value, "a table");
        return None;
    };
    let path = node.path_of("panel_depth");
    let pd = Node { table, path: &path };
    pd.only(faults, &["fills", "lines", "flat"]);
    let flat = pd.flag(faults, "flat");
    let has_fills = table.contains_key("fills");
    let has_lines = table.contains_key("lines");
    if flat && (has_fills || has_lines) {
        faults.shape(
            &pd.path_of("flat"),
            "`flat = true` cannot be combined with `fills` or `lines`".to_owned(),
        );
        return None;
    }
    if flat {
        return Some([panel, panel, panel]);
    }
    let read_three = |faults: &mut Faults, key: &str| -> Option<[Rgb8; 3]> {
        let value = pd.table.get(key)?;
        let Some(items) = value.as_array() else {
            pd.wrong(faults, key, value, "an array of 3 colours");
            return None;
        };
        if items.len() != 3 {
            faults.shape(
                &pd.path_of(key),
                format!("`{key}` must have exactly 3 colours (depths 0, 1 and 2+)"),
            );
            return None;
        }
        let mut parsed = Vec::with_capacity(3);
        for item in items {
            let Some(text) = item.as_str() else {
                pd.wrong(faults, key, item, "a colour string");
                return None;
            };
            match color::parse(text) {
                Some(c) => parsed.push(c.rgb),
                None => {
                    faults.add(Code::K004, &pd.path_of(key), color::why_not(text));
                    return None;
                }
            }
        }
        parsed.try_into().ok()
    };
    let mut depths = color::default_panel_depths(panel, paper, ink);
    if has_fills {
        let fills = read_three(faults, "fills")?;
        for (slot, fill) in depths.iter_mut().zip(fills) {
            slot.fill = fill;
        }
    }
    if has_lines {
        let lines = read_three(faults, "lines")?;
        for (slot, line) in depths.iter_mut().zip(lines) {
            slot.line = line;
            slot.border = line;
        }
    }
    Some(depths)
}
