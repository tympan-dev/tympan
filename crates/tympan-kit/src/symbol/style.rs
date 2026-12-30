//! How an element is painted: its brushes and what it inherits.

use tympan_model::kit::{Rgb8, Tone};

use super::ink::Ends;
use super::path::{self, Affine};
use super::xml::Element;
use super::{bad, number, one_of};

/// A `fill` or `stroke` value.
#[derive(Clone, Debug)]
pub(super) enum Brush {
    None,
    Tone(Tone),
    Gradient(String),
}

/// What an element inherits from those around it.
#[derive(Clone, Debug)]
pub(super) struct State {
    pub(super) transform: Affine,
    pub(super) fill: Option<Brush>,
    pub(super) stroke: Brush,
    pub(super) width: f64,
    pub(super) ends: Ends,
}

fn hex(text: &str) -> Option<Rgb8> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |at: usize| {
        digits
            .get(at..at.saturating_add(2))
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
    };
    Some(Rgb8 {
        r: channel(0)?,
        g: channel(2)?,
        b: channel(4)?,
    })
}

/// `#RRGGBB`, `var(--tone)` with an optional `#RRGGBB` for viewers of the file itself, or
/// `currentColor`, which is the box's line.
pub(super) fn tone(text: &str) -> Option<Tone> {
    if text == "currentColor" {
        return Some(Tone::Line);
    }
    if let Some(colour) = hex(text) {
        return Some(Tone::Fixed(colour));
    }
    let inner = text.strip_prefix("var(--")?.strip_suffix(')')?;
    let name = match inner.split_once(',') {
        None => inner,
        Some((name, fallback)) => {
            hex(fallback.trim_ascii())?;
            name
        }
    };
    match name.trim_ascii_end() {
        "fill" => Some(Tone::Fill),
        "line" => Some(Tone::Line),
        "text" => Some(Tone::Text),
        "paper" => Some(Tone::Paper),
        "ink" => Some(Tone::Ink),
        _ => None,
    }
}

pub(super) fn brush(element: &Element, key: &str) -> Result<Option<Brush>, String> {
    let Some(text) = element.attribute(key) else {
        return Ok(None);
    };
    let found = if text == "none" {
        Some(Brush::None)
    } else if let Some(id) = text
        .strip_prefix("url(#")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        Some(Brush::Gradient(id.to_owned()))
    } else {
        tone(text).map(Brush::Tone)
    };
    found.map(Some).ok_or_else(|| bad(element, key))
}

/// The state inside `element`.
pub(super) fn inherit(element: &Element, mut state: State) -> Result<State, String> {
    if let Some(text) = element.attribute("transform") {
        let own = path::transform(text).ok_or_else(|| bad(element, "transform"))?;
        state.transform = state.transform.then(own);
    }
    if let Some(fill) = brush(element, "fill")? {
        state.fill = Some(fill);
    }
    if let Some(stroke) = brush(element, "stroke")? {
        state.stroke = stroke;
    }
    state.width = number(element, "stroke-width", state.width)?;
    if state.width < 0.0 {
        return Err(bad(element, "stroke-width"));
    }
    if let Some(round) = one_of(element, "stroke-linecap", "butt")? {
        state.ends.caps = round;
    }
    if let Some(round) = one_of(element, "stroke-linejoin", "miter")? {
        state.ends.joins = round;
    }
    Ok(state)
}
