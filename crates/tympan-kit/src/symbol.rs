//! Reading a symbol: the safe subset of SVG of the [source and kit RFC, "A kit"], flattened
//! into the model's painted paths. The subset is listed in the crate documentation; whatever
//! is not on that list is refused (K007), never skipped, so a symbol draws as it was written
//! or not at all.
//!
//! [source and kit RFC, "A kit"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-source-and-kit.md#a-kit

mod ink;
mod path;
mod xml;

use tympan_model::geom::{PathCommand, Point, Rect};
use tympan_model::kit::{Paint, Rgb8, Shape, Stop, Stroke, Tone};

use ink::Ends;
use path::{Affine, MOST_STEPS, Numbers, P, Step, p};
use xml::Element;

/// Sub-units in one scene unit.
const SUBUNITS: f64 = 1024.0;
/// The farthest a point may be from a symbol's origin, in scene units: the kit's largest length.
const MOST_COORDINATE: f64 = 16_384.0;
/// How far rounding to sub-units and curve approximation may put ink past the bounds.
const SLACK: f64 = 2.0;
/// The most colours one gradient may have.
const MOST_STOPS: usize = 16;

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
/// What any element that paints or groups may state.
const PRESENTATION: &[&str] = &[
    "id",
    "transform",
    "fill",
    "stroke",
    "stroke-width",
    "stroke-linecap",
    "stroke-linejoin",
];

/// A `fill` or `stroke` value.
#[derive(Clone, Debug)]
enum Brush {
    None,
    Tone(Tone),
    Gradient(String),
}

/// What an element inherits from those around it.
#[derive(Clone, Debug)]
struct State {
    transform: Affine,
    fill: Option<Brush>,
    stroke: Brush,
    width: f64,
    ends: Ends,
}

/// A `linearGradient`, in the user space of whatever uses it.
struct Gradient {
    id: String,
    from: P,
    to: P,
    stops: Vec<Stop<Tone>>,
}

struct Reader {
    gradients: Vec<Gradient>,
    shapes: Vec<Shape<Tone>>,
    steps: usize,
    /// The bounds in sub-units: left, top, right, bottom.
    bounds: [f64; 4],
}

/// The painted paths of one symbol file, all inside `bounds`; or why it is refused.
pub(crate) fn read(bytes: &[u8], bounds: Rect) -> Result<Vec<Shape<Tone>>, String> {
    let root = xml::parse(bytes)?;
    if root.name != "svg" {
        return Err(format!("the root element is `{}`, not `svg`", root.name));
    }
    let known: Vec<&str> = ["xmlns", "viewBox"]
        .into_iter()
        .chain(PRESENTATION.iter().copied())
        .filter(|&key| key != "id" && key != "transform")
        .collect();
    only(&root, &known)?;
    if root.attribute("xmlns") != Some(SVG_NAMESPACE) {
        return Err(format!("`svg` must state xmlns=\"{SVG_NAMESPACE}\""));
    }
    let sides = [bounds.x0, bounds.y0, bounds.x1, bounds.y1].map(f64::from);
    if let Some(view) = root.attribute("viewBox") {
        let [x0, y0, x1, y1] = sides.map(|side| side / SUBUNITS);
        let mut input = Numbers::new(view);
        let stated: Vec<f64> = std::iter::from_fn(|| input.number()).take(5).collect();
        if !input.done() || stated != [x0, y0, x1 - x0, y1 - y0] {
            return Err(format!(
                "`viewBox` must be the symbol's bounds, \"{x0} {y0} {} {}\", or be left out",
                x1 - x0,
                y1 - y0
            ));
        }
    }
    let mut reader = Reader {
        gradients: Vec::new(),
        shapes: Vec::new(),
        steps: 0,
        bounds: sides,
    };
    reader.gradients(&root)?;
    let state = State {
        transform: Affine::IDENTITY,
        fill: None,
        stroke: Brush::None,
        width: 1.0,
        ends: Ends::default(),
    };
    let state = inherit(&root, state)?;
    for child in &root.children {
        reader.element(child, &state)?;
    }
    Ok(reader.shapes)
}

/// Refuses every attribute that is not one of `known`.
fn only(element: &Element, known: &[&str]) -> Result<(), String> {
    match element
        .attributes
        .iter()
        .find(|(key, _)| !known.contains(&key.as_str()))
    {
        None => Ok(()),
        Some((key, _)) => Err(format!(
            "`{}` states `{key}`, which is not supported",
            element.name
        )),
    }
}

fn bad(element: &Element, key: &str) -> String {
    format!(
        "`{}` has a `{key}` that is not supported: \"{}\"",
        element.name,
        element
            .attribute(key)
            .unwrap_or_default()
            .chars()
            .take(40)
            .collect::<String>()
    )
}

/// A number attribute; absent, the default.
fn number(element: &Element, key: &str, default: f64) -> Result<f64, String> {
    let Some(text) = element.attribute(key) else {
        return Ok(default);
    };
    let mut input = Numbers::new(text);
    input
        .number()
        .filter(|_| input.done() && !text.contains(','))
        .ok_or_else(|| bad(element, key))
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
fn tone(text: &str) -> Option<Tone> {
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

fn brush(element: &Element, key: &str) -> Result<Option<Brush>, String> {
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
fn inherit(element: &Element, mut state: State) -> Result<State, String> {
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

/// Whether an attribute says `round`, not `other`; `None` where it is not stated.
fn one_of(element: &Element, key: &str, other: &str) -> Result<Option<bool>, String> {
    match element.attribute(key) {
        None => Ok(None),
        Some("round") => Ok(Some(true)),
        Some(value) if value == other => Ok(Some(false)),
        Some(_) => Err(bad(element, key)),
    }
}

/// The nearest sub-unit, when it is one a figure can have.
fn subunits(value: f64) -> Option<i32> {
    let scaled = (value * SUBUNITS).round();
    // Through text: an exact conversion of a whole number, without a lossy cast.
    (scaled.abs() <= MOST_COORDINATE * SUBUNITS)
        .then(|| format!("{scaled:.0}").parse().ok())
        .flatten()
}

fn point(q: P) -> Option<Point> {
    Some(Point {
        x: subunits(q.x)?,
        y: subunits(q.y)?,
    })
}

fn command(step: Step, transform: Affine) -> Option<PathCommand> {
    let at = |q: P| point(transform.point(q));
    Some(match step {
        Step::Move(q) => PathCommand::MoveTo(at(q)?),
        Step::Line(q) => PathCommand::LineTo(at(q)?),
        Step::Quad(c, q) => PathCommand::QuadTo(at(c)?, at(q)?),
        Step::Cubic(a, b, q) => PathCommand::CubicTo(at(a)?, at(b)?, at(q)?),
        Step::Close => PathCommand::Close,
    })
}

/// The painted path as it will be drawn, in sub-units, for measuring.
fn rounded(command: PathCommand) -> Step {
    let at = |q: Point| p(f64::from(q.x), f64::from(q.y));
    match command {
        PathCommand::MoveTo(q) => Step::Move(at(q)),
        PathCommand::LineTo(q) => Step::Line(at(q)),
        PathCommand::QuadTo(c, q) => Step::Quad(at(c), at(q)),
        PathCommand::CubicTo(a, b, q) => Step::Cubic(at(a), at(b), at(q)),
        PathCommand::Close => Step::Close,
    }
}

impl Reader {
    /// Every gradient of the file, wherever its `defs` stand, since a shape may come first.
    fn gradients(&mut self, element: &Element) -> Result<(), String> {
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

    fn element(&mut self, element: &Element, state: &State) -> Result<(), String> {
        let geometry: &[&str] = match element.name.as_str() {
            "defs" => return Ok(()),
            "g" => &[],
            "path" => &["d"],
            "rect" => &["x", "y", "width", "height", "rx", "ry"],
            "circle" => &["cx", "cy", "r"],
            "ellipse" => &["cx", "cy", "rx", "ry"],
            "line" => &["x1", "y1", "x2", "y2"],
            "polyline" | "polygon" => &["points"],
            other => return Err(format!("the element `{other}` is not supported")),
        };
        let known: Vec<&str> = PRESENTATION.iter().chain(geometry).copied().collect();
        only(element, &known)?;
        let state = inherit(element, state.clone())?;
        if element.name == "g" {
            for child in &element.children {
                self.element(child, &state)?;
            }
            return Ok(());
        }
        if let Some(child) = element.children.first() {
            return Err(format!(
                "`{}` in `{}` is not supported",
                child.name, element.name
            ));
        }
        let steps = steps(element)?;
        if !steps.is_empty() {
            self.shape(element, &state, &steps)?;
        }
        Ok(())
    }

    fn shape(&mut self, element: &Element, state: &State, steps: &[Step]) -> Result<(), String> {
        let name = element.name.as_str();
        self.steps = self.steps.saturating_add(steps.len());
        if self.steps > MOST_STEPS {
            return Err(format!("more than {MOST_STEPS} path steps, at a `{name}`"));
        }
        let far = || format!("`{name}` reaches farther than {MOST_COORDINATE} units");
        let path: Vec<PathCommand> = steps
            .iter()
            .map(|step| command(*step, state.transform))
            .collect::<Option<_>>()
            .ok_or_else(far)?;
        let fill = match (&state.fill, name) {
            (_, "line") | (Some(Brush::None), _) => None,
            (None, _) => {
                return Err(format!(
                    "`{name}` states no `fill`; write fill=\"none\" or a colour"
                ));
            }
            (Some(Brush::Tone(tone)), _) => Some(Paint::Solid(*tone)),
            (Some(Brush::Gradient(id)), _) => Some(self.paint(id, state.transform)?),
        };
        let stroke = match &state.stroke {
            Brush::None => None,
            Brush::Gradient(_) => return Err(format!("`{name}` has a gradient stroke")),
            Brush::Tone(tone) => {
                let scale = state.transform.uniform_scale().ok_or_else(|| {
                    format!("`{name}` is stroked under a transform that stretches or shears it")
                })?;
                // Rounded up: ink is never narrower than stated.
                let width = (state.width * scale * SUBUNITS).ceil() / SUBUNITS;
                let width = subunits(width).ok_or_else(far)?;
                (width > 0).then_some(Stroke {
                    color: *tone,
                    width,
                })
            }
        };
        if fill.is_none() && stroke.is_none() {
            return Ok(());
        }
        let half = stroke.map_or(0.0, |s| f64::from(s.width) / 2.0);
        let drawn: Vec<Step> = path.iter().copied().map(rounded).collect();
        // Ends and corners are of the outline: without one there are none.
        let ends = stroke.map_or_else(Ends::default, |_| state.ends);
        let ink = ink::extent(&drawn, half, ends);
        let [x0, y0, x1, y1] = self.bounds;
        let over = (x0 - ink.min.x)
            .max(y0 - ink.min.y)
            .max(ink.max.x - x1)
            .max(ink.max.y - y1);
        if over > SLACK {
            return Err(format!(
                "`{name}` paints {:.3} units outside the symbol's bounds",
                over / SUBUNITS
            ));
        }
        self.shapes.push(Shape {
            path,
            fill,
            stroke,
            round_caps: ends.caps,
            round_joins: ends.joins,
        });
        Ok(())
    }

    /// A gradient as painted under `transform`. Its colour stays constant across the lines it
    /// was constant across, which a stretch or shear turns, so the far end is found from the
    /// gradient's normal rather than by mapping the point.
    fn paint(&self, id: &str, transform: Affine) -> Result<Paint<Tone>, String> {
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

/// The geometry of one shape element, untransformed. A size of zero draws nothing.
fn steps(element: &Element) -> Result<Vec<Step>, String> {
    let n = |key: &str| number(element, key, 0.0);
    let size = |key: &str| {
        let value = n(key)?;
        if value < 0.0 {
            Err(bad(element, key))
        } else {
            Ok(value)
        }
    };
    let text = |key: &str| element.attribute(key).unwrap_or_default();
    Ok(match element.name.as_str() {
        "path" => path::data(text("d")).ok_or_else(|| bad(element, "d"))?,
        "polyline" => path::points(text("points"), false).ok_or_else(|| bad(element, "points"))?,
        "polygon" => path::points(text("points"), true).ok_or_else(|| bad(element, "points"))?,
        "line" => vec![
            Step::Move(p(n("x1")?, n("y1")?)),
            Step::Line(p(n("x2")?, n("y2")?)),
        ],
        "rect" => {
            let (w, h) = (size("width")?, size("height")?);
            // One radius given serves for both.
            let rx = size("rx")?;
            let ry = number(element, "ry", rx)?.max(0.0);
            let rx = if element.attribute("rx").is_some() {
                rx
            } else {
                ry
            };
            if w > 0.0 && h > 0.0 {
                path::rect(n("x")?, n("y")?, w, h, rx, ry)
            } else {
                Vec::new()
            }
        }
        "circle" => {
            let r = size("r")?;
            if r > 0.0 {
                path::ellipse(n("cx")?, n("cy")?, r, r)
            } else {
                Vec::new()
            }
        }
        "ellipse" => {
            let (rx, ry) = (size("rx")?, size("ry")?);
            if rx > 0.0 && ry > 0.0 {
                path::ellipse(n("cx")?, n("cy")?, rx, ry)
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use tympan_model::geom::Rect;

    use super::read;

    /// Thousands of damaged copies of real symbols: read or refused, never a panic.
    #[test]
    fn damaged_files_never_panic() {
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = |below: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            usize::try_from(state % u64::try_from(below.max(1)).expect("small")).expect("small")
        };
        let alphabet = b"<>/=\"' .-,()#&;!?0123456789eMLCQAZz";
        let seeds: [&[u8]; 3] = [
            include_bytes!("../../../kits/tympan/symbols/service.svg"),
            include_bytes!("../../../kits/tympan/symbols/document.svg"),
            include_bytes!("../../../kits/tympan/symbols/store.svg"),
        ];
        let side = 11 * 1024;
        let bounds = Rect {
            x0: -side,
            y0: -side,
            x1: side,
            y1: side,
        };
        let (mut read_well, mut refused) = (0_u32, 0_u32);
        for seed in seeds.iter().cycle().take(6_000) {
            let mut file = seed.to_vec();
            for _ in 0..=next(4) {
                let at = next(file.len());
                match next(3) {
                    0 => file[at] = alphabet[next(alphabet.len())],
                    1 => file.insert(at, alphabet[next(alphabet.len())]),
                    _ => {
                        file.remove(at);
                    }
                }
            }
            match read(&file, bounds) {
                Ok(_) => read_well += 1,
                Err(_) => refused += 1,
            }
        }
        assert!(
            read_well > 100 && refused > 100,
            "{read_well} and {refused}"
        );
    }
}
