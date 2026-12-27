//! The figure in words, derived from the placed scene ([figure in words RFC]).
//!
//! Pure, integer-only, deterministic. Reads `pipeline::routes(placed)`, the scene's items and
//! parents, `placed.drawing().ops` (via [`crate::route_facts`]), and `figure` for labels and ids.
//! Describes what was placed and never judges it.
//!
//! [figure in words RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-figure-in-words.md

use std::collections::{BTreeMap, BTreeSet};

use tympan_chart::scale;
use tympan_kernel::{Rect, Role};
use tympan_model::chart::{Chart, Kind as ChartKind};
use tympan_model::diag::{
    ChartReading, DiagramReading, FlowDirection, Reading, ReadingFlow, ReadingGroup, ReadingLine,
    SequenceReading, TimelineReading,
};
use tympan_model::figure::Figure;
use tympan_model::id::{ItemRef, Name};
use tympan_model::placed::Placed;
use tympan_model::sequence::{Sequence, StepKind};
use tympan_model::timeline::{Extent, Timeline};

use crate::changes::crossed;
use crate::pipeline::{routes, stems};
use crate::route_facts;

/// Builds the [`Reading`] of a placed figure.
pub(crate) fn words(figure: &Figure, placed: &Placed) -> Reading {
    if let Some(sequence) = figure.sequence() {
        return Reading::Sequence(sequence_reading(sequence, placed));
    }
    if let Some(chart) = figure.chart() {
        return Reading::Chart(chart_reading(chart, placed));
    }
    if let Some(timeline) = figure.timeline() {
        return Reading::Timeline(timeline_reading(timeline));
    }
    Reading::Diagram(diagram_reading(figure, placed))
}

/// Strips newlines, collapses whitespace, and removes paired inline markup marks
/// (`` `...` ``, `**...**`, `*...*`) without altering unpaired characters such as `0..*`.
pub(crate) fn plain_label(raw: &str) -> String {
    let single: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let without_code = strip_delimited(&single, "`");
    let without_bold = strip_delimited(&without_code, "**");
    strip_delimited(&without_bold, "*")
}

/// Removes matching pairs of `mark` around non-empty text that does not start or end with a space.
fn strip_delimited(input: &str, mark: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    let mark_len = mark.len();
    while let Some(open) = rest.find(mark) {
        let Some(before) = rest.get(..open) else {
            break;
        };
        let after_open = rest
            .get(open.saturating_add(mark_len)..)
            .unwrap_or_default();
        if let Some(close) = after_open.find(mark)
            && close > 0
            && let Some(inner) = after_open.get(..close)
            && !inner.starts_with(' ')
            && !inner.ends_with(' ')
        {
            out.push_str(before);
            out.push_str(inner);
            rest = after_open
                .get(close.saturating_add(mark_len)..)
                .unwrap_or_default();
            continue;
        }
        out.push_str(before);
        out.push_str(mark);
        rest = after_open;
    }
    out.push_str(rest);
    out
}

/// One placed box item from the scene.
#[derive(Clone)]
struct PlacedBox {
    index: usize,
    name: Name,
    rect: Rect,
    parent: Option<usize>,
}

/// Horizontal midpoint (doubled to stay exact in integers).
fn mid_x2(r: Rect) -> i64 {
    i64::from(r.x0).saturating_add(i64::from(r.x1))
}

/// Vertical midpoint (doubled to stay exact in integers).
fn mid_y2(r: Rect) -> i64 {
    i64::from(r.y0).saturating_add(i64::from(r.y1))
}

/// Groups boxes into placed rows (top to bottom), ordering each row left to right by horizontal
/// middles. Boxes that vertically overlap two vertically disjoint boxes are placed in their first
/// overlapping row and recorded in `spans` with the number of rows they span.
fn group_into_rows(boxes: &[PlacedBox]) -> (Vec<Vec<&PlacedBox>>, BTreeMap<String, usize>) {
    if boxes.is_empty() {
        return (Vec::new(), BTreeMap::new());
    }
    let overlaps_y = |a: Rect, b: Rect| a.y0 < b.y1 && b.y0 < a.y1;
    let mut spanning_flags = vec![false; boxes.len()];
    for (i, cand) in boxes.iter().enumerate() {
        // Find all boxes overlapping `cand` vertically; if any two of those are vertically
        // disjoint, `cand` spans multiple rows.
        let mut min_y1 = i32::MAX;
        let mut max_y0 = i32::MIN;
        for (j, other) in boxes.iter().enumerate() {
            if i == j || !overlaps_y(cand.rect, other.rect) {
                continue;
            }
            min_y1 = min_y1.min(other.rect.y1);
            max_y0 = max_y0.max(other.rect.y0);
        }
        if min_y1 <= max_y0
            && let Some(flag) = spanning_flags.get_mut(i)
        {
            *flag = true;
        }
    }

    // Group non-spanning boxes into disjoint horizontal bands sorted top to bottom.
    let mut singles: Vec<&PlacedBox> = boxes
        .iter()
        .zip(&spanning_flags)
        .filter(|(_, spanning)| !**spanning)
        .map(|(b, _)| b)
        .collect();
    singles.sort_by_key(|b| (b.rect.y0, b.rect.y1, mid_x2(b.rect), b.name.as_str()));

    let mut bands: Vec<(i32, i32, Vec<&PlacedBox>)> = Vec::new();
    for b in singles {
        if let Some(last) = bands.last_mut()
            && b.rect.y0 < last.1
        {
            last.0 = last.0.min(b.rect.y0);
            last.1 = last.1.max(b.rect.y1);
            last.2.push(b);
        } else {
            bands.push((b.rect.y0, b.rect.y1, vec![b]));
        }
    }

    // Place each spanning box in its first overlapping band and record its row span.
    let mut spans = BTreeMap::new();
    for (b, &spanning) in boxes.iter().zip(&spanning_flags) {
        if !spanning {
            continue;
        }
        let matching: Vec<usize> = bands
            .iter()
            .enumerate()
            .filter(|(_, (y0, y1, _))| b.rect.y0 < *y1 && *y0 < b.rect.y1)
            .map(|(idx, _)| idx)
            .collect();
        if let Some(&first) = matching.first() {
            if let Some(band) = bands.get_mut(first) {
                band.2.push(b);
            }
            if matching.len() > 1 {
                spans.insert(b.name.to_string(), matching.len());
            }
        } else {
            bands.push((b.rect.y0, b.rect.y1, vec![b]));
        }
    }

    // Sort bands top to bottom by representative vertical middle, then boxes left to right.
    bands.sort_by_key(|(y0, y1, _)| (i64::from(*y0).saturating_add(i64::from(*y1)), *y0));
    let rows = bands
        .into_iter()
        .map(|(_, _, mut members)| {
            members.sort_by_key(|b| (mid_x2(b.rect), b.rect.x0, b.name.as_str()));
            members
        })
        .collect();
    (rows, spans)
}

/// Display names for boxes: plain label (without markup), falling back to id when empty, and
/// disambiguated with `(id)` when two boxes share the same plain label.
fn box_labels(figure: &Figure, names: &[Name]) -> BTreeMap<String, String> {
    let raw: Vec<(String, String)> = names
        .iter()
        .map(|name| {
            let text = figure
                .box_named(name)
                .map(|b| plain_label(&b.label.value))
                .unwrap_or_default();
            let display = if text.is_empty() {
                name.to_string()
            } else {
                text
            };
            (name.to_string(), display)
        })
        .collect();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (_, label) in &raw {
        let n = counts.entry(label.clone()).or_default();
        *n = n.saturating_add(1);
    }
    raw.into_iter()
        .map(|(id, label)| {
            let display = if counts.get(label.as_str()).copied().unwrap_or(0) > 1 {
                format!("{label} ({id})")
            } else {
                label
            };
            (id, display)
        })
        .collect()
}

fn diagram_reading(figure: &Figure, placed: &Placed) -> DiagramReading {
    let placed_boxes: Vec<PlacedBox> = placed
        .scene()
        .items
        .iter()
        .zip(placed.items().iter())
        .enumerate()
        .filter_map(|(index, (item, what))| {
            let ItemRef::Box(name) = what else {
                return None;
            };
            (item.role == Role::Box).then(|| PlacedBox {
                index,
                name: name.clone(),
                rect: item.rect,
                parent: item.parent,
            })
        })
        .collect();

    let by_index: BTreeMap<usize, &PlacedBox> = placed_boxes.iter().map(|b| (b.index, b)).collect();
    let by_name: BTreeMap<&Name, Rect> = placed_boxes.iter().map(|b| (&b.name, b.rect)).collect();

    let all_names: Vec<Name> = placed_boxes.iter().map(|b| b.name.clone()).collect();
    let labels = box_labels(figure, &all_names);

    // Top-level boxes (`parent == None`) form `rows`.
    let top_level: Vec<PlacedBox> = placed_boxes
        .iter()
        .filter(|b| b.parent.is_none())
        .cloned()
        .collect();
    let (grouped_rows, spans) = group_into_rows(&top_level);

    // For single-box rows after the first, record which box in an earlier row it stands under.
    let mut under = BTreeMap::new();
    for (r_idx, row) in grouped_rows.iter().enumerate().skip(1) {
        let [only] = row.as_slice() else {
            continue;
        };
        if spans.contains_key(only.name.as_str()) {
            continue;
        }
        let mx = mid_x2(only.rect);
        // Prefer the nearest earlier row that has a box overlapping horizontally.
        let above = grouped_rows
            .get(..r_idx)
            .unwrap_or_default()
            .iter()
            .rev()
            .find_map(|prev| {
                prev.iter()
                    .filter(|cand| cand.rect.x0 < only.rect.x1 && only.rect.x0 < cand.rect.x1)
                    .min_by_key(|cand| mid_x2(cand.rect).abs_diff(mx))
                    .copied()
            });
        if let Some(above) = above {
            under.insert(only.name.to_string(), above.name.to_string());
        }
    }

    let rows: Vec<Vec<String>> = grouped_rows
        .iter()
        .map(|row| row.iter().map(|b| b.name.to_string()).collect())
        .collect();

    // Direct children of each container from the scene's `parent` links.
    let mut children_by_parent: BTreeMap<usize, Vec<PlacedBox>> = BTreeMap::new();
    for b in &placed_boxes {
        if let Some(parent_idx) = b.parent
            && by_index.contains_key(&parent_idx)
        {
            children_by_parent
                .entry(parent_idx)
                .or_default()
                .push(b.clone());
        }
    }
    let mut parent_order: Vec<&PlacedBox> = children_by_parent
        .keys()
        .filter_map(|idx| by_index.get(idx).copied())
        .collect();
    parent_order.sort_by_key(|b| (mid_y2(b.rect), mid_x2(b.rect), b.name.as_str()));

    let mut groups = Vec::new();
    let mut container_ids = BTreeSet::new();
    for parent in parent_order {
        let Some(children) = children_by_parent.get(&parent.index) else {
            continue;
        };
        let (child_rows, _) = group_into_rows(children);
        let child_ids: Vec<String> = child_rows
            .into_iter()
            .flatten()
            .map(|b| b.name.to_string())
            .collect();
        container_ids.insert(parent.name.to_string());
        groups.push(ReadingGroup {
            id: parent.name.to_string(),
            children: child_ids,
        });
    }

    // Lines from placed routes and shared route facts.
    let stem_map = stems(placed);
    let mut lines = Vec::new();
    let mut connected = BTreeSet::new();
    for (edge_idx, points) in routes(placed) {
        let Some(decl) = figure.edges.get(edge_idx) else {
            continue;
        };
        let (Some(&from_rect), Some(&to_rect)) =
            (by_name.get(&decl.from.value), by_name.get(&decl.to.value))
        else {
            continue;
        };
        let same_box = decl.from.value == decl.to.value;
        let rf = route_facts::facts(placed, edge_idx, from_rect, to_rect, same_box, &points);
        let from_id = decl.from.value.to_string();
        let to_id = decl.to.value.to_string();
        connected.insert(from_id.clone());
        connected.insert(to_id.clone());
        let label = decl
            .label
            .as_ref()
            .map(|l| plain_label(&l.value))
            .filter(|s| !s.is_empty());
        let stem = stem_map
            .get(&edge_idx)
            .map(|&first| figure.report_id(&ItemRef::Edge(first)));
        lines.push(ReadingLine {
            id: figure.report_id(&ItemRef::Edge(edge_idx)),
            from: from_id,
            to: to_id,
            label,
            leaves: rf.leaves,
            enters: rf.enters,
            legs: rf.legs,
            way: rf.way,
            direction: rf.direction,
            heads: rf.heads,
            stem,
        });
    }

    let flow = compute_flow(&lines);
    let crossings = crossed(placed).len();

    // Leaf boxes (not containers holding children) with no incident edge, in reading order.
    let mut alone = Vec::new();
    let mut seen_alone = BTreeSet::new();
    for id in rows
        .iter()
        .flatten()
        .chain(groups.iter().flat_map(|g| &g.children))
    {
        if !container_ids.contains(id) && !connected.contains(id) && seen_alone.insert(id.clone()) {
            alone.push(id.clone());
        }
    }

    let charts: BTreeMap<String, ChartReading> = figure
        .embedded_charts()
        .iter()
        .map(|chart| {
            (
                chart.name.value.to_string(),
                chart_reading_for(chart, placed.axis_of(&chart.name.value)),
            )
        })
        .collect();

    DiagramReading {
        rows,
        groups,
        lines,
        flow,
        crossings,
        alone,
        labels,
        spans,
        under,
        charts,
    }
}

fn compute_flow(lines: &[ReadingLine]) -> Option<ReadingFlow> {
    let (mut right, mut down, mut left, mut up) = (0_usize, 0_usize, 0_usize, 0_usize);
    for line in lines {
        match line.direction {
            Some(FlowDirection::Right) => right = right.saturating_add(1),
            Some(FlowDirection::Down) => down = down.saturating_add(1),
            Some(FlowDirection::Left) => left = left.saturating_add(1),
            Some(FlowDirection::Up) => up = up.saturating_add(1),
            None => {}
        }
    }
    let forward = right.saturating_add(down);
    let backward = left.saturating_add(up);
    if forward == 0 && backward == 0 {
        return None;
    }
    if forward >= backward {
        let most = if right >= down {
            FlowDirection::Right
        } else {
            FlowDirection::Down
        };
        Some(ReadingFlow {
            most,
            with: forward,
            against: backward,
        })
    } else {
        let most = if left >= up {
            FlowDirection::Left
        } else {
            FlowDirection::Up
        };
        Some(ReadingFlow {
            most,
            with: backward,
            against: forward,
        })
    }
}

fn sequence_reading(sequence: &Sequence, placed: &Placed) -> SequenceReading {
    // Participant order from placed boxes left to right, falling back to declared order.
    let mut placed_lifelines: Vec<(i64, Name)> = placed
        .scene()
        .items
        .iter()
        .zip(placed.items().iter())
        .filter_map(|(item, what)| {
            let ItemRef::Box(name) = what else {
                return None;
            };
            (item.role == Role::Box).then(|| (mid_x2(item.rect), name.clone()))
        })
        .collect();
    placed_lifelines.sort_by_key(|(mx, _)| *mx);
    let mut seen = BTreeSet::new();
    let mut names: Vec<Name> = placed_lifelines
        .into_iter()
        .filter_map(|(_, name)| seen.insert(name.clone()).then_some(name))
        .collect();
    if names.is_empty() {
        names = sequence
            .participants
            .iter()
            .map(|p| p.name.value.clone())
            .collect();
    }

    let raw: Vec<(String, String)> = names
        .iter()
        .map(|name| {
            let text = sequence
                .participants
                .iter()
                .find(|p| p.name.value == *name)
                .map(|p| plain_label(&p.label.value))
                .unwrap_or_default();
            let display = if text.is_empty() {
                name.to_string()
            } else {
                text
            };
            (name.to_string(), display)
        })
        .collect();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (_, label) in &raw {
        let n = counts.entry(label.clone()).or_default();
        *n = n.saturating_add(1);
    }
    let labels: BTreeMap<String, String> = raw
        .into_iter()
        .map(|(id, label)| {
            let display = if counts.get(label.as_str()).copied().unwrap_or(0) > 1 {
                format!("{label} ({id})")
            } else {
                label
            };
            (id, display)
        })
        .collect();

    let messages = sequence
        .steps
        .iter()
        .filter(|step| matches!(step.kind, StepKind::Message(_)))
        .count();
    let mut frames = Vec::new();
    for step in &sequence.steps {
        if let StepKind::Open { group, .. } = step.kind {
            let word = group.word().to_owned();
            if !frames.contains(&word) {
                frames.push(word);
            }
        }
    }

    SequenceReading {
        lifelines: names.into_iter().map(|n| n.to_string()).collect(),
        labels,
        messages,
        frames,
    }
}

fn chart_reading(chart: &Chart, placed: &Placed) -> ChartReading {
    chart_reading_for(chart, placed.axis())
}

fn chart_reading_for(chart: &Chart, axis: &[String]) -> ChartReading {
    let kind = match chart.kind {
        ChartKind::Line => "line",
        ChartKind::Bar => "bar",
        ChartKind::Area => "area",
        ChartKind::Scatter => "scatter",
        ChartKind::Heatmap => "heatmap",
        ChartKind::Waffle => "waffle",
    }
    .to_owned();
    let series = if let Some(waffle) = &chart.waffle {
        waffle
            .parts
            .iter()
            .map(|p| plain_label(&p.label.value))
            .collect()
    } else if let Some(heatmap) = &chart.heatmap {
        vec![plain_label(&heatmap.value_column.value)]
    } else {
        chart
            .series
            .iter()
            .map(|s| {
                let text = s
                    .label
                    .as_ref()
                    .map_or(s.column.value.as_str(), |l| l.value.as_str());
                plain_label(text)
            })
            .collect()
    };
    let x = if chart.x.is_empty() {
        None
    } else {
        let points = scale::points(&chart.x);
        let least = points
            .iter()
            .enumerate()
            .min_by_key(|(_, at)| **at)
            .map_or(0, |(row, _)| row);
        let most = points
            .iter()
            .enumerate()
            .max_by_key(|(_, at)| **at)
            .map_or(0, |(row, _)| row);
        Some([
            scale::moment(&chart.x, least),
            scale::moment(&chart.x, most),
        ])
    };
    let y = axis
        .first()
        .zip(axis.last())
        .map(|(a, b)| [a.clone(), b.clone()]);
    ChartReading { kind, series, x, y }
}

fn timeline_reading(timeline: &Timeline) -> TimelineReading {
    let lanes = timeline
        .lanes
        .iter()
        .map(|l| plain_label(&l.name.value))
        .collect();
    let from = timeline
        .axis
        .from
        .as_ref()
        .map(|w| w.written.value.clone())
        .or_else(|| {
            timeline
                .items
                .iter()
                .map(|item| {
                    let w = match &item.extent {
                        Extent::Span { from, .. } => from,
                        Extent::Point { at } => at,
                    };
                    (w.begins, w.written.value.as_str())
                })
                .chain(
                    timeline
                        .lines
                        .iter()
                        .map(|l| (l.x.begins, l.x.written.value.as_str())),
                )
                .chain(
                    timeline
                        .bands
                        .iter()
                        .map(|b| (b.from.begins, b.from.written.value.as_str())),
                )
                .min_by_key(|&(at, _)| at)
                .map(|(_, s)| s.to_owned())
        });
    let to = timeline
        .axis
        .to
        .as_ref()
        .map(|w| w.written.value.clone())
        .or_else(|| {
            timeline
                .items
                .iter()
                .map(|item| {
                    let (at, w) = match &item.extent {
                        Extent::Span { to, .. } => (to.ends, to),
                        Extent::Point { at } => (at.begins, at),
                    };
                    (at, w.written.value.as_str())
                })
                .chain(
                    timeline
                        .lines
                        .iter()
                        .map(|l| (l.x.begins, l.x.written.value.as_str())),
                )
                .chain(
                    timeline
                        .bands
                        .iter()
                        .map(|b| (b.to.ends, b.to.written.value.as_str())),
                )
                .max_by_key(|&(at, _)| at)
                .map(|(_, s)| s.to_owned())
        });
    TimelineReading {
        kind: "timeline".to_owned(),
        lanes,
        items: timeline.items.len(),
        arrows: timeline.arrows().len(),
        x: from.zip(to).map(|(a, b)| [a, b]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_label_strips_paired_marks_and_collapses_newlines() {
        assert_eq!(plain_label("Orders\nby mail"), "Orders by mail");
        assert_eq!(plain_label("Call `submit()` now"), "Call submit() now");
        assert_eq!(plain_label("**Primary** *store*"), "Primary store");
        assert_eq!(plain_label("0..*"), "0..*");
        assert_eq!(plain_label("a * b"), "a * b");
    }
}
