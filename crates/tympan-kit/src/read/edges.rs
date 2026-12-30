//! `[edge.*]` and `[spacing]`.

use super::boxes::dash;
use super::faults::Faults;
use super::node::Node;
use super::number::{LENGTH_LIMIT_MILLI, SUBUNITS, insets, milli_of};
use tympan_model::kit::{ArrowHead, EdgeStyle, Spacing};

/// An arrowhead that is not given a size is this many strokes long and wide.
pub(super) const HEAD_LENGTH_MILLI: i64 = 6000;

pub(super) const HEAD_WIDTH_MILLI: i64 = 5000;

pub(super) fn edge_style(faults: &mut Faults, node: Node<'_>) -> Option<EdgeStyle> {
    node.only(
        faults,
        &[
            "stroke",
            "corner",
            "head",
            "head_length",
            "head_width",
            "label_gap",
            "label_margin",
            "dash",
        ],
    );
    let dash = dash(faults, node);
    let stroke = node.length(faults, "stroke", 1);
    let corner = node.length(faults, "corner", 0);
    let label_gap = node.length(faults, "label_gap", 0);
    let label_margin = node.length_or(faults, "label_margin", 0, 0);
    let length = factor_milli(faults, node, "head_length", HEAD_LENGTH_MILLI);
    let width = factor_milli(faults, node, "head_width", HEAD_WIDTH_MILLI);
    let has_head = match node.text(faults, "head") {
        Some("arrow") => Some(true),
        Some("none") => Some(false),
        Some(other) => {
            faults.shape(
                &node.path_of("head"),
                format!("`head` is \"arrow\" or \"none\", not \"{other}\""),
            );
            None
        }
        None => None,
    };
    let stroke = stroke?;
    // The head's size is a multiple of the stroke, so it grows with it.
    let scaled = |faults: &mut Faults, key: &str, factor: i64| {
        let size = i64::from(stroke)
            .checked_mul(factor)
            .filter(|product| product.checked_rem(1000) == Some(0))
            .and_then(|product| product.checked_div(1000))
            .and_then(|size| i32::try_from(size).ok());
        if size.is_none() {
            faults.shape(
                &node.path_of(key),
                format!("`{key}` times the stroke is not a multiple of 1/{SUBUNITS} units"),
            );
        }
        size
    };
    let head = if has_head? {
        let length = scaled(faults, "head_length", length?);
        let width = scaled(faults, "head_width", width?);
        Some(ArrowHead {
            length: length?,
            width: width?,
        })
    } else {
        None
    };
    Some(EdgeStyle {
        stroke,
        corner: corner?,
        head,
        label_gap: label_gap?,
        label_margin: label_margin?,
        dash: dash?,
    })
}

/// A multiplier in thousandths, at least zero; absent, the default.
fn factor_milli(faults: &mut Faults, node: Node<'_>, key: &str, default: i64) -> Option<i64> {
    let Some(value) = node.table.get(key) else {
        return Some(default);
    };
    let milli = milli_of(value).filter(|m| (0..=LENGTH_LIMIT_MILLI).contains(m));
    if milli.is_none() {
        faults.shape(
            &node.path_of(key),
            format!("`{key}` must be a number from 0 with at most three decimal places"),
        );
    }
    milli
}

pub(super) fn spacing(faults: &mut Faults, node: Node<'_>) -> Option<Spacing> {
    node.only(
        faults,
        &[
            "column_gap",
            "row_gap",
            "clearance",
            "lane_pitch",
            "margin",
            "title_gap",
        ],
    );
    let column_gap = node.length(faults, "column_gap", 0);
    let row_gap = node.length(faults, "row_gap", 0);
    let clearance = node.length(faults, "clearance", 0);
    let lane_pitch = node.length(faults, "lane_pitch", 1);
    let margin = insets(faults, node, "margin");
    let title_gap = node.length(faults, "title_gap", 0);
    Some(Spacing {
        column_gap: column_gap?,
        row_gap: row_gap?,
        clearance: clearance?,
        lane_pitch: lane_pitch?,
        margin: margin?,
        title_gap: title_gap?,
    })
}
