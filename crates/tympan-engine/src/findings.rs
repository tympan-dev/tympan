//! Kernel findings as diagnostics an author can act on ([diagnostics RFC, "The report"];
//! [kernel RFC, "Checker semantics"]).
//!
//! A message is one sentence that names things by the author's ids, gives exact numbers and
//! says which side is at fault where the scene tells. The subjects point at what the author
//! would edit: an override that moves or sizes an item if there is one, else its declaration.
//! Every finding gives exactly one diagnostic; one that cannot be described gives `I001`.
//!
//! [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
//! [kernel RFC, "Checker semantics"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#checker-semantics

use tympan_kernel::{Edge, Finding, Item, Rect, Role, Rule, Scene, geom};
use tympan_model::diag::{Code, Diagnostic, Subject, Units};
use tympan_model::figure::{BoxDecl, EdgeDecl, Figure, Lane, Port, PortAt, Side, TrackSpec};
use tympan_model::geom::Point;
use tympan_model::id::{ChartPart, ItemRef, ItemTable, KeyPart, Name, RowPart};
use tympan_model::span::{Located, Span};

/// The most characters of a label quoted in a message.
const QUOTED: usize = 40;

/// The diagnostics of the findings of `check` on `scene`, one each and in the same order (the
/// report sorts them). `items` says what each scene item stands for.
#[must_use]
pub fn from_findings(
    findings: &[Finding],
    scene: &Scene,
    items: &ItemTable,
    figure: &Figure,
) -> Vec<Diagnostic> {
    let run = Run {
        scene,
        items,
        figure,
    };
    findings
        .iter()
        .map(|finding| {
            run.describe(*finding)
                .unwrap_or_else(|| run.undescribed(*finding))
        })
        .collect()
}

/// The code of a finding as a message writes it.
fn code_of(finding: Finding) -> Code {
    Code::of_rule(finding.rule)
}

/// An exact number of scene units in decimal, as a source value is written back.
pub(crate) fn number(value: i32) -> String {
    let magnitude = value.unsigned_abs();
    let sign = if value < 0 { "-" } else { "" };
    let whole = magnitude.checked_div(1024).unwrap_or_default();
    let rest = magnitude.checked_rem(1024).unwrap_or_default();
    if rest == 0 {
        return format!("{sign}{whole}");
    }
    // 10^10 / 1024 is whole, so ten places are exact.
    let places = format!("{:010}", u64::from(rest).saturating_mul(9_765_625));
    format!("{sign}{whole}.{}", places.trim_end_matches('0'))
}

/// `hundredths` of a unit in decimal.
fn hundredths(value: u64) -> String {
    let whole = value.checked_div(100).unwrap_or_default();
    let rest = value.checked_rem(100).unwrap_or_default();
    if rest == 0 {
        return whole.to_string();
    }
    let places = format!("{rest:02}");
    format!("{whole}.{}", places.trim_end_matches('0'))
}

/// An amount as a message shows it: two places, away from zero. For what is painted, what is
/// needed and what must move.
fn up(value: i32) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let amount = u64::from(value.unsigned_abs())
        .saturating_mul(100)
        .div_ceil(1024);
    format!("{sign}{}", hundredths(amount))
}

/// An amount as a message shows it: two places, towards zero. For the room there is.
fn down(value: i32) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let amount = u64::from(value.unsigned_abs())
        .saturating_mul(100)
        .checked_div(1024)
        .unwrap_or_default();
    format!("{sign}{}", hundredths(amount))
}

fn plural(value: i32, shown: String) -> String {
    let plural = if value == 1024 { "" } else { "s" };
    format!("{shown} unit{plural}")
}

/// An amount needed, painted or to be moved, with its unit.
fn units(value: i32) -> String {
    plural(value, up(value))
}

fn area(common: Rect) -> String {
    format!(
        "{} x {} unit area",
        up(geom::width(common)),
        up(geom::height(common))
    )
}

/// A text as quoted in a message: one line, cut when long.
fn quoted(text: &str) -> String {
    let line = text.replace('\n', " ").replace('"', "'");
    let mut short: String = line.chars().take(QUOTED).collect();
    if short.len() < line.len() {
        short.push_str("...");
    }
    format!("\"{short}\"")
}

/// The message as a sentence: a capital first and a full stop last. No message starts with an
/// id.
fn sentence(message: &str) -> String {
    let mut chars = message.chars();
    chars
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .chain(chars)
        .chain(['.'])
        .collect()
}

/// `a`, `a and b`, `a, b and c`.
fn listed(parts: &[String]) -> String {
    match parts.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// The smallest rectangle containing an item's ink and the room reserved for it.
fn room(item: Item) -> Rect {
    Rect {
        x0: item.rect.x0.min(item.slot.x0),
        y0: item.rect.y0.min(item.slot.y0),
        x1: item.rect.x1.max(item.slot.x1),
        y1: item.rect.y1.max(item.slot.y1),
    }
}

/// How far `inner` reaches beyond each side of `outer`: left, right, top, bottom.
fn excess(outer: Rect, inner: Rect) -> [i32; 4] {
    [
        outer.x0.saturating_sub(inner.x0).max(0),
        inner.x1.saturating_sub(outer.x1).max(0),
        outer.y0.saturating_sub(inner.y0).max(0),
        inner.y1.saturating_sub(outer.y1).max(0),
    ]
}

const SIDE_NAMES: [(&str, &str); 4] = [
    ("overflow_left", "on the left"),
    ("overflow_right", "on the right"),
    ("overflow_top", "at the top"),
    ("overflow_bottom", "at the bottom"),
];

/// "3 units on the left and 7 units at the bottom", or `None` when nothing sticks out.
fn sides(excess: [i32; 4]) -> Option<String> {
    let parts: Vec<String> = excess
        .into_iter()
        .zip(SIDE_NAMES)
        .filter(|&(amount, _)| amount > 0)
        .map(|(amount, (_, side))| format!("{} {side}", units(amount)))
        .collect();
    (!parts.is_empty()).then(|| listed(&parts))
}

fn record_sides(diagnostic: &mut Diagnostic, finding: Finding, excess: [i32; 4]) {
    diagnostic.measurements.set("overflow_x", Units(finding.dx));
    diagnostic.measurements.set("overflow_y", Units(finding.dy));
    for (amount, (name, _)) in excess.into_iter().zip(SIDE_NAMES) {
        if amount > 0 {
            diagnostic.measurements.set(name, Units(amount));
        }
    }
}

/// The least move of `mover` along each axis that would leave `gap` between it and `other`:
/// the distance and the direction.
fn way_out(mover: Rect, other: Rect, gap: i32) -> [(i32, &'static str); 2] {
    let axis = |low: i32, high: i32, from: i32, to: i32, names: [&'static str; 2]| {
        let back = high.saturating_sub(from).saturating_add(gap);
        let on = to.saturating_sub(low).saturating_add(gap);
        let [back_name, on_name] = names;
        if on <= back {
            (on, on_name)
        } else {
            (back, back_name)
        }
    };
    [
        axis(
            mover.x0,
            mover.x1,
            other.x0,
            other.x1,
            ["to the left", "to the right"],
        ),
        axis(
            mover.y0,
            mover.y1,
            other.y0,
            other.y1,
            ["upwards", "downwards"],
        ),
    ]
}

/// How far `ink` would have to move to each side to miss `hit`: left, right, up, down.
fn ways_past(ink: Rect, hit: Rect) -> [i32; 4] {
    [
        ink.x1.saturating_sub(hit.x0),
        hit.x1.saturating_sub(ink.x0),
        ink.y1.saturating_sub(hit.y0),
        hit.y1.saturating_sub(ink.y0),
    ]
}

/// How two rectangles with no common area stand: they touch, or are only so far apart.
fn nearness(a: Rect, b: Rect) -> Option<String> {
    let apart = geom::gap_x(a, b).max(geom::gap_y(a, b));
    (apart > 0).then(|| plural(apart, down(apart)))
}

/// What a route finding leaves between its two items on each axis, taken from the kernel's own
/// amount: how far apart they must be, which is nothing for a mark or an end leg at its own box.
fn least_between(finding: Finding, a: Rect, b: Rect) -> i32 {
    finding.dx.saturating_add(geom::gap_x(a, b))
}

/// "4 units horizontally", "3 units vertically" or both, naming only the axes with a gap.
fn gaps(x: i32, y: i32) -> String {
    let parts: Vec<String> = [(x, "horizontally"), (y, "vertically")]
        .into_iter()
        .filter(|&(gap, _)| gap > 0)
        .map(|(gap, way)| format!("{} {way}", units(gap)))
        .collect();
    listed(&parts)
}

fn moves(out: [(i32, &'static str); 2]) -> String {
    let [(x, across), (y, down)] = out;
    format!("{} {across} or {} {down}", units(x), units(y))
}

/// Where `b` lies as seen from `a`, by their centres.
fn direction(a: Rect, b: Rect) -> &'static str {
    let across = b.x0.saturating_add(b.x1).cmp(&a.x0.saturating_add(a.x1));
    let down = b.y0.saturating_add(b.y1).cmp(&a.y0.saturating_add(a.y1));
    match (across, down) {
        (std::cmp::Ordering::Less, std::cmp::Ordering::Less) => "above and to the left of",
        (std::cmp::Ordering::Less, std::cmp::Ordering::Equal) => "to the left of",
        (std::cmp::Ordering::Less, std::cmp::Ordering::Greater) => "below and to the left of",
        (std::cmp::Ordering::Equal, std::cmp::Ordering::Less) => "above",
        (std::cmp::Ordering::Equal, std::cmp::Ordering::Equal) => "centred on",
        (std::cmp::Ordering::Equal, std::cmp::Ordering::Greater) => "below",
        (std::cmp::Ordering::Greater, std::cmp::Ordering::Less) => "above and to the right of",
        (std::cmp::Ordering::Greater, std::cmp::Ordering::Equal) => "to the right of",
        (std::cmp::Ordering::Greater, std::cmp::Ordering::Greater) => "below and to the right of",
    }
}

fn horizontal(r: Rect) -> bool {
    geom::width(r) > geom::height(r)
}

/// The label of the edge whose line or arrowhead `item` is.
fn own_label(item: &ItemRef) -> ItemRef {
    match item {
        ItemRef::Edge(n) | ItemRef::EdgeMark(n) | ItemRef::EdgeLabel(n) => ItemRef::EdgeLabel(*n),
        ItemRef::Figure
        | ItemRef::EndLabel(..)
        | ItemRef::Box(_)
        | ItemRef::BoxLabel(_)
        | ItemRef::BoxNote(_)
        | ItemRef::Row(..)
        | ItemRef::Chart(..)
        | ItemRef::Step(_)
        | ItemRef::Sequence
        | ItemRef::Key(..) => item.clone(),
    }
}

/// Which keys can be at fault for an item, given the rule.
#[derive(Clone, Copy)]
enum Cause {
    /// A box out of place or too big: its offset, or its fixed or least size on the faulted
    /// axes.
    Placement { x: bool, y: bool },
    /// Something in the way: only what moves it.
    Obstacle,
    /// An edge's line: what steers it.
    Route,
}

/// One thing a diagnostic is about.
struct Party {
    /// As a message names it: `box 'archive'`.
    name: String,
    item: ItemRef,
    path: String,
    span: Span,
    /// The text of an edge's label as quoted; empty for anything else.
    quoted: String,
    /// The override the subject points at, as written: `offset = [0, -20] on 'archive'`.
    set_here: Option<String>,
}

impl Party {
    fn at<T>(&mut self, value: &Located<T>, shown: String) {
        self.path.clone_from(&value.path);
        self.span = value.span;
        self.set_here = Some(shown);
    }
}

fn point(at: Point) -> String {
    format!("[{}, {}]", number(at.x), number(at.y))
}

fn port(port: Port) -> String {
    let side = match port.side {
        Side::N => "n",
        Side::E => "e",
        Side::S => "s",
        Side::W => "w",
    };
    match port.at {
        PortAt::Auto => side.to_owned(),
        PortAt::Fraction(f) => format!("{side}:{}/{}", f.numerator(), f.denominator()),
        PortAt::Offset(by) => {
            let sign = if by < 0 { "" } else { "+" };
            format!("{side}:{sign}{}", number(by))
        }
    }
}

fn lane(lane: Lane) -> String {
    match lane {
        Lane::Above => "above".to_owned(),
        Lane::Below => "below".to_owned(),
        Lane::Left => "left".to_owned(),
        Lane::Right => "right".to_owned(),
        Lane::Row(n) => format!("row:{n}"),
        Lane::Column(n) => format!("column:{n}"),
    }
}

/// The override of a box that bears on `cause`, applied to `party`.
fn box_override(party: &mut Party, decl: &BoxDecl, cause: Cause) {
    let id = &decl.name.value;
    if let Some(offset) = &decl.offset {
        party.at(
            offset,
            format!("offset = {} on '{id}'", point(offset.value)),
        );
        return;
    }
    let Cause::Placement { x, y } = cause else {
        return;
    };
    let sizes = [
        (x, "width", &decl.width),
        (x, "min_width", &decl.min_width),
        (y, "height", &decl.height),
        (y, "min_height", &decl.min_height),
    ];
    for (faulted, key, size) in sizes {
        if faulted && let Some(size) = size {
            party.at(size, format!("{key} = {} on '{id}'", number(size.value)));
            return;
        }
    }
}

/// The overrides that steer an edge's line, applied to `party`: waypoints, else its lane and
/// its ports.
fn route_override(party: &mut Party, edge: &EdgeDecl, id: &str) {
    if let Some(via) = &edge.via {
        let points: Vec<String> = via.value.iter().map(|&p| point(p)).collect();
        party.at(via, format!("via = [{}] on {id}", points.join(", ")));
        return;
    }
    let mut set = Vec::new();
    // The last one applied is where the subject points.
    for (key, value) in [("to_port", &edge.to_port), ("from_port", &edge.from_port)] {
        if let Some(value) = value {
            let shown = format!("{key} = '{}' on {id}", port(value.value));
            party.at(value, shown.clone());
            set.insert(0, shown);
        }
    }
    if let Some(value) = &edge.lane {
        let shown = format!("lane = '{}' on {id}", lane(value.value));
        party.at(value, shown.clone());
        set.insert(0, shown);
    }
    if !set.is_empty() {
        party.set_here = Some(listed(&set));
    }
}

/// The overrides named after a sentence, or nothing.
fn set_here(parties: &[&Party]) -> String {
    let set: Vec<String> = parties.iter().filter_map(|p| p.set_here.clone()).collect();
    if set.is_empty() {
        String::new()
    } else {
        format!(" (set here: {})", listed(&set))
    }
}

/// What the findings are described from.
struct Run<'a> {
    scene: &'a Scene,
    items: &'a ItemTable,
    figure: &'a Figure,
}

impl Run<'_> {
    fn item(&self, index: usize) -> Option<Item> {
        self.scene.items.get(index).copied()
    }

    fn reference(&self, index: usize) -> Option<&ItemRef> {
        self.items.get(index)
    }

    /// `edge 'replay'`, `edge 'desk>shelf'`, or of a row `the line 'loan.member_id.line'`.
    fn edge_id(&self, n: usize) -> Option<String> {
        let decl = self.figure.edges.get(n)?;
        let id = self.figure.report_id(&ItemRef::Edge(n));
        Some(match &decl.id {
            None if decl.by_row => format!("the line '{id}'"),
            Some(_) | None => format!("edge '{id}'"),
        })
    }

    /// An edge with the boxes it joins, which an id made from them already says.
    fn edge_name(&self, n: usize) -> Option<String> {
        let decl = self.figure.edges.get(n)?;
        if decl.id.is_none() && !decl.by_row {
            return self.edge_id(n);
        }
        let end = |name: &Name, row: Option<&str>| {
            row.map_or_else(|| name.to_string(), |row| format!("{name}.{row}"))
        };
        Some(format!(
            "{} ('{}' to '{}')",
            self.edge_id(n)?,
            end(&decl.from.value, decl.row(false)),
            end(&decl.to.value, decl.row(true))
        ))
    }

    fn box_decl(&self, name: &Name) -> Option<&BoxDecl> {
        self.figure.box_named(name)
    }

    /// What `item` is, where it was written and what is set on it that bears on `cause`.
    fn party(&self, item: &ItemRef, cause: Cause) -> Option<Party> {
        let new = |name: String, path: &str, span: Span| Party {
            name,
            item: item.clone(),
            path: path.to_owned(),
            span,
            quoted: String::new(),
            set_here: None,
        };
        match item {
            ItemRef::Figure => {
                let title = self.figure.title.as_ref()?;
                let name = format!("the title {}", quoted(&title.value));
                Some(new(name, &title.path, title.span))
            }
            ItemRef::Step(n) => {
                let step = self.figure.sequence()?.steps.get(*n)?;
                let name = format!("the words of {}", step.id);
                Some(new(name, "sequence.steps", step.span))
            }
            ItemRef::Sequence => Some(new(
                "the sequence".to_owned(),
                "sequence.steps",
                Span::default(),
            )),
            ItemRef::Chart(..) | ItemRef::Box(_) if self.figure.timeline().is_some() => {
                let (name, path, span) = timed(self.figure, item)?;
                Some(new(name, &path, span))
            }
            ItemRef::Chart(chart_name, ..) => {
                let chart = self.figure.chart_named(chart_name)?;
                let name = format!("the label {}", self.figure.report_id(item));
                Some(new(name, &chart.name.path, chart.name.span))
            }
            ItemRef::Box(id) if self.figure.chart_named(id).is_some() => {
                let chart = self.figure.chart_named(id)?;
                let name = format!("chart '{id}'");
                Some(new(name, &chart.name.path, chart.name.span))
            }
            ItemRef::Box(id) => {
                let decl = self.box_decl(id)?;
                let mut party = new(format!("box '{id}'"), &decl.name.path, decl.name.span);
                if !matches!(cause, Cause::Route) {
                    box_override(&mut party, decl, cause);
                }
                Some(party)
            }
            ItemRef::BoxLabel(id) => {
                if let Some(decl) = self.box_decl(id) {
                    let name = format!("the label {} of box '{id}'", quoted(&decl.label.value));
                    let mut party = new(name, &decl.label.path, decl.label.span);
                    // A nudged box takes its texts with it.
                    box_override(&mut party, decl, Cause::Obstacle);
                    return Some(party);
                }
                if let Some(z) = self.figure.zones.iter().find(|z| &z.name.value == id)
                    && let Some(lbl) = &z.label
                {
                    let name = format!("the label {} of zone '{id}'", quoted(&lbl.value));
                    return Some(new(name, &lbl.path, lbl.span));
                }
                None
            }
            ItemRef::BoxNote(id) => {
                if let Some(decl) = self.box_decl(id) {
                    let note = decl.note.as_ref().or(decl.footer.as_ref())?;
                    let name = format!("the note {} of box '{id}'", quoted(&note.value));
                    let mut party = new(name, &note.path, note.span);
                    box_override(&mut party, decl, Cause::Obstacle);
                    return Some(party);
                }
                if let Some(z) = self.figure.zones.iter().find(|z| &z.name.value == id)
                    && let Some(foot) = z.footer.as_ref().or(z.note.as_ref())
                {
                    let name = format!("the footer {} of zone '{id}'", quoted(&foot.value));
                    return Some(new(name, &foot.path, foot.span));
                }
                if let Some(c) = self.figure.callouts.iter().find(|c| &c.name.value == id) {
                    let name =
                        format!("the callout {} on '{}'", quoted(&c.label.value), c.to.value);
                    return Some(new(name, &c.label.path, c.label.span));
                }
                None
            }
            ItemRef::Row(id, row, part) => {
                let decl = self.box_decl(id)?;
                if let Some((said, at)) = decl.table.as_ref().and_then(|t| t.word(row, *part)) {
                    let name = match part {
                        RowPart::Name => format!("the row {} of box '{id}'", quoted(said)),
                        RowPart::Kind => {
                            format!("the type {} of '{row}' in box '{id}'", quoted(said))
                        }
                        RowPart::Keys => {
                            format!("the key {} of '{row}' in box '{id}'", quoted(said))
                        }
                    };
                    let mut party = new(name, &at.path, at.span);
                    box_override(&mut party, decl, Cause::Obstacle);
                    return Some(party);
                }
                let name = format!("the slot '{row}' of box '{id}'");
                let mut party = new(name, &decl.name.path, decl.name.span);
                box_override(&mut party, decl, Cause::Obstacle);
                Some(party)
            }
            ItemRef::Edge(n) | ItemRef::EdgeMark(n) => {
                let decl = self.figure.edges.get(*n)?;
                let what = if matches!(item, ItemRef::EdgeMark(_)) {
                    "the arrowhead of "
                } else {
                    ""
                };
                let name = format!("{what}{}", self.edge_name(*n)?);
                let mut party = new(name, &self.figure.edge_path(*n), decl.span);
                route_override(&mut party, decl, &self.edge_id(*n)?);
                Some(party)
            }
            ItemRef::EndLabel(n, to) => {
                let decl = self.figure.edges.get(*n)?;
                let label = if *to {
                    decl.to_label.as_ref()?
                } else {
                    decl.from_label.as_ref()?
                };
                let key = if *to { "to_label" } else { "from_label" };
                let name = format!(
                    "the {key} {} of {}",
                    quoted(&label.value),
                    self.edge_name(*n)?
                );
                let mut party = new(name, &label.path, label.span);
                party.quoted = quoted(&label.value);
                self.fixed_gap(&mut party, &decl.from.value, &decl.to.value);
                Some(party)
            }
            ItemRef::Key(n, KeyPart::Swatch) => {
                let decl = self.figure.key.get(*n)?;
                let name = format!("key[{n}]");
                Some(new(name.clone(), &name, decl.span))
            }
            ItemRef::Key(n, KeyPart::Label) => {
                let decl = self.figure.key.get(*n)?;
                let name = format!("the label {} of key[{n}]", quoted(&decl.label.value));
                Some(new(name, &decl.label.path, decl.label.span))
            }
            ItemRef::EdgeLabel(n) => {
                let label = self.figure.edges.get(*n)?.label.as_ref()?;
                let name = format!(
                    "the label {} of {}",
                    quoted(&label.value),
                    self.edge_name(*n)?
                );
                let mut party = new(name, &label.path, label.span);
                party.quoted = quoted(&label.value);
                let decl = self.figure.edges.get(*n)?;
                if let Some(offset) = &decl.label_offset {
                    let id = self.edge_id(*n)?;
                    party.at(
                        offset,
                        format!("label_offset = {} on {id}", point(offset.value)),
                    );
                }
                // A label stands in the gap its edge crosses.
                self.fixed_gap(&mut party, &decl.from.value, &decl.to.value);
                Some(party)
            }
        }
    }

    fn party_at(&self, index: usize, cause: Cause) -> Option<Party> {
        let reference = self.reference(index)?;
        let party = self.party(reference, cause)?;
        // A label that goes by its box's name is that container's symbol.
        match (reference, self.item(index)?.role) {
            (ItemRef::Box(id), Role::Label) => Some(self.symbol(party, id)),
            _ => Some(party),
        }
    }

    /// The party of a box as its symbol.
    fn symbol(&self, mut party: Party, id: &Name) -> Party {
        if let Some(symbol) = self.box_decl(id).and_then(|decl| decl.symbol.as_ref()) {
            party.name = format!("the symbol of box '{id}'");
            party.path.clone_from(&symbol.path);
            party.span = symbol.span;
        }
        party
    }

    fn subject(&self, party: &Party) -> Subject {
        self.figure
            .subject(Some(&party.item), &party.path, party.span)
    }

    /// A diagnostic about these parties; those with an override come first, so that the first
    /// subject is what the author would edit.
    fn diagnostic(&self, finding: Finding, message: &str, parties: &[&Party]) -> Diagnostic {
        let mut diagnostic = Diagnostic::new(code_of(finding), sentence(message));
        let overridden = parties.iter().filter(|p| p.set_here.is_some());
        let plain = parties.iter().filter(|p| p.set_here.is_none());
        diagnostic.subjects = overridden.chain(plain).map(|p| self.subject(p)).collect();
        diagnostic
    }

    fn undescribed(&self, finding: Finding) -> Diagnostic {
        let second = finding
            .b
            .map_or_else(|| "none".to_owned(), |b| b.to_string());
        let mut diagnostic = Diagnostic::new(
            Code::I001,
            format!(
                "Tympan could not describe a {} finding (items {} and {second}), which is a bug \
                 in Tympan; the figure did not pass.",
                code_of(finding),
                finding.a
            ),
        );
        diagnostic.subjects.push(Subject {
            id: None,
            path: None,
            file: self.figure.file.clone(),
            location: None,
        });
        diagnostic.measurements.set("dx", Units(finding.dx));
        diagnostic.measurements.set("dy", Units(finding.dy));
        diagnostic
    }

    fn describe(&self, finding: Finding) -> Option<Diagnostic> {
        match finding.rule {
            Rule::OutsideCanvas => self.outside_canvas(finding),
            Rule::OutsideParent => self.outside_parent(finding),
            Rule::BoxOverlap => self.box_overlap(finding),
            Rule::LabelOverflow => self.label_overflow(finding),
            Rule::LabelCollision => self.label_collision(finding),
            Rule::EdgeThroughBox => self.edge_through_box(finding),
            Rule::EdgeOverlap => self.edge_overlap(finding),
            Rule::EdgeOverLabel => self.edge_over_label(finding),
            Rule::RouteBroken => self.route_broken(finding),
            // Strokes are a chart's or sequence's, and their stage words what they break.
            Rule::StrokeOutsideCanvas
            | Rule::StrokeOutsideParent
            | Rule::LabelOnStroke
            | Rule::StrokeThroughBox
            | Rule::StrokeBroken => {
                if let Some(sequence) = self.figure.sequence() {
                    return tympan_sequence::stroke_finding(
                        self.figure,
                        sequence,
                        self.scene,
                        self.items,
                        finding,
                    );
                }
                if let Some(timeline) = self.figure.timeline() {
                    let what = self.items.get(finding.a)?;
                    return tympan_chart::timeline_stroke_finding(
                        self.figure,
                        timeline,
                        what,
                        finding.b?,
                    );
                }
                let group = match finding.rule {
                    Rule::LabelOnStroke | Rule::StrokeThroughBox => finding.b?,
                    Rule::StrokeOutsideCanvas | Rule::StrokeOutsideParent | Rule::StrokeBroken => {
                        finding.a
                    }
                    Rule::OutsideCanvas
                    | Rule::OutsideParent
                    | Rule::BoxOverlap
                    | Rule::LabelOverflow
                    | Rule::LabelCollision
                    | Rule::EdgeThroughBox
                    | Rule::EdgeOverlap
                    | Rule::EdgeOverLabel
                    | Rule::RouteBroken
                    | Rule::UnusedAllow => return None,
                };
                self.figure
                    .chart_for_group(group)
                    .and_then(|(chart, local_group)| {
                        tympan_chart::stroke_finding_in_group(
                            self.figure,
                            chart,
                            self.scene,
                            self.items,
                            finding,
                            local_group,
                        )
                    })
            }
            Rule::UnusedAllow => self.unused_allow(finding),
        }
    }

    fn outside_canvas(&self, finding: Finding) -> Option<Diagnostic> {
        let item = self.item(finding.a)?;
        let canvas = self.scene.canvas;
        let out = excess(canvas, room(item));
        let cause = Cause::Placement {
            x: finding.dx > 0,
            y: finding.dy > 0,
        };
        let party = self.party_at(finding.a, cause)?;
        let message = format!(
            "{} reaches outside the {} x {} canvas by {}{}",
            self.painted(finding.a, &party)
                .unwrap_or_else(|| party.name.clone()),
            down(geom::width(canvas)),
            down(geom::height(canvas)),
            sides(out)?,
            set_here(&[&party])
        );
        let mut diagnostic = self.diagnostic(finding, &message, &[&party]);
        record_sides(&mut diagnostic, finding, out);
        diagnostic
            .measurements
            .set("canvas_width", Units(geom::width(canvas)));
        diagnostic
            .measurements
            .set("canvas_height", Units(geom::height(canvas)));
        Some(diagnostic)
    }

    fn outside_parent(&self, finding: Finding) -> Option<Diagnostic> {
        let outer = finding.b?;
        // The parent's slot is the inside of its border.
        let container = self.item(outer)?;
        let out = excess(container.slot, room(self.item(finding.a)?));
        let reaches = if container.slot == container.rect {
            "reaches outside"
        } else {
            "reaches onto or past the border of"
        };
        let cause = Cause::Placement {
            x: finding.dx > 0,
            y: finding.dy > 0,
        };
        let mut child = self.party_at(finding.a, cause)?;
        let mut parent = self.party_at(outer, cause)?;
        self.fixed_padding(&mut parent);
        // A box's own text moves with it: only the box's size can have pushed it out.
        if let Some(sized) = self.owner_size(&child.item, finding.dx > 0, finding.dy > 0)
            && sized.item == parent.item
        {
            (child.set_here, parent) = (None, sized);
        }
        let message = format!(
            "{} {reaches} its enclosing {} by {}{}",
            child.name,
            parent.name,
            sides(out)?,
            set_here(&[&child, &parent])
        );
        let mut diagnostic = self.diagnostic(finding, &message, &[&child, &parent]);
        record_sides(&mut diagnostic, finding, out);
        Some(diagnostic)
    }

    fn box_overlap(&self, finding: Finding) -> Option<Diagnostic> {
        let second = finding.b?;
        let a = self.item(finding.a)?.rect;
        let b = self.item(second)?.rect;
        let clearance = self.scene.clearance;
        let cause = Cause::Placement { x: true, y: true };
        let mut first = self.party_at(finding.a, cause)?;
        let other = self.party_at(second, cause)?;
        if first.set_here.is_none()
            && other.set_here.is_none()
            && let (ItemRef::Box(a), ItemRef::Box(b)) = (&first.item, &other.item)
        {
            let (a, b) = (a.clone(), b.clone());
            self.fixed_gap(&mut first, &a, &b);
        }
        let common = geom::intersection(a, b);
        let state = match common {
            Some(common) => format!("overlap in a {}", area(common)),
            None => {
                let (gap_x, gap_y) = (geom::gap_x(a, b), geom::gap_y(a, b));
                let apart = gap_x.max(gap_y).max(0);
                if apart == 0 {
                    "touch".to_owned()
                } else {
                    format!("are only {} apart", plural(apart, down(apart)))
                }
            }
        };
        let wanted = if clearance > 0 {
            format!(" but need {} between them", units(clearance))
        } else {
            String::new()
        };
        let message = format!(
            "{} and {} {state}{wanted}, and to separate them '{}' ({} '{}') would have to move \
             {}{}",
            first.name,
            other.name,
            self.figure.report_id(&other.item),
            direction(a, b),
            self.figure.report_id(&first.item),
            moves(way_out(b, a, clearance)),
            set_here(&[&first, &other])
        );
        let mut diagnostic = self.diagnostic(finding, &message, &[&first, &other]);
        let m = &mut diagnostic.measurements;
        m.set("clearance", Units(clearance));
        m.set("missing_x", Units(finding.dx));
        m.set("missing_y", Units(finding.dy));
        if let Some(common) = common {
            m.set("overlap_x", Units(geom::width(common)));
            m.set("overlap_y", Units(geom::height(common)));
        }
        Some(diagnostic)
    }

    /// A box and everything that holds it, inside out.
    fn chain<'n>(&'n self, name: &'n Name) -> Vec<&'n Name> {
        std::iter::successors(Some(name), |n| self.figure.parent_of(n)).collect()
    }

    /// Points `party` at a fixed gap between the boxes `a` and `b`, or the boxes that hold
    /// them, when the grid that holds both has one there.
    fn fixed_gap(&self, party: &mut Party, a: &Name, b: &Name) {
        let others = self.chain(b);
        let held = self.chain(a).into_iter().find_map(|a| {
            let holder = self.figure.parent_of(a);
            let b = others
                .iter()
                .find(|&&b| self.figure.parent_of(b) == holder)?;
            Some((holder, a, *b))
        });
        let Some((holder, a, b)) = held else { return };
        let container = holder.and_then(|name| self.box_decl(name)?.container.as_ref());
        let grid = container.map_or(&self.figure.grid, |c| &c.grid);
        let areas = grid.areas.value.areas();
        let area = |name: &Name| areas.iter().find(|area| &area.name == name);
        let (Some(a), Some(b)) = (area(a), area(b)) else {
            return;
        };
        let columns = (a.column, a.columns, b.column, b.columns, &grid.column_gaps);
        let rows = (a.row, a.rows, b.row, b.rows, &grid.row_gaps);
        for (at, span, other_at, other_span, specs) in [columns, rows] {
            let (end, other_end) = (at.saturating_add(span), other_at.saturating_add(other_span));
            // The gaps from the end of the nearer box to the start of the farther one.
            let between = if end <= other_at {
                end.saturating_sub(1)..other_at
            } else if other_end <= at {
                other_end.saturating_sub(1)..at
            } else {
                continue;
            };
            let fixed = specs.iter().flatten().enumerate().find_map(|(n, spec)| {
                let TrackSpec::Fixed(size) = spec.value else {
                    return None;
                };
                between.contains(&n).then_some((spec, size))
            });
            if let Some((spec, size)) = fixed {
                let added = format!("{} = {}", spec.path, number(size));
                match &mut party.set_here {
                    Some(set) => *set = format!("{set} and {added}"),
                    None => party.at(spec, added),
                }
                return;
            }
        }
    }

    /// Points `party`, a container, at the padding the figure gives it.
    fn fixed_padding(&self, party: &mut Party) {
        let ItemRef::Box(name) = &party.item else {
            return;
        };
        let container = self.box_decl(name).and_then(|d| d.container.as_ref());
        if let Some(padding) = container.and_then(|c| c.grid.padding.as_ref()) {
            let added = format!("padding on '{name}'");
            match &mut party.set_here {
                Some(set) => *set = format!("{set} and {added}"),
                None => party.at(padding, added),
            }
        }
    }

    /// The fixed size of the box that owns a label, on a faulted axis.
    fn owner_size(&self, label: &ItemRef, x: bool, y: bool) -> Option<Party> {
        let (ItemRef::BoxLabel(id) | ItemRef::BoxNote(id) | ItemRef::Row(id, ..)) = label else {
            return None;
        };
        let decl = self.box_decl(id)?;
        let item = ItemRef::Box(id.clone());
        let mut party = self.party(&item, Cause::Obstacle)?;
        let sizes = [(x, "width", &decl.width), (y, "height", &decl.height)];
        for (faulted, key, size) in sizes {
            if faulted && let Some(size) = size {
                party.at(size, format!("{key} = {} on '{id}'", number(size.value)));
                return Some(party);
            }
        }
        None
    }

    fn label_overflow(&self, finding: Finding) -> Option<Diagnostic> {
        let item = self.item(finding.a)?;
        if item.role != Role::Label {
            return None;
        }
        let out = excess(item.slot, item.rect);
        let label = self.party_at(finding.a, Cause::Obstacle)?;
        let (ink_w, ink_h) = (geom::width(item.rect), geom::height(item.rect));
        let (slot_w, slot_h) = (geom::width(item.slot), geom::height(item.slot));
        let wider = ink_w.saturating_sub(slot_w);
        let taller = ink_h.saturating_sub(slot_h);
        let owner = self.owner_size(&label.item, wider > 0, taller > 0);
        let mut larger = Vec::new();
        if wider > 0 {
            larger.push(format!("{} wider", units(wider)));
        }
        if taller > 0 {
            larger.push(format!("{} taller", units(taller)));
        }
        let fit = if larger.is_empty() {
            "is out of place in".to_owned()
        } else {
            format!("is {} than", listed(&larger))
        };
        let parties: Vec<&Party> = owner.iter().chain([&label]).collect();
        let room = if slot_w <= 0 || slot_h <= 0 {
            let none = match (slot_w <= 0, slot_h <= 0) {
                (true, false) => "no width",
                (false, true) => "no height",
                _ => "no room",
            };
            format!(
                "is {} x {} units and is left {none}: it",
                up(ink_w),
                up(ink_h)
            )
        } else {
            format!(
                "{fit} the room reserved for it ({} x {} against {} x {}) and",
                up(ink_w),
                up(ink_h),
                down(slot_w),
                down(slot_h)
            )
        };
        let message = format!(
            "{} {room} sticks out by {}{}",
            label.name,
            sides(out)?,
            set_here(&parties)
        );
        let mut diagnostic = self.diagnostic(finding, &message, &parties);
        let m = &mut diagnostic.measurements;
        m.set("ink_width", Units(ink_w));
        m.set("slot_width", Units(slot_w));
        m.set("ink_height", Units(ink_h));
        m.set("slot_height", Units(slot_h));
        record_sides(&mut diagnostic, finding, out);
        Some(diagnostic)
    }

    fn label_collision(&self, finding: Finding) -> Option<Diagnostic> {
        let second = finding.b?;
        let a = room(self.item(finding.a)?);
        let b = room(self.item(second)?);
        let common = geom::intersection(a, b)?;
        let label = self.party_at(finding.a, Cause::Obstacle)?;
        let other = self.party_at(second, Cause::Obstacle)?;
        let message = format!(
            "{} overlaps {} ({} the label) in a {}, and to clear it {} would have to move {}{}",
            label.name,
            other.name,
            direction(a, b),
            area(common),
            if self.item(second)?.role == Role::Label {
                "the first label"
            } else {
                "the label"
            },
            moves(way_out(a, b, 0)),
            set_here(&[&label, &other])
        );
        let mut diagnostic = self.diagnostic(finding, &message, &[&label, &other]);
        diagnostic.measurements.set("overlap_x", Units(finding.dx));
        diagnostic.measurements.set("overlap_y", Units(finding.dy));
        Some(diagnostic)
    }

    /// The edge of a segment or mark.
    fn edge_at(&self, index: usize) -> Option<Edge> {
        self.scene.edges.get(self.item(index)?.edge?).copied()
    }

    /// The number of a segment in its route, from 1, and how many the route has.
    fn leg(&self, index: usize) -> Option<(usize, usize)> {
        let edge = self.edge_at(index)?;
        let n = index.checked_sub(edge.first)?;
        (n < edge.count).then_some((n.saturating_add(1), edge.count))
    }

    /// Whether the item is a rounded corner: a mark that stands for the line itself.
    fn is_bend(&self, index: usize) -> bool {
        self.item(index).is_some_and(|item| item.role == Role::Mark)
            && matches!(self.reference(index), Some(ItemRef::Edge(_)))
    }

    /// "leg 2 of 3 (horizontal) of edge[1] ('a' to 'b')", a bend of it, or the arrowhead.
    fn painted(&self, index: usize, party: &Party) -> Option<String> {
        let item = self.item(index)?;
        match item.role {
            Role::Segment => {
                let (leg, count) = self.leg(index)?;
                let way = if horizontal(item.rect) {
                    "horizontal"
                } else {
                    "vertical"
                };
                Some(format!("leg {leg} of {count} ({way}) of {}", party.name))
            }
            Role::Mark if self.is_bend(index) => Some(format!("a bend of {}", party.name)),
            Role::Mark => Some(party.name.clone()),
            Role::Box | Role::Label => None,
        }
    }

    /// A line or arrowhead that meets something it must not: G006 and G008.
    fn line_meets(&self, finding: Finding, verb: &str) -> Option<Diagnostic> {
        let second = finding.b?;
        let item = self.item(finding.a)?;
        if self.holds_an_end(second, self.edge_at(finding.a)?) {
            return self.runs_along(finding, second);
        }
        let ink = item.rect;
        let hit = room(self.item(second)?);
        let common = geom::intersection(ink, hit);
        let least = least_between(finding, ink, hit);
        let edge = self.party_at(finding.a, Cause::Route)?;
        let other = self.party_at(second, Cause::Obstacle)?;
        let ends = self.edge_at(finding.a)?;
        let own = if second == ends.from {
            "its own source "
        } else if second == ends.to {
            "its own target "
        } else {
            ""
        };
        // A leg clears what it crosses by moving at right angles to itself; a bend or an
        // arrowhead may go any way.
        let [left, right, up, down] = ways_past(ink, hit).map(|way| way.saturating_add(least));
        let segment = item.role == Role::Segment;
        let sideways = !segment || !horizontal(ink);
        let vertically = !segment || horizontal(ink);
        let mut ways = Vec::new();
        if sideways {
            ways.push(format!("{} to the left", units(left)));
            ways.push(format!("{} to the right", units(right)));
        }
        if vertically {
            ways.push(format!("{} upwards", units(up)));
            ways.push(format!("{} downwards", units(down)));
        }
        let other_name = if self.reference(second) == Some(&own_label(&edge.item)) {
            format!("its own label {}", other.quoted)
        } else {
            format!("{own}{}", other.name)
        };
        let met = match (common, nearness(ink, hit)) {
            (Some(common), _) => format!("{verb} {other_name} in a {}", area(common)),
            (None, Some(apart)) => format!("comes within {apart} of {other_name}"),
            (None, None) => format!("touches {other_name}"),
        };
        let keep = if least > 0 {
            format!(" (keeping {} from it)", units(least))
        } else {
            String::new()
        };
        let message = format!(
            "{} {met}, and to clear it{keep} the {} would have to move {}{}",
            self.painted(finding.a, &edge)?,
            if segment {
                "leg"
            } else if self.is_bend(finding.a) {
                "bend"
            } else {
                "arrowhead"
            },
            ways.join(" or "),
            set_here(&[&edge, &other])
        );
        let mut diagnostic = self.diagnostic(finding, &message, &[&edge, &other]);
        let m = &mut diagnostic.measurements;
        // What the two share, and how far one has to move on each axis alone to be clear.
        m.set("overlap_x", Units(common.map_or(0, geom::width)));
        m.set("overlap_y", Units(common.map_or(0, geom::height)));
        if sideways {
            m.set("past_left", Units(left));
            m.set("past_right", Units(right));
        }
        if vertically {
            m.set("past_top", Units(up));
            m.set("past_bottom", Units(down));
        }
        Some(diagnostic)
    }

    /// Whether box `outer` is around either box of an edge.
    fn holds_an_end(&self, outer: usize, edge: Edge) -> bool {
        [edge.from, edge.to].into_iter().any(|end| {
            std::iter::successors(self.item(end).and_then(|item| item.parent), |&p| {
                self.item(p).and_then(|item| item.parent)
            })
            .any(|p| p == outer)
        })
    }

    /// G006 for a box the route belongs in: a leg lies along its border.
    fn runs_along(&self, finding: Finding, second: usize) -> Option<Diagnostic> {
        let edge = self.party_at(finding.a, Cause::Route)?;
        let other = self.party_at(second, Cause::Obstacle)?;
        let level = horizontal(self.item(finding.a)?.rect);
        let (amount, way) = if level {
            (finding.dy, "vertically")
        } else {
            (finding.dx, "horizontally")
        };
        let message = format!(
            "{} runs along the border of its container, {}, which it may only cross, and to clear it the leg \
             would have to move {} {way}{}",
            self.painted(finding.a, &edge)?,
            other.name,
            units(amount),
            set_here(&[&edge, &other])
        );
        let mut diagnostic = self.diagnostic(finding, &message, &[&edge, &other]);
        let name = if level { "clear_y" } else { "clear_x" };
        diagnostic.measurements.set(name, Units(amount));
        Some(diagnostic)
    }

    fn edge_through_box(&self, finding: Finding) -> Option<Diagnostic> {
        self.line_meets(finding, "goes through")
    }

    fn edge_over_label(&self, finding: Finding) -> Option<Diagnostic> {
        self.line_meets(finding, "runs through")
    }

    fn edge_overlap(&self, finding: Finding) -> Option<Diagnostic> {
        let second = finding.b?;
        let a = self.item(finding.a)?;
        let b = self.item(second)?;
        let common = geom::intersection(a.rect, b.rect);
        let least = least_between(finding, a.rect, b.rect);
        let first = self.party_at(finding.a, Cause::Route)?;
        let other = self.party_at(second, Cause::Route)?;
        let both_legs = a.role == Role::Segment && b.role == Role::Segment;
        let level = both_legs && horizontal(a.rect) && horizontal(b.rect);
        let upright = both_legs && !horizontal(a.rect) && !horizontal(b.rect);
        // Two parallel legs: the way they run, how far side by side, and what is between them.
        let side_by_side = if level {
            let along = geom::gap_x(a.rect, b.rect).saturating_neg();
            Some(("horizontally", along, geom::gap_y(a.rect, b.rect)))
        } else if upright {
            let along = geom::gap_y(a.rect, b.rect).saturating_neg();
            Some(("vertically", along, geom::gap_x(a.rect, b.rect)))
        } else {
            None
        };
        let state = match (common, side_by_side) {
            (Some(common), _) if level => format!(
                "run along each other horizontally for {}",
                units(geom::width(common))
            ),
            (Some(common), _) if upright => format!(
                "run along each other vertically for {}",
                units(geom::height(common))
            ),
            (Some(common), _) => format!(
                "touch other than in a clean crossing, in a {}",
                area(common)
            ),
            (None, Some((way, along, between))) if along > 0 => {
                let between = if between > 0 {
                    format!("only {} apart", plural(between, down(between)))
                } else {
                    "with nothing between them".to_owned()
                };
                format!("run side by side {way} for {}, {between}", units(along))
            }
            (None, _) => match nearness(a.rect, b.rect) {
                Some(apart) => format!("come within {apart} of each other"),
                None => "touch".to_owned(),
            },
        };
        // Legs side by side part across their length; anything else along either axis.
        let [across, downwards] = way_out(b.rect, a.rect, least);
        let part = match side_by_side {
            Some((_, along, _)) if along > 0 && level => {
                format!("{} {}", units(downwards.0), downwards.1)
            }
            Some((_, along, _)) if along > 0 => format!("{} {}", units(across.0), across.1),
            _ => moves([across, downwards]),
        };
        let message = format!(
            "{} and {} {state}, and to part them the second would have to move {part}{}",
            self.painted(finding.a, &first)?,
            self.painted(second, &other)?,
            set_here(&[&first, &other])
        );
        let mut diagnostic = self.diagnostic(finding, &message, &[&first, &other]);
        let m = &mut diagnostic.measurements;
        m.set("overlap_x", Units(common.map_or(0, geom::width)));
        m.set("overlap_y", Units(common.map_or(0, geom::height)));
        m.set("clear_x", Units(finding.dx));
        m.set("clear_y", Units(finding.dy));
        Some(diagnostic)
    }

    fn route_broken(&self, finding: Finding) -> Option<Diagnostic> {
        let item = self.item(finding.a)?;
        let edge = self.party_at(finding.a, Cause::Route)?;
        let what = self.painted(finding.a, &edge)?;
        let Some(second) = finding.b else {
            // Only a mark is reported alone.
            if item.role != Role::Mark {
                return None;
            }
            let message = format!("{what} touches no leg of its route{}", set_here(&[&edge]));
            return Some(self.diagnostic(finding, &message, &[&edge]));
        };
        if item.role == Role::Mark {
            let other = self.item(second)?;
            let state = match other.role {
                Role::Segment => {
                    let (leg, _) = self.leg(second)?;
                    match geom::intersection(item.rect, other.rect) {
                        Some(common) => {
                            format!("runs into leg {leg} of its own route in a {}", area(common))
                        }
                        None => format!("touches leg {leg} of its own route"),
                    }
                }
                Role::Mark => match geom::intersection(item.rect, other.rect) {
                    Some(common) => format!(
                        "runs into a bend or mark of its own route in a {}",
                        area(common)
                    ),
                    None => "touches a bend or mark of its own route".to_owned(),
                },
                Role::Box | Role::Label => return None,
            };
            let message = format!("{what} {state}{}", set_here(&[&edge]));
            let mut diagnostic = self.diagnostic(finding, &message, &[&edge]);
            diagnostic.measurements.set("overlap_x", Units(finding.dx));
            diagnostic.measurements.set("overlap_y", Units(finding.dy));
            return Some(diagnostic);
        }
        if item.role != Role::Segment {
            return None;
        }
        let other = self.item(second)?;
        match other.role {
            Role::Segment => {
                let (leg, _) = self.leg(second)?;
                let (gap_x, gap_y) = (
                    geom::gap_x(item.rect, other.rect).max(0),
                    geom::gap_y(item.rect, other.rect).max(0),
                );
                let common = geom::intersection(item.rect, other.rect);
                let next = second == finding.a.saturating_add(1);
                let state = match common {
                    Some(common) if !next => format!(
                        "meets leg {leg} of the same route again in a {}, so the route crosses \
                         itself or doubles back",
                        area(common)
                    ),
                    Some(_) => format!("does not turn into leg {leg} at a clean corner"),
                    None if gap_x > 0 || gap_y > 0 => format!(
                        "does not reach leg {leg}: there are {} between them",
                        gaps(gap_x, gap_y)
                    ),
                    None => format!("touches leg {leg} without turning into it"),
                };
                let message = format!("{what} {state}{}", set_here(&[&edge]));
                let mut diagnostic = self.diagnostic(finding, &message, &[&edge]);
                let m = &mut diagnostic.measurements;
                if next {
                    m.set("gap_x", Units(gap_x));
                    m.set("gap_y", Units(gap_y));
                } else {
                    m.set("overlap_x", Units(finding.dx));
                    m.set("overlap_y", Units(finding.dy));
                }
                Some(diagnostic)
            }
            Role::Box => {
                let ends = self.edge_at(finding.a)?;
                let (leg, count) = self.leg(finding.a)?;
                let (verb, end) = if leg == 1 && second == ends.from {
                    ("start on", "its source")
                } else if leg == count && second == ends.to {
                    ("end on", "its target")
                } else {
                    return None;
                };
                let target = self.party_at(second, Cause::Obstacle)?;
                let gap_x = geom::gap_x(item.rect, other.rect).max(0);
                let gap_y = geom::gap_y(item.rect, other.rect).max(0);
                let state = if gap_x > 0 || gap_y > 0 {
                    format!(": there are {} between them", gaps(gap_x, gap_y))
                } else if let Some(common) = geom::intersection(item.rect, other.rect) {
                    format!(": it runs into the box by a {}", area(common))
                } else {
                    ": it touches the box but not squarely on a side".to_owned()
                };
                let message = format!(
                    "{what} does not {verb} {end} {}{state}{}",
                    target.name,
                    set_here(&[&edge, &target])
                );
                let mut diagnostic = self.diagnostic(finding, &message, &[&edge, &target]);
                diagnostic.measurements.set("gap_x", Units(gap_x));
                diagnostic.measurements.set("gap_y", Units(gap_y));
                Some(diagnostic)
            }
            Role::Label | Role::Mark => None,
        }
    }

    /// The `[[allow]]` that one of the scene's exceptions came from, matched by its rule and
    /// items, since the scene may hold several exceptions for one declaration.
    fn unused_allow(&self, finding: Finding) -> Option<Diagnostic> {
        let allow = self.scene.allows.get(finding.a)?;
        let a = self.reference(allow.a)?;
        let b = match allow.b {
            Some(b) => Some(self.reference(b)?),
            None => None,
        };
        let (n, decl) = self.figure.allows.iter().enumerate().find(|(_, decl)| {
            let first = &decl.first.value;
            let second = decl.second.as_ref().map(|s| &s.value);
            let straight = first == a && second == b;
            let swapped = Some(first) == b && second == Some(a);
            decl.rule.value.rule() == allow.rule && (straight || swapped)
        })?;
        let mut named = vec![format!("'{}'", self.figure.report_id(&decl.first.value))];
        if let Some(second) = &decl.second {
            named.push(format!("'{}'", self.figure.report_id(&second.value)));
        }
        let code = Code::of_rule(allow.rule);
        let message = format!(
            "the exception allow[{n}] excuses nothing: there is no {code} finding on {}",
            listed(&named)
        );
        let mut diagnostic = Diagnostic::new(Code::A001, sentence(&message));
        diagnostic.subjects.push(self.figure.subject(
            Some(&decl.first.value),
            &format!("allow[{n}]"),
            decl.span,
        ));
        Some(diagnostic)
    }
}
/// What a message calls a part of a timeline, and where its source states it.
pub(crate) fn timed(figure: &Figure, item: &ItemRef) -> Option<(String, String, Span)> {
    let timeline = figure.timeline()?;
    let chart = (&timeline.name.path, timeline.span);
    let found = match item {
        ItemRef::Chart(_, ChartPart::Item(n)) => {
            let one = timeline.items.get(*n)?;
            (format!("'{}'", one.id), &one.label.path, one.label.span)
        }
        ItemRef::Chart(_, ChartPart::ItemLabel(n)) => {
            let one = timeline.items.get(*n)?;
            let name = format!("the words of '{}'", one.id);
            (name, &one.label.path, one.label.span)
        }
        ItemRef::Chart(_, ChartPart::Lane(n)) => {
            let lane = &timeline.lanes.get(*n)?.name;
            (
                format!("the name of a lane, {}", quoted(&lane.value)),
                &lane.path,
                lane.span,
            )
        }
        ItemRef::Chart(_, ChartPart::Line(n)) => {
            let label = timeline.lines.get(*n)?.label.as_ref()?;
            let name = format!("the name of a line, {}", quoted(&label.value));
            (name, &label.path, label.span)
        }
        ItemRef::Chart(_, ChartPart::Band(n)) => {
            let label = timeline.bands.get(*n)?.label.as_ref()?;
            let name = format!("the name of a band, {}", quoted(&label.value));
            (name, &label.path, label.span)
        }
        ItemRef::Chart(..) => (
            format!("the label {}", figure.report_id(item)),
            chart.0,
            chart.1,
        ),
        ItemRef::Box(id) => (format!("chart '{id}'"), chart.0, chart.1),
        ItemRef::Figure
        | ItemRef::BoxLabel(_)
        | ItemRef::BoxNote(_)
        | ItemRef::Row(..)
        | ItemRef::Edge(_)
        | ItemRef::EdgeLabel(_)
        | ItemRef::EndLabel(..)
        | ItemRef::EdgeMark(_)
        | ItemRef::Step(_)
        | ItemRef::Sequence
        | ItemRef::Key(..) => return None,
    };
    Some((found.0, found.1.clone(), found.2))
}
