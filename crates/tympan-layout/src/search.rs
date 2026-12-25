//! The path search of [`tympan_model::path`], with the answers it remembers.

use std::cell::RefCell;
use std::collections::BTreeMap;

pub(crate) use tympan_model::path::{Costs, Ground, Point, Wanted, corners, enters, path};

/// All that a search reads.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Asked {
    pub ground: Ground,
    pub xs: Vec<i64>,
    pub ys: Vec<i64>,
    pub measures: (Vec<i64>, Vec<i64>),
    pub wanted: Wanted,
}

/// How many answers are kept: twice what the gallery's busiest figure asks. A figure near the
/// routing limit would otherwise hold hundreds of megabytes of them.
const REMEMBERED: usize = 4096;

/// What [`path`] found, by all that it read. Routing tries one arrangement after another and
/// asks most searches again unchanged: three in four on a figure of many routes ([#240]).
/// Looked up, never walked, so its order shows nowhere.
///
/// [#240]: https://github.com/tympan-dev/tympan/issues/240
#[derive(Default)]
pub(crate) struct Memo(RefCell<BTreeMap<Asked, Found>>);

/// The corners of a path and its cost, where there is one.
type Found = Option<(Vec<Point>, i64)>;

impl Memo {
    /// [`path`] of what is `asked`, searched for only the first time, while there is room to
    /// remember it.
    pub(crate) fn path(&self, asked: Asked) -> Found {
        if let Some(found) = self.0.borrow().get(&asked) {
            return found.clone();
        }
        let (mx, my) = &asked.measures;
        let found = path(&asked.ground, &asked.xs, &asked.ys, (mx, my), &asked.wanted);
        let mut kept = self.0.borrow_mut();
        if kept.len() < REMEMBERED {
            kept.insert(asked, found.clone());
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XS: &[i64] = &[0, 5, 25, 30];
    const YS: &[i64] = &[0, 8];

    fn wanted(start: Point, goal: Point) -> Wanted {
        Wanted {
            start,
            start_heading: 0,
            goal,
            goal_heading: 0,
            via: None,
        }
    }

    /// An answer remembered is the one searched for, and only for the same question.
    #[test]
    fn what_is_remembered_is_what_would_be_found() {
        let memo = Memo::default();
        let asked = |routes: Vec<(Point, Point)>| Asked {
            ground: Ground {
                routes,
                near: 1,
                ..Ground::default()
            },
            xs: XS.to_vec(),
            ys: YS.to_vec(),
            measures: (XS.to_vec(), YS.to_vec()),
            wanted: wanted((0, 0), (30, 0)),
        };
        let straight = memo.path(asked(Vec::new()));
        let kept_off = memo.path(asked(vec![((10, 0), (20, 0))]));
        assert_eq!(straight.as_ref().map(|f| f.0.len()), Some(2));
        assert_ne!(straight, kept_off);
        assert_eq!(memo.path(asked(Vec::new())), straight);
        assert_eq!(memo.path(asked(vec![((10, 0), (20, 0))])), kept_off);
    }
}
