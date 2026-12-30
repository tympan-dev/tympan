//! Independent audit of `reading` ([figure in words RFC, "Proof obligations"]):
//! over the gallery, examples, and reading fixtures, verifies directly against the placed scene
//! (without calling `words` or `route_facts`) that:
//! - the side a line is said to leave/enter is the side its first/last segment touches;
//! - every row in `rows` is ordered left-to-right by the rectangles' horizontal middles, and every
//!   top-level box appears once;
//! - every group in `groups` lists exactly the scene's direct `Role::Box` children.
//!
//! [figure in words RFC, "Proof obligations"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-figure-in-words.md#proof-obligations

use std::collections::{BTreeMap, BTreeSet};

use tympan_engine::{CompassSide, Options, Reading, Want, run};
use tympan_kernel::{Rect, Role, admit, crossings};
use tympan_model::id::ItemRef;
use tympan_text::Fonts;

use crate::support::{passing, root};

/// Independently determines which side of `box_rect` is touched by `seg_rect` when moving
/// away from `box_rect` (for a rectangular box, the border that `seg_rect` lies on/against; for
/// a shaped outline whose border sits inside `box_rect`, the side the segment extends towards).
fn independent_side(seg: Rect, box_rect: Rect, away_from_box: Rect) -> CompassSide {
    // Check which side of `box_rect` the segment touches directly.
    let touches_n = seg.y1 == box_rect.y0 && seg.x0 >= box_rect.x0 && seg.x1 <= box_rect.x1;
    let touches_s = seg.y0 == box_rect.y1 && seg.x0 >= box_rect.x0 && seg.x1 <= box_rect.x1;
    let touches_w = seg.x1 == box_rect.x0 && seg.y0 >= box_rect.y0 && seg.y1 <= box_rect.y1;
    let touches_e = seg.x0 == box_rect.x1 && seg.y0 >= box_rect.y0 && seg.y1 <= box_rect.y1;
    if touches_n {
        return CompassSide::N;
    }
    if touches_s {
        return CompassSide::S;
    }
    if touches_w {
        return CompassSide::W;
    }
    if touches_e {
        return CompassSide::E;
    }
    // For shaped boxes (diamond/oval/cloud/document), the segment's end may sit slightly inside
    // `box_rect`: compare the segment's far end against the box centre along the segment's axis.
    let seg_w = i64::from(seg.x1) - i64::from(seg.x0);
    let seg_h = i64::from(seg.y1) - i64::from(seg.y0);
    let box_cx2 = i64::from(box_rect.x0) + i64::from(box_rect.x1);
    let box_cy2 = i64::from(box_rect.y0) + i64::from(box_rect.y1);
    let seg_cx2 = i64::from(away_from_box.x0) + i64::from(away_from_box.x1);
    let seg_cy2 = i64::from(away_from_box.y0) + i64::from(away_from_box.y1);
    if seg_w >= seg_h {
        if seg_cx2 >= box_cx2 {
            CompassSide::E
        } else {
            CompassSide::W
        }
    } else if seg_cy2 >= box_cy2 {
        CompassSide::S
    } else {
        CompassSide::N
    }
}

fn corpus_with_reading_fixtures() -> Vec<(String, Vec<u8>)> {
    let mut all = passing();
    for name in [
        "reading-print.toml",
        "reading-print-reversed.toml",
        "reading-container.toml",
        "reading-30-lines.toml",
        "edge-list.toml",
        "heads-at-both-ends.toml",
    ] {
        let path = root()
            .join("crates/tympan-engine/tests/fixtures")
            .join(name);
        all.push((
            format!("fixtures/{name}"),
            std::fs::read(&path).expect("fixture"),
        ));
    }
    all
}

#[test]
fn reading_sides_rows_and_groups_match_the_placed_scene() {
    let mut checked_diagrams = 0_usize;
    let mut checked_lines = 0_usize;
    let mut checked_groups = 0_usize;

    for (name, source) in corpus_with_reading_fixtures() {
        let Ok(figure) = tympan_source::parse(&name, &source) else {
            continue;
        };
        if figure.charts().standalone().is_some()
            || figure.sequence().is_some()
            || figure.timeline().is_some()
            || figure.style.kit.is_some()
        {
            continue;
        }
        let options = Options {
            theme: "",
            want: Want::ReportOnly,
            geometry: false,
        };
        let report = run(&name, &source, None, &options).report;
        let Some(Reading::Diagram(reading)) = report.content.reading.as_ref() else {
            panic!(
                "{name}: expected diagram reading, got {:?}",
                report.content.reading.as_ref()
            );
        };

        // Independently place the figure through `tympan_layout`.
        let theme = figure
            .style
            .theme
            .as_ref()
            .map_or("light", |t| t.value.as_str());
        let kit = tympan_kit::builtin(theme).expect("kit");
        let fonts = Fonts::new(&kit.typography.fonts)
            .with_math(kit.typography.math.filter(|_| figure.settings.math));
        let Ok(placed) = tympan_engine::place_diagram(&figure, &kit, &fonts) else {
            continue;
        };
        let scene = placed.scene();
        let items = placed.items();
        checked_diagrams += 1;

        // Collect all Role::Box items directly from `scene`.
        let mut box_rects: BTreeMap<String, Rect> = BTreeMap::new();
        let mut idx_to_id: BTreeMap<usize, String> = BTreeMap::new();
        let mut top_level_ids: BTreeSet<String> = BTreeSet::new();
        let mut scene_children: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

        for (idx, (item, what)) in scene.items.iter().zip(items.iter()).enumerate() {
            if item.role != Role::Box {
                continue;
            }
            let ItemRef::Box(box_name) = what else {
                continue;
            };
            let id = box_name.to_string();
            box_rects.insert(id.clone(), item.rect);
            idx_to_id.insert(idx, id.clone());
            if item.parent.is_none() {
                top_level_ids.insert(id);
            }
        }
        for (idx, item) in scene.items.iter().enumerate() {
            if item.role != Role::Box {
                continue;
            }
            let Some(child_id) = idx_to_id.get(&idx) else {
                continue;
            };
            if let Some(parent_idx) = item.parent
                && let Some(parent_id) = idx_to_id.get(&parent_idx)
            {
                scene_children
                    .entry(parent_id.clone())
                    .or_default()
                    .insert(child_id.clone());
            }
        }

        // 1. Verify rows: every top-level box appears once, and each row is ordered left to right
        // by horizontal midpoints.
        let mut seen_in_rows = BTreeSet::new();
        for (r_idx, row) in reading.rows.iter().enumerate() {
            assert!(!row.is_empty(), "{name}: empty row {r_idx}");
            let mut prev_mid_x = i64::MIN;
            for id in row {
                assert!(
                    seen_in_rows.insert(id.clone()),
                    "{name}: duplicate box '{id}' in rows"
                );
                let rect = box_rects
                    .get(id)
                    .unwrap_or_else(|| panic!("{name}: unknown box '{id}'"));
                let mid_x2 = i64::from(rect.x0) + i64::from(rect.x1);
                assert!(
                    mid_x2 >= prev_mid_x,
                    "{name}: row {r_idx} not sorted left-to-right at '{id}'"
                );
                prev_mid_x = mid_x2;
            }
        }
        assert_eq!(
            seen_in_rows, top_level_ids,
            "{name}: rows do not match top-level scene boxes"
        );

        // 2. Verify groups: exact match with scene's parent-child map.
        let mut reported_groups: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for group in &reading.groups {
            let children: BTreeSet<String> = group.children.iter().cloned().collect();
            assert_eq!(
                children.len(),
                group.children.len(),
                "{name}: duplicate children in group '{}'",
                group.id
            );
            reported_groups.insert(group.id.clone(), children);
            checked_groups += 1;
        }
        assert_eq!(
            reported_groups, scene_children,
            "{name}: groups disagree with scene parents"
        );

        // 3. Verify sides: each line's `leaves` and `enters` match what the first and last
        // segments in `scene.edges` touch on `from` and `to`.
        let mut edge_by_id: BTreeMap<String, &tympan_kernel::Edge> = BTreeMap::new();
        for edge in &scene.edges {
            if let Some(what) = items.get(edge.first) {
                edge_by_id.insert(figure.report_id(what), edge);
            }
        }
        for line in &reading.lines {
            let edge = edge_by_id
                .get(&line.id)
                .unwrap_or_else(|| panic!("{name}: missing scene edge for '{}'", line.id));
            let from_rect = scene.items[edge.from].rect;
            let to_rect = scene.items[edge.to].rect;
            let first_seg = scene.items[edge.first].rect;
            let last_seg = scene.items[edge.first + edge.count - 1].rect;
            let expected_leaves = independent_side(first_seg, from_rect, first_seg);
            let expected_enters = independent_side(last_seg, to_rect, last_seg);
            assert_eq!(
                line.leaves, expected_leaves,
                "{name}: '{}' leaves {:?}, first segment {:?} on {:?}",
                line.id, line.leaves, first_seg, from_rect
            );
            assert_eq!(
                line.enters, expected_enters,
                "{name}: '{}' enters {:?}, last segment {:?} on {:?}",
                line.id, line.enters, last_seg, to_rect
            );
            checked_lines += 1;
        }

        // 4. Verify crossing count independently via kernel.
        let mut clean_scene = scene.clone();
        clean_scene.allows.clear();
        if let Ok(admitted) = admit(clean_scene) {
            assert_eq!(
                reading.crossings,
                crossings(&admitted).len(),
                "{name}: crossing count mismatch"
            );
        }
    }

    assert!(
        checked_diagrams >= 35 && checked_lines >= 80 && checked_groups >= 5,
        "audit checked too little: {checked_diagrams} diagrams, {checked_lines} lines, {checked_groups} groups"
    );
}
