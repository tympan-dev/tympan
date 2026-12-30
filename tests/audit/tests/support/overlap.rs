//! An overlap detector of its own. It reads an SVG's geometry and the source's structure and
//! never the checker's scene, rules or helpers.
//!
//! What may touch, from the RFCs and nothing else:
//!
//! - a container holds its children, and what a container holds may be drawn inside it;
//! - an edge starts on its `from` box and ends on its `to` box, from inside when that box holds
//!   the other end; it crosses the border of every container that holds one of its ends;
//! - two edges may cross, each going straight on past the other;
//! - two edges of one `trunk` that share a `from` or a `to` may run together from that end
//!   until they first part;
//! - so may the branches of a fork from where they leave their box: two edges that the source
//!   gives no way of their own, alike in style and heads, to targets beyond one side of the
//!   box;
//! - so may rows that refer (`->`) to one row by one head, back from that row; lines at two
//!   rows of a box never;
//! - whatever an `[[allow]]` names (figures with one are left out of the smoke test).
//!
//! In a sequence an arrow starts on its sender's lifeline or the side of a bar there, ends on its
//! receiver's and may cross what is between them, broken where it passes a bar; a lifeline hangs
//! under the middle of its participant's box. A bar is closed only where it begins and ends, and
//! runs on behind a note. A frame holds the steps of its group and no other, and its sides, like a
//! note's, stand well clear of every lifeline and bar.
//!
//! Everything else must be apart: not overlapping and not touching.

use tympan_engine::{
    Code, DataFiles, KitFiles, Options, Outcome, Report, Severity, Want, run_with,
};
use tympan_export::{size, snapped, snapped_scene};
use tympan_kernel::Role;
use tympan_kit::Builtin;
use tympan_model::figure::{EdgeDecl, Figure};
use tympan_model::id::{ChartPart, ItemRef, ItemTable, Name};
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;
use tympan_model::sequence::{Message, StepKind};

use crate::support::svg::{self, B, Picture, Piece, Shape};

/// Closer than this, in the file's units, is touching. Coordinates are exact 1/1024ths.
const TOUCH: f64 = 0.001;

/// A figure with its identity: who each entry of the drawing belongs to.
pub struct Subject {
    /// Pixels of the picture to a unit of the figure.
    scale: f64,
    pub figure: Figure,
    pub placed: Placed,
    /// For what a colour's name is drawn as.
    pub kit: Kit,
}

impl Subject {
    /// `None` when the source gives no drawing.
    #[must_use]
    pub fn new(source: &[u8]) -> Option<Subject> {
        Subject::in_kit(source, &Builtin)
    }

    /// [`Subject::new`] drawn with the kit of `files`.
    #[must_use]
    pub fn in_kit(source: &[u8], files: &dyn KitFiles) -> Option<Subject> {
        Subject::reading(source, files, &Alone)
    }

    /// [`Subject::in_kit`] of a figure whose data files are read through `data`.
    #[must_use]
    pub fn reading(source: &[u8], files: &dyn KitFiles, data: &dyn DataFiles) -> Option<Subject> {
        let figure = tympan_source::parse_with("figure.toml", source, data).ok()?;
        let theme = figure
            .style
            .theme
            .as_ref()
            .map_or("light", |t| t.value.as_str());
        let kit = tympan_kit::resolve(files, theme).ok()?;
        let fonts = tympan_text::Fonts::new(&kit.typography.fonts)
            .with_math(kit.typography.math.filter(|_| figure.settings.math));
        let placed = match (figure.charts().standalone(), figure.sequence()) {
            (Some(chart), _) => tympan_chart::place(&figure, chart, &kit, &fonts).ok()?,
            (None, Some(sequence)) => {
                tympan_sequence::place(&figure, sequence, &kit, &fonts).ok()?
            }
            (None, None) => match figure.timeline() {
                Some(t) => tympan_chart::place_timeline(&figure, t, &kit, &fonts).ok()?,
                None => tympan_engine::place_diagram(&figure, &kit, &fonts).ok()?,
            },
        };
        let placed = tympan_engine::outlines::dressed(&figure, &kit, placed);
        Some(Subject {
            scale: 1.0,
            figure,
            placed,
            kit,
        })
    }

    fn items(&self) -> &ItemTable {
        self.placed.items()
    }

    /// The containers that hold a box, nearest first.
    fn holders<'a>(&'a self, name: &'a Name) -> impl Iterator<Item = &'a Name> {
        std::iter::successors(self.figure.parent_of(name), |n| self.figure.parent_of(n))
    }

    fn holds(&self, outer: &Name, inner: &Name) -> bool {
        self.holders(inner).any(|n| n == outer)
    }
}

/// The report of one run, in process.
#[must_use]
pub fn render(source: &[u8], want: Want) -> Outcome {
    render_in(source, want, None)
}

/// Select the same figures as before `check` snapped to a page. A refusal on the page
/// must be real, but must not spare a sound scene the audit at other widths.
#[must_use]
pub fn before_snap(source: &[u8]) -> Report {
    let check = render(source, Want::ReportOnly).report;
    if check.ok() {
        return check;
    }
    let svg = render(source, Want::Svg).report;
    if svg.ok() {
        let grid = check.content.judged.first().expect("the page was checked");
        assert!(!grid.ok);
        let snapped = render(
            source,
            Want::SnappedSvg {
                width: grid.width_px,
                upscale: false,
            },
        )
        .report;
        assert!(!snapped.ok());
        let errors = |report: &Report| {
            report
                .findings()
                .diagnostics
                .iter()
                .filter(|d| d.severity() == Severity::Error)
                .cloned()
                .collect::<Vec<_>>()
        };
        let failed = errors(&check);
        assert!(
            failed
                .iter()
                .any(|d| matches!(d.code(), Code::X001 | Code::X002))
        );
        assert_eq!(failed, errors(&snapped));
    }
    svg
}

/// [`render`] with the kit of `files`, where it is given.
#[must_use]
pub fn render_in(source: &[u8], want: Want, files: Option<&dyn KitFiles>) -> Outcome {
    run_with(
        "figure.toml",
        source,
        files,
        &Alone,
        &Options {
            theme: "",
            want,
            geometry: false,
        },
    )
}

/// A figure with its data in it reads nothing.
pub struct Alone;

impl DataFiles for Alone {
    fn read(&self, _path: &str) -> Option<Vec<u8>> {
        None
    }
}

struct Framed<'a> {
    name: &'a Name,
    /// Whether a frame is painted: words without a box have none.
    painted: bool,
    rect: B,
    border: f64,
    radius: f64,
    /// The outline of a shaped box.
    outline: Option<Vec<(f64, f64)>>,
    /// The outer tips of a diamond's mitred corners, where a line may end too.
    tips: Vec<(f64, f64)>,
}

struct Words {
    what: ItemRef,
    lines: Vec<Vec<B>>,
    bounds: B,
}

struct Way {
    edge: usize,
    pieces: Vec<Piece>,
    width: f64,
    start: Option<(f64, f64)>,
    end: Option<(f64, f64)>,
    heads: Vec<Vec<(f64, f64)>>,
}

fn head_bounds(corners: &[(f64, f64)]) -> B {
    let mut ink = B::NONE;
    for &(x, y) in corners {
        ink.add(x, y);
    }
    ink
}

/// Whether two rectangles overlap or touch.
fn meet(a: B, b: B) -> bool {
    a.x0 <= b.x1 + TOUCH && b.x0 <= a.x1 + TOUCH && a.y0 <= b.y1 + TOUCH && b.y0 <= a.y1 + TOUCH
}

/// Whether two rectangles share more than a border.
fn overlap(a: B, b: B) -> bool {
    a.x0 < b.x1 - TOUCH && b.x0 < a.x1 - TOUCH && a.y0 < b.y1 - TOUCH && b.y0 < a.y1 - TOUCH
}

/// How two rectangles that meet do so, for the message.
fn how(a: B, b: B) -> String {
    let wide = a.x1.min(b.x1) - a.x0.max(b.x0);
    let high = a.y1.min(b.y1) - a.y0.max(b.y0);
    if overlap(a, b) {
        format!(
            "overlapping {wide:.3} x {high:.3} at {:.3} {:.3}",
            a.x0.max(b.x0),
            a.y0.max(b.y0)
        )
    } else {
        format!(
            "touching along {:.3} at {:.3} {:.3}",
            wide.max(high),
            a.x0.max(b.x0),
            a.y0.max(b.y0)
        )
    }
}

/// Whether a polygon (convex: an arrowhead) and a rectangle meet: no axis of either separates
/// them.
fn head_meets(corners: &[(f64, f64)], rect: B) -> bool {
    convex_meet(corners, rect, TOUCH)
}

/// Whether the polygon and the rectangle share more than a border.
fn head_overlaps(corners: &[(f64, f64)], rect: B) -> bool {
    convex_meet(corners, rect, -TOUCH)
}

fn convex_meet(corners: &[(f64, f64)], rect: B, slack: f64) -> bool {
    if !meet(head_bounds(corners), rect) {
        return false;
    }
    let square = [
        (rect.x0, rect.y0),
        (rect.x1, rect.y0),
        (rect.x1, rect.y1),
        (rect.x0, rect.y1),
    ];
    (0..corners.len()).all(|i| {
        let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
        let normal = (b.1 - a.1, a.0 - b.0);
        let length = normal.0.hypot(normal.1);
        if length == 0.0 {
            return true;
        }
        let span = |of: &[(f64, f64)]| {
            of.iter().fold((f64::MAX, f64::MIN), |(low, high), p| {
                let at = (p.0 * normal.0 + p.1 * normal.1) / length;
                (low.min(at), high.max(at))
            })
        };
        let (p, q) = (span(corners), span(&square));
        p.0 <= q.1 + slack && q.0 <= p.1 + slack
    }) && (slack > 0.0 || overlap(head_bounds(corners), rect))
}

fn on_border(point: (f64, f64), rect: B) -> bool {
    let inside = rect.grown(TOUCH);
    let (x, y) = point;
    let within = x >= inside.x0 && x <= inside.x1 && y >= inside.y0 && y <= inside.y1;
    let near = (x - rect.x0).abs() <= TOUCH
        || (x - rect.x1).abs() <= TOUCH
        || (y - rect.y0).abs() <= TOUCH
        || (y - rect.y1).abs() <= TOUCH;
    within && near
}

/// Two straight legs at right angles that share a square, where one of them ends: it goes no
/// further, because it turns or gets its arrowhead exactly on the far side of the other line.
fn crosses_at_an_end(a: Piece, b: Piece) -> bool {
    let (across, down) = match (a, b) {
        (Piece::Across(across), Piece::Down(down)) | (Piece::Down(down), Piece::Across(across)) => {
            (across, down)
        }
        _ => return false,
    };
    let near = |a: f64, b: f64| (a - b).abs() <= TOUCH;
    overlap(across, down)
        && (near(across.x0, down.x0)
            || near(across.x1, down.x1)
            || near(down.y0, across.y0)
            || near(down.y1, across.y1))
}

/// A straight leg of one line going straight on past a straight leg of the other, both ways, by
/// more than `by`: a crossing and not a junction.
fn crosses(a: Piece, b: Piece, by: f64) -> bool {
    let (across, down) = match (a, b) {
        (Piece::Across(across), Piece::Down(down)) | (Piece::Down(down), Piece::Across(across)) => {
            (across, down)
        }
        _ => return false,
    };
    across.x0 <= down.x0 - by
        && across.x1 >= down.x1 + by
        && down.y0 <= across.y0 - by
        && down.y1 >= across.y1 + by
}

struct Parts<'a> {
    boxes: Vec<Framed<'a>>,
    words: Vec<Words>,
    symbols: Vec<(&'a Name, B)>,
    ways: Vec<Way>,
    /// A sequence's lines: the pieces of its lifelines, and its arrows in the order of their
    /// messages.
    lifelines: Vec<B>,
    arrows: Vec<Way>,
    /// What else a sequence draws.
    panels: Vec<Panel>,
    /// A timeline's bars and diamonds, by item, and the ink of its gridlines and rules.
    spans: Vec<(usize, B)>,
    rules: Vec<B>,
}

fn parts<'a>(subject: &'a Subject, picture: &Picture) -> Parts<'a> {
    let mut parts = Parts {
        boxes: Vec::new(),
        words: Vec::new(),
        symbols: Vec::new(),
        ways: Vec::new(),
        lifelines: Vec::new(),
        arrows: Vec::new(),
        panels: Vec::new(),
        spans: Vec::new(),
        rules: Vec::new(),
    };
    // Words without a box paint no frame: what was checked for them is where they are.
    let items = subject.items().iter().zip(&subject.placed.scene().items);
    for (what, item) in items {
        if let ItemRef::Box(name) = what
            && item.role == Role::Box
            && subject
                .figure
                .box_named(name)
                .is_some_and(|b| b.asks_words())
        {
            let unit = |v: i32| f64::from(v) / 1024.0;
            parts.boxes.push(Framed {
                name,
                painted: false,
                rect: B {
                    x0: unit(item.rect.x0),
                    y0: unit(item.rect.y0),
                    x1: unit(item.rect.x1),
                    y1: unit(item.rect.y1),
                },
                border: 0.0,
                radius: 0.0,
                outline: None,
                tips: Vec::new(),
            });
        }
    }
    let sequence = subject.figure.sequence().is_some();
    let timeline = subject.figure.timeline().is_some();
    let ops = subject.placed.drawing().ops.iter().zip(&picture.shapes);
    for (place, (op, shape)) in ops.enumerate() {
        // A route's first item is its first leg, which names its edge; so does a head's.
        let what = subject
            .items()
            .get(op.item)
            .expect("an item for every entry");
        if timeline {
            let item = match what {
                ItemRef::Chart(_, ChartPart::Item(n)) => Some(*n),
                _ => None,
            };
            match (shape, item) {
                (Shape::Frame { rect, .. }, Some(n)) => {
                    parts.spans.push((n, *rect));
                    continue;
                }
                (Shape::Head { corners }, Some(n)) => {
                    parts.spans.push((n, head_bounds(corners)));
                    continue;
                }
                (Shape::Data { ink }, _) => {
                    parts.rules.extend_from_slice(ink);
                    continue;
                }
                _ => {}
            }
        }
        match shape {
            // A line between branches lies across; a lifeline runs down.
            Shape::Data { ink } if sequence => parts
                .lifelines
                .extend(ink.iter().filter(|b| b.y1 - b.y0 > b.x1 - b.x0)),
            // A chart's lines are checked against its labels in the pixel audit.
            Shape::Data { .. } => {}
            Shape::Frame {
                rect,
                border,
                radius,
            } => {
                if let Some(panel) = panel(subject, &parts, what, place, *rect, *border) {
                    parts.panels.push(panel);
                    continue;
                }
                if matches!(what, ItemRef::Key(..)) {
                    continue;
                }
                let ItemRef::Box(name) = what else {
                    panic!("a frame for {what}")
                };
                // The head of a table and its border again are painted in the table's frame. The
                // round corners at the top are the frame's, a square strip is lower, and the
                // border again is a ring, read without its radius.
                let table = subject.figure.box_named(name);
                if table.is_some_and(|b| b.inside.table.is_some())
                    && let Some(first) = parts.boxes.iter().find(|b| b.name == name)
                    && first.rect.holds(*rect, TOUCH)
                    && (rect.y0 - first.rect.y0 >= first.radius - TOUCH
                        || (*radius - first.radius).abs() <= TOUCH
                        || *rect == first.rect)
                {
                    continue;
                }
                parts.boxes.push(Framed {
                    name,
                    painted: true,
                    rect: *rect,
                    border: *border,
                    radius: *radius,
                    outline: None,
                    tips: Vec::new(),
                });
            }
            Shape::Shaped {
                rect,
                border,
                outline,
                tips,
            } => {
                if matches!(what, ItemRef::Key(..)) {
                    continue;
                }
                let ItemRef::Box(name) = what else {
                    panic!("an outline for {what}")
                };
                parts.boxes.push(Framed {
                    name,
                    painted: true,
                    rect: *rect,
                    border: *border,
                    radius: 0.0,
                    outline: Some(outline.clone()),
                    tips: tips.clone(),
                });
            }
            Shape::Symbol { ink } => {
                let ItemRef::Box(name) = what else {
                    panic!("a symbol for {what}")
                };
                parts.symbols.push((name, *ink));
            }
            Shape::Text { glyphs } => {
                let at = parts.words.iter().position(|w| &w.what == what);
                let at = at.unwrap_or_else(|| {
                    parts.words.push(Words {
                        what: what.clone(),
                        lines: Vec::new(),
                        bounds: B::NONE,
                    });
                    parts.words.len() - 1
                });
                for glyph in glyphs {
                    parts.words[at].bounds.union(*glyph);
                }
                parts.words[at].lines.push(glyphs.clone());
            }
            Shape::Line {
                pieces,
                width,
                start,
                end,
            } if sequence => {
                // A message to oneself is two lines and one head.
                match parts.arrows.last_mut().filter(|a| a.heads.is_empty()) {
                    Some(arrow) => {
                        arrow.pieces.extend_from_slice(pieces);
                        arrow.end = Some(*end);
                    }
                    None => parts.arrows.push(Way {
                        edge: parts.arrows.len(),
                        pieces: pieces.clone(),
                        width: *width,
                        start: Some(*start),
                        end: Some(*end),
                        heads: Vec::new(),
                    }),
                }
            }
            Shape::Head { corners } if sequence => {
                let arrow = parts.arrows.last_mut().expect("a line before its head");
                arrow.heads.push(corners.clone());
            }
            Shape::Line {
                pieces,
                width,
                start,
                end,
            } => {
                let ItemRef::Edge(n) = what else {
                    panic!("a line for {what}")
                };
                let way = way(&mut parts.ways, *n);
                way.pieces.clone_from(pieces);
                way.width = *width;
                way.start = Some(*start);
                way.end = Some(*end);
            }
            // A chart's fills, bars and bands, are asked about in the pixel audit.
            Shape::Head { .. } if subject.figure.charts().standalone().is_some() => {}
            // The band of a timeline is its chart's, and lies under everything.
            Shape::Head { .. } if matches!(what, ItemRef::Box(_)) => {}
            Shape::Head { corners } => {
                let (ItemRef::Edge(n) | ItemRef::EdgeMark(n)) = what else {
                    panic!("a head for {what}")
                };
                way(&mut parts.ways, *n).heads.push(corners.clone());
            }
            Shape::Blank => {}
        }
    }
    parts
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum What {
    /// The frame of the group this step opens.
    Frame(usize),
    /// The corner badge of a group opening or `else` branch.
    Badge(usize),
    Note,
    /// A bar of this lane.
    Bar(usize),
    /// Paper painted over what is under it.
    Paper,
}

struct Panel {
    what: What,
    rect: B,
    /// Its place among what is drawn.
    place: usize,
}

/// What a rectangle of a sequence is, if it is not a participant's box.
fn panel(
    subject: &Subject,
    parts: &Parts,
    what: &ItemRef,
    place: usize,
    rect: B,
    border: f64,
) -> Option<Panel> {
    let sequence = subject.figure.sequence()?;
    let what = match what {
        ItemRef::Step(at) => match sequence.steps.get(*at)?.kind {
            StepKind::Note { .. } => What::Note,
            StepKind::Else { .. } => What::Badge(*at),
            StepKind::Open { .. } => {
                if parts.panels.iter().any(|p| p.what == What::Frame(*at)) {
                    What::Badge(*at)
                } else {
                    What::Frame(*at)
                }
            }
            _ => What::Frame(*at),
        },
        ItemRef::Box(name) if parts.boxes.iter().any(|b| b.name == name) => {
            if border > 0.0 {
                let lane = sequence
                    .participants
                    .iter()
                    .position(|p| p.name.value == *name)?;
                What::Bar(lane)
            } else {
                What::Paper
            }
        }
        _ => return None,
    };
    Some(Panel { what, rect, place })
}

fn way(ways: &mut Vec<Way>, edge: usize) -> &mut Way {
    let at = ways.iter().position(|w| w.edge == edge).unwrap_or_else(|| {
        ways.push(Way {
            edge,
            pieces: Vec::new(),
            width: 0.0,
            start: None,
            end: None,
            heads: Vec::new(),
        });
        ways.len() - 1
    });
    &mut ways[at]
}

fn line_bounds(glyphs: &[B]) -> B {
    let mut ink = B::NONE;
    for glyph in glyphs {
        ink.union(*glyph);
    }
    ink
}

/// [`detect`] on the SVG snapped for `width`; `None` when the report there is not `ok`.
#[must_use]
pub fn detect_snapped(source: &[u8], width: u32) -> Option<Vec<String>> {
    detect_snapped_in(source, width, &Builtin)
}

/// [`detect_snapped`] with the kit of `files`.
#[must_use]
pub fn detect_snapped_in(source: &[u8], width: u32, files: &dyn KitFiles) -> Option<Vec<String>> {
    let file = render_in(
        source,
        Want::SnappedSvg {
            width,
            upscale: true,
        },
        Some(files),
    )
    .artifact?;
    let subject = Subject::in_kit(source, files).expect("an ok figure is placed");
    let drawing = subject.placed.drawing();
    let (across, _) = size(drawing.width, drawing.height, u64::from(width)).expect("a size");
    let across = i32::try_from(across).expect("a width");
    let on_grid = snapped(drawing, drawing.width, across).expect("snaps");
    // The snapped file is in pixels, 1024 units to one; its entries are the snapped drawing's.
    let mut scene = subject.placed.scene().clone();
    let pixels = on_grid.width / 1024;
    let moved = snapped_scene(&scene, drawing, &on_grid, pixels).expect("snaps");
    for (item, moved) in scene.items.iter_mut().zip(&moved.items) {
        if item.role == Role::Box {
            item.rect = moved.rect;
        }
    }
    scene.canvas.x1 = on_grid.width;
    scene.canvas.y1 = on_grid.height;
    let items = subject.placed.items().clone();
    let subject = Subject {
        scale: f64::from(across) * 1024.0 / f64::from(drawing.width),
        figure: subject.figure,
        placed: Placed::new(scene, items, on_grid).expect("the same items"),
        kit: subject.kit,
    };
    let found = detect(&subject, &file);
    Some(
        found
            .into_iter()
            .map(|f| format!("{f} (at {width} px)"))
            .collect(),
    )
}

/// Everything that is wrong with a picture of `subject`, each named once.
#[must_use]
pub fn detect(subject: &Subject, file: &[u8]) -> Vec<String> {
    let picture = svg::read(file, subject.placed.drawing());
    let parts = parts(subject, &picture);
    let mut found = Vec::new();
    on_canvas(&picture, &parts, &mut found);
    boxes(subject, &parts, &mut found);
    corners(&parts, &mut found);
    words(subject, &parts, &mut found);
    ways(subject, &parts, &mut found);
    outlines(&parts, &mut found);
    sequence(subject, &parts, &mut found);
    timeline(subject, &parts, &mut found);
    found.sort();
    found.dedup();
    found
}

fn on_canvas(picture: &Picture, parts: &Parts, found: &mut Vec<String>) {
    let canvas = B {
        x0: 0.0,
        y0: 0.0,
        x1: picture.width,
        y1: picture.height,
    };
    let mut require = |what: String, ink: B| {
        if ink.x0 <= ink.x1 && !canvas.holds(ink, TOUCH) {
            found.push(format!("canvas: {what} leaves it: {ink:?}"));
        }
    };
    for b in &parts.boxes {
        require(format!("box {}", b.name.as_str()), b.rect);
    }
    for w in &parts.words {
        require(w.what.to_string(), w.bounds);
    }
    for &line in &parts.lifelines {
        require("a lifeline".to_owned(), line);
    }
    for panel in &parts.panels {
        require(format!("{:?}", panel.what), panel.rect);
    }
    for way in parts.ways.iter().chain(&parts.arrows) {
        for piece in &way.pieces {
            require(format!("edge[{}]", way.edge), piece.ink());
        }
        for head in &way.heads {
            require(format!("head of edge[{}]", way.edge), head_bounds(head));
        }
    }
}

/// Words, symbols and boxes inside a box keep off the round corners of its border.
fn corners(parts: &Parts, found: &mut Vec<String>) {
    for b in &parts.boxes {
        let round = b.radius - b.border;
        if round <= 0.0 {
            continue;
        }
        let inner = b.rect.grown(-b.border);
        // `own` is how round what is painted is itself. Past one straight side alone is for the
        // rules of rectangles.
        let crosses = |ink: B, own: f64| {
            let reach = round - own;
            let out = |from_edge: f64| (reach - from_edge).max(0.0);
            let across = [out(ink.x0 - inner.x0), out(inner.x1 - ink.x1)];
            let down = [out(ink.y0 - inner.y0), out(inner.y1 - ink.y1)];
            b.rect.holds(ink, 0.0)
                && across.iter().any(|x| {
                    down.iter()
                        .any(|y| *x > 0.0 && *y > 0.0 && x.hypot(*y) > reach + TOUCH)
                })
        };
        let name = b.name.as_str();
        for w in &parts.words {
            if w.lines
                .iter()
                .any(|glyphs| crosses(line_bounds(glyphs), 0.0))
            {
                found.push(format!("corner: {} crosses the corner of {name}", w.what));
            }
        }
        for (symbol, ink) in &parts.symbols {
            if crosses(*ink, 0.0) {
                found.push(format!(
                    "corner: the symbol of {} crosses the corner of {name}",
                    symbol.as_str()
                ));
            }
        }
        for other in &parts.boxes {
            // What paints no frame has only its words and symbol to cross with, seen above.
            if other.painted && other.name != b.name && crosses(other.rect, other.radius) {
                found.push(format!(
                    "corner: {} crosses the corner of {name}",
                    other.name.as_str()
                ));
            }
        }
    }
}

fn boxes(subject: &Subject, parts: &Parts, found: &mut Vec<String>) {
    for (i, a) in parts.boxes.iter().enumerate() {
        for b in &parts.boxes[i + 1..] {
            let names = format!("{} and {}", a.name.as_str(), b.name.as_str());
            let (outer, inner) = if subject.holds(a.name, b.name) {
                (a, b)
            } else if subject.holds(b.name, a.name) {
                (b, a)
            } else {
                // A kit that asks no clearance lets boxes touch; they still may not overlap.
                let touching = subject.placed.scene().clearance == 0;
                if meet(a.rect, b.rect) && !(touching && !overlap(a.rect, b.rect)) {
                    found.push(format!("box-box: {names} meet, {}", how(a.rect, b.rect)));
                }
                continue;
            };
            if !outer.rect.grown(-outer.border).holds(inner.rect, TOUCH) {
                let kind = if outer.rect.holds(inner.rect, TOUCH) {
                    "on-border"
                } else {
                    "box-box"
                };
                found.push(format!(
                    "{kind}: {names}: a child is not inside its container"
                ));
            }
        }
    }
    for (name, ink) in &parts.symbols {
        for b in &parts.boxes {
            if b.name == *name {
                if !b.rect.grown(-b.border).holds(*ink, TOUCH) {
                    // A hundredth of a pixel past the edge is the border still: a snapped
                    // symbol's stroke is a whole pixel wide.
                    let kind = if b.rect.holds(*ink, 0.01) {
                        "on-border"
                    } else {
                        "symbol"
                    };
                    found.push(format!(
                        "{kind}: the symbol of {} leaves its box",
                        name.as_str()
                    ));
                }
            } else if !subject.holds(b.name, name) && meet(b.rect, *ink) {
                found.push(format!(
                    "symbol: of {} meets box {}",
                    name.as_str(),
                    b.name.as_str()
                ));
            }
        }
    }
}

fn of_container(subject: &Subject, name: &Name) -> &'static str {
    match subject.figure.box_named(name) {
        Some(b) if b.inside.container.is_some() => "container ",
        _ => "",
    }
}

/// The box whose caption this is.
fn owner(what: &ItemRef) -> Option<&Name> {
    match what {
        ItemRef::BoxLabel(name) | ItemRef::BoxNote(name) | ItemRef::Row(name, ..) => Some(name),
        _ => None,
    }
}

fn words(subject: &Subject, parts: &Parts, found: &mut Vec<String>) {
    let containers: Vec<&Name> = parts
        .boxes
        .iter()
        .filter_map(|b| subject.figure.parent_of(b.name))
        .collect();
    for (i, w) in parts.words.iter().enumerate() {
        for other in &parts.words[i + 1..] {
            let (p, q) = (&w.what, &other.what);
            for a in &w.lines {
                for b in &other.lines {
                    if meet(line_bounds(a), line_bounds(b)) {
                        let how = how(line_bounds(a), line_bounds(b));
                        found.push(format!("text-text: {p} and {q} meet, {how}"));
                    }
                }
            }
        }
        // Lines of one block: their glyphs must not run into one another.
        for (l, a) in w.lines.iter().enumerate() {
            for b in &w.lines[l + 1..] {
                if a.iter().any(|x| b.iter().any(|y| overlap(*x, *y))) {
                    found.push(format!("text-lines: two lines of {} overlap", w.what));
                }
            }
        }
        for b in &parts.boxes {
            let what = &w.what;
            let name = b.name.as_str();
            let inside = b.rect.grown(-b.border);
            match owner(what) {
                Some(own) if own == b.name => {
                    if !inside.holds(w.bounds, TOUCH) {
                        let kind = if b.rect.holds(w.bounds, TOUCH) {
                            "on-border"
                        } else {
                            "text-box"
                        };
                        found.push(format!(
                            "{kind}: {what} leaves its box by {:.2} {:.2}",
                            (inside.x0 - w.bounds.x0).max(w.bounds.x1 - inside.x1),
                            (inside.y0 - w.bounds.y0).max(w.bounds.y1 - inside.y1)
                        ));
                    }
                }
                Some(own) if subject.holds(b.name, own) => {}
                Some(_) => {
                    if meet(b.rect, w.bounds) {
                        let how = how(w.bounds, b.rect);
                        found.push(format!("text-box: {what} meets box {name}, {how}"));
                    }
                }
                None => {
                    // An edge's label may lie in a container that holds one of the edge's ends.
                    let may_hold = match what {
                        ItemRef::EdgeLabel(n) => {
                            let edge = &subject.figure.edges[*n];
                            containers.contains(&b.name)
                                && (subject.holds(b.name, &edge.from.value)
                                    || subject.holds(b.name, &edge.to.value))
                        }
                        _ => false,
                    };
                    if meet(b.rect, w.bounds) && !(may_hold && inside.holds(w.bounds, TOUCH)) {
                        let kind = if may_hold && b.rect.holds(w.bounds, TOUCH) {
                            "on-border"
                        } else {
                            "text-box"
                        };
                        let how = how(w.bounds, b.rect);
                        found.push(format!("{kind}: {what} meets box {name}, {how}"));
                    }
                }
            }
        }
        for (name, ink) in &parts.symbols {
            if meet(*ink, w.bounds) {
                found.push(format!(
                    "text-symbol: {} meets the symbol of {}{}",
                    w.what,
                    of_container(subject, name),
                    name.as_str()
                ));
            }
        }
    }
}

fn ways(subject: &Subject, parts: &Parts, found: &mut Vec<String>) {
    if subject.figure.timeline().is_some() {
        arrows_of_a_timeline(subject, parts, found);
        return;
    }
    for (i, way) in parts.ways.iter().enumerate() {
        let n = way.edge;
        let edge = &subject.figure.edges[n];
        let (from, to) = (&edge.from.value, &edge.to.value);
        // An end reaches its box with the line itself, or with the head there where the line
        // stops short of the tip.
        let reaches = |point: Option<(f64, f64)>, name: &Name| {
            point.is_some_and(|p| on_box(parts, p, name))
                || way.heads.iter().any(|head| touches_box(parts, head, name))
        };
        if !reaches(way.start, from) {
            found.push(format!(
                "ends: edge[{n}] does not start on {}",
                from.as_str()
            ));
        }
        if !reaches(way.end, to) {
            found.push(format!(
                "ends: edge[{n}] does not arrive on {}",
                to.as_str()
            ));
        }

        // Legs against boxes and text.
        let straight: Vec<usize> = (0..way.pieces.len())
            .filter(|&p| !matches!(way.pieces[p], Piece::Arc { .. }))
            .collect();
        let (first, last) = (straight.first().copied(), straight.last().copied());
        for b in &parts.boxes {
            let name = b.name.as_str();
            let holds_an_end = subject.holds(b.name, from) || subject.holds(b.name, to);
            if holds_an_end {
                // It may cross the border, not run along it.
                for piece in &way.pieces {
                    if along(*piece, b.rect, b.border) {
                        found.push(format!(
                            "on-border: edge[{n}] runs along the border of {name}"
                        ));
                    }
                }
                continue;
            }
            let ends_here = b.name == from || b.name == to;
            for (p, piece) in way.pieces.iter().enumerate() {
                let terminal =
                    (b.name == from && Some(p) == first) || (b.name == to && Some(p) == last);
                let bad = if ends_here && terminal {
                    overlap(piece.ink(), b.rect)
                } else {
                    meet(piece.ink(), b.rect)
                };
                if bad {
                    let kind = if overlap(piece.ink(), b.rect) {
                        "edge-box"
                    } else {
                        "flush-box"
                    };
                    let how = how(piece.ink(), b.rect);
                    found.push(format!("{kind}: edge[{n}] runs into {name}, {how}"));
                }
            }
            for head in &way.heads {
                let bad = if ends_here {
                    overlap(head_bounds(head), b.rect)
                } else {
                    head_meets(head, b.rect)
                };
                if bad {
                    let kind = if head_overlaps(head, b.rect) {
                        "edge-box"
                    } else {
                        "flush-box"
                    };
                    found.push(format!("{kind}: the head of edge[{n}] is on {name}"));
                }
            }
        }
        for w in &parts.words {
            for glyphs in &w.lines {
                let ink = line_bounds(glyphs);
                if way.pieces.iter().any(|p| meet(p.ink(), ink)) {
                    found.push(format!("edge-text: edge[{n}] runs through {}", w.what));
                }
                if way.heads.iter().any(|h| head_meets(h, ink)) {
                    found.push(format!("edge-text: the head of edge[{n}] is on {}", w.what));
                }
            }
        }
        for (name, ink) in &parts.symbols {
            if way.pieces.iter().any(|p| meet(p.ink(), *ink)) {
                found.push(format!(
                    "edge-symbol: edge[{n}] meets the symbol of {}{}",
                    of_container(subject, name),
                    name.as_str()
                ));
            }
        }

        // The line against itself: legs that are not neighbours stay apart.
        let groups = grouped(&way.pieces);
        for (a, first) in groups.iter().enumerate() {
            for (b, second) in groups.iter().enumerate().skip(a + 2) {
                // Two bends with one short leg between them share ink: one line still. So do
                // two legs about a bend tighter than half the line.
                let bend = |g: &[Piece]| matches!(g[0], Piece::Arc { .. });
                let one_line = (bend(first) && bend(second)) || bend(&groups[a + 1]);
                if !(one_line && b == a + 2)
                    && first
                        .iter()
                        .any(|p| second.iter().any(|q| overlap(p.ink(), q.ink())))
                {
                    found.push(format!("edge-self: edge[{n}] runs over itself"));
                }
            }
        }
        for head in &way.heads {
            for (p, piece) in way.pieces.iter().enumerate() {
                // A head lies on the leg it ends: the last one, unless the edge asks for a head
                // at `from` too and this is the one there.
                let asked = edge
                    .from_end
                    .head
                    .as_ref()
                    .is_some_and(|h| h.value.is_some());
                let own = if asked && nearer(head, way.start, way.end) {
                    first
                } else {
                    last
                };
                if Some(p) != own && head_meets(head, piece.ink()) {
                    // A head as long as its last leg reaches the bend before it.
                    found.push(format!(
                        "edge-self: the head of edge[{n}] covers a bend or leg"
                    ));
                }
            }
        }

        for other in &parts.ways[i + 1..] {
            let shared = shared_runs(subject, parts, way, other);
            // Where two that may run together still do.
            let excused = |a: B, b: B| {
                let both = B {
                    x0: a.x0.max(b.x0),
                    y0: a.y0.max(b.y0),
                    x1: a.x1.min(b.x1),
                    y1: a.y1.min(b.y1),
                };
                shared.iter().any(|run| run.holds(both, TOUCH))
            };
            let pair = format!("edge[{n}] and edge[{}]", other.edge);
            // Flush is judged by `crosses_at_an_end`; here each need only go on at all.
            let by = TOUCH;
            for &a in &way.pieces {
                for &b in &other.pieces {
                    if meet(a.ink(), b.ink()) && !crosses(a, b, by) && !excused(a.ink(), b.ink()) {
                        let kind = if !overlap(a.ink(), b.ink()) {
                            "flush-edge"
                        } else if crosses_at_an_end(a, b) {
                            "flush-crossing"
                        } else {
                            "edge-edge"
                        };
                        let how = how(a.ink(), b.ink());
                        found.push(format!("{kind}: {pair} meet, {how}"));
                    }
                }
            }
            let (mut meets, mut covers) = (false, false);
            for (heads, against) in [(&way.heads, other), (&other.heads, way)] {
                for head in heads {
                    for piece in &against.pieces {
                        if excused(head_bounds(head), piece.ink()) {
                            continue;
                        }
                        meets |= head_meets(head, piece.ink());
                        covers |= head_overlaps(head, piece.ink());
                    }
                }
            }
            for head in &way.heads {
                for second in &other.heads {
                    // One head drawn twice, where two lines end as one.
                    let one = head_bounds(head);
                    let twice = head_bounds(second);
                    let drawn_twice = one.holds(twice, TOUCH) && twice.holds(one, TOUCH);
                    if drawn_twice && shared.iter().any(|run| meet(*run, one)) {
                        continue;
                    }
                    meets |= head_meets(head, head_bounds(second));
                    covers |= head_overlaps(head, head_bounds(second));
                }
            }
            if meets {
                let kind = if covers { "edge-head" } else { "flush-head" };
                found.push(format!("{kind}: {pair} meet at an arrowhead"));
            }
        }
    }
}

/// Whether `a` and `b` are one place: half a pixel of a snapped line, and the point of an open
/// head.
fn at_one(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1.0
}

/// What is painted over, of a panel drawn at `place`.
fn covers<'a>(parts: &'a Parts, place: usize) -> impl Iterator<Item = &'a Panel> {
    parts
        .panels
        .iter()
        .filter(move |p| p.place > place && matches!(p.what, What::Note | What::Paper))
}

/// The pieces of a bar that are seen, and whether its top and bottom are.
fn seen(parts: &Parts, bar: &Panel) -> (Vec<B>, bool, bool) {
    let r = bar.rect;
    let mut hidden: Vec<(f64, f64)> = covers(parts, bar.place)
        .filter(|c| c.rect.x0 <= r.x0 + TOUCH && c.rect.x1 >= r.x1 - TOUCH)
        .map(|c| (c.rect.y0, c.rect.y1))
        .filter(|&(y0, y1)| y1 > r.y0 && y0 < r.y1)
        .collect();
    hidden.sort_by(|a, b| a.0.total_cmp(&b.0));
    let top = !hidden.iter().any(|h| h.0 <= r.y0 + TOUCH);
    let bottom = !hidden.iter().any(|h| h.1 >= r.y1 - TOUCH);
    let mut pieces = Vec::new();
    let mut from = r.y0;
    for (y0, y1) in hidden {
        if y0 > from + TOUCH {
            pieces.push(B {
                y0: from,
                y1: y0,
                ..r
            });
        }
        from = from.max(y1);
    }
    if r.y1 > from + TOUCH {
        pieces.push(B { y0: from, ..r });
    }
    (pieces, top, bottom)
}

/// Where an arrow meets lane `lane` at height `y`, coming from the right or the left: the side of
/// the outermost bar there, else the lifeline.
fn face(parts: &Parts, lane: usize, x: f64, y: f64, rightward: bool) -> f64 {
    let sides = parts
        .panels
        .iter()
        .filter(|p| p.what == What::Bar(lane) && p.rect.y0 <= y && p.rect.y1 >= y)
        .map(|p| if rightward { p.rect.x1 } else { p.rect.x0 });
    if rightward {
        sides.reduce(f64::max).unwrap_or(x)
    } else {
        sides.reduce(f64::min).unwrap_or(x)
    }
}

/// Each arrow of a timeline's `after` is there, begins at its earlier item, ends with its head
/// on the later one, and passes no other bar and no words.
fn arrows_of_a_timeline(subject: &Subject, parts: &Parts, found: &mut Vec<String>) {
    let Some(timeline) = subject.figure.timeline() else {
        return;
    };
    let arrows = timeline.arrows();
    if parts.ways.len() != arrows.len() {
        found.push(format!(
            "timeline: {} lines for {} arrows",
            parts.ways.len(),
            arrows.len()
        ));
    }
    let bar = |n: usize| parts.spans.iter().find(|s| s.0 == n).map(|s| s.1);
    let grown = |r: B| B {
        x0: r.x0 - 1.0,
        y0: r.y0 - 1.0,
        x1: r.x1 + 1.0,
        y1: r.y1 + 1.0,
    };
    for way in &parts.ways {
        let Some(&(from, to)) = arrows.get(way.edge) else {
            continue;
        };
        let (Some(a), Some(b)) = (bar(from), bar(to)) else {
            continue;
        };
        let on = |p: (f64, f64), r: B| {
            let r = grown(r);
            p.0 >= r.x0 && p.0 <= r.x1 && p.1 >= r.y0 && p.1 <= r.y1
        };
        if !way.start.is_some_and(|p| on(p, a)) {
            found.push(format!(
                "timeline: arrow {from}>{to} does not start on {from}"
            ));
        }
        if !way.heads.iter().any(|head| head.iter().any(|&p| on(p, b))) {
            found.push(format!("timeline: arrow {from}>{to} has no head on {to}"));
        }
        let inks = way.pieces.iter().map(|p| p.ink());
        let inks: Vec<B> = inks
            .chain(way.heads.iter().map(|h| head_bounds(h)))
            .collect();
        for &ink in &inks {
            for &(n, span) in &parts.spans {
                if n != from && n != to && meet(ink, span) {
                    found.push(format!("timeline: arrow {from}>{to} meets item {n}"));
                }
            }
            for words in &parts.words {
                if meet(ink, words.bounds) {
                    found.push(format!("timeline: arrow {from}>{to} meets {}", words.what));
                }
            }
        }
    }
}

/// A timeline's bars and diamonds are apart, words stand in their own bar or clear of every bar,
/// and no gridline or rule shows through words.
fn timeline(subject: &Subject, parts: &Parts, found: &mut Vec<String>) {
    let Some(timeline) = subject.figure.timeline() else {
        return;
    };
    if parts.spans.len() != timeline.items.len() {
        found.push(format!(
            "timeline: {} bars and diamonds for {} items",
            parts.spans.len(),
            timeline.items.len()
        ));
    }
    for (at, &(n, one)) in parts.spans.iter().enumerate() {
        for &(m, other) in &parts.spans[at + 1..] {
            if meet(one, other) {
                found.push(format!(
                    "timeline: items {n} and {m} meet: {}",
                    how(one, other)
                ));
            }
        }
    }
    for words in &parts.words {
        let own = match words.what {
            ItemRef::Chart(_, ChartPart::ItemLabel(n)) => Some(n),
            _ => None,
        };
        for &(n, span) in &parts.spans {
            let held = own == Some(n) && span.holds(words.bounds, TOUCH);
            if !held && meet(words.bounds, span) {
                found.push(format!("timeline: {} meets item {n}", words.what));
            }
        }
        // A line may run up to a bar that hides it: what is under the bar is not seen.
        let inside = parts
            .spans
            .iter()
            .any(|&(n, span)| own == Some(n) && span.holds(words.bounds, TOUCH));
        for &rule in &parts.rules {
            if !inside && meet(words.bounds, rule) {
                found.push(format!("timeline: a line runs through {}", words.what));
            }
        }
    }
}

/// A sequence's arrows, lifelines, bars, frames and notes.
fn sequence(subject: &Subject, parts: &Parts, found: &mut Vec<String>) {
    let Some(sequence) = subject.figure.sequence() else {
        return;
    };
    let messages: Vec<_> = sequence
        .steps
        .iter()
        .enumerate()
        .filter_map(|(at, step)| match &step.kind {
            StepKind::Message(message) => Some((at, message)),
            _ => None,
        })
        .collect();
    // The pieces of each lifeline, from the left.
    let mut middles: Vec<f64> = parts
        .lifelines
        .iter()
        .map(|b| (b.x0 + b.x1) / 2.0)
        .collect();
    middles.sort_by(f64::total_cmp);
    middles.dedup_by(|a, b| at_one(*a, *b));
    let participants = sequence.participants.len();
    if parts.arrows.len() != messages.len() || middles.len() != participants {
        found.push(format!(
            "sequence: {} arrows for {} messages, {} lifelines for {participants} participants",
            parts.arrows.len(),
            messages.len(),
            middles.len()
        ));
        return;
    }
    for (declared, &middle) in sequence.participants.iter().zip(&middles) {
        let name = &declared.name.value;
        let under = parts
            .boxes
            .iter()
            .any(|b| b.name == name && at_one((b.rect.x0 + b.rect.x1) / 2.0, middle));
        if !under {
            found.push(format!(
                "sequence: the lifeline of {} is not under its box",
                name.as_str()
            ));
        }
    }
    arrows(parts, &messages, &middles, found);
    bars(subject, parts, found);
    panels(subject, parts, &messages, &middles, found);
    clear(parts, found);
}

fn arrows(parts: &Parts, messages: &[(usize, &Message)], middles: &[f64], found: &mut Vec<String>) {
    for (arrow, &(_, message)) in parts.arrows.iter().zip(messages) {
        let n = arrow.edge;
        let own = message.from == message.to;
        let forward = message.to > message.from;
        let starts = arrow.start.is_some_and(|p| {
            let rightward = own || forward;
            let x = face(parts, message.from, middles[message.from], p.1, rightward);
            at_one(p.0, x)
        });
        if !starts {
            found.push(format!("ends: arrow {n} does not start on its sender"));
        }
        let arrives = arrow.heads.first().is_some_and(|corners| {
            let head = head_bounds(corners);
            let y = (head.y0 + head.y1) / 2.0;
            let rightward = own || !forward;
            let x = face(parts, message.to, middles[message.to], y, rightward);
            at_one(if rightward { head.x0 } else { head.x1 }, x)
        });
        if !arrives {
            found.push(format!("ends: arrow {n} does not arrive on its receiver"));
        }
        // It is broken where it passes a bar.
        let Some(y) = arrow.start.map(|p| p.1) else {
            continue;
        };
        for lane in message.from.min(message.to) + 1..message.from.max(message.to) {
            for bar in parts.panels.iter().filter(|p| p.what == What::Bar(lane)) {
                if bar.rect.y0 > y || bar.rect.y1 < y {
                    continue;
                }
                let gap = covers(parts, 0).any(|c| {
                    c.what == What::Paper
                        && c.place < bar.place
                        && c.rect.y0 < y
                        && c.rect.y1 > y
                        && c.rect.x0 <= bar.rect.x0 - 2.0
                        && c.rect.x1 >= bar.rect.x1 + 2.0
                });
                if !gap {
                    found.push(format!("edge-edge: arrow {n} runs into a bar it passes"));
                }
            }
        }
    }
}

/// Each bar of the sequence begins once and ends once: an end that is seen closed is one of those.
fn bars(subject: &Subject, parts: &Parts, found: &mut Vec<String>) {
    let Some(sequence) = subject.figure.sequence() else {
        return;
    };
    for (lane, declared) in sequence.participants.iter().enumerate() {
        let meant = sequence.bars.iter().filter(|b| b.who == lane).count();
        let drawn: Vec<_> = parts
            .panels
            .iter()
            .filter(|p| p.what == What::Bar(lane))
            .map(|p| seen(parts, p))
            .collect();
        let tops = drawn.iter().filter(|d| d.1).count();
        let bottoms = drawn.iter().filter(|d| d.2).count();
        if tops != meant || bottoms != meant {
            found.push(format!(
                "bars: {} has {meant} bars, and {tops} closed tops and {bottoms} closed bottoms",
                declared.name.value.as_str()
            ));
        }
    }
}

/// Frames and notes: clear of lifelines and bars at their sides, and holding their own steps.
fn panels(
    subject: &Subject,
    parts: &Parts,
    messages: &[(usize, &Message)],
    middles: &[f64],
    found: &mut Vec<String>,
) {
    let Some(sequence) = subject.figure.sequence() else {
        return;
    };
    // In the pixels of the picture, half a pixel of a snapped line allowed.
    let margin = f64::from(subject.kit.sequence.margin) / 1024.0 * subject.scale;
    let opens = sequence
        .steps
        .iter()
        .filter(|s| matches!(s.kind, StepKind::Open { .. }))
        .count();
    let elses = sequence
        .steps
        .iter()
        .filter(|s| matches!(s.kind, StepKind::Else { .. }))
        .count();
    let notes = sequence
        .steps
        .iter()
        .filter(|s| matches!(s.kind, StepKind::Note { .. }))
        .count();
    let frames = parts
        .panels
        .iter()
        .filter(|p| matches!(p.what, What::Frame(_)))
        .count();
    let badges = parts
        .panels
        .iter()
        .filter(|p| matches!(p.what, What::Badge(_)))
        .count();
    let boxed = parts.panels.iter().filter(|p| p.what == What::Note).count();
    if frames != opens || badges != opens + elses || boxed != notes {
        found.push(format!(
            "sequence: {frames} frames for {opens} groups, {badges} badges for {} labels, \
             {boxed} notes for {notes}",
            opens + elses
        ));
    }
    for panel in &parts.panels {
        let r = panel.rect;
        let what = match panel.what {
            What::Frame(_) => "a frame",
            What::Note => "a note",
            What::Badge(_) | What::Bar(_) | What::Paper => continue,
        };
        for (lane, &middle) in middles.iter().enumerate() {
            let (low, high) = parts
                .panels
                .iter()
                .filter(|p| p.what == What::Bar(lane) && p.rect.y0 < r.y1 && p.rect.y1 > r.y0)
                .fold((middle, middle), |(low, high), p| {
                    (low.min(p.rect.x0), high.max(p.rect.x1))
                });
            for side in [r.x0, r.x1] {
                if side > low - margin + 1.0 && side < high + margin - 1.0 {
                    let name = sequence.participants[lane].name.value.as_str();
                    found.push(format!(
                        "frame-line: {what} has a side by the line of {name}"
                    ));
                }
            }
        }
        if let What::Frame(open) = panel.what {
            let mut depth = 0;
            let end = sequence
                .steps
                .iter()
                .enumerate()
                .skip(open)
                .find_map(|(at, s)| {
                    match s.kind {
                        StepKind::Open { .. } => depth += 1,
                        StepKind::End => depth -= 1,
                        _ => {}
                    }
                    (depth == 0).then_some(at)
                });
            for (arrow, &(at, _)) in parts.arrows.iter().zip(messages) {
                let holds = end.is_some_and(|end| at > open && at < end);
                let inside = arrow.pieces.iter().all(|p| r.holds(p.ink(), TOUCH));
                let outside = arrow.pieces.iter().all(|p| !meet(p.ink(), r));
                if holds && !inside {
                    found.push(format!("group: arrow {} leaves its frame", arrow.edge));
                }
                if !holds && !outside {
                    found.push(format!("group: arrow {} is in a frame", arrow.edge));
                }
            }
        }
    }
}

/// Words, boxes, lifelines and arrows keep off each other.
fn clear(parts: &Parts, found: &mut Vec<String>) {
    let notes: Vec<&Panel> = parts
        .panels
        .iter()
        .filter(|p| p.what == What::Note)
        .collect();
    for note in &notes {
        if parts.lifelines.iter().any(|&line| overlap(line, note.rect)) {
            found.push("edge-box: a lifeline runs into a note".to_owned());
        }
        for arrow in &parts.arrows {
            if arrow.pieces.iter().any(|p| meet(p.ink(), note.rect)) {
                found.push(format!("edge-box: arrow {} meets a note", arrow.edge));
            }
        }
    }
    for badge in parts
        .panels
        .iter()
        .filter(|p| matches!(p.what, What::Badge(_)))
    {
        if parts
            .lifelines
            .iter()
            .any(|&line| overlap(line, badge.rect))
        {
            found.push("edge-box: a lifeline runs into a frame badge".to_owned());
        }
        for arrow in &parts.arrows {
            if arrow.pieces.iter().any(|p| meet(p.ink(), badge.rect)) {
                found.push(format!(
                    "edge-box: arrow {} meets a frame badge",
                    arrow.edge
                ));
            }
        }
    }
    let bars: Vec<B> = parts
        .panels
        .iter()
        .filter(|p| matches!(p.what, What::Bar(_)))
        .flat_map(|p| seen(parts, p).0)
        .collect();
    for w in &parts.words {
        for glyphs in &w.lines {
            let ink = line_bounds(glyphs);
            if parts.lifelines.iter().any(|&line| meet(line, ink)) {
                found.push(format!("edge-text: a lifeline runs through {}", w.what));
            }
            if bars.iter().any(|&bar| meet(bar, ink)) {
                found.push(format!("edge-text: a bar runs through {}", w.what));
            }
            for arrow in &parts.arrows {
                if arrow.pieces.iter().any(|p| meet(p.ink(), ink))
                    || arrow.heads.iter().any(|h| head_meets(h, ink))
                {
                    found.push(format!("edge-text: arrow {} is on {}", arrow.edge, w.what));
                }
            }
        }
    }
    for b in &parts.boxes {
        let name = b.name.as_str();
        // A lifeline starts on its box; the square end read for it reaches half its width in.
        if parts
            .lifelines
            .iter()
            .any(|line| overlap(line.grown((line.x0 - line.x1) / 2.0), b.rect))
        {
            found.push(format!("edge-box: a lifeline runs into {name}"));
        }
        for arrow in &parts.arrows {
            if arrow.pieces.iter().any(|p| meet(p.ink(), b.rect))
                || arrow.heads.iter().any(|h| head_meets(h, b.rect))
            {
                found.push(format!("edge-box: arrow {} meets {name}", arrow.edge));
            }
        }
    }
    for (i, one) in parts.arrows.iter().enumerate() {
        for other in &parts.arrows[i + 1..] {
            let lines = one
                .pieces
                .iter()
                .any(|a| other.pieces.iter().any(|b| meet(a.ink(), b.ink())));
            let heads = one.heads.iter().any(|h| {
                other.pieces.iter().any(|p| head_meets(h, p.ink()))
                    || other.heads.iter().any(|o| head_meets(h, head_bounds(o)))
            });
            if lines || heads {
                found.push(format!(
                    "edge-edge: arrows {} and {} meet",
                    one.edge, other.edge
                ));
            }
        }
    }
}

/// The ground on which two lines may run together: for two that may, what they cover between
/// their common end and the point where they first part, with the bends they part by.
fn shared_runs(subject: &Subject, parts: &Parts, one: &Way, other: &Way) -> Vec<B> {
    let edges = &subject.figure.edges;
    let (a, b) = (&edges[one.edge], &edges[other.edge]);
    let same = |p: Option<(f64, f64)>, q: Option<(f64, f64)>| matches!((p, q), (Some(p), Some(q)) if (p.0 - q.0).hypot(p.1 - q.1) < TOUCH);
    let trunk = a.routing.trunk.as_ref().map(|t| &t.value);
    let trunked = trunk.is_some() && trunk == b.routing.trunk.as_ref().map(|t| &t.value);
    let leaving = a.from.value == b.from.value
        && same(one.start, other.start)
        && (trunked || may_fork(parts, a, b));
    let head = |e: &EdgeDecl| e.to_end.head.as_ref().map(|h| h.value);
    let refer = a.by_row && b.by_row && a.row(true) == b.row(true) && head(a) == head(b);
    let arriving = (trunked || refer) && a.to.value == b.to.value && same(one.end, other.end);
    let mut runs = Vec::new();
    if leaving {
        common(&one.pieces, &other.pieces, &mut runs);
    }
    if arriving {
        let back = |way: &Way| way.pieces.iter().rev().copied().collect::<Vec<_>>();
        common(&back(one), &back(other), &mut runs);
    }
    runs
}

/// Whether what the source says of two edges from one box lets them be a fork: neither told its
/// way, one style and the same heads, and both targets beyond one side of the box.
fn may_fork(parts: &Parts, a: &EdgeDecl, b: &EdgeDecl) -> bool {
    let told = |e: &EdgeDecl| {
        e.routing.trunk.is_some()
            || e.routing.lane.is_some()
            || e.routing.via.is_some()
            || e.from_end.port.is_some()
            || e.to_end.port.is_some()
    };
    let drawn = |e: &EdgeDecl| {
        (
            e.look.style.as_ref().map(|s| s.value.clone()),
            e.from_end.head.as_ref().map(|h| h.value),
            e.to_end.head.as_ref().map(|h| h.value),
        )
    };
    let rect = |name: &Name| parts.boxes.iter().find(|p| p.name == name).map(|p| p.rect);
    let (Some(from), Some(one), Some(two)) =
        (rect(&a.from.value), rect(&a.to.value), rect(&b.to.value))
    else {
        return false;
    };
    let both = |beyond: &dyn Fn(B) -> bool| beyond(one) && beyond(two);
    let one_side = both(&|t| t.y0 >= from.y1)
        || both(&|t| t.y1 <= from.y0)
        || both(&|t| t.x0 >= from.x1)
        || both(&|t| t.x1 <= from.x0);
    !told(a) && !told(b) && a.row(false) == b.row(false) && drawn(a) == drawn(b) && one_side
}

/// What two routes that start together cover until they first part, the bends they part by
/// with it.
fn common(one: &[Piece], other: &[Piece], runs: &mut Vec<B>) {
    let near = |a: f64, b: f64| (a - b).abs() < TOUCH;
    let alike =
        |a: B, b: B| near(a.x0, b.x0) && near(a.y0, b.y0) && near(a.x1, b.x1) && near(a.y1, b.y1);
    let mut at = 0;
    while let (Some(a), Some(b)) = (one.get(at), other.get(at))
        && alike(a.ink(), b.ink())
    {
        runs.push(a.ink());
        at += 1;
    }
    // Two legs along one line from one end: together as far as the shorter goes.
    let part = |a: B, b: B| B {
        x0: a.x0.max(b.x0),
        y0: a.y0.max(b.y0),
        x1: a.x1.min(b.x1),
        y1: a.y1.min(b.y1),
    };
    let (mut first, mut second) = (at, at);
    match (one.get(at), other.get(at)) {
        (Some(&Piece::Across(a)), Some(&Piece::Across(b)))
            if near(a.y0, b.y0) && (near(a.x0, b.x0) || near(a.x1, b.x1)) =>
        {
            runs.push(part(a, b));
            first += usize::from(a.x1 - a.x0 <= b.x1 - b.x0 + TOUCH);
            second += usize::from(b.x1 - b.x0 <= a.x1 - a.x0 + TOUCH);
        }
        (Some(&Piece::Down(a)), Some(&Piece::Down(b)))
            if near(a.x0, b.x0) && (near(a.y0, b.y0) || near(a.y1, b.y1)) =>
        {
            runs.push(part(a, b));
            first += usize::from(a.y1 - a.y0 <= b.y1 - b.y0 + TOUCH);
            second += usize::from(b.y1 - b.y0 <= a.y1 - a.y0 + TOUCH);
        }
        _ => {}
    }
    for (way, from) in [(one, first), (other, second)] {
        let bend = way
            .get(from..)
            .and_then(|rest| grouped(rest).into_iter().next());
        if let Some(bend) = bend
            && matches!(bend.first(), Some(Piece::Arc { .. }))
        {
            let mut ink = B::NONE;
            for piece in bend {
                ink.union(piece.ink());
            }
            runs.push(ink);
        }
    }
}

/// Whether the middle of a head is nearer the first point than the second.
fn nearer(head: &[(f64, f64)], one: Option<(f64, f64)>, other: Option<(f64, f64)>) -> bool {
    let bounds = head_bounds(head);
    let middle = ((bounds.x0 + bounds.x1) / 2.0, (bounds.y0 + bounds.y1) / 2.0);
    let away =
        |p: Option<(f64, f64)>| p.map_or(f64::MAX, |p| (p.0 - middle.0).hypot(p.1 - middle.1));
    away(one) < away(other)
}

/// Whether a point is on the border of the box of that name, and on its outline if it has one.
fn on_box(parts: &Parts, point: (f64, f64), name: &Name) -> bool {
    parts.boxes.iter().any(|b| {
        b.name == name
            && on_border(point, b.rect)
            && b.outline.as_ref().is_none_or(|o| {
                // The same slack from the outer edge of a mitre as from any outline: a
                // snapped line may sit half a pixel beside a diamond's point.
                let slack = b.border.max(1.0);
                away(o, point) <= slack || (!b.tips.is_empty() && away(&b.tips, point) <= slack)
            })
    })
}

/// Whether a corner or side midpoint of a head lies on the box of that name.
fn touches_box(parts: &Parts, head: &[(f64, f64)], name: &Name) -> bool {
    let bounds = head_bounds(head);
    let mid_x = (bounds.x0 + bounds.x1) / 2.0;
    let mid_y = (bounds.y0 + bounds.y1) / 2.0;
    let mids = [
        (mid_x, bounds.y0),
        (mid_x, bounds.y1),
        (bounds.x0, mid_y),
        (bounds.x1, mid_y),
    ];
    head.iter()
        .copied()
        .chain(mids)
        .any(|p| on_box(parts, p, name))
}

/// The distance from a point to a closed polyline.
fn away(outline: &[(f64, f64)], (x, y): (f64, f64)) -> f64 {
    let closed = outline.iter().zip(outline.iter().cycle().skip(1));
    closed
        .map(|(&(ax, ay), &(bx, by))| {
            let (dx, dy) = (bx - ax, by - ay);
            let length = dx * dx + dy * dy;
            let t = if length == 0.0 {
                0.0
            } else {
                (((x - ax) * dx + (y - ay) * dy) / length).clamp(0.0, 1.0)
            };
            (x - ax - t * dx).hypot(y - ay - t * dy)
        })
        .fold(f64::MAX, f64::min)
}

/// Whether a point is inside a closed polyline.
fn inside(outline: &[(f64, f64)], (x, y): (f64, f64)) -> bool {
    let closed = outline.iter().zip(outline.iter().cycle().skip(1));
    closed
        .filter(|&(&(ax, ay), &(bx, by))| {
            (ay > y) != (by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax)
        })
        .count()
        % 2
        == 1
}

/// The text of a shaped box is within its outline and clear of it.
fn outlines(parts: &Parts, found: &mut Vec<String>) {
    for b in &parts.boxes {
        let Some(outline) = &b.outline else {
            continue;
        };
        for (name, ink) in &parts.symbols {
            let corners = [
                (ink.x0, ink.y0),
                (ink.x1, ink.y0),
                (ink.x1, ink.y1),
                (ink.x0, ink.y1),
            ];
            if *name == b.name && !corners.iter().all(|&p| inside(outline, p)) {
                found.push(format!("symbol: of {} leaves its outline", name.as_str()));
            }
        }
        for w in &parts.words {
            if owner(&w.what) != Some(b.name) {
                continue;
            }
            for glyphs in &w.lines {
                let ink = line_bounds(glyphs);
                let corners = [
                    (ink.x0, ink.y0),
                    (ink.x1, ink.y0),
                    (ink.x1, ink.y1),
                    (ink.x0, ink.y1),
                ];
                if !corners
                    .iter()
                    .all(|&p| inside(outline, p) && away(outline, p) > b.border / 2.0)
                {
                    found.push(format!("text-outline: {} touches its outline", w.what));
                }
            }
        }
    }
}

/// A route's pieces, the steps of each bend together.
fn grouped(pieces: &[Piece]) -> Vec<Vec<Piece>> {
    let mut groups: Vec<Vec<Piece>> = Vec::new();
    let mut last_bend = None;
    for &piece in pieces {
        let bend = match piece {
            Piece::Arc { bend, .. } => Some(bend),
            _ => None,
        };
        if bend.is_some() && bend == last_bend {
            groups.last_mut().expect("a bend").push(piece);
        } else {
            groups.push(vec![piece]);
        }
        last_bend = bend;
    }
    groups
}

/// Whether a straight leg lies along a side of a box's border for more than a unit.
fn along(piece: Piece, rect: B, border: f64) -> bool {
    let border = border.max(TOUCH);
    let shared = |a0: f64, a1: f64, b0: f64, b1: f64| a1.min(b1) - a0.max(b0);
    match piece {
        Piece::Across(ink) => [rect.y0, rect.y1 - border].iter().any(|&top| {
            shared(ink.y0, ink.y1, top, top + border) > TOUCH
                && shared(ink.x0, ink.x1, rect.x0, rect.x1) > 1.0
        }),
        Piece::Down(ink) => [rect.x0, rect.x1 - border].iter().any(|&left| {
            shared(ink.x0, ink.x1, left, left + border) > TOUCH
                && shared(ink.y0, ink.y1, rect.y0, rect.y1) > 1.0
        }),
        Piece::Arc { .. } => false,
    }
}
