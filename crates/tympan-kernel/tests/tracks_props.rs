//! `size_tracks` against its statement (T4), for every layout of up to three tracks drawn from
//! a few sizes, negative ones included, and every list of up to three gaps.

use tympan_kernel::tracks::{Placed, Track, TrackError, size_tracks};

const SIZES: [i32; 4] = [-1, 0, 2, 5];
const GAPS: [i32; 3] = [-1, 0, 3];

/// Every list of at most three of `items`.
fn lists<T: Copy>(items: &[T]) -> Vec<Vec<T>> {
    let mut all = vec![Vec::new()];
    let mut from = 0;
    for _ in 0..3 {
        let to = all.len();
        for k in from..to {
            for &item in items {
                let mut longer = all[k].clone();
                longer.push(item);
                all.push(longer);
            }
        }
        from = to;
    }
    all
}

fn every_track() -> Vec<Track> {
    let mut all = Vec::new();
    for content in SIZES {
        all.push(Track {
            content,
            fixed: None,
        });
        for size in SIZES {
            all.push(Track {
                content,
                fixed: Some(size),
            });
        }
    }
    all
}

fn sound(track: Track) -> bool {
    track.content >= 0 && track.fixed.is_none_or(|f| f >= 0 && f >= track.content)
}

fn check_placed(origin: i32, tracks: &[Track], gaps: &[i32], placed: &[Placed]) {
    assert_eq!(placed.len(), tracks.len());
    let mut end = origin;
    let mut sum = 0;
    for (i, (p, track)) in placed.iter().zip(tracks).enumerate() {
        let gap = if i == 0 { 0 } else { gaps[i - 1] };
        let size = track.fixed.unwrap_or(track.content);
        assert_eq!(p.start - end, gap, "{tracks:?} {gaps:?}");
        assert_eq!(p.end - p.start, size, "{tracks:?} {gaps:?}");
        assert!(p.start >= end && p.end >= p.start && size >= track.content);
        end = p.end;
        sum += gap + size;
    }
    assert_eq!(end - origin, sum, "{tracks:?} {gaps:?}");
}

#[test]
fn every_small_layout() {
    let gap_lists = lists(&GAPS);
    let origin = -7;
    for tracks in lists(&every_track()) {
        for gaps in &gap_lists {
            let counted = gaps.len() == tracks.len().saturating_sub(1);
            let valid = counted && tracks.iter().all(|&t| sound(t)) && gaps.iter().all(|&g| g >= 0);
            match size_tracks(origin, &tracks, gaps) {
                Ok(placed) => {
                    assert!(valid, "{tracks:?} {gaps:?}");
                    check_placed(origin, &tracks, gaps, &placed);
                }
                Err(error) => {
                    assert!(!valid, "{tracks:?} {gaps:?} {error:?}");
                    check_error(&tracks, gaps, error);
                }
            }
        }
    }
}

/// The error names a fault that is really there.
fn check_error(tracks: &[Track], gaps: &[i32], error: TrackError) {
    match error {
        TrackError::Misfit {
            track,
            content,
            fixed,
        } => {
            assert_eq!(
                tracks[track],
                Track {
                    content,
                    fixed: Some(fixed)
                }
            );
            assert!(0 <= fixed && fixed < content);
        }
        TrackError::NegativeContent { track } => assert!(tracks[track].content < 0),
        TrackError::NegativeFixed { track } => assert!(tracks[track].fixed.is_some_and(|f| f < 0)),
        TrackError::NegativeGap { gap } => assert!(gaps[gap] < 0),
        TrackError::GapCount => assert_ne!(gaps.len(), tracks.len().saturating_sub(1)),
        TrackError::TooLarge => panic!("no small layout is too large: {tracks:?} {gaps:?}"),
    }
}
