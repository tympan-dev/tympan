//! The days and stretches a timeline names: `lines` down all lanes and `bands` behind them, with
//! their names in rows of their own above the lanes.
//!
//! A name stands centred over its day or stretch. Where two would meet, or a line would run
//! through a name on its way up to its own, one moves to a side of its line or up a row: the
//! fewest rows first, then the most names centred. Everything here follows from the axis alone,
//! so it is the same however often the lanes are laid out.

use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, ItemRef, Name};
use tympan_model::kit::{ColorRole, Kit, TextStyle};
use tympan_model::span::Located;
use tympan_model::timeline::Timeline;

use super::words::{block, role_of, units};
use crate::place::frame::line_box;
use crate::place::geometry::{U, mix, up};
use crate::place::look::{LEVEL, LEVEL_DASH, QUIET};
use crate::place::sheet::{At, Set, Sheet};
use crate::stroke;

/// How much of its hue a band's tint takes, as in any chart.
const TINT: u32 = 14;
/// The least room between two names in one row.
const APART: i32 = 12 * U;
/// Between a line and its name beside it.
const BESIDE: i32 = 5 * U;
/// The least room between a line and the name of another it passes.
const PAST: i32 = 4 * U;
/// Between the names and the lanes.
const OVER: i32 = 4 * U;
/// The most names said to have no place.
const SHOWN: usize = 6;
/// How often every name is tried at each of its places.
const TURNS: usize = 3;

/// Where a name stands: over the middle of what it names, right of its line or from the
/// beginning of its band, or left of its line or up to the end of its band.
const PLACES: usize = 3;

struct Line {
    x: i32,
    color: ColorRole,
}

struct Band {
    x: (i32, i32),
    color: ColorRole,
}

/// A name with the places it may take.
struct Label {
    what: ChartPart,
    sets: Vec<Set>,
    wide: i32,
    tall: i32,
    /// The line that runs up to it; a band has none.
    line: Option<i32>,
    /// The left end at each of its places; `None` where the chart has no room there.
    places: [Option<i32>; PLACES],
    color: ColorRole,
    by: Point,
    /// The place and the row it has, rows counted up from the lanes.
    at: (usize, usize),
}

/// The lines and bands of a timeline, measured, with a place for every name.
pub(super) struct Marks {
    lines: Vec<Line>,
    bands: Vec<Band>,
    labels: Vec<Label>,
    /// The height of each row of names, from the lanes up.
    rows: Vec<i32>,
}

/// How good an arrangement is, the least first: names left without a place, rows, names off
/// their middle, and how high the names stand.
type Cost = (usize, usize, usize, usize);

impl Marks {
    /// Measures the lines and bands, whose dates stand where `at` puts them, and places their
    /// names between `left` and `right`.
    ///
    /// # Errors
    ///
    /// A colour the kit lacks (K003), text that cannot be set, or a name with no place (G004).
    pub(super) fn of(
        sheet: &Sheet<'_>,
        (figure, timeline, kit): (&Figure, &Timeline, &Kit),
        style: &TextStyle,
        at: impl Fn(i128) -> i32,
        (left, right): (i32, i32),
    ) -> Result<Marks, Vec<Diagnostic>> {
        let color = |stated: Option<&Located<Name>>| match stated {
            Some(c) => role_of(figure, kit, &c.value, &c.path, c.span).map_err(|d| vec![d]),
            None => {
                let quiet = Name::new(QUIET).and_then(|n| kit.colors.get(&n).copied());
                Ok(quiet.unwrap_or(kit.neutral))
            }
        };
        let mut marks = Marks {
            lines: Vec::new(),
            bands: Vec::new(),
            labels: Vec::new(),
            rows: Vec::new(),
        };
        for (n, day) in timeline.lines.iter().enumerate() {
            let (x, color) = (at(day.x.begins), color(day.color.as_ref())?);
            marks.lines.push(Line { x, color });
            let Some(label) = &day.label else { continue };
            let by = day
                .offset
                .as_ref()
                .map_or(Point { x: 0, y: 0 }, |o| o.value);
            let mut one = Label::set(sheet, label, style, ChartPart::Line(n), color, by)?;
            one.line = Some(x);
            one.places = [
                within(x.saturating_sub(one.wide >> 1), one.wide, (left, right)),
                Some(x.saturating_add(BESIDE)),
                Some(x.saturating_sub(BESIDE).saturating_sub(one.wide)),
            ];
            marks.labels.push(one);
        }
        for (n, band) in timeline.bands.iter().enumerate() {
            let x = (at(band.from.begins), at(band.to.ends));
            let color = color(band.color.as_ref())?;
            marks.bands.push(Band { x, color });
            let Some(label) = &band.label else { continue };
            let by = Point { x: 0, y: 0 };
            let mut one = Label::set(sheet, label, style, ChartPart::Band(n), color, by)?;
            let middle = x.0.midpoint(x.1);
            one.places = [
                within(
                    middle.saturating_sub(one.wide >> 1),
                    one.wide,
                    (left, right),
                ),
                Some(x.0),
                Some(x.1.saturating_sub(one.wide)),
            ];
            marks.labels.push(one);
        }
        for one in &mut marks.labels {
            let wide = one.wide;
            for place in &mut one.places {
                *place = place.filter(|&x| x >= left && x.saturating_add(wide) <= right);
            }
        }
        let lost: Vec<Diagnostic> = marks
            .labels
            .iter()
            .filter(|one| one.places.iter().all(Option::is_none))
            .map(|one| {
                let short = one.wide.saturating_sub(right.saturating_sub(left));
                let why = format!("it is {} units wider than the chart", units(short));
                no_place(figure, timeline, one.what, &why)
            })
            .collect();
        if !lost.is_empty() {
            return Err(lost);
        }
        marks.arrange().map_err(|left| {
            let why = "the lines and names on both sides of it leave none";
            let all = left.into_iter();
            let mut all: Vec<Diagnostic> = all
                .map(|what| no_place(figure, timeline, what, why))
                .collect();
            figure.keep_most(&mut all, SHOWN);
            all
        })?;
        Ok(marks)
    }

    /// The room the names take between the title and the lanes.
    pub(super) fn height(&self) -> i32 {
        if self.rows.is_empty() {
            return 0;
        }
        let rows: i32 = self.rows.iter().sum();
        up(rows.saturating_add(OVER))
    }

    /// Whether a line stands over the gridline at `x`, which is then not drawn: it would fill
    /// the gaps between the dashes.
    pub(super) fn cover(&self, x: i32) -> bool {
        let near = u32::try_from(LEVEL).unwrap_or(0);
        self.lines.iter().any(|line| line.x.abs_diff(x) < near)
    }

    /// Gives every name its place and row, or says which names find none.
    fn arrange(&mut self) -> Result<(), Vec<ChartPart>> {
        let count = self.labels.len();
        // All centred, all right of their lines, all left; a name with no room at one side of
        // its line stands at the other.
        let start = |place: usize| -> Vec<usize> {
            let tried = [place, PLACES.saturating_sub(place), 0, 1, 2];
            let has = |one: &Label, p: usize| one.places.get(p).copied().flatten().is_some();
            let first = |one: &Label| tried.into_iter().find(|&p| has(one, p));
            self.labels
                .iter()
                .map(|one| first(one).unwrap_or(0))
                .collect()
        };
        let mut best: Option<(Cost, Vec<usize>, Vec<Option<usize>>)> = None;
        for place in 0..PLACES {
            let mut chosen = start(place);
            let (mut cost, mut rows) = self.stacked(&chosen);
            for _ in 0..TURNS {
                // One row with every name centred cannot be bettered.
                if cost.0 == 0 && cost.1 <= 1 && cost.2 == 0 {
                    break;
                }
                let before = cost;
                for n in 0..count {
                    let had = chosen.get(n).copied().unwrap_or(0);
                    let mut kept = had;
                    for other in (0..PLACES).filter(|&p| p != had) {
                        let has = self.labels.get(n).and_then(|one| *one.places.get(other)?);
                        if has.is_none() {
                            continue;
                        }
                        if let Some(slot) = chosen.get_mut(n) {
                            *slot = other;
                        }
                        let (now, stand) = self.stacked(&chosen);
                        if now < cost {
                            (cost, rows, kept) = (now, stand, other);
                        }
                    }
                    if let Some(slot) = chosen.get_mut(n) {
                        *slot = kept;
                    }
                }
                if cost == before {
                    break;
                }
            }
            let good = cost.0 == 0 && cost.1 <= 1;
            if best.as_ref().is_none_or(|(least, ..)| cost < *least) {
                best = Some((cost, chosen, rows));
            }
            if good {
                break;
            }
        }
        let Some((_, chosen, rows)) = best else {
            return Ok(());
        };
        // Each is in the way of another, so all are named: a fix may have to break more than one.
        let left: Vec<ChartPart> = self
            .labels
            .iter()
            .zip(&rows)
            .filter(|(_, row)| row.is_none())
            .map(|(one, _)| one.what)
            .collect();
        if !left.is_empty() {
            return Err(left);
        }
        for ((one, place), row) in self.labels.iter_mut().zip(chosen).zip(rows) {
            let row = row.unwrap_or(0);
            one.at = (place, row);
            if self.rows.len() <= row {
                self.rows.resize(row.saturating_add(1), 0);
            }
            if let Some(high) = self.rows.get_mut(row) {
                *high = (*high).max(up(one.tall));
            }
        }
        Ok(())
    }

    /// The row of each name with every name at its place in `chosen`. From the lanes up, a row
    /// takes from the left each name that is clear of those in it, once every line that would
    /// run through that name ends below it.
    fn stacked(&self, chosen: &[usize]) -> (Cost, Vec<Option<usize>>) {
        let spans: Vec<(i32, i32)> = self
            .labels
            .iter()
            .zip(chosen)
            .map(|(one, &place)| {
                let x = one.places.get(place).copied().flatten().unwrap_or(0);
                (x, x.saturating_add(one.wide))
            })
            .collect();
        // Whether the line of `b` would run through the name of `a` if `b` stood higher.
        let through = |a: usize, b: usize| {
            let line = self.labels.get(b).and_then(|one| one.line);
            let span = spans.get(a);
            line.zip(span).is_some_and(|(x, &(from, to))| {
                x > from.saturating_sub(PAST) && x < to.saturating_add(PAST)
            })
        };
        let meet = |a: usize, b: usize| {
            let near = spans.get(a).zip(spans.get(b)).is_some_and(|(a, b)| {
                a.0 < b.1.saturating_add(APART) && b.0 < a.1.saturating_add(APART)
            });
            near || through(a, b) || through(b, a)
        };
        let mut order: Vec<usize> = (0..spans.len()).collect();
        order.sort_by_key(|&n| (spans.get(n).copied(), n));
        let mut rows: Vec<Option<usize>> = vec![None; spans.len()];
        let mut left = order;
        let mut row = 0;
        while !left.is_empty() {
            let mut taken: Vec<usize> = Vec::new();
            for &n in &left {
                let free = left.iter().all(|&b| b == n || !through(n, b));
                if free && taken.iter().all(|&m| !meet(n, m)) {
                    taken.push(n);
                }
            }
            if taken.is_empty() {
                break;
            }
            for &n in &taken {
                if let Some(slot) = rows.get_mut(n) {
                    *slot = Some(row);
                }
            }
            left.retain(|n| !taken.contains(n));
            row = row.saturating_add(1);
        }
        let aside = chosen.iter().filter(|&&place| place > 0).count();
        let high = rows.iter().flatten().sum();
        ((left.len(), row, aside, high), rows)
    }

    /// Where row `row` ends below, over lanes that begin at `top`.
    fn foot(&self, row: usize, top: i32) -> i32 {
        let below: i32 = self.rows.iter().take(row).sum();
        top.saturating_sub(OVER).saturating_sub(below)
    }

    /// Writes the names, over lanes that begin at `top`.
    pub(super) fn name(
        &mut self,
        sheet: &mut Sheet<'_>,
        chart: &Name,
        style: &TextStyle,
        top: i32,
    ) {
        for n in 0..self.labels.len() {
            let Some(row) = self.labels.get(n).map(|one| one.at.1) else {
                continue;
            };
            let foot = self.foot(row, top);
            let Some(one) = self.labels.get_mut(n) else {
                continue;
            };
            let x = one.places.get(one.at.0).copied().flatten().unwrap_or(0);
            // The lines of a name on two stand under one another as the name stands to its line.
            let (at, x) = match one.at.0 {
                0 => (At::Centre, x.saturating_add(one.wide >> 1)),
                1 => (At::Left, x),
                _ => (At::Right, x.saturating_add(one.wide)),
            };
            let place = (
                at,
                x.saturating_add(one.by.x),
                foot.saturating_sub(one.tall).saturating_add(one.by.y),
            );
            let sets = std::mem::take(&mut one.sets);
            let what = ItemRef::Chart(chart.clone(), one.what);
            block(sheet, sets, style, place, one.color.text, 0, what);
        }
    }

    /// Draws the bands from `top` to `bottom`: the first thing painted.
    pub(super) fn tint(&self, sheet: &mut Sheet<'_>, kit: &Kit, (top, bottom): (i32, i32)) {
        for band in &self.bands {
            let (x0, x1) = band.x;
            let at = |x, y| Point { x, y };
            sheet.draw(OpKind::Polygon {
                points: vec![at(x0, top), at(x1, top), at(x1, bottom), at(x0, bottom)],
                fill: mix(kit.paper, band.color.line, TINT),
            });
        }
    }

    /// Draws the lines from their names down to `bottom`, broken at each of `taken`.
    pub(super) fn rule(&self, sheet: &mut Sheet<'_>, taken: &[Rect], (top, bottom): (i32, i32)) {
        for (n, line) in self.lines.iter().enumerate() {
            let own = self
                .labels
                .iter()
                .find(|one| one.what == ChartPart::Line(n));
            let from = own.filter(|one| one.by == Point { x: 0, y: 0 });
            let from = from.map_or(top, |one| {
                let foot = self.foot(one.at.1, top);
                // Up beside a name that stands at its side.
                if one.at.0 == 0 {
                    foot
                } else {
                    foot.saturating_sub(one.tall).saturating_add(3 * U)
                }
            });
            let across = taken.iter().filter(|r| r.x0 < line.x && line.x < r.x1);
            let spans = across.map(|r| (r.y0, r.y1)).collect();
            for (a, b) in Sheet::open(from, bottom, spans) {
                sheet.draw(OpKind::Rule {
                    from: Point { x: line.x, y: a },
                    to: Point { x: line.x, y: b },
                    width: LEVEL,
                    color: line.color.line,
                    group: n.saturating_add(1),
                    dash: Some(LEVEL_DASH),
                });
            }
        }
    }
}

impl Label {
    fn set(
        sheet: &Sheet<'_>,
        label: &Located<String>,
        style: &TextStyle,
        what: ChartPart,
        color: ColorRole,
        by: Point,
    ) -> Result<Label, Vec<Diagnostic>> {
        let sets = sheet
            .set_lines(&label.value, style, &label.path, label.span)
            .map_err(|d| vec![d])?;
        let (mut wide, mut tall) = (0, 0_i32);
        for set in &sets {
            wide = wide.max(set.width());
            tall = tall.saturating_add(line_box(set, style));
        }
        Ok(Label {
            what,
            sets,
            wide,
            tall,
            line: None,
            places: [None; PLACES],
            color,
            by,
            at: (0, 0),
        })
    }
}

/// The left end of a name `wide`, moved to stand between `left` and `right`.
fn within(x: i32, wide: i32, (left, right): (i32, i32)) -> Option<i32> {
    let last = right.saturating_sub(wide);
    (last >= left).then(|| x.clamp(left, last))
}

/// The label of a line or band as the source has it.
fn label_of(timeline: &Timeline, what: ChartPart) -> Option<&Located<String>> {
    if let ChartPart::Line(n) = what {
        return timeline.lines.get(n)?.label.as_ref();
    }
    if let ChartPart::Band(n) = what {
        return timeline.bands.get(n)?.label.as_ref();
    }
    None
}

/// G004: the name of a line or band with no place over the lanes.
fn no_place(figure: &Figure, timeline: &Timeline, what: ChartPart, why: &str) -> Diagnostic {
    let label = label_of(timeline, what);
    let said = label.map_or_else(String::new, |l| l.value.replace('\n', " "));
    let message = format!(
        "The name \"{said}\" finds no place above the lanes: {why}. Break it with `\\n`, shorten \
         it, or make the chart wider with `size`."
    );
    let mut diagnostic = Diagnostic::new(Code::G004, message);
    if let Some(label) = label {
        let item = ItemRef::Chart(timeline.name.value.clone(), what);
        diagnostic
            .subjects
            .push(figure.subject(Some(&item), &label.path, label.span));
    }
    diagnostic
}

/// W007: two lines, or a line and the edge of a band, that name different moments and are drawn
/// with less than a unit of paper between them; and two lines at one moment, of which only one
/// is seen. A line on the very date a band begins or ends says what it shows.
#[must_use]
pub fn timeline_findings(
    figure: &Figure,
    timeline: &Timeline,
    drawing: &Drawing,
) -> Vec<Diagnostic> {
    let mut lines: Vec<(i32, usize)> = Vec::new();
    for op in &drawing.ops {
        if let OpKind::Rule {
            from,
            group,
            dash: Some(_),
            ..
        } = &op.kind
            && let Some(n) = group.checked_sub(1)
            && !lines.iter().any(|&(_, m)| m == n)
        {
            lines.push((from.x, n));
        }
    }
    lines.sort_unstable();
    let near = |a: i32, b: i32, ink: i32| {
        a.abs_diff(b) < ink.saturating_add(stroke::INK_GAP).unsigned_abs()
    };
    let mut found = Vec::new();
    let mut warn = |one: &Located<String>, two: &Located<String>, what: &str| {
        let message = format!(
            "{} ({}) and {what}{} ({}) are drawn too close to tell apart.",
            one.path, one.value, two.path, two.value
        );
        let mut diagnostic = Diagnostic::new(Code::W007, message);
        for at in [one, two] {
            let subject = figure.subject(None, &at.path, at.span);
            diagnostic.subjects.push(subject);
        }
        found.push(diagnostic);
    };
    for pair in lines.windows(2) {
        if let [(a, n), (b, m)] = *pair
            && near(a, b, LEVEL)
            && let (Some(one), Some(two)) =
                (timeline.lines.get(n.min(m)), timeline.lines.get(n.max(m)))
        {
            warn(&one.x.written, &two.x.written, "");
        }
    }
    // The bands are the first things painted, in their order.
    let fills = drawing.ops.iter().filter_map(|op| {
        let OpKind::Polygon { points, .. } = &op.kind else {
            return None;
        };
        Some((points.first()?.x, points.get(1)?.x))
    });
    for (band, (x0, x1)) in timeline.bands.iter().zip(fills) {
        let ends = [
            (x0, band.from.begins, &band.from),
            (x1, band.to.ends, &band.to),
        ];
        for &(x, n) in &lines {
            let Some(day) = timeline.lines.get(n) else {
                continue;
            };
            let close = ends
                .iter()
                .find(|&&(edge, date, _)| near(x, edge, LEVEL >> 1) && date != day.x.begins);
            if let Some((_, _, when)) = close {
                warn(&day.x.written, &when.written, "an edge of the band to ");
            }
        }
    }
    found
}

/// G013 for words that stand on a line of a timeline, which only a `label_offset` can do.
#[must_use]
pub fn timeline_stroke_finding(
    figure: &Figure,
    timeline: &Timeline,
    what: &ItemRef,
    group: usize,
) -> Option<Diagnostic> {
    let ItemRef::Chart(_, part) = what else {
        return None;
    };
    let label = label_of(timeline, *part)?;
    let line = match group.checked_sub(1) {
        None => "the axis or a rule of the lanes".to_owned(),
        Some(n) => format!("the line at {}", timeline.lines.get(n)?.x.written.value),
    };
    let message = format!(
        "The name \"{}\" stands on {line}. Change or take out its label_offset.",
        label.value.replace('\n', " ")
    );
    let mut diagnostic = Diagnostic::new(Code::G013, message);
    diagnostic
        .subjects
        .push(figure.subject(Some(what), &label.path, label.span));
    Some(diagnostic)
}
