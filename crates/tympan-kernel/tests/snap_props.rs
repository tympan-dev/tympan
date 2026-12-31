//! `snap` against its statement (T5): unit cases at named ratios, and the properties over every
//! ratio of a list, at every coordinate near zero and near the coordinate limit.

use tympan_kernel::snap::{Ratio, ratio, snap, snap_rect, snap_span, snap_width};
use tympan_kernel::{COORD_LIMIT, Rect, SCALE_LIMIT};

fn of(pixels: i32, width: i32) -> Ratio {
    ratio(pixels, width).expect("a ratio")
}

/// `(P, W)`: whole, halving, odd and extreme ratios.
const RATIOS: [(i32, i32); 11] = [
    (1, 1),
    (1, 2),
    (5, 4),
    (2, 1),
    (830, 1066),
    (533, 1066),
    (1333, 1066),
    (830, 1066 * 1024),
    (16_384, 3),
    (65_536, i32::MAX),
    (1, i32::MAX),
];

fn coordinates() -> Vec<i32> {
    let mut all: Vec<i32> = (-3000..=3000).collect();
    for near in [-COORD_LIMIT, -1_091_584, 1_091_584, COORD_LIMIT] {
        all.extend(near - 3..=near + 3);
    }
    all.sort_unstable();
    all.dedup();
    all
}

/// Whether the exact result fits `i32`, so that nothing saturated.
fn fits(c: i32, pixels: i32, width: i32) -> bool {
    (i64::from(c) * i64::from(pixels) / i64::from(width)).abs() < i64::from(i32::MAX)
}

/// A ratio and the pixels some coordinates land on.
type Case = ((i32, i32), &'static [(i32, i32)]);

#[test]
fn a_ratio_has_two_positive_terms_and_a_bounded_width_in_pixels() {
    assert!(ratio(0, 1).is_none());
    assert!(ratio(1, 0).is_none());
    assert!(ratio(-1, 1).is_none());
    assert!(ratio(1, -1).is_none());
    let most = i32::try_from(SCALE_LIMIT).unwrap();
    assert!(ratio(most, 1).is_some());
    assert!(ratio(most + 1, 1).is_none());
}

#[test]
fn named_ratios_round_to_nearest_with_ties_upward() {
    let cases: [Case; 5] = [
        ((1, 1), &[(-7, -7), (0, 0), (7, 7)]),
        (
            (1, 2),
            &[(-3, -1), (-2, -1), (-1, 0), (0, 0), (1, 1), (2, 1), (3, 2)],
        ),
        // 5/4: -2 is -2.5, a tie, and goes up to -2.
        (
            (5, 4),
            &[(-6, -7), (-2, -2), (-1, -1), (1, 1), (2, 3), (6, 8)],
        ),
        ((2, 1), &[(-7, -14), (7, 14)]),
        (
            (830, 1066),
            &[
                (-1066, -830),
                (-2, -2),
                (1, 1),
                (100, 78),
                (533, 415),
                (1066, 830),
            ],
        ),
    ];
    for ((pixels, width), expected) in cases {
        for &(c, at) in expected {
            assert_eq!(snap(c, &of(pixels, width)), at, "{c} at {pixels}/{width}");
        }
    }
}

#[test]
fn snapping_is_monotone_and_within_half_a_pixel() {
    let all = coordinates();
    for (pixels, width) in RATIOS {
        let r = of(pixels, width);
        let mut before: Option<i32> = None;
        for &c in &all {
            let at = snap(c, &r);
            assert_eq!(at, snap(c, &r), "equal in, equal out");
            assert!(before.is_none_or(|b| b <= at), "{c} at {pixels}/{width}");
            before = Some(at);
            if fits(c, pixels, width) {
                let error = i128::from(at) * i128::from(width) - i128::from(c) * i128::from(pixels);
                assert!(
                    error.abs() * 2 <= i128::from(width),
                    "{c} at {pixels}/{width}"
                );
            }
        }
    }
}

#[test]
fn a_stroke_keeps_at_least_one_pixel_and_a_span_is_exactly_that_wide() {
    let widths = [-5, 0, 1, 2, 3, 1023, 1024, 1536, 2048, 5000, 1 << 20];
    for (pixels, width) in RATIOS {
        let r = of(pixels, width);
        for w in widths {
            let n = snap_width(w, &r);
            if w > 0 {
                assert!(n >= 1, "{w} at {pixels}/{width}");
                assert_eq!(n, snap(w, &r).max(1));
            } else {
                assert_eq!(n, 0);
            }
            for centre in [
                -COORD_LIMIT,
                -1537,
                -1,
                0,
                1,
                512,
                1536,
                99_999,
                COORD_LIMIT,
            ] {
                let (low, high) = snap_span(centre, w, &r);
                assert_eq!(high - low, n, "{centre} {w} at {pixels}/{width}");
                if fits(centre, pixels, width) && fits(w, pixels, width) {
                    // Twice the distance of the span's middle from the true centre, times W.
                    let error = (i128::from(low) + i128::from(high)) * i128::from(width)
                        - 2 * i128::from(centre) * i128::from(pixels);
                    assert!(
                        error.abs() <= i128::from(width),
                        "{centre} {w} {pixels}/{width}"
                    );
                }
            }
        }
    }
}

#[test]
fn equal_strokes_stay_equal_and_a_tie_goes_up() {
    let r = of(1, 2);
    // One sub-unit wide at 1/2: one pixel, centred on 0.5, 1.5, ...
    assert_eq!(snap_span(1, 1, &r), (0, 1));
    assert_eq!(snap_span(2, 1, &r), (1, 2));
    assert_eq!(snap_span(-2, 1, &r), (-1, 0));
    let r = of(830, 1066 * 1024);
    let widths: Vec<i32> = (0..200)
        .map(|k| {
            let (low, high) = snap_span(k * 977, 1536, &r);
            high - low
        })
        .collect();
    assert!(widths.iter().all(|&n| n == 1));
}

#[test]
fn a_rectangle_is_snapped_edge_by_edge_and_never_inverted() {
    let r = of(1, 2);
    let rect = Rect {
        x0: -3,
        y0: 1,
        x1: 3,
        y1: 2,
    };
    let snapped = snap_rect(&rect, &r);
    assert_eq!(
        (snapped.x0, snapped.y0, snapped.x1, snapped.y1),
        (-1, 1, 2, 1)
    );
    let backwards = Rect {
        x0: 8,
        y0: 8,
        x1: 0,
        y1: 0,
    };
    let snapped = snap_rect(&backwards, &r);
    assert_eq!(
        (snapped.x0, snapped.y0, snapped.x1, snapped.y1),
        (4, 4, 4, 4)
    );
}

#[test]
fn check_merged_finds_foreign_merges_and_respects_ancestors_and_allows() {
    use tympan_kernel::{Allow, Item, Role, Rule, Scene, admit, check_merged};

    let rect = |x0, y0, x1, y1| Rect { x0, y0, x1, y1 };
    let item = |role, at, parent| Item {
        role,
        rect: at,
        slot: at,
        parent,
        edge: None,
    };
    let make = |second_x0: i32, allows: Vec<Allow>| {
        admit(Scene {
            canvas: rect(0, 0, 200, 200),
            clearance: 0,
            items: vec![
                item(Role::Box, rect(0, 0, 100, 100), None),
                item(Role::Box, rect(10, 10, 40, 40), Some(0)),
                item(Role::Box, rect(second_x0, 10, 80, 40), Some(0)),
                item(Role::Label, rect(10, 50, 40, 60), Some(0)),
                item(Role::Label, rect(40, 50, 70, 60), Some(0)),
            ],
            edges: Vec::new(),
            allows,
            strokes: Vec::new(),
            groups: Vec::new(),
            curved: tympan_kernel::Curved::default(),
        })
        .expect("admitted")
    };
    let before = make(42, Vec::new());
    let on_grid = make(40, Vec::new());
    // Boxes 1 & 2 merged from gap 2 to 0; labels 3 & 4 are flush; parent 0 is an ancestor.
    assert_eq!(check_merged(&before, &on_grid), [(1, 2), (3, 4)]);
    // Excusing (2, 1) in reverse order suppresses (1, 2).
    let excused = make(
        42,
        vec![Allow {
            rule: Rule::BoxOverlap,
            a: 2,
            b: Some(1),
        }],
    );
    assert_eq!(check_merged(&excused, &on_grid), [(3, 4)]);
    // Different item counts return empty.
    let shorter = admit(Scene {
        canvas: rect(0, 0, 200, 200),
        clearance: 0,
        items: vec![item(Role::Box, rect(0, 0, 100, 100), None)],
        edges: Vec::new(),
        allows: Vec::new(),
        strokes: Vec::new(),
        groups: Vec::new(),
        curved: tympan_kernel::Curved::default(),
    })
    .expect("admitted");
    assert_eq!(check_merged(&before, &shorter), []);
}
