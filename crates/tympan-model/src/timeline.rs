//! A timeline as its source states it: lanes, the spans and milestones in them, and what each
//! comes after, with every date exact ([timelines RFC]). No distance is here: the stage of
//! charts measures those.
//!
//! [timelines RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-timelines.md

use crate::chart::TimeForm;
use crate::geom::Point;
use crate::id::Name;
use crate::span::{Located, Span};

/// The most lanes of one timeline.
pub const MAX_LANES: usize = 24;
/// The most spans and points of one timeline, together.
pub const MAX_ITEMS: usize = 400;
/// The most arrows of one timeline.
pub const MAX_ARROWS: usize = 400;

/// One `[chart.<id>]` with `kind = "timeline"`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Timeline {
    /// Its id.
    pub name: Located<Name>,
    /// The table's header.
    pub span: Span,
    /// A line under the figure's title.
    pub subtitle: Option<Located<String>>,
    /// Where the data is from, in a line under the chart.
    pub source: Option<Located<String>>,
    /// The lanes, top to bottom.
    pub lanes: Vec<Lane>,
    /// The spans and points, in the order written.
    pub items: Vec<Item>,
    /// Whether the positions are of dates: otherwise of numbers.
    pub dated: bool,
    /// The finest form a date is written in; `None` for numbers.
    pub finest: Option<TimeForm>,
    /// The axis, where it is stated.
    pub axis: Axis,
    /// Days that matter, drawn down all lanes.
    pub lines: Vec<Day>,
    /// Stretches of time behind all lanes.
    pub bands: Vec<Period>,
    /// Width and height of the chart box in sub-units; the default when absent.
    pub size: Option<Located<(i32, i32)>>,
}

impl Timeline {
    /// The arrows of `after`, each from the earlier item to the later, in the order of the
    /// items: an arrow's number in reports and in the scene is its place here.
    #[must_use]
    pub fn arrows(&self) -> Vec<(usize, usize)> {
        let items = self.items.iter().enumerate();
        items
            .flat_map(|(later, item)| item.after.iter().map(move |&(earlier, _)| (earlier, later)))
            .collect()
    }
}

/// One lane.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Lane {
    /// The words drawn at its left, each lane's once.
    pub name: Located<String>,
    /// A kit colour role.
    pub color: Option<Located<Name>>,
}

/// A date or a number as written, and where it stands. A position is a count of microseconds
/// from 1970 for a date and of 10^-12 for a number.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct When {
    /// The beginning of what it names.
    pub begins: i128,
    /// Its end, where the next one begins; a time of day and a number name an instant.
    pub ends: i128,
    /// As the source writes it.
    pub written: Located<String>,
}

/// What an item is in time.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Extent {
    /// From the beginning of `from` to the end of `to`.
    Span {
        /// Its first date.
        from: When,
        /// Its last.
        to: When,
    },
    /// A milestone, at the beginning of what `at` names.
    Point {
        /// Its date.
        at: When,
    },
}

/// One span or milestone.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Item {
    /// How a report names it after the chart: its `id`, or its lane and words.
    pub id: String,
    /// The `id` the source states.
    pub stated: Option<Located<Name>>,
    /// Its table.
    pub span: Span,
    /// Its lane, by its number.
    pub lane: usize,
    /// Its words; `\n` breaks them.
    pub label: Located<String>,
    /// A kit colour role; its lane's without one.
    pub color: Option<Located<Name>>,
    /// When it is.
    pub extent: Extent,
    /// The items it comes after, by their numbers, with where each is named.
    pub after: Vec<(usize, Span)>,
}

impl Item {
    /// Where it begins.
    #[must_use]
    pub fn begins(&self) -> i128 {
        match &self.extent {
            Extent::Span { from, .. } => from.begins,
            Extent::Point { at } => at.begins,
        }
    }

    /// Where it ends: a point ends where it stands.
    #[must_use]
    pub fn ends(&self) -> i128 {
        match &self.extent {
            Extent::Span { to, .. } => to.ends,
            Extent::Point { at } => at.begins,
        }
    }
}

/// The time axis as the source states it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Axis {
    /// Where it begins: the beginning of `from`.
    pub from: Option<When>,
    /// Where it ends: the end of `to`.
    pub to: Option<When>,
    /// Set under it.
    pub title: Option<Located<String>>,
}

/// A day that matters: a reference line down all lanes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Day {
    /// Where it stands.
    pub x: When,
    /// Its name.
    pub label: Option<Located<String>>,
    /// A kit colour role.
    pub color: Option<Located<Name>>,
    /// `label_offset`: moves the name from where it was placed.
    pub offset: Option<Located<Point>>,
}

/// A stretch of time behind all lanes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Period {
    /// Its first date.
    pub from: When,
    /// Its last.
    pub to: When,
    /// Its name.
    pub label: Option<Located<String>>,
    /// A kit colour role.
    pub color: Option<Located<Name>>,
}
