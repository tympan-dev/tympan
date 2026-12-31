//! One `[shape.<name>]`: its contour, how it is sized and where edges may meet it.

use toml::de::DeValue;
use tympan_model::diag::Code;
use tympan_model::geom::Insets;
use tympan_model::id::Name;
use tympan_model::pack::{ShapePortRule, ShapePorts, ShapeSizing, ShapeTemplate};

use super::tables::{inner, text_of};
use crate::read::{Field, Table};
use crate::sink::Sink;

const SHAPE_KEYS: [&str; 5] = ["path", "contour_1000", "detail", "sizing", "ports"];
const PORT_KEYS: [&str; 4] = ["n", "e", "s", "w"];

/// The kinds of `sizing`, each with the keys it takes.
const KINDS: [(&str, &[&str]); 3] = [
    ("nine_slice", &["kind", "insets", "slant", "fold"]),
    ("extruded", &["kind", "insets", "cap"]),
    ("proportional", &["kind", "slot"]),
];

pub(super) fn parse_shape_template(
    sink: &mut Sink,
    name: Name,
    table: &Table<'_, '_>,
    origin_path: &str,
) -> Option<ShapeTemplate> {
    table.known_keys(sink, &SHAPE_KEYS, |_, _| None);
    let path = text_of(sink, table, "path");
    let contour = text_of(sink, table, "contour_1000");
    if path.is_some()
        && let Some(field) = table.get("contour_1000")
    {
        field.error(sink, Code::S013, || {
            format!(
                "{} does not go with `path`: a shape has one outline.",
                field.path
            )
        });
    }
    let detail = text_of(sink, table, "detail");
    let sizing = match inner(sink, table, "sizing") {
        Some(sizing) => parse_shape_sizing(sink, &sizing),
        None => default_sizing(),
    };
    let ports = inner(sink, table, "ports")
        .map(|ports| parse_shape_ports(sink, &ports))
        .unwrap_or_default();

    let normalized_1000 = path.is_none();
    let Some(path) = path.or(contour) else {
        sink.error(
            Code::K005,
            Some(name.as_str()),
            Some(origin_path),
            table.span,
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

fn default_insets() -> Insets {
    Insets {
        top: 10 * 1024,
        right: 14 * 1024,
        bottom: 10 * 1024,
        left: 14 * 1024,
    }
}

fn default_sizing() -> ShapeSizing {
    ShapeSizing::NineSlice {
        insets: default_insets(),
        slant: 0,
    }
}

fn parse_shape_sizing(sink: &mut Sink, table: &Table<'_, '_>) -> ShapeSizing {
    let kind = table
        .get("kind")
        .and_then(|field| field.word(sink, &KINDS.map(|(kind, _)| (kind, kind))))
        .unwrap_or("nine_slice");
    let keys = KINDS
        .iter()
        .find(|(name, _)| *name == kind)
        .map_or(&[][..], |(_, keys)| *keys);
    table.known_keys(sink, keys, |key, _| {
        KINDS
            .iter()
            .any(|(_, keys)| keys.contains(&key))
            .then(|| {
                format!(
                    ": a shape sized `{kind}` takes {}; take `{key}` out.",
                    keys.join(", ")
                )
            })
            .or_else(|| {
                (key == "aspect").then(|| {
                    ": no shape is held to a ratio of its sides; size the box with `width` and \
                     `height`, and take `aspect` out."
                        .to_owned()
                })
            })
    });

    let insets = four(sink, table, "insets", read_subunits).map_or_else(default_insets, |n| {
        let [top, right, bottom, left] = n;
        Insets {
            top,
            right,
            bottom,
            left,
        }
    });
    let slant = one(sink, table, "slant");
    let fold = one(sink, table, "fold");
    if slant.is_some()
        && let Some(field) = table.get("fold")
    {
        field.error(sink, Code::S013, || {
            format!("{} is another word for `slant`; write one.", field.path)
        });
    }
    match kind {
        "proportional" => ShapeSizing::Proportional {
            slot_permille: four(sink, table, "slot", read_permille).unwrap_or([140, 200, 860, 820]),
            aspect_permille: None,
        },
        "extruded" => ShapeSizing::Extruded {
            insets,
            cap: one(sink, table, "cap").unwrap_or(12 * 1024),
        },
        _ => ShapeSizing::NineSlice {
            insets,
            slant: slant.or(fold).unwrap_or(0),
        },
    }
}

/// A size under `key`.
fn one(sink: &mut Sink, table: &Table<'_, '_>, key: &str) -> Option<i32> {
    let field = table.get(key)?;
    let value = read_subunits(field.node.value);
    if value.is_none() {
        field.wrong_type(sink, "a number");
    }
    value
}

/// The four numbers of the array under `key`.
fn four(
    sink: &mut Sink,
    table: &Table<'_, '_>,
    key: &str,
    read: impl Fn(&DeValue<'_>) -> Option<i32>,
) -> Option<[i32; 4]> {
    let field = table.get(key)?;
    let elements = field.array(sink, "an array of four numbers")?;
    let read: Vec<i32> = elements.iter().filter_map(|e| read(e.node.value)).collect();
    let four = <[i32; 4]>::try_from(read)
        .ok()
        .filter(|_| elements.len() == 4);
    if four.is_none() {
        field.error(sink, Code::S013, || {
            format!("{} must be an array of four numbers.", field.path)
        });
    }
    four
}

fn parse_shape_ports(sink: &mut Sink, table: &Table<'_, '_>) -> ShapePorts {
    table.known_keys(sink, &PORT_KEYS, |_, _| None);
    let mut out = ShapePorts::default();
    for (key, field) in table.fields() {
        let slot = match key {
            "n" => &mut out.n,
            "e" => &mut out.e,
            "s" => &mut out.s,
            "w" => &mut out.w,
            _ => continue,
        };
        if let Some(rule) = parse_port_rule(sink, &field) {
            *slot = rule;
        }
    }
    out
}

fn parse_port_rule(sink: &mut Sink, field: &Field<'_, '_>) -> Option<ShapePortRule> {
    if field.node.value.as_str().is_some() {
        let words = ["all", "mid", "slant_e", "slant_w"].map(|w| (w, w));
        return Some(match field.word(sink, &words)? {
            "mid" => ShapePortRule::Mid,
            "slant_e" => ShapePortRule::SlantEast,
            "slant_w" => ShapePortRule::SlantWest,
            _ => ShapePortRule::All,
        });
    }
    let elements = field.array(sink, "a word or [from, to]")?;
    let [from, to] = elements.as_slice() else {
        field.error(sink, Code::S013, || {
            format!("{} must be [from, to].", field.path)
        });
        return None;
    };
    let start = read_subunits(from.node.value).unwrap_or(0);
    let end_inset = to
        .node
        .value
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
    Some(ShapePortRule::Span { start, end_inset })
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
