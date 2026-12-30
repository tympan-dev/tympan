//! `[text.*]` and `[math]`: how words are set.

use super::faults::Faults;
use super::files::Fonts;
use super::node::Node;
use std::collections::BTreeMap;
use toml::Value;
use tympan_model::diag::Code;
use tympan_model::kit::{Feature, MathFace, TextRoles, TextStyle};
use tympan_model::near;

pub(super) fn feature(text: &str) -> Option<Feature> {
    match text.split_once('=') {
        None => Feature::new(text, 1),
        Some((tag, value)) => Feature::new(tag, value.parse().ok()?),
    }
}

pub(super) fn text_style(faults: &mut Faults, node: Node<'_>, fonts: &Fonts) -> Option<TextStyle> {
    node.only(
        faults,
        &[
            "font",
            "size",
            "weight",
            "optical_size",
            "tracking",
            "features",
            "line_height",
            "uppercase",
            "wrap_width",
            "fallbacks",
            "mono",
            "italic",
        ],
    );
    let lookup_font = |faults: &mut Faults, key: &str, name: &str| {
        let id = fonts.ids.get(name).copied();
        if id.is_none() {
            let meant = near::ending(name, fonts.ids.keys().map(String::as_str));
            faults.add(
                Code::K003,
                &node.path_of(key),
                format!("the kit has no font `{name}`{meant}"),
            );
        }
        id
    };
    let font = node
        .text(faults, "font")
        .and_then(|name| lookup_font(faults, "font", name));
    let size = node.length(faults, "size", 1);
    let weight = node.required(faults, "weight").and_then(|value| {
        let weight = value
            .as_integer()
            .and_then(|w| u16::try_from(w).ok())
            .filter(|w| (1..=1000).contains(w));
        if weight.is_none() {
            faults.shape(
                &node.path_of("weight"),
                "`weight` must be a whole number from 1 to 1000".to_owned(),
            );
        }
        weight
    });
    let optical_size = match node.table.get("optical_size") {
        None => Some(None),
        Some(_) => node.length(faults, "optical_size", 1).map(Some),
    };
    let tracking = node.length_or(faults, "tracking", i64::MIN, 0);
    let line_height = node.length(faults, "line_height", 1);
    let uppercase = node.flag(faults, "uppercase");
    let wrap_width = match node.table.get("wrap_width") {
        None => Some(None),
        Some(_) => node.length(faults, "wrap_width", 1).map(Some),
    };
    let mut fallbacks = Vec::new();
    let mut fallbacks_ok = true;
    match node.table.get("fallbacks") {
        None => {}
        Some(Value::Array(items)) => {
            for item in items {
                match item.as_str() {
                    Some(name) => match lookup_font(faults, "fallbacks", name) {
                        Some(id) => fallbacks.push(id),
                        None => fallbacks_ok = false,
                    },
                    None => {
                        fallbacks_ok = false;
                        faults.shape(
                            &node.path_of("fallbacks"),
                            "`fallbacks` must be an array of font names".to_owned(),
                        );
                    }
                }
            }
        }
        Some(other) => {
            fallbacks_ok = false;
            node.wrong(faults, "fallbacks", other, "an array of font names");
        }
    }
    let mono = match node.table.get("mono") {
        None => Some(None),
        Some(_) => node
            .text(faults, "mono")
            .and_then(|name| lookup_font(faults, "mono", name))
            .map(Some),
    };
    let italic = match node.table.get("italic") {
        None => Some(None),
        Some(_) => node
            .text(faults, "italic")
            .and_then(|name| lookup_font(faults, "italic", name))
            .map(Some),
    };
    let mut features = Vec::new();
    let mut features_ok = true;
    match node.table.get("features") {
        None => {}
        Some(Value::Array(items)) => {
            for item in items {
                match item.as_str().and_then(feature) {
                    Some(feature) => features.push(feature),
                    None => {
                        features_ok = false;
                        faults.shape(
                            &node.path_of("features"),
                            "a feature is a four-letter tag, or `tag=value`: \"kern\", \"liga=0\""
                                .to_owned(),
                        );
                    }
                }
            }
        }
        Some(other) => {
            features_ok = false;
            node.wrong(faults, "features", other, "an array of strings");
        }
    }
    Some(TextStyle {
        font: font?,
        size: size?,
        weight: weight?,
        optical_size: optical_size?,
        tracking: tracking?,
        features: features_ok.then_some(features)?,
        line_height: line_height?,
        uppercase,
        wrap_width: wrap_width?,
        fallbacks: fallbacks_ok.then_some(fallbacks)?,
        mono: mono?,
        italic: italic?,
    })
}

/// `[math]`: which of the kit's fonts sets math, and the least size of a script.
pub(super) fn math_face(faults: &mut Faults, node: Node<'_>, fonts: &Fonts) -> Option<MathFace> {
    node.only(faults, &["font", "smallest"]);
    let font = node.text(faults, "font").and_then(|name| {
        let id = fonts.ids.get(name).copied();
        if id.is_none() {
            faults.add(
                Code::K003,
                &node.path_of("font"),
                format!("the kit has no font `{name}`"),
            );
        }
        id
    });
    let smallest = node.length(faults, "smallest", 1);
    Some(MathFace {
        font: font?,
        smallest: smallest?,
    })
}

/// The text roles every kit has.
pub(super) const TEXT_ROLES: [&str; 5] = ["title", "box", "note", "group", "edge"];

pub(super) fn text_roles(text: &BTreeMap<String, TextStyle>) -> Option<TextRoles> {
    let role = |name: &str| text.get(name).cloned();
    Some(TextRoles {
        title: role("title")?,
        label: role("box")?,
        note: role("note")?,
        group: role("group")?,
        edge: role("edge")?,
    })
}
