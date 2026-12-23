//! Compares every rectangle predicate with its definition over points, for all pairs of
//! rectangles on a small grid. Exhaustive, so there is no seed and nothing to sample.

use tympan_kernel::Rect;
use tympan_kernel::geom::{contains, gap_x, gap_y, height, intersection, intersects, width};

const N: i32 = 4;

fn all() -> Vec<Rect> {
    let mut out = Vec::new();
    for x0 in 0..=N {
        for x1 in x0..=N {
            for y0 in 0..=N {
                for y1 in y0..=N {
                    out.push(Rect { x0, y0, x1, y1 });
                }
            }
        }
    }
    out
}

fn holds(r: Rect, x: i32, y: i32) -> bool {
    r.x0 <= x && x < r.x1 && r.y0 <= y && y < r.y1
}

fn points(f: impl Fn(i32, i32) -> bool) -> i32 {
    let mut n = 0;
    for x in 0..N {
        for y in 0..N {
            n += i32::from(f(x, y));
        }
    }
    n
}

/// Signed distance of two intervals: free space between them, or minus the shorter push that
/// would separate them.
fn interval_gap(a: (i32, i32), b: (i32, i32)) -> i32 {
    if a.1 <= b.0 {
        b.0 - a.1
    } else if b.1 <= a.0 {
        a.0 - b.1
    } else {
        -(a.1 - b.0).min(b.1 - a.0)
    }
}

#[test]
fn predicates_match_their_definitions() {
    let rects = all();
    for &a in &rects {
        assert_eq!(width(a) * height(a), points(|x, y| holds(a, x, y)));
        for &b in &rects {
            let common = points(|x, y| holds(a, x, y) && holds(b, x, y));
            assert_eq!(intersects(a, b), common > 0, "{a:?} {b:?}");
            match intersection(a, b) {
                Some(c) => {
                    assert_eq!(width(c) * height(c), common, "{a:?} {b:?}");
                    assert!(contains(a, c) && contains(b, c));
                }
                None => assert_eq!(common, 0, "{a:?} {b:?}"),
            }
            if width(b) > 0 && height(b) > 0 {
                let outside = points(|x, y| holds(b, x, y) && !holds(a, x, y));
                assert_eq!(contains(a, b), outside == 0, "{a:?} {b:?}");
            }
            assert_eq!(gap_x(a, b), interval_gap((a.x0, a.x1), (b.x0, b.x1)));
            assert_eq!(gap_y(a, b), interval_gap((a.y0, a.y1), (b.y0, b.y1)));
        }
    }
}
