//! How near words stand to the lines of a figure: the one measure the placer of the labels of
//! the ends keeps to and W018 judges by.

use tympan_kernel::{Item, Rect, Role};

/// A rectangle wide enough for the arithmetic: left, top, right, bottom.
type Area = [i64; 4];

fn area(r: Rect) -> Area {
    [r.x0, r.y0, r.x1, r.y1].map(i64::from)
}

/// What is left of `of` outside `without`: two edges of a trunk run as one line, and what a
/// label's own line covers is its own.
fn outside(of: Area, without: Area, left: &mut Vec<Area>) {
    let [x0, y0, x1, y1] = of;
    let [a, b, c, d] = without;
    if a >= x1 || c <= x0 || b >= y1 || d <= y0 {
        left.push(of);
        return;
    }
    let (top, bottom) = (y0.max(b), y1.min(d));
    for piece in [
        [x0, y0, x1, b],
        [x0, d, x1, y1],
        [x0, top, a, bottom],
        [c, top, x1, bottom],
    ] {
        let [l, t, r, u] = piece;
        if l < r && t < u {
            left.push(piece);
        }
    }
}

/// The way from the words to the line, on each axis: how far apart they stand, signed towards
/// the line, and 0 where they share the axis.
fn way(words: Area, line: Area) -> (i64, i64) {
    let [x0, y0, x1, y1] = words;
    let [a, b, c, d] = line;
    let axis = |low: i64, high: i64, from: i64, to: i64| {
        if from > high {
            from.saturating_sub(high)
        } else if low > to {
            to.saturating_sub(low)
        } else {
            0
        }
    };
    (axis(x0, x1, a, c), axis(y0, y1, b, d))
}

/// The square of the length of a way, exactly.
#[must_use]
pub fn squared((x, y): (i64, i64)) -> u128 {
    let square = |v: i64| u128::from(v.unsigned_abs()).saturating_mul(u128::from(v.unsigned_abs()));
    square(x).saturating_add(square(y))
}

/// The distance in sub-units, rounded down.
#[must_use]
pub fn distance(way: (i64, i64)) -> i64 {
    i64::try_from(squared(way).isqrt()).unwrap_or(i64::MAX)
}

/// The nearest leg, bend or head of another line.
#[derive(Clone, Copy, Debug)]
pub struct Stranger {
    /// Which item of the scene it is.
    pub item: usize,
    /// From the words to it.
    pub way: (i64, i64),
}

/// How far words stand from the lines.
#[derive(Clone, Copy, Debug)]
pub struct Near {
    /// From their own line, for words of an edge.
    pub own: Option<i64>,
    /// The nearest line that is not their own, if the figure has one.
    pub stranger: Option<Stranger>,
}

impl Near {
    /// Whether the words of an edge stand as near to another line as to their own, or nearer,
    /// so that they read as that line's.
    #[must_use]
    pub fn taken(&self) -> bool {
        matches!((self.own, self.stranger), (Some(own), Some(other)) if distance(other.way) <= own)
    }
}

/// The distances of words with the ink `ink`, of the edge `mine` of the kernel if they belong
/// to one, among the lines of `items`.
#[must_use]
pub fn near(ink: Rect, mine: Option<usize>, items: &[Item]) -> Near {
    let ink = area(ink);
    let lines = || {
        items.iter().enumerate().filter(|(_, item)| {
            matches!(item.role, Role::Segment | Role::Mark) && item.edge.is_some()
        })
    };
    let own: Vec<Area> = lines()
        .filter(|(_, line)| line.edge == mine)
        .map(|(_, line)| area(line.rect))
        .collect();
    let stranger = lines()
        .filter(|(_, line)| line.edge != mine)
        .flat_map(|(item, line)| {
            let mut pieces = vec![area(line.rect)];
            for &shared in &own {
                let mut left = Vec::new();
                for piece in pieces {
                    outside(piece, shared, &mut left);
                }
                pieces = left;
            }
            pieces.into_iter().map(move |piece| Stranger {
                item,
                way: way(ink, piece),
            })
        })
        .min_by_key(|s| squared(s.way));
    Near {
        own: own.iter().map(|&line| distance(way(ink, line))).min(),
        stranger,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two edges of a trunk run as one line: what they share is no other's.
    #[test]
    fn what_a_line_covers_is_taken_from_another() {
        let mut left = Vec::new();
        outside([0, 0, 10, 2], [0, 0, 6, 2], &mut left);
        assert_eq!(left, [[6, 0, 10, 2]]);
        left.clear();
        outside([0, 0, 10, 2], [0, 0, 10, 2], &mut left);
        assert!(left.is_empty());
        outside([0, 0, 10, 2], [20, 0, 30, 2], &mut left);
        assert_eq!(left, [[0, 0, 10, 2]]);
    }
}
