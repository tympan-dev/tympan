//! The styles of what is drawn as more than a box or an edge: tables, timelines and sequences.

use super::{TextRoles, TextStyle};

/// How a table is set: `[table]` of the kit over its text roles ([tables RFC, "What is
/// measured"]).
///
/// [tables RFC, "What is measured"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-tables-and-classes.md#what-is-measured
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TableStyle {
    /// The height of the head: an even number of whole units.
    pub head: i32,
    /// The height of a row: an even number of whole units, so that its middle is a whole one.
    pub row: i32,
    /// Between the side of the box and the words.
    pub padding: i32,
    /// Above the first row and below the last: whole units.
    pub inset: i32,
    /// Between the names and the types.
    pub column_gap: i32,
    /// Before the keys.
    pub key_gap: i32,
    /// The words of the head: the `box` role at `[table]`'s size.
    pub head_text: TextStyle,
    /// The names of the rows: the `edge` role.
    pub name_text: TextStyle,
    /// The types: the `note` role.
    pub type_text: TextStyle,
    /// The keys: the `group` role.
    pub key_text: TextStyle,
}

impl TableStyle {
    /// The built-in table over these text roles, in a kit whose lanes are `lane_pitch` apart: a
    /// row is no lower than that, so that a line may end at each of two neighbouring rows.
    #[must_use]
    pub fn standard(text: &TextRoles, lane_pitch: i32) -> TableStyle {
        let units = |n: i32| n.saturating_mul(1024);
        let set = |role: &TextStyle, size: i32| TextStyle {
            size: units(size),
            wrap_width: None,
            ..role.clone()
        };
        let pair = units(2);
        let lanes = lane_pitch
            .saturating_add(pair.saturating_sub(1))
            .div_euclid(pair)
            .saturating_mul(pair);
        TableStyle {
            head: units(34),
            row: units(26).max(lanes),
            padding: units(14),
            inset: units(6),
            column_gap: units(18),
            key_gap: units(14),
            head_text: set(&text.label, 16),
            name_text: set(&text.edge, 15),
            type_text: TextStyle {
                font: text.note.mono.unwrap_or(text.note.font),
                ..set(&text.note, 14)
            },
            // Two capitals side by side need less air than a heading of small capitals.
            key_text: TextStyle {
                tracking: text.group.tracking >> 1,
                ..set(&text.group, 11)
            },
        }
    }
}

/// How a timeline is spaced ([timelines RFC]). Lengths in sub-units.
///
/// [timelines RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-timelines.md
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TimelineStyle {
    /// How high a bar is.
    pub bar_height: i32,
    /// The least distance between two bars, and between words and a bar that is not theirs.
    pub gap: i32,
    /// Between a lane's edge and its first and last rows.
    pub inset: i32,
    /// How wide and high the diamond of a point is.
    pub diamond: i32,
    /// The radius of a bar's corners.
    pub radius: i32,
    /// Between a bar's ends and the words in it.
    pub padding: i32,
    /// The width of the line of an arrow; its head is four fifths of a diagram's.
    pub arrow: i32,
}

impl Default for TimelineStyle {
    fn default() -> TimelineStyle {
        TimelineStyle {
            bar_height: 26 * 1024,
            gap: 6 * 1024,
            inset: 8 * 1024,
            diamond: 12 * 1024,
            radius: 4 * 1024,
            padding: 6 * 1024,
            arrow: 1536,
        }
    }
}

/// How a sequence diagram is spaced ([sequence RFC, "Design and boundaries"]). A kit states it
/// in `[sequence]`; what it does not state is as [`Default`] has it.
///
/// [sequence RFC, "Design and boundaries"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-sequence.md#design-and-boundaries
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SequenceStyle {
    /// The least distance between two lifelines.
    pub gap: i32,
    /// The least distance between two participants' boxes.
    pub box_gap: i32,
    /// Between words and the lifelines on either side of them, and under the last step.
    pub margin: i32,
    /// How far a message to oneself goes out.
    pub loop_width: i32,
    /// How far it goes down.
    pub loop_height: i32,
    /// How much of its participant's line colour a lifeline has, in percent; the rest is paper.
    pub lifeline: i32,
    /// The width of an activation bar, an even number of units.
    pub bar_width: i32,
    /// Between a group's frame and the outermost lifeline it holds.
    pub frame_inset: i32,
}

impl Default for SequenceStyle {
    fn default() -> SequenceStyle {
        SequenceStyle {
            gap: 112 * 1024,
            box_gap: 28 * 1024,
            margin: 14 * 1024,
            loop_width: 30 * 1024,
            loop_height: 20 * 1024,
            lifeline: 50,
            bar_width: 10 * 1024,
            frame_inset: 14 * 1024,
        }
    }
}
