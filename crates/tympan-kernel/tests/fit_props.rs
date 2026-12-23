//! `fit` against its statement (T8), for every size from 4 to 200 pixels of the em, a sixteenth
//! of a pixel apart at the small end, and every height a letter of these cuts can have.

use tympan_kernel::fit::{Lines, Takes, fit, fit_bottom, fit_lines, fit_top};

/// Heights of the built-in kit's faces at their cuts, and a face unlike them.
const CUTS: [(Lines, i32); 4] = [
    (
        Lines {
            x: 504,
            cap: 700,
            over: 12,
        },
        1000,
    ),
    (
        Lines {
            x: 513,
            cap: 700,
            over: 12,
        },
        1000,
    ),
    (
        Lines {
            x: 496,
            cap: 700,
            over: 10,
        },
        1000,
    ),
    (
        Lines {
            x: 1100,
            cap: 1490,
            over: 0,
        },
        2048,
    ),
];

const EVERY: [Takes; 4] = [
    Takes {
        x: false,
        cap: false,
    },
    Takes {
        x: true,
        cap: false,
    },
    Takes {
        x: false,
        cap: true,
    },
    Takes { x: true, cap: true },
];

fn sizes() -> impl Iterator<Item = i32> {
    let fine = (4 * 16..24 * 16).map(|sixteenths| sixteenths * 64);
    fine.chain((24..=200).map(|pixels| pixels * 1024))
}

#[test]
fn every_height_of_every_cut() {
    for (lines, upem) in CUTS {
        for size in sizes() {
            for level in [false, true] {
                let by = fit_lines(&lines, size, upem, level).expect("admitted");
                one_fit(&lines, size, upem, level, &by);
            }
        }
    }
}

fn one_fit(lines: &Lines, size: i32, upem: i32, level: bool, by: &tympan_kernel::fit::Fit) {
    let (size_wide, upem_wide) = (i64::from(size), i64::from(upem));
    let exact = |h: i32| i64::from(h) * size_wide;
    let half = exact(lines.over) / upem_wide * 2 < 1024;
    let band = if level && half { lines.over } else { 0 };
    // `fit_near` speaks of sizes where neither floor of a pixel applies.
    let near = exact(lines.x) / upem_wide >= 512
        && exact(lines.cap) / upem_wide + 512 >= 1024 * (exact(lines.x) / upem_wide / 1024 + 2);
    assert_eq!(fit(0, by, EVERY[3]), 0);
    assert_eq!(fit(lines.x, by, EVERY[1]) % 1024, 0);
    assert_eq!(fit(lines.cap, by, EVERY[2]) % 1024, 0);
    assert!(0 < fit(lines.x, by, EVERY[3]));
    assert!(fit(lines.x, by, EVERY[3]) < fit(lines.cap, by, EVERY[3]));
    for takes in EVERY {
        let mut last = i32::MIN;
        for h in -upem / 2..=upem + upem / 4 {
            let to = fit(h, by, takes);
            assert!(last <= to, "{h} goes below the height under it");
            last = to;
            assert!(fit_bottom(h, by) <= to && to <= fit_top(h, by));
            let off = i64::from(to) * upem_wide - exact(h);
            if near {
                assert!(off <= 512 * upem_wide, "{h} of {size}: {off}");
                assert!(
                    off > -(513 * upem_wide + exact(band)),
                    "{h} of {size}: {off}"
                );
            }
            if takes.x && (lines.x..=lines.x + band).contains(&h) {
                assert_eq!(to, fit(lines.x, by, takes));
            }
            if takes.cap && (lines.cap..=lines.cap + band).contains(&h) {
                assert_eq!(to, fit(lines.cap, by, takes));
            }
            if (takes.x || takes.cap) && (-band..=0).contains(&h) {
                assert_eq!(to, 0);
            }
        }
    }
    for h in -upem / 2..upem + upem / 4 {
        assert!(fit_top(h, by) <= fit_top(h + 1, by));
        assert!(fit_bottom(h, by) <= fit_bottom(h + 1, by));
    }
}

#[test]
fn what_is_not_fitted() {
    let lines = |x, cap, over| Lines { x, cap, over };
    let good = lines(504, 700, 12);
    assert!(fit_lines(&good, 17 * 1024, 1000, true).is_some());
    for bad in [
        lines(0, 700, 12),
        lines(504, 700, -1),
        lines(504, 516, 12),
        lines(504, 65_537, 12),
    ] {
        assert!(fit_lines(&bad, 17 * 1024, 1000, true).is_none(), "{bad:?}");
    }
    for (size, upem) in [
        (0, 1000),
        (16_777_217, 1000),
        (17 * 1024, 0),
        (17 * 1024, 16_385),
    ] {
        assert!(
            fit_lines(&good, size, upem, true).is_none(),
            "{size} {upem}"
        );
    }
    // Capitals of more than 2^30 sub-units.
    assert!(fit_lines(&lines(504, 65_536, 12), 16_777_216, 1, true).is_none());
}

#[test]
fn every_height_of_an_i32_returns() {
    let lines = Lines {
        x: 1,
        cap: 65_536,
        over: 0,
    };
    let by = fit_lines(&lines, 16_384, 1, false).expect("admitted");
    for h in [i32::MIN, -1, 0, 1, 65_536, i32::MAX] {
        for takes in EVERY {
            assert!(fit_bottom(h, &by) <= fit(h, &by, takes));
            assert!(fit(h, &by, takes) <= fit_top(h, &by));
        }
    }
}
