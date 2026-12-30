//! A timeline to a placed figure: lanes, rows, bars, diamonds, their words and the time axis
//! ([timelines RFC]).
//!
//! Each item, in the order written, takes the first row of its lane where it and its words are
//! clear of what is there. A span's words stand inside its bar when they fit as written or broken
//! into two balanced lines; else right of it, else left, tied within the kit's label gap and clear
//! of the next item on the row by at least twice that gap. Where an arrow finds no way, the lanes
//! it passes are given more room and the plan is placed again.
//!
//! [timelines RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-timelines.md#what-tympan-places

mod arrows;
mod axis;
mod marks;
mod rows;

pub use marks::{timeline_findings, timeline_stroke_finding};
mod search;

use tympan_kernel::{Item, Role, Scene};
use tympan_model::breaks;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Drawing, Op, OpKind};
use tympan_model::figure::Figure;
use tympan_model::geom::{Point, Rect};
use tympan_model::id::{ChartPart, ItemRef, ItemTable, Name};
use tympan_model::kit::{ColorRole, Kit, Rgb8, Stroke, TextStyle};
use tympan_model::placed::Placed;
use tympan_model::span::Span;
use tympan_model::text::Measure;
use tympan_model::timeline::{Extent, Timeline};

use super::{
    At, NOWHERE, SIZE, Set, Sheet, U, baseline, boxed, down, line_box, mix, no_colour, origin,
    tabular, titles, up,
};
use crate::stroke;

/// The paper left between a gridline and the words or the bar it stops at.
const AIR: i32 = 4 * U;
/// Between the names of the lanes and the plot.
const NAMES: i32 = 20 * U;
/// Words on two lines stand in a bar this much taller than they are.
const ABOUT: i32 = 6 * U;
/// The least width of a bar, so that a span too short for the axis is still seen.
const LEAST_BAR: i32 = 8 * U;
/// Between an item and words beside it that an arrow passes between.
const ARROW_ROOM: i32 = 10 * U;
/// How many times a lane may be given more room for its arrows.
const MOST_ROOM: u8 = 2;
/// How many items' words are tried on their other side.
const MOST_TURNED: usize = 8;
/// The colours of lanes that state none, in order. Red says late or wrong in a plan, so it is the
/// last.
const HUES: [&str; 8] = [
    "blue", "orange", "jade", "iris", "cyan", "pink", "green", "red",
];

/// Where an item's words stand.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Inside,
    Right,
    Left,
}

/// One item as measured and placed.
struct Laid {
    /// The bar, or the square round the diamond: its sides.
    x0: i32,
    x1: i32,
    point: bool,
    words: Vec<Set>,
    side: Side,
    /// How far its words stand from it, where they are beside it.
    off: i32,
    row: usize,
    /// How high its bar or diamond is.
    tall: i32,
    color: ColorRole,
}

/// One item's horizontal reach on a row, and the clearance it keeps on each side.
#[derive(Clone, Copy)]
struct Taken {
    x0: i32,
    x1: i32,
    left: i32,
    right: i32,
}

struct Lane {
    name: Vec<Set>,
    rows: Vec<i32>,
    taken: Vec<Vec<Taken>>,
    top: i32,
    bottom: i32,
    /// Between its rows, and above the first and below the last.
    gap: i32,
    inset: i32,
}

/// Places a timeline.
///
/// # Errors
///
/// A colour the kit lacks (K003), words that find no place (G004) or text that cannot be set.
pub fn place(
    figure: &Figure,
    timeline: &Timeline,
    kit: &Kit,
    measure: &dyn Measure,
) -> Result<Placed, Vec<Diagnostic>> {
    let mut steps = search::STEPS;
    let none = vec![0_u8; timeline.lanes.len()];
    let (mut best, mut looks) = roomy(
        figure,
        timeline,
        kit,
        measure,
        (&none, &[], false),
        &mut steps,
    )?;
    let better =
        |again: &Looks, had: &Looks| (again.over4, again.corners) < (had.over4, had.corners);
    // A plan with an arrow of many corners is placed again with the words standing off where the
    // arrows leave and arrive, which opens the way out between a bar and its words, and stays so
    // only if its arrows then have fewer long paths or fewer corners in all. Trying again costs
    // as much as the first time did: it stops with half the searching left.
    if looks.long && !looks.apart && steps > search::STEPS >> 1 {
        let from = (looks.room.clone(), true);
        match roomy(
            figure,
            timeline,
            kit,
            measure,
            (&from.0, &[], from.1),
            &mut steps,
        ) {
            Ok((placed, again)) if better(&again, &looks) => {
                (best, looks) = (placed, again);
            }
            _ => {}
        }
    }
    // Where an arrow still turns too often, give the lanes it crosses more room between rows and
    // at their edges, keeping the change only when it reduces long arrows or total corners.
    while looks.long && steps > search::STEPS >> 1 {
        let mut next_room = looks.room.clone();
        let mut grown = false;
        for &(from, to) in &looks.long_lanes {
            for level in next_room.iter_mut().take(to.saturating_add(1)).skip(from) {
                if *level < MOST_ROOM {
                    *level = level.saturating_add(1);
                    grown = true;
                }
            }
        }
        if !grown {
            break;
        }
        match placed(
            figure,
            timeline,
            kit,
            measure,
            (&next_room, &[], looks.apart, false),
            &mut steps,
        ) {
            Ok((placed, again)) if better(&again, &looks) => {
                (best, looks) = (placed, again);
            }
            _ => break,
        }
    }
    // Words an arrow goes round try their other side, one item after another, and stay there
    // only if the plan's arrows then turn fewer corners in all.
    let mut turned: Vec<usize> = Vec::new();
    let mut tried: Vec<usize> = Vec::new();
    while tried.len() < MOST_TURNED && steps > search::STEPS >> 1 {
        let Some(&item) = looks.in_the_way.iter().find(|n| !tried.contains(n)) else {
            break;
        };
        tried.push(item);
        turned.push(item);
        let room = looks.room.clone();
        let from = (&room[..], &turned[..], looks.apart);
        match roomy(figure, timeline, kit, measure, from, &mut steps) {
            Ok((placed, again)) if better(&again, &looks) => {
                (best, looks) = (placed, again);
            }
            _ => {
                turned.pop();
            }
        }
    }
    Ok(best)
}

/// The plan placed with as much room in each lane as its arrows need, and no less than `from`
/// gives; the words of the items in `turned` on the left where they fit there.
fn roomy(
    figure: &Figure,
    timeline: &Timeline,
    kit: &Kit,
    measure: &dyn Measure,
    (from, turned, apart): (&[u8], &[usize], bool),
    steps: &mut usize,
) -> Result<(Placed, Looks), Vec<Diagnostic>> {
    let mut room = from.to_vec();
    // Words stand as near their items as they can until an arrow finds no way.
    let mut apart = apart;
    let mut compact = false;
    loop {
        let failed = match placed(
            figure,
            timeline,
            kit,
            measure,
            (&room, turned, apart, compact),
            steps,
        ) {
            Ok(placed) => return Ok(placed),
            Err(failed) => failed,
        };
        if !compact && failed.too_tall {
            compact = true;
            continue;
        }
        if !apart && !failed.lanes.is_empty() {
            apart = true;
            continue;
        }
        let mut grown = false;
        for &(from, to) in &failed.lanes {
            for level in room.iter_mut().take(to.saturating_add(1)).skip(from) {
                if *level < MOST_ROOM {
                    *level = level.saturating_add(1);
                    grown = true;
                }
            }
        }
        if !grown {
            return Err(failed.why);
        }
    }
}

/// What is looked at again in a plan that is placed.
struct Looks {
    /// How many arrows have more than four corners.
    over4: usize,
    /// The corners of all its arrows.
    corners: usize,
    /// The items whose words stand where an arrow of many corners would have gone.
    in_the_way: Vec<usize>,
    /// The lane spans `(min_lane, max_lane)` of arrows with more than four corners.
    long_lanes: Vec<(usize, usize)>,
    /// Whether an arrow has too many corners.
    long: bool,
    /// The room of each lane, and whether words stood off their items.
    room: Vec<u8>,
    apart: bool,
}

/// Why a plan was not placed, and the lanes between which its arrows found no way.
struct Failed {
    why: Vec<Diagnostic>,
    lanes: Vec<(usize, usize)>,
    too_tall: bool,
}

impl From<Vec<Diagnostic>> for Failed {
    fn from(why: Vec<Diagnostic>) -> Failed {
        Failed {
            why,
            lanes: Vec::new(),
            too_tall: false,
        }
    }
}

/// The plan placed with as much room in each lane as `room` says.
fn placed(
    figure: &Figure,
    timeline: &Timeline,
    kit: &Kit,
    measure: &dyn Measure,
    (room, turned, apart, compact): (&[u8], &[usize], bool, bool),
    steps: &mut usize,
) -> Result<(Placed, Looks), Failed> {
    let one = |d: Diagnostic| Failed::from(vec![d]);
    let mut sheet = Sheet {
        figure,
        measure,
        items: Vec::new(),
        table: ItemTable::default(),
        ops: Vec::new(),
    };
    let look = kit.timeline;
    let text = &kit.typography.text;
    let margin = kit.spacing.margin;
    let note = tabular(&text.note);
    let words = text.edge.clone();
    let mut strong = text.edge.clone();
    strong.weight = 700;
    let panel = kit
        .palette
        .colors
        .iter()
        .find(|(n, _)| n.as_str() == "panel");
    let panel = panel.map_or(kit.palette.muted, |(_, role)| role.line);
    let grid = mix(kit.palette.paper, panel, 55);
    let base = mix(kit.palette.paper, kit.palette.muted, 60);

    let name = timeline.name.value.clone();
    sheet.table.push(ItemRef::Box(name.clone()));
    sheet.items.push(Item {
        role: Role::Box,
        rect: NOWHERE,
        slot: NOWHERE,
        parent: None,
        edge: None,
    });
    let (head, title_width) = titles(
        &mut sheet,
        figure,
        (&name, timeline.subtitle.as_ref()),
        kit,
        &note,
    )?;

    // The names of the lanes, which set where the plot begins.
    let colors = lane_colors(figure, timeline, kit).map_err(one)?;
    let mut lanes = Vec::new();
    let mut names_wide = 0;
    for lane in &timeline.lanes {
        let sets = sheet
            .set_lines(&lane.name.value, &strong, &lane.name.path, lane.name.span)
            .map_err(one)?;
        for set in &sets {
            names_wide = names_wide.max(set.width());
        }
        lanes.push(Lane {
            name: sets,
            rows: Vec::new(),
            taken: Vec::new(),
            top: 0,
            bottom: 0,
            gap: look.gap,
            inset: look.inset,
        });
    }

    let left = margin.left;
    let across = timeline.size.as_ref().map_or(SIZE.0, |s| up(s.value.0));
    let right = left.saturating_add(across);
    let start = down(left.saturating_add(names_wide).saturating_add(NAMES)).saturating_add(U >> 1);
    // A milestone at the end of the axis keeps half its diamond inside the chart.
    let mut end = down(right.saturating_sub(look.diamond >> 1)).saturating_sub(U >> 1);
    // It also ends early enough for the last tick's words to stand centred under their tick.
    // Fewer ticks may fit a shorter axis, so this is asked again until nothing overhangs.
    let mut turns: i32 = 0;
    let (scale, plot) = loop {
        let plot = end.saturating_sub(start);
        if plot < 120 * U {
            return Err(one(no_room(figure, timeline)));
        }
        let scale = axis::of(timeline, plot);
        let mut over = 0;
        if let Some(tick) = scale.ticks.last() {
            let at = start.saturating_add(scale.along(tick.at, plot));
            let mut half = 0;
            for (words, style) in [(Some(&tick.label), &note), (tick.period.as_ref(), &strong)] {
                if let Some(words) = words {
                    let set = sheet
                        .set(words, style, &timeline.name.path, timeline.span)
                        .map_err(one)?;
                    half = half.max(set.width() >> 1);
                }
            }
            over = at
                .saturating_add(half)
                .saturating_add(U)
                .saturating_sub(right);
        }
        turns = turns.saturating_add(1);
        if over <= 0 || turns > 4 {
            break (scale, plot);
        }
        end = down(end.saturating_sub(up(over))).saturating_sub(U >> 1);
    };
    let place_x = |v: i128| start.saturating_add(scale.along(v, plot));
    let whole = |x: i32| down(x.saturating_add(U >> 1));
    let mut marks = marks::Marks::of(
        &sheet,
        (figure, timeline, kit),
        &strong,
        |v| whole(place_x(v)),
        (left, right),
    )?;

    // Measure every item in the order written: its bar, its words and its candidate label sides.
    struct Measured {
        n: usize,
        lane: usize,
        x0: i32,
        x1: i32,
        point: bool,
        begins: i128,
        sets: Vec<Set>,
        high: i32,
        color: ColorRole,
        out: bool,
        into: bool,
        sides: Vec<(Side, Taken)>,
    }
    let arrows_of = timeline.arrows();
    let near = kit.edges.default.label_gap.min(look.gap);
    let off = |arrow: bool| {
        if arrow && apart {
            look.gap.max(ARROW_ROOM)
        } else {
            near
        }
    };
    let away = |gap: i32| {
        look.gap
            .max(kit.edges.default.label_gap.saturating_mul(2))
            .max(gap.saturating_mul(2))
    };
    let mut measured = Vec::new();
    let mut unplaced = Vec::new();
    for (n, item) in timeline.items.iter().enumerate() {
        let point = matches!(item.extent, Extent::Point { .. });
        let color = match &item.color {
            Some(c) => role_of(figure, kit, &c.value, &c.path, c.span).map_err(one)?,
            None => colors
                .get(item.lane)
                .copied()
                .unwrap_or(kit.palette.neutral),
        };
        let (x0, x1) = if point {
            let middle = whole(place_x(item.begins()));
            let half = look.diamond >> 1;
            (middle.saturating_sub(half), middle.saturating_add(half))
        } else {
            // A bar stops half the gap short of each of its dates, so that one stretch of work
            // and the next stand in one row with the gap between them.
            let inset = look.gap >> 1;
            let a = whole(place_x(item.begins())).saturating_add(inset);
            let b = whole(place_x(item.ends())).saturating_sub(inset);
            if b.saturating_sub(a) < LEAST_BAR {
                // Centred on the stretch, and inside the axis also at its ends.
                let middle = whole(a.saturating_add(b) >> 1);
                let first = middle
                    .saturating_sub(LEAST_BAR >> 1)
                    .min(down(end).saturating_sub(LEAST_BAR))
                    .max(up(start));
                (first, first.saturating_add(LEAST_BAR))
            } else {
                (a, b)
            }
        };
        let (sets, wide, inked, high, fits) = fit_label(
            &sheet,
            &item.label,
            &words,
            point,
            x1.saturating_sub(x0),
            look.padding,
        )
        .map_err(one)?;
        // Outside words sit close to their own item (at most the kit's label gap) and keep at
        // least twice that gap from the next item on the row, so they read as belonging to their
        // bar rather than the one beside them. Where an arrow needs to pass between an item and
        // its words, they stand off further on that side and keep twice as far from the next item.
        let out = arrows_of.iter().any(|&(from, _)| from == n);
        let into = arrows_of.iter().any(|&(_, to)| to == n);
        let extent = wide.max(inked);
        let right_off = off(out);
        let left_off = off(into);
        let after = x1.saturating_add(right_off);
        let before = x0.saturating_sub(left_off);
        let mut sides = Vec::new();
        if fits {
            sides.push((
                Side::Inside,
                Taken {
                    x0,
                    x1,
                    left: look.gap,
                    right: look.gap,
                },
            ));
        } else {
            if after.saturating_add(extent) <= right {
                sides.push((
                    Side::Right,
                    Taken {
                        x0,
                        x1: after.saturating_add(extent),
                        left: look.gap,
                        right: away(right_off),
                    },
                ));
            }
            if before.saturating_sub(extent) >= start {
                sides.push((
                    Side::Left,
                    Taken {
                        x0: before.saturating_sub(extent),
                        x1,
                        left: away(left_off),
                        right: look.gap,
                    },
                ));
            }
        }
        if turned.contains(&n) {
            sides.sort_by_key(|&(side, _)| side == Side::Right);
        }
        if item.lane >= lanes.len() {
            continue;
        }
        if sides.is_empty() {
            let room = right
                .saturating_sub(after)
                .max(before.saturating_sub(start));
            unplaced.push(no_place(figure, timeline, n, extent.saturating_sub(room)));
            continue;
        }
        measured.push(Measured {
            n,
            lane: item.lane,
            x0,
            x1,
            point,
            begins: item.begins(),
            sets,
            high,
            color,
            out,
            into,
            sides,
        });
    }
    if !unplaced.is_empty() {
        return Err(unplaced.into());
    }

    // Choose rows per lane independently: lanes without arrows keep first-fit source order
    // (byte-for-byte identical for plans without `after`), while lanes with arrows choose rows
    // so same-lane and cross-lane arrows stay short and unobstructed.
    let mut chosen: Vec<(usize, usize)> = vec![(0, 0); measured.len()];
    let mut by_lane: Vec<Vec<usize>> = vec![Vec::new(); lanes.len()];
    for (idx, m) in measured.iter().enumerate() {
        if let Some(slot) = by_lane.get_mut(m.lane) {
            slot.push(idx);
        }
    }
    let mut item_to_local: Vec<Option<(usize, usize)>> = vec![None; timeline.items.len()];
    for (lane_idx, members) in by_lane.iter().enumerate() {
        for (local, &m_idx) in members.iter().enumerate() {
            if let Some(m) = measured.get(m_idx)
                && let Some(slot) = item_to_local.get_mut(m.n)
            {
                *slot = Some((lane_idx, local));
            }
        }
    }
    let head_len = kit.edges.default.head.map_or(6 * U, |h| h.length);
    let straight_need = up(head_len.saturating_mul(4).div_euclid(5));
    let metrics = rows::Metrics {
        straight_need,
        inset: arrows::IN,
        air: arrows::AIR,
        compact,
    };
    let clear = |taken: &[Taken], one: Taken| {
        taken.iter().all(|other| {
            one.x0 >= other.x1.saturating_add(other.right.max(one.left))
                || other.x0 >= one.x1.saturating_add(one.right.max(other.left))
        })
    };
    for (lane_idx, members) in by_lane.iter().enumerate() {
        let mut same_edges = Vec::new();
        let mut up_counts = vec![0_usize; members.len()];
        let mut down_counts = vec![0_usize; members.len()];
        let mut has_arrows = false;
        let bump = |counts: &mut [usize], idx: usize| {
            if let Some(slot) = counts.get_mut(idx) {
                *slot = slot.saturating_add(1);
            }
        };
        for &(from, to) in &arrows_of {
            let Some(&(fl, f_loc)) = item_to_local.get(from).and_then(Option::as_ref) else {
                continue;
            };
            let Some(&(tl, t_loc)) = item_to_local.get(to).and_then(Option::as_ref) else {
                continue;
            };
            if fl == lane_idx && tl == lane_idx {
                same_edges.push((f_loc, t_loc));
                has_arrows = true;
            } else if fl == lane_idx {
                if tl < lane_idx {
                    bump(&mut up_counts, f_loc);
                } else {
                    bump(&mut down_counts, f_loc);
                }
                has_arrows = true;
            } else if tl == lane_idx {
                if fl < lane_idx {
                    bump(&mut up_counts, t_loc);
                } else {
                    bump(&mut down_counts, t_loc);
                }
                has_arrows = true;
            }
        }
        if !has_arrows {
            let mut taken_rows: Vec<Vec<Taken>> = Vec::new();
            for &m_idx in members {
                let Some(m) = measured.get(m_idx) else {
                    continue;
                };
                let found = (0..taken_rows.len()).find_map(|row| {
                    let taken = taken_rows.get(row)?;
                    m.sides
                        .iter()
                        .enumerate()
                        .find(|(_, (_, span))| clear(taken, *span))
                        .map(|(s_idx, &(_, span))| (row, s_idx, span))
                });
                let (row, s_idx, span) = match (found, m.sides.first()) {
                    (Some(found), _) => found,
                    (None, Some(&(_, span))) => {
                        taken_rows.push(Vec::new());
                        (taken_rows.len().saturating_sub(1), 0, span)
                    }
                    (None, None) => continue,
                };
                if let Some(taken) = taken_rows.get_mut(row) {
                    taken.push(span);
                }
                if let Some(slot) = chosen.get_mut(m_idx) {
                    *slot = (row, s_idx);
                }
            }
        } else {
            let lane_items: Vec<rows::LaneItem> = members
                .iter()
                .enumerate()
                .filter_map(|(local, &m_idx)| {
                    let m = measured.get(m_idx)?;
                    Some(rows::LaneItem {
                        x0: m.x0,
                        x1: m.x1,
                        point: m.point,
                        begins: m.begins,
                        sides: m.sides.clone(),
                        up: up_counts.get(local).copied().unwrap_or(0),
                        down: down_counts.get(local).copied().unwrap_or(0),
                    })
                })
                .collect();
            let assigned = rows::assign(&lane_items, &same_edges, metrics);
            for (&m_idx, (row, s_idx)) in members.iter().zip(assigned) {
                if let Some(slot) = chosen.get_mut(m_idx) {
                    *slot = (row, s_idx);
                }
            }
        }
    }

    let mut laid = Vec::with_capacity(measured.len());
    for (m, (row, s_idx)) in measured.into_iter().zip(chosen) {
        let Some(&(side, span)) = m.sides.get(s_idx) else {
            continue;
        };
        let Some(lane) = lanes.get_mut(m.lane) else {
            continue;
        };
        if lane.taken.len() <= row {
            lane.taken.resize_with(row.saturating_add(1), Vec::new);
            lane.rows.resize(row.saturating_add(1), 0);
        }
        let tall = if m.point {
            look.diamond
        } else if side == Side::Inside {
            look.bar_height.max(up(m.high.saturating_add(ABOUT)))
        } else {
            look.bar_height
        };
        if let Some(taken) = lane.taken.get_mut(row) {
            taken.push(span);
        }
        if let Some(had) = lane.rows.get_mut(row) {
            let needs = if m.point { look.bar_height } else { tall };
            *had = (*had).max(needs).max(up(m.high));
        }
        laid.push((
            m.n,
            Laid {
                x0: m.x0,
                x1: m.x1,
                point: m.point,
                words: m.sets,
                off: off(if side == Side::Left { m.into } else { m.out }),
                side,
                row,
                tall,
                color: m.color,
            },
        ));
    }

    // The lanes, one under another.
    let top = up(head.saturating_add(4 * U)).saturating_add(marks.height());
    let mut y = top;
    for (lane, &level) in lanes.iter_mut().zip(room) {
        (lane.gap, lane.inset) = spacing(look.gap, look.inset, level);
        if lane.rows.is_empty() {
            lane.rows.push(look.bar_height);
        }
        let gaps = i32::try_from(lane.rows.len().saturating_sub(1)).unwrap_or(0);
        let rows: i32 = lane.rows.iter().sum();
        let content = rows.saturating_add(lane.gap.saturating_mul(gaps));
        let names = lane
            .name
            .iter()
            .fold(0_i32, |sum, set| sum.saturating_add(line_box(set, &strong)));
        let inner = content.max(up(names));
        lane.top = y;
        y = y
            .saturating_add(inner)
            .saturating_add(lane.inset.saturating_mul(2));
        lane.bottom = y;
    }
    let bottom = y.saturating_add(U >> 1);

    let periods = scale.ticks.iter().any(|t| t.period.is_some());
    let mut below = if periods { 44 * U } else { 26 * U };
    let title = match &timeline.axis.title {
        Some(title) => Some(
            sheet
                .set(&title.value, &note, &title.path, title.span)
                .map_err(one)?,
        ),
        None => None,
    };
    if let Some(set) = &title {
        below = below
            .saturating_add(up(line_box(set, &note)))
            .saturating_add(4 * U);
    }
    let foot = up(bottom.saturating_add(below));
    if let Some(size) = &timeline.size
        && foot.saturating_sub(head) > up(size.value.1)
    {
        let needs = units(foot.saturating_sub(head));
        let message = format!(
            "{} gives the chart less height than its lanes need: {needs} units. Make it that \
             or more, or take it out.",
            size.path
        );
        let mut found = Diagnostic::new(Code::S013, message);
        found
            .subjects
            .push(figure.subject(None, &size.path, size.span));
        return Err(Failed {
            why: vec![found],
            lanes: Vec::new(),
            too_tall: true,
        });
    }
    let frame = Rect {
        x0: left,
        y0: head,
        x1: right,
        y1: foot,
    };
    let canvas = Rect {
        x0: 0,
        y0: 0,
        x1: up(right
            .max(left.saturating_add(title_width))
            .saturating_add(margin.right)),
        y1: up(foot.saturating_add(margin.bottom)),
    };
    if let Some(item) = sheet.items.first_mut() {
        item.rect = boxed(frame, canvas, margin);
        item.slot = item.rect;
    }

    // Bars and diamonds, then every word, then the lines under them.
    let mut bars = Vec::new();
    for (n, one) in &mut laid {
        let Some(item) = timeline.items.get(*n) else {
            continue;
        };
        let Some(lane) = lanes.get(item.lane) else {
            continue;
        };
        let above: i32 = lane.rows.iter().take(one.row).sum();
        let gaps = i32::try_from(one.row).unwrap_or(0);
        let row = lane
            .top
            .saturating_add(lane.inset)
            .saturating_add(above)
            .saturating_add(lane.gap.saturating_mul(gaps));
        let high = lane.rows.get(one.row).copied().unwrap_or(one.tall);
        let y0 = row.saturating_add(down(high.saturating_sub(one.tall) >> 1));
        let rect = Rect {
            x0: one.x0,
            y0,
            x1: one.x1,
            y1: y0.saturating_add(one.tall),
        };
        let border = kit.boxes.plain.stroke;
        let inner = Rect {
            x0: rect.x0.saturating_add(border),
            y0: rect.y0.saturating_add(border),
            x1: rect.x1.saturating_sub(border),
            y1: rect.y1.saturating_sub(border),
        };
        let index = sheet
            .table
            .push(ItemRef::Chart(name.clone(), ChartPart::Item(*n)));
        sheet.items.push(Item {
            role: Role::Box,
            rect,
            slot: if one.point { rect } else { inner },
            parent: Some(0),
            edge: None,
        });
        let kind = if one.point {
            let (x, y) = (rect.x0.midpoint(rect.x1), rect.y0.midpoint(rect.y1));
            let at = |x, y| Point { x, y };
            OpKind::Polygon {
                points: vec![
                    at(x, rect.y0),
                    at(rect.x1, y),
                    at(x, rect.y1),
                    at(rect.x0, y),
                ],
                fill: one.color.line,
            }
        } else {
            OpKind::Rect {
                rect,
                radius: look.radius.min(one.tall >> 1),
                fill: Some(one.color.fill),
                stroke: (border > 0).then_some(Stroke {
                    color: one.color.line,
                    width: border,
                }),
                dash: None,
                gaps: Vec::new(),
            }
        };
        sheet.ops.push(Op {
            item: index,
            parts: false,
            kind,
        });
        bars.push((*n, index, rect, high, row));
    }

    for ((n, one), &(_, bar, rect, high, row)) in laid.iter_mut().zip(&bars) {
        let sets = std::mem::take(&mut one.words);
        let tall: i32 = sets.iter().map(|set| line_box(set, &words)).sum();
        let top = if one.side == Side::Inside {
            rect.y0
                .saturating_add(rect.y1.saturating_sub(rect.y0).saturating_sub(tall) >> 1)
        } else {
            row.saturating_add(high.saturating_sub(tall) >> 1)
        };
        let what = ItemRef::Chart(name.clone(), ChartPart::ItemLabel(*n));
        // Words claim their ink and no room about it: a gridline runs up to their bar, and in
        // whole pixels a claim of the whole inside would meet it.
        let parent = if one.side == Side::Inside { bar } else { 0 };
        match one.side {
            Side::Inside => block(
                &mut sheet,
                sets,
                &words,
                (At::Centre, rect.x0.midpoint(rect.x1), top),
                one.color.text,
                parent,
                what,
            ),
            Side::Right => block(
                &mut sheet,
                sets,
                &words,
                (At::Ink, rect.x1.saturating_add(one.off), top),
                one.color.text,
                parent,
                what,
            ),
            Side::Left => block_right_ink(
                &mut sheet,
                sets,
                &words,
                (rect.x0.saturating_sub(one.off), top),
                one.color.text,
                parent,
                what,
            ),
        }
    }

    for (n, lane) in lanes.iter_mut().enumerate() {
        let sets = std::mem::take(&mut lane.name);
        let tall: i32 = sets.iter().map(|set| line_box(set, &strong)).sum();
        let line = lane
            .top
            .saturating_add(lane.bottom.saturating_sub(lane.top).saturating_sub(tall) >> 1);
        let what = ItemRef::Chart(name.clone(), ChartPart::Lane(n));
        block(
            &mut sheet,
            sets,
            &strong,
            (At::Ink, left, line),
            kit.palette.ink,
            0,
            what,
        );
    }

    // The ticks' names, then the gridlines and rules, broken under all that stands on them.
    let (mut last_end, mut period_end) = (i32::MIN, i32::MIN);
    for (n, tick) in scale.ticks.iter().enumerate() {
        let at = down(place_x(tick.at)).saturating_add(U >> 1);
        sheet.rule((at, bottom), (at, bottom.saturating_add(5 * U)), base);
        // The year or day under the axis stands apart from the tick's own words, so that it is
        // shown also where they are not; it moves right of one before it that is in its way.
        if let Some(period) = &tick.period {
            let set = sheet
                .set(period, &strong, &timeline.name.path, timeline.span)
                .map_err(one)?;
            let from = at
                .saturating_sub(set.width() >> 1)
                .max(period_end.saturating_add(8 * U));
            let from = from.min(frame.x1.saturating_sub(set.width()));
            period_end = from.saturating_add(set.width());
            let y = bottom
                .saturating_add(26 * U)
                .saturating_add(baseline(&set, &note));
            let middle = from.saturating_add(set.width() >> 1);
            let what = ItemRef::Chart(name.clone(), ChartPart::XPeriod(n));
            sheet.label(set, At::Centre, middle, y, kit.palette.ink, Some(0), what);
        }
        let set = sheet
            .set(&tick.label, &note, &timeline.name.path, timeline.span)
            .map_err(one)?;
        let half = set.width() >> 1;
        let (anchor, x) = if at.saturating_add(half) > frame.x1 {
            (At::Right, frame.x1)
        } else if at.saturating_sub(half) < frame.x0.saturating_add(U) {
            // Under a lane with a short name.
            (At::Ink, frame.x0)
        } else {
            (At::Centre, at)
        };
        let from = match anchor {
            At::Right => x.saturating_sub(set.width()),
            At::Ink | At::Left => x,
            At::Centre => x.saturating_sub(half),
        };
        if from < last_end.saturating_add(8 * U) {
            continue;
        }
        last_end = from.saturating_add(set.width());
        let y = bottom
            .saturating_add(8 * U)
            .saturating_add(baseline(&set, &note));
        let what = ItemRef::Chart(name.clone(), ChartPart::XTick(n));
        sheet.label(set, anchor, x, y, kit.palette.muted, Some(0), what);
    }
    if let Some(set) = title {
        let y = foot
            .saturating_sub(up(line_box(&set, &note)))
            .saturating_add(baseline(&set, &note));
        let what = ItemRef::Chart(name.clone(), ChartPart::XTitle);
        let middle = start.midpoint(end);
        sheet.label(set, At::Centre, middle, y, kit.palette.muted, Some(0), what);
    }

    marks.name(&mut sheet, &name, &strong, top);

    // The arrows, round everything that is placed.
    let mut ends: Vec<Option<arrows::End>> = vec![None; timeline.items.len()];
    for &(n, index, rect, ..) in &bars {
        let point = timeline
            .items
            .get(n)
            .is_some_and(|i| matches!(i.extent, Extent::Point { .. }));
        if let Some(slot) = ends.get_mut(n) {
            *slot = Some(arrows::End { index, rect, point });
        }
    }
    let plot = Rect {
        x0: start,
        y0: top,
        x1: right,
        y1: bottom,
    };
    // Where rules are drawn across the plot: over the first lane, between lanes and at the axis.
    let mut rules: Vec<i32> = vec![down(top).saturating_add(U >> 1), bottom];
    let between = lanes.iter().skip(1);
    rules.extend(between.map(|lane| down(lane.top).saturating_add(U >> 1)));
    let (edges, mut looks) = arrows::draw(
        &mut sheet,
        figure,
        timeline,
        kit,
        (&ends, plot, &rules),
        steps,
    )
    .map_err(|lost| {
        let lane = |n: usize| timeline.items.get(n).map_or(0, |i| i.lane);
        let between = |l: &arrows::Lost| {
            let (a, b) = (lane(l.from), lane(l.to));
            (a.min(b), a.max(b))
        };
        Failed {
            lanes: lost.iter().map(between).collect(),
            why: lost.into_iter().map(|l| l.why).collect(),
            too_tall: false,
        }
    })?;
    (looks.room, looks.apart) = (room.to_vec(), apart);

    // Gridlines run behind the bars and break only for words that stand on them. A bar with
    // words in it takes a line up to its edge and hides it: what is under it is not drawn, so
    // that the check finds no line under the words.
    let drawn = sheet.ops.len();
    let held: Vec<usize> = sheet
        .items
        .iter()
        .filter(|item| item.role == Role::Label)
        .filter_map(|item| item.parent.filter(|&p| p > 0))
        .collect();
    let taken: Vec<Rect> = sheet
        .items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| {
            let r = item.rect;
            if held.contains(&at) {
                Some(r)
            } else if item.role == Role::Label && item.parent.is_none_or(|p| p == 0) {
                Some(Rect {
                    x0: r.x0.saturating_sub(AIR),
                    y0: r.y0.saturating_sub(AIR),
                    x1: r.x1.saturating_add(AIR),
                    y1: r.y1.saturating_add(AIR),
                })
            } else {
                None
            }
        })
        .collect();
    marks.tint(&mut sheet, kit, (top, bottom));
    for tick in &scale.ticks {
        let x = down(place_x(tick.at)).saturating_add(U >> 1);
        if marks.cover(x) {
            continue;
        }
        let across = taken.iter().filter(|r| r.x0 < x && x < r.x1);
        let spans = across.map(|r| (r.y0, r.y1)).collect();
        for (from, to) in Sheet::open(top, bottom, spans) {
            sheet.rule((x, from), (x, to), grid);
        }
    }
    for lane in lanes.iter().skip(1) {
        let y = down(lane.top).saturating_add(U >> 1);
        let across = taken.iter().filter(|r| r.y0 < y && y < r.y1);
        let spans = across.map(|r| (r.x0, r.x1)).collect();
        for (from, to) in Sheet::open(left, end, spans) {
            sheet.rule((from, y), (to, y), grid);
        }
    }
    sheet.rule(
        (left, down(top).saturating_add(U >> 1)),
        (end, down(top).saturating_add(U >> 1)),
        grid,
    );
    sheet.rule((start, bottom), (end, bottom), base);
    marks.rule(&mut sheet, &taken, (top, bottom));
    let lines = sheet.ops.split_off(drawn);
    sheet.ops.splice(0..0, lines);

    let drawing = Drawing {
        width: canvas.x1,
        height: canvas.y1,
        background: kit.palette.paper,
        ops: sheet.ops,
    };
    let scene = Scene {
        canvas,
        clearance: look.gap,
        items: sheet.items,
        edges,
        allows: Vec::new(),
        strokes: stroke::of_scene(&drawing),
        groups: Vec::new(),
    };
    let axis = scale.ticks.iter().map(|t| t.label.clone()).collect();
    Placed::new(scene, sheet.table, drawing)
        .map(|placed| (placed.with_axis(axis), looks))
        .map_err(|why| {
            let mut found = Diagnostic::new(
                Code::I001,
                format!("The timeline's scene and drawing do not fit: {why:?}."),
            );
            found
                .subjects
                .push(figure.subject(None, &timeline.name.path, timeline.span));
            vec![found].into()
        })
}

/// The room between the rows of a lane and at its edges, `level` steps up from a kit's.
fn spacing(gap: i32, inset: i32, level: u8) -> (i32, i32) {
    match level {
        0 => (gap, inset),
        1 => (gap.max(16 * U), inset.saturating_add(4 * U)),
        _ => (gap.max(24 * U), inset.saturating_add(10 * U)),
    }
}

/// The colours of the role `name`.
#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
fn role_of(
    figure: &Figure,
    kit: &Kit,
    name: &Name,
    path: &str,
    span: Span,
) -> Result<ColorRole, Diagnostic> {
    let found = kit.palette.colors.iter().find(|(n, _)| *n == name);
    found.map(|(_, role)| *role).ok_or_else(|| {
        let message = no_colour(kit, path, name.as_str());
        let mut diagnostic = Diagnostic::new(Code::K003, message);
        diagnostic.subjects.push(figure.subject(None, path, span));
        diagnostic
    })
}

/// Each lane's colour: its own, or the next a chart gives an unnamed series.
#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
fn lane_colors(
    figure: &Figure,
    timeline: &Timeline,
    kit: &Kit,
) -> Result<Vec<ColorRole>, Diagnostic> {
    let stated: Vec<&str> = timeline
        .lanes
        .iter()
        .filter_map(|l| l.color.as_ref().map(|c| c.value.as_str()))
        .collect();
    let free: Vec<&str> = HUES
        .iter()
        .copied()
        // A kit that lacks a hue passes it by, so that two lanes still differ.
        .filter(|h| {
            !stated.contains(h) && Name::new(h).is_some_and(|h| kit.palette.colors.contains_key(&h))
        })
        .collect();
    let mut next = free.iter().copied().cycle();
    timeline
        .lanes
        .iter()
        .map(|lane| match &lane.color {
            Some(c) => role_of(figure, kit, &c.value, &c.path, c.span),
            None => {
                let hue = next.next().and_then(Name::new);
                Ok(hue
                    .and_then(|hue| kit.palette.colors.get(&hue).copied())
                    .unwrap_or(kit.palette.neutral))
            }
        })
        .collect()
}

/// The whole units that hold `length`.
fn units(length: i32) -> i32 {
    up(length).div_euclid(U)
}

/// G004: an item whose words find no place.
fn no_place(figure: &Figure, timeline: &Timeline, n: usize, short: i32) -> Diagnostic {
    let item = timeline.items.get(n);
    let id = item.map_or("", |i| i.id.as_str());
    let message = format!(
        "The words of '{id}' find no place: they are {} units wider than the room right or left \
         of it. Make the chart wider with `size`, or break the label with `\\n`.",
        units(short)
    );
    let mut diagnostic = Diagnostic::new(Code::G004, message);
    if let Some(item) = item {
        let what = ItemRef::Chart(timeline.name.value.clone(), ChartPart::ItemLabel(n));
        diagnostic
            .subjects
            .push(figure.subject(Some(&what), &item.label.path, item.label.span));
    }
    diagnostic
}

/// G004: names so long, or a chart so narrow, that no plot is left.
fn no_room(figure: &Figure, timeline: &Timeline) -> Diagnostic {
    let message = "The names of the lanes leave no room for the time axis. Make the chart wider \
                   with `size`, or break a name with `\\n`."
        .to_owned();
    let mut diagnostic = Diagnostic::new(Code::G004, message);
    let what = ItemRef::Box(timeline.name.value.clone());
    diagnostic
        .subjects
        .push(figure.subject(Some(&what), &timeline.name.path, timeline.span));
    diagnostic
}

/// Measures `label`'s lines and checks whether they fit inside a bar `bar_width` wide. For a
/// single-line span label that does not fit as written, first tries breaking it into two balanced
/// lines inside the bar; keeps the original lines when it still does not fit.
#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
fn fit_label(
    sheet: &Sheet<'_>,
    label: &tympan_model::span::Located<String>,
    style: &TextStyle,
    point: bool,
    bar_width: i32,
    padding: i32,
) -> Result<(Vec<Set>, i32, i32, i32, bool), Diagnostic> {
    let measure = |text: &str| -> Result<(Vec<Set>, i32, i32, i32), Diagnostic> {
        let sets = sheet.set_lines(text, style, &label.path, label.span)?;
        let (mut wide, mut inked, mut high) = (0_i32, 0_i32, 0_i32);
        for set in &sets {
            wide = wide.max(set.width());
            let ink = set.line.unfitted;
            inked = inked.max(ink.x1.saturating_sub(ink.x0));
            high = high.saturating_add(line_box(set, style));
        }
        Ok((sets, wide, inked, high))
    };
    let fits_in =
        |inked: i32| !point && inked.saturating_add(padding.saturating_mul(2)) <= bar_width;
    let (sets, wide, inked, high) = measure(&label.value)?;
    if fits_in(inked) {
        return Ok((sets, wide, inked, high, true));
    }
    if !point && !label.value.contains('\n') {
        let mut line_width = |part: &str| {
            let line = sheet.measure.shape(part, style).ok()?;
            let ink = line.unfitted;
            Some(ink.x1.saturating_sub(ink.x0))
        };
        if let Some(at) = breaks::balanced(&label.value, false, 1, &mut line_width)
            .into_iter()
            .next()
            && let Some(&split) = at.first()
            && let (Some(first), Some(second)) = (
                label.value.get(..split),
                label.value.get(split.saturating_add(1)..),
            )
        {
            let broken = format!("{first}\n{second}");
            let (broken_sets, broken_wide, broken_inked, broken_high) = measure(&broken)?;
            if fits_in(broken_inked) {
                return Ok((broken_sets, broken_wide, broken_inked, broken_high, true));
            }
        }
    }
    if !point
        && sheet.figure.wraps()
        && let Some(limit) = style.wrap_width
        && !label.value.contains('\n')
    {
        let mut line_width = |part: &str| sheet.measure.shape(part, style).ok().map(|l| l.advance);
        let wrapped = breaks::wrap_to(
            &label.value,
            sheet.figure.settings.math,
            limit,
            &mut line_width,
        );
        if wrapped != label.value {
            let (wrapped_sets, wrapped_wide, wrapped_inked, wrapped_high) = measure(&wrapped)?;
            return Ok((
                wrapped_sets,
                wrapped_wide,
                wrapped_inked,
                wrapped_high,
                false,
            ));
        }
    }
    Ok((sets, wide, inked, high, false))
}

/// The lines of one text from `top` down, as one item held by `parent`.
fn block(
    sheet: &mut Sheet<'_>,
    sets: Vec<Set>,
    style: &TextStyle,
    (at, x, top): (At, i32, i32),
    color: Rgb8,
    parent: usize,
    what: ItemRef,
) {
    block_aligned(sheet, sets, style, top, color, parent, what, |set, y| {
        origin(set, at, x, y)
    });
}

/// Like [`block`], with each line's right ink edge flush at `right`.
fn block_right_ink(
    sheet: &mut Sheet<'_>,
    sets: Vec<Set>,
    style: &TextStyle,
    (right, top): (i32, i32),
    color: Rgb8,
    parent: usize,
    what: ItemRef,
) {
    block_aligned(sheet, sets, style, top, color, parent, what, |set, y| {
        let ink = set.line.unfitted;
        let left = right.saturating_sub(ink.x1.saturating_sub(ink.x0));
        origin(set, At::Ink, left, y)
    });
}

#[expect(
    clippy::too_many_arguments,
    reason = "a block is its text, style, vertical place, colour, parent, name and line origin"
)]
fn block_aligned(
    sheet: &mut Sheet<'_>,
    sets: Vec<Set>,
    style: &TextStyle,
    top: i32,
    color: Rgb8,
    parent: usize,
    what: ItemRef,
    place: impl Fn(&Set, i32) -> Point,
) {
    let mut all: Option<Rect> = None;
    let mut set_down = Vec::new();
    let mut line = top;
    for set in sets {
        let y = line.saturating_add(baseline(&set, style));
        line = line.saturating_add(line_box(&set, style));
        let origin = place(&set, y);
        let ink = set.line.unfitted;
        if ink.x0 >= ink.x1 || ink.y0 >= ink.y1 {
            continue;
        }
        let rect = Rect {
            x0: origin.x.saturating_add(ink.x0),
            y0: origin.y.saturating_add(ink.y0),
            x1: origin.x.saturating_add(ink.x1),
            y1: origin.y.saturating_add(ink.y1),
        };
        all = Some(all.map_or(rect, |a: Rect| Rect {
            x0: a.x0.min(rect.x0),
            y0: a.y0.min(rect.y0),
            x1: a.x1.max(rect.x1),
            y1: a.y1.max(rect.y1),
        }));
        set_down.push((set.line, origin));
    }
    let Some(rect) = all else { return };
    let item = sheet.table.push(what);
    sheet.items.push(Item {
        role: Role::Label,
        rect,
        slot: rect,
        parent: Some(parent),
        edge: None,
    });
    for (line, origin) in set_down {
        sheet.ops.push(Op {
            item,
            parts: false,
            kind: OpKind::Glyphs {
                line,
                origin,
                color,
            },
        });
    }
}
