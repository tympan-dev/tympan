//! One `[shape.<name>]`: its contour, how it is sized and where edges may meet it.

use toml::de::{DeTable, DeValue};
use tympan_model::diag::Code;
use tympan_model::geom::Insets;
use tympan_model::id::Name;
use tympan_model::pack::{ShapePortRule, ShapePorts, ShapeSizing, ShapeTemplate};
use tympan_model::span::Span;

use crate::read::entries;
use crate::sink::Sink;

pub(super) fn parse_shape_template(
    sink: &mut Sink,
    name: Name,
    tbl: &DeTable<'_>,
    origin_path: &str,
    span: Span,
) -> Option<ShapeTemplate> {
    let mut path = None;
    let mut normalized_1000 = false;
    let mut detail = None;
    let mut sizing = ShapeSizing::NineSlice {
        insets: Insets {
            top: 10 * 1024,
            right: 14 * 1024,
            bottom: 10 * 1024,
            left: 14 * 1024,
        },
        slant: 0,
    };
    let mut ports = ShapePorts::default();

    for (k, _, v) in entries(tbl) {
        match k {
            "path" => {
                if let Some(s) = v.value.as_str() {
                    path = Some(s.to_owned());
                    normalized_1000 = false;
                }
            }
            "contour_1000" => {
                if let Some(s) = v.value.as_str() {
                    path = Some(s.to_owned());
                    normalized_1000 = true;
                }
            }
            "detail" => {
                if let Some(s) = v.value.as_str() {
                    detail = Some(s.to_owned());
                }
            }
            "sizing" => {
                if let Some(stbl) = v.value.as_table() {
                    sizing = parse_shape_sizing(stbl);
                }
            }
            "ports" => {
                if let Some(ptbl) = v.value.as_table() {
                    ports = parse_shape_ports(ptbl);
                }
            }
            _ => {}
        }
    }

    let Some(path) = path else {
        sink.error(
            Code::K005,
            Some(name.as_str()),
            Some(origin_path),
            span,
            || {
                format!(
                    "Shape '{}' must state `path` or `contour_1000`.",
                    name.as_str()
                )
            },
        );
        return None;
    };

    Some(ShapeTemplate {
        name,
        sizing,
        path,
        detail,
        normalized_1000,
        ports,
    })
}

fn parse_shape_sizing(tbl: &DeTable<'_>) -> ShapeSizing {
    let mut kind = "nine_slice";
    let mut insets = [10 * 1024, 14 * 1024, 10 * 1024, 14 * 1024];
    let mut slant = 0i32;
    let mut cap = 12 * 1024;
    let mut slot_permille = [140, 200, 860, 820];
    let mut aspect_permille = None;

    for (k, _, v) in entries(tbl) {
        match k {
            "kind" => {
                if let Some(s) = v.value.as_str() {
                    kind = match s {
                        "proportional" => "proportional",
                        "extruded" => "extruded",
                        _ => "nine_slice",
                    };
                }
            }
            "insets" => insets = numbers(v.value, read_subunits).unwrap_or(insets),
            "slant" | "fold" => {
                if let Some(n) = read_subunits(v.value) {
                    slant = n;
                }
            }
            "cap" => {
                if let Some(n) = read_subunits(v.value) {
                    cap = n;
                }
            }
            "slot" => slot_permille = numbers(v.value, read_permille).unwrap_or(slot_permille),
            "aspect" => {
                aspect_permille = numbers(v.value, read_permille).or(aspect_permille);
            }
            _ => {}
        }
    }

    let insets = Insets {
        top: insets[0],
        right: insets[1],
        bottom: insets[2],
        left: insets[3],
    };
    match kind {
        "proportional" => ShapeSizing::Proportional {
            slot_permille,
            aspect_permille,
        },
        "extruded" => ShapeSizing::Extruded { insets, cap },
        _ => ShapeSizing::NineSlice { insets, slant },
    }
}

/// The `N` numbers of an array that holds exactly as many that can be read.
fn numbers<const N: usize>(
    value: &DeValue<'_>,
    read: impl Fn(&DeValue<'_>) -> Option<i32>,
) -> Option<[i32; N]> {
    let held = value.as_array()?.iter().filter_map(|e| read(e.get_ref()));
    held.collect::<Vec<i32>>().try_into().ok()
}

fn parse_shape_ports(tbl: &DeTable<'_>) -> ShapePorts {
    let mut out = ShapePorts::default();
    for (k, _, v) in entries(tbl) {
        let rule = parse_port_rule(v.value);
        match k {
            "n" => out.n = rule,
            "e" => out.e = rule,
            "s" => out.s = rule,
            "w" => out.w = rule,
            _ => {}
        }
    }
    out
}

fn parse_port_rule(val: &DeValue<'_>) -> ShapePortRule {
    if let Some(s) = val.as_str() {
        return match s {
            "mid" => ShapePortRule::Mid,
            "slant_e" => ShapePortRule::SlantEast,
            "slant_w" => ShapePortRule::SlantWest,
            _ => ShapePortRule::All,
        };
    }
    if let Some(arr) = val.as_array()
        && arr.len() == 2
    {
        let start = read_subunits(arr[0].get_ref()).unwrap_or(0);
        let end_inset = arr[1]
            .get_ref()
            .as_str()
            .and_then(|s| {
                let inner = s.trim().strip_prefix('{')?.strip_suffix('}')?.trim();
                let (_, rhs) = inner.split_once('-')?;
                rhs.trim()
                    .parse::<i32>()
                    .ok()
                    .map(|n| n.saturating_mul(1024))
            })
            .unwrap_or(0);
        return ShapePortRule::Span { start, end_inset };
    }
    ShapePortRule::All
}

fn read_subunits(val: &DeValue<'_>) -> Option<i32> {
    match val {
        DeValue::Integer(n) => n
            .as_str()
            .parse::<i32>()
            .ok()
            .map(|v| v.saturating_mul(1024)),
        DeValue::Float(f) => crate::number::decimal(f.as_str()).ok(),
        _ => None,
    }
}

fn read_permille(val: &DeValue<'_>) -> Option<i32> {
    match val {
        DeValue::Float(f) => {
            let s = f.as_str();
            let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
            let w: i32 = whole.parse().ok()?;
            let mut f_val = 0i32;
            let mut mult = 100i32;
            for b in frac.bytes().take(3) {
                if !b.is_ascii_digit() {
                    return None;
                }
                f_val = f_val.saturating_add(i32::from(b - b'0').saturating_mul(mult));
                mult /= 10;
            }
            // The sign belongs to the fraction as well, and "-0" would lose it.
            let part = if whole.starts_with('-') {
                -f_val
            } else {
                f_val
            };
            Some(w.saturating_mul(1000).saturating_add(part))
        }
        DeValue::Integer(n) => n
            .as_str()
            .parse::<i32>()
            .ok()
            .map(|v| v.saturating_mul(1000)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_permille_keeps_its_sign() {
        let read = |text: &str| {
            let table = toml::de::DeTable::parse(text).unwrap();
            read_permille(table.get_ref().get("v").unwrap().get_ref())
        };
        assert_eq!(read("v = 0.19"), Some(190));
        assert_eq!(read("v = 1.5"), Some(1500));
        assert_eq!(read("v = -0.5"), Some(-500));
        assert_eq!(read("v = -1.25"), Some(-1250));
        assert_eq!(read("v = -2"), Some(-2000));
    }
}
