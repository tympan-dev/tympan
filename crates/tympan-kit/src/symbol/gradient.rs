//! `linearGradient`: read, and laid on a shape.

use tympan_model::kit::{Paint, Stop, Tone};

use super::path::{Affine, Numbers, P, p};
use super::style::tone;
use super::xml::Element;
use super::{Reader, SUBUNITS, bad, number, only, point};

/// The most colours one gradient may have.
const MOST_STOPS: usize = 16;

/// A `linearGradient`, in the user space of whatever uses it.
pub(super) struct Gradient {
    pub(super) id: String,
    pub(super) from: P,
    pub(super) to: P,
    pub(super) stops: Vec<Stop<Tone>>,
}

impl Reader {
    /// Every gradient of the file, wherever its `defs` stand, since a shape may come first.
    pub(super) fn gradients(&mut self, element: &Element) -> Result<(), String> {
        for child in &element.children {
            if child.name == "defs" {
                only(child, &["id"])?;
                for gradient in &child.children {
                    let gradient = self.gradient(gradient)?;
                    self.gradients.push(gradient);
                }
            } else {
                self.gradients(child)?;
            }
        }
        Ok(())
    }

    fn gradient(&self, element: &Element) -> Result<Gradient, String> {
        if element.name != "linearGradient" {
            return Err(format!(
                "`{}` in `defs` is not supported: only `linearGradient` is",
                element.name
            ));
        }
        only(element, &["id", "x1", "y1", "x2", "y2", "gradientUnits"])?;
        if element.attribute("gradientUnits") != Some("userSpaceOnUse") {
            return Err("`linearGradient` must state gradientUnits=\"userSpaceOnUse\"".to_owned());
        }
        let id = element
            .attribute("id")
            .ok_or("`linearGradient` has no `id`")?;
        if self.gradients.iter().any(|g| g.id == id) {
            return Err(format!("two `linearGradient` have the id `{id}`"));
        }
        let from = p(number(element, "x1", 0.0)?, number(element, "y1", 0.0)?);
        let to = p(number(element, "x2", 0.0)?, number(element, "y2", 0.0)?);
        let mut stops: Vec<Stop<Tone>> = Vec::new();
        for stop in &element.children {
            if stop.name != "stop" || !stop.children.is_empty() {
                return Err(format!(
                    "`{}` in a `linearGradient` is not supported",
                    stop.name
                ));
            }
            only(stop, &["offset", "stop-color"])?;
            let at = stop
                .attribute("offset")
                .and_then(|text| {
                    let (text, whole) = match text.strip_suffix('%') {
                        Some(percent) => (percent, 100.0),
                        None => (text, 1.0),
                    };
                    let mut input = Numbers::new(text);
                    let value = input.number().filter(|_| input.done())? / whole;
                    (0.0..=1.0)
                        .contains(&value)
                        .then(|| {
                            format!("{:.0}", (value * SUBUNITS).round())
                                .parse::<u16>()
                                .ok()
                        })
                        .flatten()
                })
                .filter(|at| stops.last().is_none_or(|last| last.at <= *at))
                .ok_or_else(|| bad(stop, "offset"))?;
            let color = stop
                .attribute("stop-color")
                .and_then(tone)
                .ok_or_else(|| bad(stop, "stop-color"))?;
            stops.push(Stop { at, color });
        }
        if !(2..=MOST_STOPS).contains(&stops.len()) {
            return Err(format!("`linearGradient` needs 2 to {MOST_STOPS} stops"));
        }
        Ok(Gradient {
            id: id.to_owned(),
            from,
            to,
            stops,
        })
    }

    /// A gradient as painted under `transform`. Its colour stays constant across the lines it
    /// was constant across, which a stretch or shear turns, so the far end is found from the
    /// gradient's normal rather than by mapping the point.
    pub(super) fn paint(&self, id: &str, transform: Affine) -> Result<Paint<Tone>, String> {
        let gradient = self
            .gradients
            .iter()
            .find(|g| g.id == id)
            .ok_or_else(|| format!("there is no `linearGradient` with the id `{id}`"))?;
        let flat = || format!("`linearGradient` `{id}` has no direction");
        let (dx, dy) = (
            gradient.to.x - gradient.from.x,
            gradient.to.y - gradient.from.y,
        );
        let square = dx * dx + dy * dy;
        let Affine { a, b, c, d, .. } = transform;
        let det = a * d - b * c;
        if square < 1e-12 || det.abs() < 1e-12 {
            return Err(flat());
        }
        // The inverse transpose of the linear part, applied to d / |d|^2.
        let (nx, ny) = (
            (d * dx - b * dy) / det / square,
            (a * dy - c * dx) / det / square,
        );
        let normal = nx * nx + ny * ny;
        let from = transform.point(gradient.from);
        let to = p(from.x + nx / normal, from.y + ny / normal);
        match (point(from), point(to)) {
            (Some(from), Some(to)) if from != to => Ok(Paint::Linear {
                from,
                to,
                stops: gradient.stops.clone(),
            }),
            _ => Err(flat()),
        }
    }
}
