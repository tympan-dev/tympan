//! `[timeline]`, `[sequence]` and `[table]`.

use super::faults::Faults;
use super::node::Node;
use tympan_model::kit::{SequenceStyle, TableStyle, TextRoles, TextStyle, TimelineStyle};

/// `[timeline]`: each key may be left out.
pub(super) fn timeline_style(faults: &mut Faults, node: Node<'_>) -> Option<TimelineStyle> {
    node.only(
        faults,
        &[
            "bar_height",
            "gap",
            "inset",
            "diamond",
            "radius",
            "padding",
            "arrow",
        ],
    );
    let as_is = TimelineStyle::default();
    let bar_height = node.length_or(faults, "bar_height", 4096, as_is.bar_height);
    let gap = node.length_or(faults, "gap", 0, as_is.gap);
    let inset = node.length_or(faults, "inset", 0, as_is.inset);
    let diamond = node.length_or(faults, "diamond", 4096, as_is.diamond);
    let radius = node.length_or(faults, "radius", 0, as_is.radius);
    let padding = node.length_or(faults, "padding", 0, as_is.padding);
    let arrow = node.length_or(faults, "arrow", 1, as_is.arrow);
    Some(TimelineStyle {
        bar_height: bar_height?,
        gap: gap?,
        inset: inset?,
        diamond: diamond?,
        radius: radius?,
        padding: padding?,
        arrow: arrow?,
    })
}

/// `[sequence]`: each key may be left out.
pub(super) fn sequence_style(faults: &mut Faults, node: Node<'_>) -> Option<SequenceStyle> {
    node.only(
        faults,
        &[
            "gap",
            "box_gap",
            "margin",
            "loop_width",
            "loop_height",
            "lifeline",
            "bar_width",
            "frame_inset",
        ],
    );
    let as_is = SequenceStyle::default();
    let gap = node.length_or(faults, "gap", 0, as_is.gap);
    let box_gap = node.length_or(faults, "box_gap", 0, as_is.box_gap);
    let margin = node.length_or(faults, "margin", 1, as_is.margin);
    let loop_width = node.length_or(faults, "loop_width", 1, as_is.loop_width);
    let loop_height = node.length_or(faults, "loop_height", 1, as_is.loop_height);
    let lifeline = match node.table.get("lifeline") {
        None => Some(as_is.lifeline),
        Some(value) => {
            let percent = value
                .as_integer()
                .and_then(|w| i32::try_from(w).ok())
                .filter(|p| (1..=100).contains(p));
            if percent.is_none() {
                faults.shape(
                    &node.path_of("lifeline"),
                    "`lifeline` must be a whole number from 1 to 100".to_owned(),
                );
            }
            percent
        }
    };
    // Even, so that its sides are whole units of a lifeline's middle.
    let bar_width = node.length_or(faults, "bar_width", 2048, as_is.bar_width);
    if bar_width.is_some_and(|w| w.checked_rem(2048) != Some(0)) {
        faults.shape(
            &node.path_of("bar_width"),
            "`bar_width` must be an even number of whole units".to_owned(),
        );
    }
    let frame_inset = node.length_or(faults, "frame_inset", 1, as_is.frame_inset);
    Some(SequenceStyle {
        bar_width: bar_width?,
        frame_inset: frame_inset?,
        gap: gap?,
        box_gap: box_gap?,
        margin: margin?,
        loop_width: loop_width?,
        loop_height: loop_height?,
        lifeline: lifeline?,
    })
}

/// `[table]`: the sizes of a table, each with a standard one. The words are the kit's text roles
/// at the sizes stated here.
pub(super) fn table_style(
    faults: &mut Faults,
    node: Node<'_>,
    text: &TextRoles,
    lane_pitch: i32,
) -> Option<TableStyle> {
    node.only(
        faults,
        &[
            "head",
            "row",
            "padding",
            "inset",
            "column_gap",
            "key_gap",
            "head_size",
            "name_size",
            "type_size",
            "key_size",
        ],
    );
    let standard = TableStyle::standard(text, lane_pitch);
    let mut length = |key: &str, least: i64, default: i32, of: i32, wanted: &str| {
        let value = node.length_or(faults, key, least, default)?;
        if value.checked_rem(of) == Some(0) {
            return Some(value);
        }
        faults.shape(&node.path_of(key), format!("`{key}` must be {wanted}"));
        None
    };
    let even = "an even number of whole units, so that rows and their middles are on whole pixels";
    let whole = "a whole number of units, so that rows are on whole pixels";
    let head = length("head", 1, standard.head, 2048, even);
    let row = length("row", 1, standard.row, 2048, even);
    let inset = length("inset", 0, standard.inset, 1024, whole);
    let mut any = |key: &str, least: i64, default: i32| length(key, least, default, 1, "");
    let padding = any("padding", 0, standard.padding);
    let column_gap = any("column_gap", 0, standard.column_gap);
    let key_gap = any("key_gap", 0, standard.key_gap);
    let head_size = any("head_size", 1, standard.head_text.size);
    let name_size = any("name_size", 1, standard.name_text.size);
    let type_size = any("type_size", 1, standard.type_text.size);
    let key_size = any("key_size", 1, standard.key_text.size);
    if row.is_some_and(|row| row < lane_pitch) {
        faults.shape(
            &node.path_of("row"),
            "`row` must be at least `spacing.lane_pitch`, so that a line may end at each of two \
             neighbouring rows"
                .to_owned(),
        );
    }
    let sized = |style: TextStyle, size: Option<i32>| {
        Some(TextStyle {
            size: size?,
            ..style
        })
    };
    Some(TableStyle {
        head: head?,
        row: row?,
        padding: padding?,
        inset: inset?,
        column_gap: column_gap?,
        key_gap: key_gap?,
        head_text: sized(standard.head_text, head_size)?,
        name_text: sized(standard.name_text, name_size)?,
        type_text: sized(standard.type_text, type_size)?,
        key_text: sized(standard.key_text, key_size)?,
    })
}
