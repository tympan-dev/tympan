//! `[box.*]` and `[border.*]`, before a theme colours them.

use super::faults::Faults;
use super::node::Node;
use super::number::{LENGTH_LIMIT_MILLI, SUBUNITS, insets, length_of};
use toml::Value;
use tympan_model::diag::Code;
use tympan_model::geom::Insets;
use tympan_model::kit::{BorderStyle, BoxStyle};
use tympan_model::outline::BoxShape;

/// A box style whose colour is still a name: each theme has its own colours.
pub(super) struct BoxSpec {
    pub(super) path: String,
    pub(super) style: BoxStyle,
    pub(super) color: Option<String>,
}

pub(super) fn box_style(faults: &mut Faults, node: Node<'_>) -> Option<BoxSpec> {
    node.only(
        faults,
        &[
            "radius",
            "stroke",
            "padding",
            "color",
            "heading_gap",
            "shape",
            "widths",
        ],
    );
    let radius = node.length(faults, "radius", 0);
    let stroke = node.length(faults, "stroke", 0);
    let padding = insets(faults, node, "padding");
    let heading_gap = node.length_or(faults, "heading_gap", 0, 0);
    let color = node.optional_text(faults, "color").map(str::to_owned);
    let shape = shape(faults, node, padding, stroke);
    let widths = widths(faults, node);
    // A shape has its own outline and asks its own least padding; rounded corners must clear text.
    if let (Some(shape), Some(padding), Some(radius), Some(stroke)) =
        (shape, padding, radius, stroke)
    {
        let check_padding = match shape {
            BoxShape::Rectangle | BoxShape::Person => Some(padding),
            BoxShape::Document => Some(Insets {
                bottom: radius,
                ..padding
            }),
            BoxShape::Cylinder
            | BoxShape::Hexagon
            | BoxShape::Queue
            | BoxShape::Diamond
            | BoxShape::Pill
            | BoxShape::Oval
            | BoxShape::Circle
            | BoxShape::Cloud
            | BoxShape::Text => None,
        };
        if let Some(least) = check_padding.and_then(|p| p.past_corner(radius, stroke)) {
            faults.add(
                Code::K009,
                &node.path_of("padding"),
                format!(
                    "The round corner of this box style reaches into its padding; write `{}` \
                     or more, or a smaller radius.",
                    least.written()
                ),
            );
        }
    }
    Some(BoxSpec {
        path: node.path.to_owned(),
        style: BoxStyle {
            radius: radius?,
            stroke: stroke?,
            dash: None,
            padding: padding?,
            color: None,
            heading_gap: heading_gap?,
            shape: shape?,
            widths: widths?,
        },
        color,
    })
}

/// `widths = [96, 128, 160, 208, 272]`: even positive whole scene units, strictly ascending;
/// absent or empty disables quantized widths.
pub(super) fn widths(faults: &mut Faults, node: Node<'_>) -> Option<Vec<i32>> {
    let Some(value) = node.table.get("widths") else {
        return Some(Vec::new());
    };
    let path = node.path_of("widths");
    let Some(items) = value.as_array() else {
        node.wrong(
            faults,
            "widths",
            value,
            "an array of even positive whole numbers",
        );
        return None;
    };
    let max_units = LENGTH_LIMIT_MILLI.checked_div(1000).unwrap_or(0);
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let valid = item
            .as_integer()
            .filter(|&n| n > 0 && n.checked_rem(2) == Some(0) && n <= max_units)
            .and_then(|n| n.checked_mul(SUBUNITS))
            .and_then(|n| i32::try_from(n).ok());
        let Some(w) = valid else {
            faults.shape(
                &path,
                "`widths` must be strictly ascending even positive whole numbers".to_owned(),
            );
            return None;
        };
        if let Some(&prev) = out.last()
            && w <= prev
        {
            faults.shape(
                &path,
                "`widths` must be strictly ascending even positive whole numbers".to_owned(),
            );
            return None;
        }
        out.push(w);
    }
    Some(out)
}

/// `shape = "cylinder"`: absent, a rectangle. The padding leaves the outline's ends and the
/// border their room, so that no text touches either.
pub(super) fn shape(
    faults: &mut Faults,
    node: Node<'_>,
    padding: Option<Insets>,
    stroke: Option<i32>,
) -> Option<BoxShape> {
    let Some(name) = node.optional_text(faults, "shape") else {
        return Some(BoxShape::Rectangle);
    };
    let Some(shape) = BoxShape::from_name(name) else {
        let names: Vec<&str> = BoxShape::names().collect();
        faults.shape(
            &node.path_of("shape"),
            format!("`shape` is one of {}", names.join(", ")),
        );
        return None;
    };
    let (padding, stroke, room) = (padding?, stroke?, shape.room());
    if shape == BoxShape::Text && stroke != 0 {
        faults.shape(
            &node.path_of("stroke"),
            "a text has no border: its `stroke` is 0".to_owned(),
        );
        return None;
    }
    // A box that asks for an outline has to get one.
    let named = node.path.rsplit('.').next().unwrap_or_default();
    let outlined = ["plain", "container"].contains(&named)
        || BoxShape::from_name(named).is_some_and(|its| its != BoxShape::Text);
    if shape == BoxShape::Text && outlined {
        faults.shape(
            &node.path_of("shape"),
            format!("the box style `{named}` has an outline: it is no text"),
        );
        return None;
    }
    let fits = |side: i32, least: i32| least == 0 || side >= least.saturating_add(stroke);
    if fits(padding.top, room.top)
        && fits(padding.right, room.right)
        && fits(padding.bottom, room.bottom)
        && fits(padding.left, room.left)
    {
        Some(shape)
    } else {
        let units = |v: i32| v.saturating_add(stroke) >> 10;
        let least = |v: i32| if v == 0 { 0 } else { units(v) };
        faults.shape(
            &node.path_of("padding"),
            format!(
                "the padding of a {name} is at least [{}, {}, {}, {}]",
                least(room.top),
                least(room.right),
                least(room.bottom),
                least(room.left)
            ),
        );
        None
    }
}

/// `dash = [on, off]`: two lengths above 0; absent, the line is solid.
pub(super) fn dash(faults: &mut Faults, node: Node<'_>) -> Option<Option<(i32, i32)>> {
    let Some(value) = node.table.get("dash") else {
        return Some(None);
    };
    let path = node.path_of("dash");
    let values: Vec<&Value> = if let Value::Array(items) = value {
        items.iter().collect()
    } else {
        Vec::new()
    };
    let &[on, off] = values.as_slice() else {
        faults.shape(&path, "`dash` is two lengths, [dash, gap]".to_owned());
        return None;
    };
    let on = length_of(faults, &path, "dash", on, 1);
    let off = length_of(faults, &path, "dash", off, 1);
    Some(Some((on?, off?)))
}

/// `[border.<name>]`: what a box's `border` makes of the border of its style.
pub(super) fn border_style(faults: &mut Faults, node: Node<'_>) -> Option<BorderStyle> {
    node.only(faults, &["stroke", "dash"]);
    let dash = dash(faults, node);
    let stroke = match node.table.get("stroke") {
        Some(_) => node.length(faults, "stroke", 1).map(Some),
        None => Some(None),
    };
    Some(BorderStyle {
        stroke: stroke?,
        dash: dash?,
    })
}
