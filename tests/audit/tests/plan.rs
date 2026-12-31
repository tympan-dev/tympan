//! The drawing plan ([plan RFC]): a picture is built from the plan alone, as printed, and the
//! fonts it names, and held to the SVG of the same figure, element by element. A number, a
//! colour or a word that the plan lacks or has wrong is a picture that differs.
//!
//! [plan RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-drawing-plan.md

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::borders::bordered;
use crate::support::{generate, parallel, passing, root};
use serde_json::Value;
use tympan_engine::{Code, Options, Report, Want, report, run};
use tympan_export::{SvgOptions, svg};
use tympan_model::border::Broken;
use tympan_model::drawing::{Dash, Drawing, Op, OpKind, Stem};
use tympan_model::geom::{Point, Rect};
use tympan_model::kit::{Feature, FontId, Kit, Rgb8, Stroke, TextStyle};
use tympan_model::text::Measure;
use tympan_text::Fonts;

type Built<T> = Result<T, String>;

/// Writes the source of the figure of a number.
type Maker = fn(u64) -> Vec<u8>;

/// The committed figures that pass: of the corpus and the showcase.
fn committed() -> Vec<(String, Vec<u8>)> {
    let mut found = passing();
    for entry in std::fs::read_dir(root().join("gallery/showcase")).expect("the showcase") {
        let path = entry.expect("a directory entry").path();
        if path.extension().is_some_and(|e| e == "toml") {
            let source = std::fs::read(&path).expect("a figure");
            found.push((path.display().to_string(), source));
        }
    }
    // The tables are among the engine's fixtures.
    let fixtures = root().join("crates/tympan-engine/tests/fixtures");
    for entry in std::fs::read_dir(fixtures).expect("the fixtures") {
        let path = entry.expect("a directory entry").path();
        if path.extension().is_some_and(|e| e == "toml") {
            let source = std::fs::read(&path).expect("a figure");
            if source.windows(9).any(|w| w == b"\ntable = ") {
                found.push((path.display().to_string(), source));
            }
        }
    }
    found
}

fn outcome(source: &[u8], theme: &str, want: Want) -> tympan_engine::Outcome {
    let options = Options {
        theme,
        want,
        geometry: false,
    };
    run("figure.toml", source, None, &options)
}

/// The plan as it is printed, `Null` where the figure has none.
fn plan_of(source: &[u8], theme: &str) -> Value {
    let run = outcome(source, theme, Want::Plan);
    printed_plan(&run.report)
}

fn printed_plan(report: &Report) -> Value {
    let mut printed: Value = serde_json::from_slice(&report::encode(report)).expect("JSON");
    printed["plan"].take()
}

/// A length back in sub-units. Every one is a whole number of them.
fn sub(value: &Value) -> Built<i32> {
    let scaled = value.as_f64().ok_or(format!("no number: {value}"))? * 1024.0;
    if scaled.fract() == 0.0 && scaled.abs() < f64::from(i32::MAX) {
        Ok(scaled as i32)
    } else {
        Err(format!("{value} is no whole number of sub-units"))
    }
}

fn point(value: &Value) -> Built<Point> {
    Ok(Point {
        x: sub(&value[0])?,
        y: sub(&value[1])?,
    })
}

fn rect(value: &Value) -> Built<Rect> {
    let (x0, y0) = (sub(&value["x"])?, sub(&value["y"])?);
    Ok(Rect {
        x0,
        y0,
        x1: x0 + sub(&value["width"])?,
        y1: y0 + sub(&value["height"])?,
    })
}

fn word(value: &Value) -> Built<&str> {
    value.as_str().ok_or(format!("no text: {value}"))
}

fn color(value: &Value) -> Built<Rgb8> {
    let hex = word(value)?.strip_prefix('#').ok_or("no colour")?;
    let part = |at: usize| {
        let digits = hex.get(at..at + 2).ok_or("a short colour")?;
        u8::from_str_radix(digits, 16).map_err(|e| e.to_string())
    };
    Ok(Rgb8 {
        r: part(0)?,
        g: part(2)?,
        b: part(4)?,
    })
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// The elements of an SVG, each on its own, with every reference replaced by what it names.
fn elements(file: &str) -> Vec<String> {
    let mut named: BTreeMap<String, String> = BTreeMap::new();
    let mut found = Vec::new();
    let mut rest = &file[file.find('>').expect("a root") + 1..];
    while let Some(start) = rest.find('<') {
        rest = &rest[start..];
        if rest.starts_with("</svg") {
            break;
        }
        // One element with all that is in it.
        let (mut depth, mut end) = (0_i32, 0);
        loop {
            let from = end + rest[end..].find('<').expect("a tag");
            end = from + rest[from..].find('>').expect("its end") + 1;
            let tag = &rest[from..end];
            if tag.starts_with("</") {
                depth -= 1;
            } else if !tag.ends_with("/>") {
                depth += 1;
            }
            if depth == 0 {
                break;
            }
        }
        let element = rest[..end].replace('\n', "");
        rest = &rest[end..];
        if let Some(defs) = element.strip_prefix("<defs>") {
            let wrapped = format!("<svg>{}</svg>", defs.strip_suffix("</defs>").expect("defs"));
            for def in elements(&wrapped) {
                let (before, after) = def.split_once(" id=\"").expect("an id");
                let (id, after) = after.split_once('"').expect("its end");
                named.insert(id.to_owned(), format!("{before}{after}"));
            }
        } else if !element.starts_with("<title>") && !element.starts_with("<desc>") {
            found.push(element);
        }
    }
    let whole = |element: String| {
        let mut out = String::new();
        let mut rest = element.as_str();
        while let Some(at) = rest.find('#') {
            out.push_str(&rest[..at]);
            rest = &rest[at + 1..];
            let end = rest.find(['"', ')']).unwrap_or(rest.len());
            match named.get(&rest[..end]) {
                Some(what) => out.push_str(what),
                None => out.push_str(&rest[..end]),
            }
            rest = &rest[end..];
        }
        out + rest
    };
    found.into_iter().map(whole).collect()
}

/// A builder of the picture. It has the plan and the font files, and nothing of the figure.
struct Painter<'a> {
    plan: &'a Value,
    kit: &'a Kit,
    fonts: Fonts,
    /// Whether it makes a file to look at, whose references are left as they are.
    file: bool,
    /// The files written so far, so that their ids differ.
    written: Cell<usize>,
}

impl Painter<'_> {
    /// One entry as Tympan's writer writes it.
    fn write(&self, kind: OpKind) -> Built<Vec<String>> {
        let canvas = &self.plan["canvas"];
        let drawing = Drawing {
            width: sub(&canvas["width"])?,
            height: sub(&canvas["height"])?,
            background: color(&canvas["paper"])?,
            ops: vec![Op {
                item: 0,
                parts: false,
                kind,
            }],
        };
        self.written.set(self.written.get() + 1);
        let options = SvgOptions {
            title: "",
            desc: "",
            id_prefix: &format!("p{}", self.written.get()),
            paper: true,
            selectable_text: false,
        };
        let file = svg(&drawing, &self.fonts, &options).map_err(|e| e.to_string())?;
        let mut all = self.parts(&String::from_utf8(file).map_err(|e| e.to_string())?);
        if !self.file {
            // The paper.
            all.remove(0);
        }
        Ok(all)
    }

    /// The elements of a small file, or for a file to look at all that is in it.
    fn parts(&self, file: &str) -> Vec<String> {
        if !self.file {
            return elements(file);
        }
        let inside = file.split_once('>').map_or("", |(_, rest)| rest);
        let inside = inside.strip_suffix('\n').unwrap_or(inside);
        let inside = inside.strip_suffix("</svg>").unwrap_or(inside);
        // What Tympan's writer puts before the one entry.
        let own = inside
            .replace("<title></title>\n<desc></desc>\n", "")
            .lines()
            .filter(|l| !l.starts_with("<rect width="))
            .collect();
        vec![own]
    }

    /// A colour in an element: the comparison has taken the `#` off.
    fn plain(&self, element: String) -> String {
        if self.file {
            element
        } else {
            element.replace('#', "")
        }
    }

    fn style(&self, name: &str) -> Built<TextStyle> {
        let entry = &self.plan["type"][name];
        let digest = word(&entry["font_sha256"])?;
        let mut fonts = self.kit.typography.fonts.iter();
        let font = fonts
            .position(|f| tympan_kit::font_digest(&f.bytes) == digest)
            .ok_or("no such font")?;
        let features = entry["features"].as_object().ok_or("no features")?;
        let weight = entry["weight"].as_u64().ok_or("no weight")?;
        Ok(TextStyle {
            font: FontId(font),
            size: sub(&entry["size"])?,
            weight: u16::try_from(weight).map_err(|e| e.to_string())?,
            optical_size: match &entry["optical_size"] {
                Value::Null => None,
                size => Some(sub(size)?),
            },
            tracking: sub(&entry["tracking"])?,
            features: features
                .iter()
                .map(|(tag, value)| {
                    let value = value.as_u64().and_then(|v| u32::try_from(v).ok());
                    value.and_then(|v| Feature::new(tag, v))
                })
                .collect::<Option<_>>()
                .ok_or("a feature without a value")?,
            line_height: sub(&entry["line_height"])?,
            // The plan's text is in capitals already.
            uppercase: false,
            wrap_width: None,
            fallbacks: Vec::new(),
            mono: None,
            italic: None,
        })
    }

    fn text(&self, text: &Value) -> Built<Vec<String>> {
        if let Some(svg) = text["svg"].as_str() {
            return Ok(self.parts(svg));
        }
        let style = self.style(word(&text["type"])?)?;
        let mut all = Vec::new();
        let mut inks = Vec::new();
        let mut said = Vec::new();
        for line in list(&text["lines"]) {
            let shaped = self.fonts.shape(word(&line["text"])?, &style);
            let shaped = shaped.map_err(|e| format!("{e:?}"))?;
            let (x, y) = (sub(&line["x"])?, sub(&line["baseline"])?);
            said.push(word(&line["text"])?);
            let ink = shaped.ink;
            if ink.x0 < ink.x1 {
                inks.push(Rect {
                    x0: x + ink.x0,
                    y0: y + ink.y0,
                    x1: x + ink.x1,
                    y1: y + ink.y1,
                });
            }
            all.extend(self.write(OpKind::Glyphs {
                line: shaped,
                origin: Point { x, y },
                color: color(&text["color"])?,
            })?);
        }
        let whole = word(&text["text"])?.split('\n');
        need(whole.filter(|l| !l.is_empty()).eq(said), "the lines", text)?;
        // The ink that is written holds the letters, by less than an eighth of a unit.
        let ink = rect(&text["ink"])?;
        if let (Some(x0), Some(y0), Some(x1), Some(y1)) = (
            inks.iter().map(|r| r.x0).min(),
            inks.iter().map(|r| r.y0).min(),
            inks.iter().map(|r| r.x1).max(),
            inks.iter().map(|r| r.y1).max(),
        ) {
            let over = [x0 - ink.x0, y0 - ink.y0, ink.x1 - x1, ink.y1 - y1];
            need(over.iter().all(|o| (0..128).contains(o)), "the ink", text)?;
        }
        Ok(all)
    }

    fn frame(&self, step: &Value, gaps: &[Rect]) -> Built<Vec<String>> {
        let border = &step["border"];
        if step["shape"] != "rectangle" {
            let svg = word(&step["svg"])?;
            need(svg.contains(word(&step["fill"])?), "the fill", step)?;
            if !border.is_null() {
                let width = format!("stroke-width=\"{}\"", border["width"]);
                need(svg.contains(word(&border["color"])?), "the border", step)?;
                need(svg.contains(&width), "the width of the border", step)?;
            }
            return Ok(self.parts(svg));
        }
        let at = rect(&step["rect"])?;
        self.block(at, sub(&step["radius"])?, &step["fill"], (border, at), gaps)
    }

    /// A rectangle, with the border of the box at `whole`.
    fn block(
        &self,
        at: Rect,
        radius: i32,
        fill: &Value,
        (border, whole): (&Value, Rect),
        gaps: &[Rect],
    ) -> Built<Vec<String>> {
        // The picture closes the gaps that lines end in; the pattern is the plan's.
        let ends = || {
            let mut ends = Vec::new();
            for line in list(&self.plan["steps"])
                .iter()
                .filter(|s| s["draw"] == "line")
            {
                for end in ["from", "to"] {
                    if !line[end].is_null() {
                        ends.push((point(&line[end]["point"])?, sub(&line["stroke"]["width"])?));
                    }
                }
            }
            Ok::<_, String>(ends)
        };
        let dash = match border.get("dash") {
            None => None,
            Some(dash) => {
                let mut broken = Broken::new(Dash {
                    on: sub(&dash[0])?,
                    off: sub(&dash[1])?,
                    grid: 1,
                });
                broken.solid_to = border.get("solid_to").map(sub).transpose()?;
                broken.end_at(whole, sub(&border["width"])?, &ends()?);
                Some(broken)
            }
        };
        self.write(OpKind::Rect {
            rect: at,
            radius,
            fill: match fill {
                Value::Null => None,
                fill => Some(color(fill)?),
            },
            stroke: if border.is_null() {
                None
            } else {
                Some(Stroke {
                    color: color(&border["color"])?,
                    width: sub(&border["width"])?,
                })
            },
            dash,
            gaps: gaps.to_vec(),
        })
    }

    /// A table: its paper, its head, round above and square below, and its border over both. A
    /// solid border is there before the head too, as in the picture.
    fn table(&self, step: &Value) -> Built<Vec<String>> {
        let (at, head) = (rect(&step["rect"])?, &step["head"]);
        let (radius, border) = (sub(&step["radius"])?, &step["border"]);
        let (strip, round) = (rect(&head["rect"])?, sub(&head["radius"])?);
        let none = (&Value::Null, at);
        let solid = border.get("dash").is_none();
        let under = if solid { border } else { &Value::Null };
        let mut all = self.block(at, radius, &step["fill"], (under, at), &[])?;
        all.extend(self.block(strip, round, &head["fill"], none, &[])?);
        if round > 0 {
            let y0 = strip.y1 - round;
            all.extend(self.block(Rect { y0, ..strip }, 0, &head["fill"], none, &[])?);
        }
        if !border.is_null() {
            all.extend(self.block(at, radius, &Value::Null, (border, at), &[])?);
        }
        Ok(all)
    }

    fn line(&self, step: &Value, gaps: &[Rect]) -> Built<Vec<String>> {
        let mut points: Vec<Point> = list(&step["points"])
            .iter()
            .map(point)
            .collect::<Result<_, _>>()?;
        if points.len() < 2 {
            return Err("a line of one point".to_owned());
        }
        let last = points.len() - 1;
        for (end, at) in [("from", 0), ("to", last)] {
            if step[end].is_null() {
                continue;
            }
            if point(&step[end]["point"])? != points[at] {
                return Err(format!("{end} is not where the line ends"));
            }
            if !step[end]["head"].is_null() {
                points[at] = point(&step[end]["head"]["line_to"])?;
            }
        }
        let mut stem = None;
        for shared in list(&step["shared"]) {
            if !shared["until"].is_null() {
                stem = Some(Stem {
                    until: point(&shared["until"])?,
                    at_end: shared["end"] == "to",
                    color: color(&shared["color"])?,
                });
            }
        }
        let stroke = &step["stroke"];
        let mut all = self.write(OpKind::Route {
            points,
            radius: sub(&step["corner"])?,
            width: sub(&stroke["width"])?,
            color: color(&stroke["color"])?,
            dash: match &stroke["dash"] {
                Value::Null => None,
                dash => Some(Dash {
                    on: sub(&dash[0])?,
                    off: sub(&dash[1])?,
                    grid: 1,
                }),
            },
            stem,
            gaps: gaps.to_vec(),
        })?;
        for end in ["to", "from"] {
            if step[end].is_null() {
                continue;
            }
            let head = &step[end]["head"];
            if !head.is_null() {
                head_agrees(step, head)?;
                let (path, fill) = (word(&head["path"])?, word(&head["color"])?);
                all.push(self.plain(format!("<path d=\"{path}\" fill=\"{fill}\"/>")));
            }
        }
        Ok(all)
    }

    /// Computes crossing cutouts across the plan's container/box frames and routes, keyed by
    /// step index, matching `tympan_model::drawing::apply_crossings`.
    fn crossing_gaps(&self) -> Built<BTreeMap<usize, Vec<Rect>>> {
        let mut ops = Vec::new();
        let mut step_of = Vec::new();
        for (idx, step) in list(&self.plan["steps"]).iter().enumerate() {
            match word(&step["draw"])? {
                "container" | "box" => {
                    if step["shape"] != "rectangle" || step["border"].is_null() {
                        continue;
                    }
                    let border = &step["border"];
                    ops.push(Op {
                        item: idx,
                        parts: false,
                        kind: OpKind::Rect {
                            rect: rect(&step["rect"])?,
                            radius: sub(&step["radius"])?,
                            fill: match &step["fill"] {
                                Value::Null => None,
                                fill => Some(color(fill)?),
                            },
                            stroke: Some(Stroke {
                                color: color(&border["color"])?,
                                width: sub(&border["width"])?,
                            }),
                            dash: None,
                            gaps: Vec::new(),
                        },
                    });
                    step_of.push(idx);
                }
                "line" if !step["from"].is_null() || !step["to"].is_null() => {
                    let mut points: Vec<Point> = list(&step["points"])
                        .iter()
                        .map(point)
                        .collect::<Result<_, _>>()?;
                    if points.len() < 2 {
                        continue;
                    }
                    let last = points.len() - 1;
                    for (end, at) in [("from", 0), ("to", last)] {
                        if !step[end].is_null() && !step[end]["head"].is_null() {
                            points[at] = point(&step[end]["head"]["line_to"])?;
                        }
                    }
                    let stroke = &step["stroke"];
                    ops.push(Op {
                        item: idx,
                        parts: false,
                        kind: OpKind::Route {
                            points,
                            radius: sub(&step["corner"])?,
                            width: sub(&stroke["width"])?,
                            color: color(&stroke["color"])?,
                            dash: None,
                            stem: None,
                            gaps: Vec::new(),
                        },
                    });
                    step_of.push(idx);
                }
                _ => {}
            }
        }
        tympan_model::drawing::apply_crossings(&mut ops, tympan_model::drawing::CROSSING_GAP);
        let mut out = BTreeMap::new();
        for (op, idx) in ops.into_iter().zip(step_of) {
            let gaps = match op.kind {
                OpKind::Rect { gaps, .. } | OpKind::Route { gaps, .. } => gaps,
                _ => Vec::new(),
            };
            if !gaps.is_empty() {
                out.insert(idx, gaps);
            }
        }
        Ok(out)
    }

    /// The elements of the picture: those of boxes, symbols and lines in their order, and
    /// those of texts, which the plan gives with their box or line.
    fn picture(&self) -> Built<(Vec<String>, Vec<String>)> {
        let canvas = &self.plan["canvas"];
        let mut things = vec![self.plain(format!(
            "<rect width=\"{}\" height=\"{}\" fill=\"{}\"/>",
            canvas["width"],
            canvas["height"],
            word(&canvas["paper"])?
        ))];
        let gaps = self.crossing_gaps()?;
        let mut words = Vec::new();
        for (idx, step) in list(&self.plan["steps"]).iter().enumerate() {
            let step_gaps = gaps.get(&idx).map_or(&[][..], Vec::as_slice);
            things.extend(match word(&step["draw"])? {
                "container" | "box" => self.frame(step, step_gaps)?,
                "table" => self.table(step)?,
                "symbol" | "chart" => self.parts(word(&step["svg"])?),
                "line" => self.line(step, step_gaps)?,
                "text" => Vec::new(),
                other => return Err(format!("an unknown step {other}")),
            });
            for text in texts(step) {
                words.extend(self.text(text)?);
            }
        }
        Ok((things, words))
    }
}

/// The texts of a step, and of the rows of a table.
fn texts(step: &Value) -> impl Iterator<Item = &Value> {
    let rows = list(&step["rows"]).iter();
    list(&step["text"])
        .iter()
        .chain(rows.flat_map(|row| list(&row["text"])))
}

/// What is wrong with a plan: where the picture made from it is not `file`, and where what it
/// says twice does not agree.
fn differs(plan: &Value, file: &str, kit: &Kit) -> Built<()> {
    let painter = Painter {
        plan,
        kit,
        fonts: Fonts::new(&kit.typography.fonts),
        file: false,
        written: Cell::new(0),
    };
    let (things, words) = painter.picture()?;
    let mut drawn = elements(file);
    // Texts are found by what they are; the rest has to be in the plan's order.
    for word in &words {
        let at = drawn.iter().position(|e| e == word);
        drawn.remove(at.ok_or_else(|| format!("not in the file: {word:.200}"))?);
    }
    if drawn != things {
        let first = drawn.iter().zip(&things).find(|(a, b)| a != b);
        let (a, b) = (drawn.len(), things.len());
        return Err(format!("{a} elements against {b}; first {first:.400?}"));
    }
    agrees(plan)
}

/// A head lies in its box, and a triangle fills it.
fn head_agrees(step: &Value, head: &Value) -> Built<()> {
    let held = rect(&head["box"])?;
    let numbers: Vec<f64> = word(&head["path"])?
        .split(|c: char| c.is_ascii_alphabetic() || c == ' ')
        .filter(|n| !n.is_empty())
        .map(|n| n.parse::<f64>().map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    let ends = |first: usize| {
        let along = numbers.iter().skip(first).step_by(2);
        along.fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)))
    };
    let ((x0, x1), (y0, y1)) = (ends(0), ends(1));
    let unit = |v: i32| f64::from(v) / 1024.0;
    let sides = [
        x0 - unit(held.x0),
        y0 - unit(held.y0),
        unit(held.x1) - x1,
        unit(held.y1) - y1,
    ];
    // Half of an odd width is rounded, by one sub-unit.
    let inside = sides.iter().all(|&s| s >= -0.001);
    let full = head["kind"] != "triangle" || sides.iter().all(|&s| s <= 0.001);
    need(inside && full, "the box of a head", step)
}

fn need(holds: bool, what: &str, at: &Value) -> Built<()> {
    let id = &at["id"];
    if holds {
        Ok(())
    } else {
        Err(format!("{what} of {id}"))
    }
}

/// Twice the middle of a rectangle, in sub-units: a middle may lie between two.
fn middle(r: Rect) -> [f64; 2] {
    [f64::from(r.x0 + r.x1), f64::from(r.y0 + r.y1)]
}

fn doubled(value: &Value) -> [f64; 2] {
    [0, 1].map(|i| value[i].as_f64().unwrap_or(f64::NAN) * 2048.0)
}

fn holds(outer: Rect, inner: Rect) -> bool {
    outer.x0 <= inner.x0 && outer.y0 <= inner.y0 && outer.x1 >= inner.x1 && outer.y1 >= inner.y1
}

/// What a plan says in more than one way says the same each time.
fn agrees(plan: &Value) -> Built<()> {
    let mut boxes: BTreeMap<&str, Rect> = BTreeMap::new();
    let mut rows: BTreeMap<(&str, &str), Rect> = BTreeMap::new();
    let mut ids: BTreeSet<&str> = BTreeSet::new();
    let mut known: [BTreeSet<&str>; 3] = Default::default();
    for (n, step) in list(&plan["steps"]).iter().enumerate() {
        need(step["step"] == n + 1, "the number", step)?;
        let id = word(&step["id"])?;
        need(ids.insert(id), "a second", step)?;
        let draw = word(&step["draw"])?;
        known[0].insert(draw);
        if matches!(draw, "box" | "container" | "table" | "symbol" | "chart") {
            let own = rect(&step["rect"])?;
            need(doubled(&step["center"]) == middle(own), "the centre", step)?;
            if step["parent"].is_null() {
                need(step["in_parent"].is_null(), "the place", step)?;
            } else {
                // A parent comes before what is in it.
                let parent = boxes.get(word(&step["parent"])?).ok_or("no parent yet")?;
                need(holds(*parent, own), "the parent", step)?;
                let from = Rect {
                    x0: own.x0 - parent.x0,
                    y0: own.y0 - parent.y0,
                    x1: own.x1 - parent.x0,
                    y1: own.y1 - parent.y0,
                };
                let within = &step["in_parent"];
                need(sub(&within["x"])? == from.x0, "x in the parent", step)?;
                need(sub(&within["y"])? == from.y0, "y in the parent", step)?;
                need(
                    doubled(&within["center"]) == middle(from),
                    "the centre in the parent",
                    step,
                )?;
            }
            if matches!(draw, "box" | "container") {
                known[1].insert(word(&step["shape"])?);
            }
            if draw != "symbol" {
                boxes.insert(id, own);
            }
            if draw == "table" {
                table_agrees(step, own)?;
                for row in list(&step["rows"]) {
                    if let Some(name) = row["row"].as_str() {
                        rows.insert((id, name), rect(&row["rect"])?);
                    }
                }
            }
        }
        // Words without a box have no rectangle of their own: it is their room and the padding of
        // the built-in kit.
        if draw == "text" && !id.starts_with("figure.") {
            let rooms = list(&step["text"]).iter().map(|text| rect(&text["room"]));
            let rooms = rooms.collect::<Result<Vec<Rect>, _>>()?;
            let all = rooms.into_iter().reduce(|a, b| Rect {
                x0: a.x0.min(b.x0),
                y0: a.y0.min(b.y0),
                x1: a.x1.max(b.x1),
                y1: a.y1.max(b.y1),
            });
            let all = all.ok_or("words without a word")?;
            let own = Rect {
                x0: all.x0 - 4 * 1024,
                y0: all.y0 - 2 * 1024,
                x1: all.x1 + 4 * 1024,
                y1: all.y1 + 2 * 1024,
            };
            boxes.insert(id, own);
        }
        if draw == "line" {
            line_agrees(step, &boxes)?;
            for end in ["from", "to"].map(|end| &step[end]) {
                if end.is_null() {
                    continue;
                }
                if let Some(name) = end["row"].as_str() {
                    // It ends in the middle of the row's side.
                    let row = rows.get(&(word(&end["id"])?, name)).ok_or("no such row")?;
                    let at = point(&end["point"])?;
                    let on = [row.x0, row.x1].contains(&at.x) && at.y * 2 == row.y0 + row.y1;
                    need(on, "the row of an end", step)?;
                }
            }
            for end in ["from", "to"] {
                if !step[end].is_null() {
                    known[2].extend(step[end]["head"]["kind"].as_str());
                }
            }
        }
        for text in texts(step) {
            let (room, ink) = (rect(&text["room"])?, rect(&text["ink"])?);
            need(holds(room, ink), "the room", text)?;
        }
        for text in list(&step["text"]) {
            let own = word(&text["id"])?;
            let (role, part) = (word(&text["role"])?, own.strip_prefix(id));
            let named = match role {
                "title" | "subtitle" if draw == "text" => own == format!("figure.{role}"),
                "heading" => part == Some(".label"),
                "label" if draw == "text" && part == Some("") => true,
                role => part.and_then(|p| p.strip_prefix('.')) == Some(role),
            };
            need(named, "the role", text)?;
            let room = rect(&text["room"])?;
            if !text["on"].is_null() {
                let (at, off) = (
                    doubled(&text["on"]["point"]),
                    doubled(&text["on"]["offset"]),
                );
                need(
                    text["on"]["share"]
                        .as_f64()
                        .is_some_and(|s| (0.0..=1.0).contains(&s)),
                    "the share",
                    text,
                )?;
                let leg = text["on"]["leg"].as_u64().unwrap_or(0) as usize;
                let points = list(&step["points"]);
                need(leg >= 1 && leg < points.len(), "the leg", text)?;
                let (a, b) = (doubled(&points[leg - 1]), doubled(&points[leg]));
                let on = |i: usize| a[i].min(b[i]) <= at[i] && at[i] <= a[i].max(b[i]);
                need(on(0) && on(1), "the point on the leg", text)?;
                // The room is rounded, by less than a quarter of a unit in all.
                let about = middle(room);
                let near = |i: usize| (at[i] + off[i] - about[i]).abs() <= 256.0;
                need(near(0) && near(1), "the offset", text)?;
            }
        }
    }
    for (key, words) in ["draw", "shape", "head"].iter().zip(&known) {
        let listed: BTreeSet<&str> = list(&plan["must_know"][key])
            .iter()
            .filter_map(Value::as_str)
            .collect();
        if listed != *words {
            return Err(format!("must_know.{key} is {listed:?}, used {words:?}"));
        }
    }
    Ok(())
}

/// The head is across the top of its table, the rows are under it, each below the last, and what
/// a row says of itself is what its words say.
fn table_agrees(step: &Value, own: Rect) -> Built<()> {
    let head = rect(&step["head"]["rect"])?;
    let across = |r: Rect| (r.x0, r.x1) == (own.x0, own.x1);
    need(across(head) && head.y0 == own.y0, "the head", step)?;
    need(rect(&step["head"]["rect"])?.y1 < own.y1, "the head", step)?;
    if let Some(foot) = step["border"].get("solid_to") {
        need(sub(foot)? == head.y1, "the foot of the head", step)?;
    }
    for text in list(&step["text"]) {
        need(holds(head, rect(&text["room"])?), "the head's room", text)?;
    }
    let (mut above, mut high) = (None, None);
    for row in list(&step["rows"]) {
        let at = rect(&row["rect"])?;
        need(across(at) && holds(own, at), "the row", row)?;
        need(at.y0 >= head.y1, "the row under the head", row)?;
        need(
            above.replace(at.y1).is_none_or(|y| y == at.y0),
            "the order",
            row,
        )?;
        let tall = at.y1 - at.y0;
        need(*high.get_or_insert(tall) == tall, "the height", row)?;
        let id = word(&row["id"])?;
        let mut said: BTreeMap<&str, &str> = BTreeMap::new();
        for text in list(&row["text"]) {
            let role = word(&text["role"])?;
            let part = word(&text["id"])?.strip_prefix(id);
            let named = match role {
                "name" | "rest" => part == Some(""),
                role => part.and_then(|p| p.strip_prefix('.')) == Some(role),
            };
            need(named, "the role", text)?;
            need(holds(at, rect(&text["room"])?), "the cell", text)?;
            said.insert(role, word(&text["text"])?);
        }
        let keys: Vec<&str> = list(&row["keys"])
            .iter()
            .filter_map(Value::as_str)
            .collect();
        need(
            said.remove("keys").unwrap_or("") == keys.join(" "),
            "the keys",
            row,
        )?;
        need(said.remove("name") == row["row"].as_str(), "the name", row)?;
        let one = if row["row"].is_null() { "rest" } else { "type" };
        need(said.keys().eq([&one]), "the words", row)?;
    }
    need(above.is_some(), "the rows", step)
}

fn line_agrees(step: &Value, boxes: &BTreeMap<&str, Rect>) -> Built<()> {
    let points: Vec<Point> = list(&step["points"])
        .iter()
        .map(point)
        .collect::<Result<_, _>>()?;
    let legs: Built<String> = points
        .windows(2)
        .map(|leg| match (leg[1].x - leg[0].x, leg[1].y - leg[0].y) {
            (1.., 0) => Ok('e'),
            (..=-1, 0) => Ok('w'),
            (0, 1..) => Ok('s'),
            (0, ..=-1) => Ok('n'),
            _ => Err("a slanting leg".to_owned()),
        })
        .collect();
    need(step["legs"] == legs?, "the legs", step)?;
    let twin = word(&step["id"])?.contains('~');
    need(step["positional"] == twin, "the kind of id", step)?;
    for end in ["from", "to"] {
        let at = &step[end];
        if at.is_null() {
            continue;
        }
        let rect = boxes.get(word(&at["id"])?).ok_or("a line before its box")?;
        let (p, side) = (point(&at["point"])?, word(&at["side"])?);
        let (on, offset, length) = match side {
            "n" => (p.y == rect.y0, p.x - rect.x0, rect.x1 - rect.x0),
            "s" => (p.y == rect.y1, p.x - rect.x0, rect.x1 - rect.x0),
            "w" => (p.x == rect.x0, p.y - rect.y0, rect.y1 - rect.y0),
            "e" => (p.x == rect.x1, p.y - rect.y0, rect.y1 - rect.y0),
            _ => return Err(format!("the side {side}")),
        };
        need(on, "the side", step)?;
        let part = |i: usize| at["fraction"][i].as_f64().unwrap_or(f64::NAN);
        let given = part(0) / part(1) * f64::from(length);
        need(
            (given - f64::from(offset)).abs() <= 1.0 + 1e-6,
            "the fraction",
            step,
        )?;
        let share = at["at"].as_f64().unwrap_or(f64::NAN);
        let exact = f64::from(offset) / f64::from(length);
        need((share - exact).abs() <= 0.5001e-4, "the share", step)?;
        if !at["head"].is_null() {
            let held = self::rect(&at["head"]["box"])?;
            let stop = point(&at["head"]["line_to"])?;
            for p in [p, stop] {
                let dot = Rect {
                    x0: p.x,
                    y0: p.y,
                    x1: p.x,
                    y1: p.y,
                };
                need(holds(held, dot), "the box of a head", step)?;
            }
        }
    }
    Ok(())
}

/// The rebuilt picture as a file, to look at.
fn as_file(plan: &Value, kit: &Kit) -> Built<String> {
    let painter = Painter {
        plan,
        kit,
        fonts: Fonts::new(&kit.typography.fonts),
        file: true,
        written: Cell::new(0),
    };
    let (things, words) = painter.picture()?;
    let (w, h) = (&plan["canvas"]["width"], &plan["canvas"]["height"]);
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\">{}{}</svg>\n",
        things.concat(),
        words.concat()
    ))
}

/// One figure in one theme: `None` when it does not pass, or is a chart or a sequence, which
/// have no plan.
fn judged(source: &[u8], theme: &str, kit: &Kit) -> Option<Built<()>> {
    let file = outcome(source, theme, Want::Svg).artifact?;
    let mut run = outcome(source, theme, Want::Plan);
    // The plain SVG has no pixel grid. If the page is too narrow, require the same
    // refusal without --plan, then still rebuild this picture at its own width.
    if run
        .report
        .findings()
        .diagnostics
        .iter()
        .any(|d| d.code() == Code::X002)
    {
        assert_eq!(run.report.plan(), Some(None));
        let plain = outcome(source, theme, Want::ReportOnly);
        assert_eq!(
            run.report.findings().diagnostics.as_slice(),
            plain.report.findings().diagnostics.as_slice()
        );
        let width = run.report.run().canvas.expect("a canvas").width.0;
        let width = u32::try_from((width + 512) / 1024).expect("a width");
        run = outcome(
            source,
            theme,
            Want::Check {
                width: Some(width),
                scale: tympan_engine::Scale::TWO,
                upscale: false,
                plan: true,
            },
        );
    }
    if !run.report.ok() {
        let all = run.report.findings().diagnostics.as_slice();
        let said: Vec<String> = all
            .iter()
            .map(|d| format!("{}: {}", d.code(), d.message))
            .collect();
        let refused = run.report.plan() == Some(None)
            && said.iter().any(|s| {
                let known = [
                    "is a chart",
                    "is a timeline",
                    "a sequence is",
                    "an editorial figure",
                ];
                s.starts_with("X004") && known.iter().any(|k| s.contains(k))
            });
        return (!refused).then(|| Err(format!("no plan and no refusal: {said:?}")));
    }
    let file = String::from_utf8(file).expect("UTF-8");
    Some(differs(&printed_plan(&run.report), &file, kit))
}

#[test]
fn a_picture_built_from_the_plan_alone_is_the_picture() {
    let kits = ["light", "dark"].map(|theme| tympan_kit::builtin(theme).expect("the kit"));
    let committed = committed();
    let mut seen = 0;
    for (kit, theme) in kits.iter().zip(["light", "dark"]) {
        let found = parallel(committed.len(), |i| judged(&committed[i].1, theme, kit));
        for ((name, _), found) in committed.iter().zip(found) {
            if let Some(found) = found {
                assert_eq!(found, Ok(()), "{name} in {theme}");
                seen += 1;
            }
        }
    }
    let count = crate::support::setting("AUDIT_PLANS", 1500) as usize;
    let makers: [(&str, Maker); 3] = [
        ("plain", |i| generate::numbered(282, i).into_bytes()),
        ("with tables", |i| generate::tabled(327, i).into_bytes()),
        ("with broken borders", |i| {
            bordered(&generate::tabled(327, i))
        }),
    ];
    for (what, make) in makers {
        let found = parallel(count, |i| {
            let (kit, theme) = [(&kits[0], "light"), (&kits[1], "dark")][i % 2];
            let source = make(i as u64);
            let table = source.windows(9).any(|w| w == b"\ntable = ");
            judged(&source, theme, kit).map(|found| (table, found))
        });
        let (mut generated, mut tables) = (0, 0);
        for (i, found) in found.into_iter().enumerate() {
            if let Some((table, found)) = found {
                assert_eq!(found, Ok(()), "figure {i}, {what}");
                generated += 1;
                tables += usize::from(table);
            }
        }
        println!("{generated} plans of generated figures {what} rebuilt, {tables} hold a table");
        assert!(generated >= count / 4, "{what}: {generated}");
        assert!(what == "plain" || tables >= count / 5, "{what}: {tables}");
    }
    println!("{seen} plans of committed figures rebuilt");
    assert!(seen >= 80, "{seen}");
}

/// What the comparison cannot see: words for a reader, and what guides an app without having
/// been painted. `crates/tympan-engine/tests/plan.rs` holds the rooms and the clearance to the
/// scene that was checked. The box of a head is here for the circle and the crow's foot, which do not fill it, and
/// the features for letters this figure does not have. An end that lost its row is still an end
/// at the table: the engine's tests hold each to the figure.
const UNSEEN: &[&str] = &[
    ".checked.clearance",
    ".checked.line_gap",
    ".figure",
    ".kit.digest",
    ".kit.name",
    ".kit.theme",
    ".schema",
    ".steps.color",
    ".steps.from.head.box.height",
    ".steps.from.head.box.width",
    ".steps.heading",
    ".steps.id",
    ".steps.name",
    ".steps.rows.text.align",
    ".steps.rows.text.room.width",
    ".steps.rows.text.written",
    ".steps.text.align",
    ".steps.text.room.height",
    ".steps.text.room.width",
    ".steps.text.room.x",
    ".steps.text.room.y",
    ".steps.text.written",
    ".steps.to.head.box.height",
    ".steps.to.head.box.width",
    ".steps.to.row",
    ".title",
    ".tympan",
    ".type.family",
    ".type.features.case",
    ".type.features.cv05",
    ".type.features.kern",
    ".type.features.ss01",
    ".type.line_height",
    ".type.optical_size",
    ".type.uppercase",
];

/// Writes the rebuilt pictures of the committed figures to the directory `PLAN_PICTURES` names, for the
/// eye: `PLAN_PICTURES=DIR cargo test --test audit plan::pictures`.
#[test]
fn pictures_to_look_at() {
    let Some(to) = std::env::var_os("PLAN_PICTURES") else {
        return;
    };
    for theme in ["light", "dark"] {
        let kit = tympan_kit::builtin(theme).expect("the kit");
        for (name, source) in committed() {
            let plan = plan_of(&source, theme);
            let name = Path::new(&name).file_stem().expect("a name");
            let file = format!("{}-{theme}.svg", name.display());
            if !plan.is_null() {
                let picture = as_file(&plan, &kit).expect("a picture");
                std::fs::write(Path::new(&to).join(file), picture).expect("written");
            }
        }
    }
}

/// Every value in `at`, by its path, with the list positions left out of the name.
fn leaves(at: &Value, path: String, name: String, out: &mut Vec<(String, String)>) {
    match at {
        Value::Object(map) => {
            for (key, value) in map {
                leaves(value, format!("{path}/{key}"), format!("{name}.{key}"), out);
            }
        }
        Value::Array(list) if !list.is_empty() => {
            for (i, value) in list.iter().enumerate() {
                leaves(value, format!("{path}/{i}"), name.clone(), out);
            }
        }
        _ => out.push((path, name)),
    }
}

/// The comparison above is worth what it notices. Each value of a plan with one of everything
/// is made another, and then dropped; what goes unnoticed is listed here, and is no part of the picture.
#[test]
fn a_wrong_value_in_a_plan_is_a_difference() {
    let source = br#"[figure]
title = "Returned books"
areas = """
desk .       loan
.    shelves .
"""
[box.desk]
label = "Front desk"
areas = "scan log"
[box.scan]
label = "Scan"
note = "by hand"
symbol = "document"
color = "iris"
[box.log]
label = "Log"
style = "cylinder"
[box.shelves]
label = "Shelves"
[box.loan]
label = "Loans"
color = "jade"
border = "dashed"
table = '''
id: integer PK
due: date
... 3 more columns
'''
[[edge]]
from = "shelves"
to = "loan.id"
to_head = "cf-many"
[[edge]]
id = "shelve"
from = "log"
to = "shelves"
label = "goes back"
to_label = "1"
from_head = "circle"
style = "dashed"
"#;
    let kit = tympan_kit::builtin("light").expect("the kit");
    let drawn = outcome(source, "light", Want::Svg);
    let file = drawn.artifact.expect("a figure that passes");
    let file = String::from_utf8(file).expect("UTF-8");
    let plan = plan_of(source, "light");
    assert_eq!(differs(&plan, &file, &kit), Ok(()));
    let mut all = Vec::new();
    leaves(&plan, String::new(), String::new(), &mut all);
    // Once by name: of a key that several steps have, any that goes unnoticed counts.
    let mut unseen = BTreeSet::new();
    for (path, name) in all {
        let mut wrong = plan.clone();
        let value = wrong.pointer_mut(&path).expect("a value");
        *value = match value {
            Value::Number(_) if name.contains(".features.") => Value::from(0),
            Value::Number(n) => Value::from(n.as_f64().expect("a number") + 3.0),
            Value::String(s) if s.starts_with("<svg") => {
                Value::from(s.replacen("d=\"M", "d=\"M1", 1))
            }
            Value::String(s) if s.starts_with('#') => Value::from("#123456"),
            Value::String(s) => Value::from(format!("{s}x")),
            Value::Bool(b) => Value::from(!*b),
            Value::Null | Value::Array(_) | Value::Object(_) => continue,
        };
        let mut without = plan.clone();
        *without.pointer_mut(&path).expect("a value") = Value::Null;
        let all_seen = [&wrong, &without].map(|p| differs(p, &file, &kit).is_err());
        if all_seen != [true, true] {
            let name = match name.strip_prefix(".type.") {
                Some(entry) => {
                    let entry = entry.strip_prefix("table.").unwrap_or(entry);
                    entry.split_once('.').map(|(_, key)| format!(".type.{key}"))
                }
                None => Some(name),
            };
            unseen.extend(name);
        }
    }
    let unseen: Vec<&str> = unseen.iter().map(String::as_str).collect();
    assert_eq!(unseen, UNSEEN);
}
