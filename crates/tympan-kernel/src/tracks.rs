//! Track sizing: the offsets of the rows or the columns of a grid.
//!
//! A track fits its content unless it is given a fixed size, and consecutive tracks are
//! separated by exactly their gap. A fixed size smaller than the content is an error, never a
//! silent clip. Negative content, fixed sizes and gaps are refused, so the tracks are ordered and
//! disjoint. Every offset returned is an admitted coordinate (magnitude at most
//! [`COORD_LIMIT`]).

use alloc::vec::Vec;

use crate::COORD_LIMIT;

/// One row or column to be sized.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Track {
    /// The room the content needs, at least zero.
    pub content: i32,
    /// The size the author fixed, at least `content`; `None` to fit the content.
    pub fixed: Option<i32>,
}

/// Where one track landed, `[start, end)`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Placed {
    /// The near offset.
    pub start: i32,
    /// The far offset, at least `start`.
    pub end: i32,
}

/// Why tracks could not be sized. Indexes count from zero.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrackError {
    /// The fixed size of a track cannot hold its content.
    Misfit {
        /// The track.
        track: usize,
        /// The room its content needs.
        content: i32,
        /// The size it was given.
        fixed: i32,
    },
    /// A track has negative content.
    NegativeContent {
        /// The track.
        track: usize,
    },
    /// A track has a negative fixed size.
    NegativeFixed {
        /// The track.
        track: usize,
    },
    /// A gap is negative.
    NegativeGap {
        /// The gap; gap `i` follows track `i`.
        gap: usize,
    },
    /// There is not exactly one gap between each pair of neighbouring tracks.
    GapCount,
    /// The origin or an offset is beyond [`COORD_LIMIT`].
    TooLarge,
}

/// Places `rows` one after another from `origin`, with `gaps[i]` between tracks `i` and
/// `i + 1`. Track `i` has its fixed size when it has one, and its content size otherwise.
///
/// # Errors
///
/// [`TrackError::TooLarge`] for an origin out of range and then [`TrackError::GapCount`] for
/// the wrong number of gaps; otherwise the first fault in order along the axis.
pub fn size_tracks(origin: i32, rows: &[Track], gaps: &[i32]) -> Result<Vec<Placed>, TrackError> {
    let above = origin >= -COORD_LIMIT;
    let below = origin <= COORD_LIMIT;
    if !(above && below) {
        return Err(TrackError::TooLarge);
    }
    if gaps.len() != rows.len().saturating_sub(1) {
        return Err(TrackError::GapCount);
    }
    place_all(origin, rows, gaps)
}

fn place_all(origin: i32, rows: &[Track], gaps: &[i32]) -> Result<Vec<Placed>, TrackError> {
    let mut placed = Vec::new();
    let mut cursor = origin;
    let mut i: usize = 0;
    while i < rows.len() {
        if let Some(track) = rows.get(i) {
            let next = place(cursor, i, *track, gaps)?;
            cursor = next.end;
            placed.push(next);
        }
        i = i.saturating_add(1);
    }
    Ok(placed)
}

/// Places track `i` after `cursor`, the far offset of the track before it.
fn place(cursor: i32, i: usize, track: Track, gaps: &[i32]) -> Result<Placed, TrackError> {
    let start = start_of(cursor, i, gaps)?;
    let size = size_of_track(i, track)?;
    let far = advance(start, size)?;
    Ok(Placed { start, end: far })
}

/// The near offset of track `i`: the first track starts at `cursor`, the others one gap on.
fn start_of(cursor: i32, i: usize, gaps: &[i32]) -> Result<i32, TrackError> {
    match i.checked_sub(1) {
        Some(before) => match gaps.get(before) {
            Some(gap) => {
                if *gap < 0 {
                    Err(TrackError::NegativeGap { gap: before })
                } else {
                    advance(cursor, *gap)
                }
            }
            None => Err(TrackError::GapCount),
        },
        None => Ok(cursor),
    }
}

/// The size track `i` takes.
fn size_of_track(i: usize, track: Track) -> Result<i32, TrackError> {
    if track.content < 0 {
        return Err(TrackError::NegativeContent { track: i });
    }
    match track.fixed {
        Some(fixed) => {
            if fixed < 0 {
                Err(TrackError::NegativeFixed { track: i })
            } else if fixed < track.content {
                Err(TrackError::Misfit {
                    track: i,
                    content: track.content,
                    fixed,
                })
            } else {
                Ok(fixed)
            }
        }
        None => Ok(track.content),
    }
}

/// `from + by`, refused when it passes [`COORD_LIMIT`].
fn advance(from: i32, by: i32) -> Result<i32, TrackError> {
    match from.checked_add(by) {
        Some(to) => {
            if to <= COORD_LIMIT {
                Ok(to)
            } else {
                Err(TrackError::TooLarge)
            }
        }
        None => Err(TrackError::TooLarge),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn fit(content: i32) -> Track {
        Track {
            content,
            fixed: None,
        }
    }

    fn fixed(content: i32, size: i32) -> Track {
        Track {
            content,
            fixed: Some(size),
        }
    }

    fn at(start: i32, end: i32) -> Placed {
        Placed { start, end }
    }

    #[test]
    fn no_tracks_and_one_track() {
        assert_eq!(size_tracks(5, &[], &[]), Ok(vec![]));
        assert_eq!(size_tracks(5, &[fit(10)], &[]), Ok(vec![at(5, 15)]));
        assert_eq!(size_tracks(-5, &[fit(0)], &[]), Ok(vec![at(-5, -5)]));
    }

    #[test]
    fn tracks_fit_their_content_or_take_their_fixed_size() {
        assert_eq!(
            size_tracks(2, &[fit(10), fixed(3, 8), fixed(4, 4)], &[1, 0]),
            Ok(vec![at(2, 12), at(13, 21), at(21, 25)])
        );
    }

    #[test]
    fn a_fixed_size_below_the_content_is_a_misfit() {
        assert_eq!(
            size_tracks(0, &[fit(1), fixed(9, 8)], &[1]),
            Err(TrackError::Misfit {
                track: 1,
                content: 9,
                fixed: 8
            })
        );
    }

    #[test]
    fn negative_sizes_and_gaps_are_refused() {
        assert_eq!(
            size_tracks(0, &[fit(1), fit(-1)], &[0]),
            Err(TrackError::NegativeContent { track: 1 })
        );
        assert_eq!(
            size_tracks(0, &[fixed(0, -1)], &[]),
            Err(TrackError::NegativeFixed { track: 0 })
        );
        assert_eq!(
            size_tracks(0, &[fit(1), fit(1), fit(1)], &[0, -1]),
            Err(TrackError::NegativeGap { gap: 1 })
        );
        // the first fault along the axis is the one named
        assert_eq!(
            size_tracks(0, &[fit(-1), fit(1)], &[-1]),
            Err(TrackError::NegativeContent { track: 0 })
        );
    }

    #[test]
    fn one_gap_between_each_pair() {
        assert_eq!(size_tracks(0, &[], &[0]), Err(TrackError::GapCount));
        assert_eq!(size_tracks(0, &[fit(1)], &[0]), Err(TrackError::GapCount));
        assert_eq!(
            size_tracks(0, &[fit(1), fit(1)], &[]),
            Err(TrackError::GapCount)
        );
        assert_eq!(
            size_tracks(0, &[fit(1), fit(1)], &[0, 0]),
            Err(TrackError::GapCount)
        );
    }

    #[test]
    fn offsets_stay_within_the_coordinate_limit() {
        let limit = COORD_LIMIT;
        let too_large = Err(TrackError::TooLarge);
        assert_eq!(size_tracks(limit, &[], &[]), Ok(vec![]));
        assert_eq!(size_tracks(limit + 1, &[], &[]), too_large);
        assert_eq!(size_tracks(-limit - 1, &[], &[]), too_large);
        assert_eq!(
            size_tracks(-limit, &[fit(limit), fit(limit)], &[0]),
            Ok(vec![at(-limit, 0), at(0, limit)])
        );
        assert_eq!(size_tracks(1, &[fit(limit)], &[]), too_large);
        assert_eq!(size_tracks(0, &[fit(limit), fit(0)], &[1]), too_large);
        assert_eq!(size_tracks(limit, &[fit(i32::MAX)], &[]), too_large);
        assert_eq!(
            size_tracks(limit, &[fit(0), fit(0)], &[i32::MAX]),
            too_large
        );
    }
}
