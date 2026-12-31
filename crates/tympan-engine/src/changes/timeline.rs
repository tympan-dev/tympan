//! What differs between two versions of a timeline: items matched by `id` (or by lane, label and
//! order when no `id` is stated), their dates, lanes and rows, added/removed items, arrows, and
//! the time axis ([timelines RFC]).
//!
//! [timelines RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-timelines.md

use std::collections::{BTreeMap, BTreeSet};

use tympan_kernel::Rect;
use tympan_model::diag::{
    AxisChange, AxisEnds, SourceChange, TimelineChanges, TimelineDateChange, TimelineItemChange,
};
use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::placed::Placed;
use tympan_model::timeline::{Extent, Timeline};

/// Which part of the earlier timeline each part of the later one is.
pub(super) struct Matched {
    /// Earlier item index -> later item index.
    pub(super) items: BTreeMap<usize, usize>,
    /// Later item indices matched without a stated `id` (by lane, label and order).
    pub(super) unnamed: BTreeSet<usize>,
    /// Earlier lane index -> later lane index.
    lanes: BTreeMap<usize, usize>,
    /// Earlier line index -> later line index.
    lines: BTreeMap<usize, usize>,
    /// Earlier band index -> later band index.
    bands: BTreeMap<usize, usize>,
    /// For each later arrow, its earlier arrow index (if both ends matched).
    pub(super) arrow_pairs: Vec<Option<usize>>,
    /// Earlier arrow index -> later arrow index.
    pub(super) arrow_back: BTreeMap<usize, usize>,
}

fn lane_name(timeline: &Timeline, lane: usize) -> &str {
    timeline
        .lanes
        .get(lane)
        .map_or("", |l| l.name.value.as_str())
}

/// Matches elements by an optional label, then by a fallback key, then by index.
fn match_marks(
    old: &[(Option<&str>, String)],
    new: &[(Option<&str>, String)],
) -> BTreeMap<usize, usize> {
    let mut found = BTreeMap::new();
    let mut used = BTreeSet::new();
    for round in 0..3 {
        for (i, (old_label, old_key)) in old.iter().enumerate() {
            if found.contains_key(&i) {
                continue;
            }
            let cand = new.iter().enumerate().find(|&(j, (new_label, new_key))| {
                if used.contains(&j) {
                    return false;
                }
                match round {
                    0 => old_label.is_some() && old_label == new_label,
                    1 => old_key == new_key,
                    _ => i == j,
                }
            });
            if let Some((j, _)) = cand {
                used.insert(j);
                found.insert(i, j);
            }
        }
    }
    found
}

impl Matched {
    pub(super) fn new(was: &Timeline, is: &Timeline) -> Matched {
        let mut items = BTreeMap::new();
        let mut used_new = BTreeSet::new();
        let mut unnamed = BTreeSet::new();

        // Round 0: match by stated `id`.
        for (i, old_item) in was.items.iter().enumerate() {
            let Some(old_id) = &old_item.stated else {
                continue;
            };
            if let Some((j, _)) = is.items.iter().enumerate().find(|(j, new_item)| {
                !used_new.contains(j)
                    && new_item
                        .stated
                        .as_ref()
                        .is_some_and(|id| id.value == old_id.value)
            }) {
                used_new.insert(j);
                items.insert(i, j);
            }
        }

        // Round 1: match remaining items without stated `id` by `(lane, label)` in order.
        for (i, old_item) in was.items.iter().enumerate() {
            if items.contains_key(&i) || old_item.stated.is_some() {
                continue;
            }
            let key = (lane_name(was, old_item.lane), old_item.label.value.as_str());
            if let Some((j, _)) = is.items.iter().enumerate().find(|(j, new_item)| {
                !used_new.contains(j)
                    && new_item.stated.is_none()
                    && (lane_name(is, new_item.lane), new_item.label.value.as_str()) == key
            }) {
                used_new.insert(j);
                items.insert(i, j);
                unnamed.insert(j);
            }
        }

        // Lanes by name.
        let mut lanes = BTreeMap::new();
        for (i, old_lane) in was.lanes.iter().enumerate() {
            if let Some(j) = is
                .lanes
                .iter()
                .position(|new_lane| new_lane.name.value == old_lane.name.value)
            {
                lanes.insert(i, j);
            }
        }

        let old_lines: Vec<_> = was
            .lines
            .iter()
            .map(|l| {
                (
                    l.label.as_ref().map(|s| s.value.as_str()),
                    l.x.written.value.clone(),
                )
            })
            .collect();
        let new_lines: Vec<_> = is
            .lines
            .iter()
            .map(|l| {
                (
                    l.label.as_ref().map(|s| s.value.as_str()),
                    l.x.written.value.clone(),
                )
            })
            .collect();
        let lines = match_marks(&old_lines, &new_lines);

        let old_bands: Vec<_> = was
            .bands
            .iter()
            .map(|b| {
                (
                    b.label.as_ref().map(|s| s.value.as_str()),
                    format!("{}..{}", b.from.written.value, b.to.written.value),
                )
            })
            .collect();
        let new_bands: Vec<_> = is
            .bands
            .iter()
            .map(|b| {
                (
                    b.label.as_ref().map(|s| s.value.as_str()),
                    format!("{}..{}", b.from.written.value, b.to.written.value),
                )
            })
            .collect();
        let bands = match_marks(&old_bands, &new_bands);

        // Arrows: match `(old_from, old_to)` to `(new_from, new_to)` via matched items.
        let old_arrows = was.arrows();
        let new_arrows = is.arrows();
        let mut arrow_pairs = vec![None; new_arrows.len()];
        let mut arrow_back = BTreeMap::new();
        for (i, &(of, ot)) in old_arrows.iter().enumerate() {
            let (Some(&nf), Some(&nt)) = (items.get(&of), items.get(&ot)) else {
                continue;
            };
            if let Some(j) = new_arrows.iter().enumerate().position(|(j, &pair)| {
                pair == (nf, nt) && arrow_pairs.get(j).copied().flatten().is_none()
            }) && let Some(slot) = arrow_pairs.get_mut(j)
            {
                *slot = Some(i);
                arrow_back.insert(i, j);
            }
        }

        Matched {
            items,
            unnamed,
            lanes,
            lines,
            bands,
            arrow_pairs,
            arrow_back,
        }
    }

    /// Maps an earlier timeline's [`ChartPart`] to the later timeline's numbering; `None` if gone.
    pub(super) fn part(&self, part: ChartPart) -> Option<ChartPart> {
        Some(match part {
            ChartPart::Item(n) => ChartPart::Item(*self.items.get(&n)?),
            ChartPart::ItemLabel(n) => ChartPart::ItemLabel(*self.items.get(&n)?),
            ChartPart::Lane(n) => ChartPart::Lane(*self.lanes.get(&n)?),
            ChartPart::Line(n) => ChartPart::Line(*self.lines.get(&n)?),
            ChartPart::Band(n) => ChartPart::Band(*self.bands.get(&n)?),
            ChartPart::Subtitle
            | ChartPart::Source
            | ChartPart::XTitle
            | ChartPart::XTick(_)
            | ChartPart::XPeriod(_)
            | ChartPart::YTitle
            | ChartPart::YTick(_)
            | ChartPart::PanelXTick(..)
            | ChartPart::PanelXPeriod(..)
            | ChartPart::PanelYTick(..)
            | ChartPart::SeriesName(_)
            | ChartPart::SeriesValue(_)
            | ChartPart::Mark(_)
            | ChartPart::MarkNote(_)
            | ChartPart::Value(..)
            | ChartPart::Total(_)
            | ChartPart::Drawn(_)
            | ChartPart::Cell(_)
            | ChartPart::CellValue(_)
            | ChartPart::KeySwatch(_)
            | ChartPart::KeyLabel(_) => part,
        })
    }
}

/// Computes the 1-based row number within its lane for each placed timeline item.
fn item_rows(timeline: &Timeline, placed: &Placed) -> BTreeMap<usize, usize> {
    let mut by_lane: BTreeMap<usize, Vec<(usize, Rect)>> = BTreeMap::new();
    for (item, what) in placed.scene().items.iter().zip(placed.items().iter()) {
        if let ItemRef::Chart(_, ChartPart::Item(n)) = what
            && let Some(decl) = timeline.items.get(*n)
        {
            by_lane.entry(decl.lane).or_default().push((*n, item.rect));
        }
    }
    let mut rows = BTreeMap::new();
    for mut entries in by_lane.into_values() {
        entries.sort_by_key(|&(_, r)| (r.y0, r.y1));
        let mut bands: Vec<(i32, i32)> = Vec::new();
        for (n, r) in entries {
            let band = bands
                .iter_mut()
                .enumerate()
                .find(|(_, (y0, y1))| r.y0 < *y1 && *y0 < r.y1);
            let row = match band {
                Some((idx, (y0, y1))) => {
                    *y0 = (*y0).min(r.y0);
                    *y1 = (*y1).max(r.y1);
                    idx.saturating_add(1)
                }
                None => {
                    bands.push((r.y0, r.y1));
                    bands.len()
                }
            };
            rows.insert(n, row);
        }
    }
    rows
}

fn axis_ends(placed: &Placed) -> Option<AxisEnds> {
    let axis = placed.axis();
    Some(AxisEnds {
        from: axis.first()?.clone(),
        to: axis.last()?.clone(),
        count: axis.len(),
    })
}

/// What differs between two versions of a timeline.
pub(super) fn compare(
    was: &Timeline,
    old: &Placed,
    is: &Timeline,
    new: &Placed,
    matched: &Matched,
) -> TimelineChanges {
    let old_rows = item_rows(was, old);
    let new_rows = item_rows(is, new);

    let kept_new: BTreeSet<usize> = matched.items.values().copied().collect();
    let reverse: BTreeMap<usize, usize> = matched.items.iter().map(|(&i, &j)| (j, i)).collect();

    let items_added: Vec<String> = is
        .items
        .iter()
        .enumerate()
        .filter(|(j, _)| !kept_new.contains(j))
        .map(|(_, item)| item.id.clone())
        .collect();
    let items_removed: Vec<String> = was
        .items
        .iter()
        .enumerate()
        .filter(|(i, _)| !matched.items.contains_key(i))
        .map(|(_, item)| item.id.clone())
        .collect();
    let matched_by_label: Vec<String> = is
        .items
        .iter()
        .enumerate()
        .filter(|(j, _)| matched.unnamed.contains(j))
        .map(|(_, item)| item.id.clone())
        .collect();

    let mut items = Vec::new();
    for (j, new_item) in is.items.iter().enumerate() {
        let Some(&i) = reverse.get(&j) else {
            continue;
        };
        let Some(old_item) = was.items.get(i) else {
            continue;
        };
        let mut dates = Vec::new();
        match (&old_item.extent, &new_item.extent) {
            (
                Extent::Span {
                    from: a_from,
                    to: a_to,
                },
                Extent::Span {
                    from: b_from,
                    to: b_to,
                },
            ) => {
                if a_from.begins != b_from.begins || a_from.written.value != b_from.written.value {
                    dates.push(TimelineDateChange {
                        field: "from".to_owned(),
                        before: a_from.written.value.clone(),
                        after: b_from.written.value.clone(),
                    });
                }
                if a_to.ends != b_to.ends || a_to.written.value != b_to.written.value {
                    dates.push(TimelineDateChange {
                        field: "to".to_owned(),
                        before: a_to.written.value.clone(),
                        after: b_to.written.value.clone(),
                    });
                }
            }
            (Extent::Point { at: a_at }, Extent::Point { at: b_at }) => {
                if a_at.begins != b_at.begins || a_at.written.value != b_at.written.value {
                    dates.push(TimelineDateChange {
                        field: "at".to_owned(),
                        before: a_at.written.value.clone(),
                        after: b_at.written.value.clone(),
                    });
                }
            }
            (Extent::Span { from, to }, Extent::Point { at }) => {
                dates.push(TimelineDateChange {
                    field: "extent".to_owned(),
                    before: format!("{}..{}", from.written.value, to.written.value),
                    after: at.written.value.clone(),
                });
            }
            (Extent::Point { at }, Extent::Span { from, to }) => {
                dates.push(TimelineDateChange {
                    field: "extent".to_owned(),
                    before: at.written.value.clone(),
                    after: format!("{}..{}", from.written.value, to.written.value),
                });
            }
        }
        let old_lane = lane_name(was, old_item.lane);
        let new_lane = lane_name(is, new_item.lane);
        let lane = (old_lane != new_lane).then(|| [old_lane.to_owned(), new_lane.to_owned()]);
        let row = match (old_rows.get(&i).copied(), new_rows.get(&j).copied()) {
            (Some(a), Some(b)) if a != b => Some([a, b]),
            _ => None,
        };
        if !dates.is_empty() || lane.is_some() || row.is_some() {
            items.push(TimelineItemChange {
                id: new_item.id.clone(),
                by_label: matched.unnamed.contains(&j),
                dates,
                lane,
                row,
            });
        }
    }

    let x = match (axis_ends(old), axis_ends(new)) {
        (Some(a), Some(b)) if old.axis() != new.axis() => Some(AxisChange {
            before: a,
            after: b,
        }),
        _ => None,
    };

    TimelineChanges {
        items_added,
        items_removed,
        items,
        matched_by_label,
        x,
    }
}

/// Whether the source changes speak of a part of the later timeline.
pub(super) fn named(
    source: &[SourceChange],
    data: &TimelineChanges,
    timeline: &Timeline,
    part: ChartPart,
) -> bool {
    let id = &timeline.name.value;
    let spoken = |path: String| {
        source.iter().any(|c| {
            c.path
                .strip_prefix(&path)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        })
    };
    let under = |key: &str| spoken(format!("chart.{id}.{key}"));
    match part {
        ChartPart::Subtitle => under("subtitle"),
        ChartPart::Source => under("source"),
        ChartPart::XTitle => under("x.title"),
        ChartPart::Line(n) => under(&format!("lines[{n}]")),
        ChartPart::Band(n) => under(&format!("bands[{n}]")),
        ChartPart::Lane(_) => under("lanes"),
        ChartPart::Item(n) | ChartPart::ItemLabel(n) => {
            let Some(item) = timeline.items.get(n) else {
                return false;
            };
            // Check if source changes touch this span/point entry or its dates/lane changed.
            let touched_item = item
                .label
                .path
                .strip_suffix(".label")
                .is_some_and(|entry| spoken(entry.to_owned()));
            touched_item
                || data
                    .items
                    .iter()
                    .any(|c| c.id == item.id && (!c.dates.is_empty() || c.lane.is_some()))
        }
        ChartPart::XTick(_)
        | ChartPart::XPeriod(_)
        | ChartPart::YTitle
        | ChartPart::YTick(_)
        | ChartPart::PanelXTick(..)
        | ChartPart::PanelXPeriod(..)
        | ChartPart::PanelYTick(..)
        | ChartPart::SeriesName(_)
        | ChartPart::SeriesValue(_)
        | ChartPart::Mark(_)
        | ChartPart::MarkNote(_)
        | ChartPart::Value(..)
        | ChartPart::Total(_)
        | ChartPart::Drawn(_)
        | ChartPart::Cell(_)
        | ChartPart::CellValue(_)
        | ChartPart::KeySwatch(_)
        | ChartPart::KeyLabel(_) => false,
    }
}

/// Whether the source changes speak of arrow `arrow_idx` of `timeline`.
pub(super) fn arrow_named(
    source: &[SourceChange],
    data: &TimelineChanges,
    timeline: &Timeline,
    arrow_idx: usize,
) -> bool {
    let Some(&(from, to)) = timeline.arrows().get(arrow_idx) else {
        return false;
    };
    named(source, data, timeline, ChartPart::Item(from))
        || named(source, data, timeline, ChartPart::Item(to))
}
