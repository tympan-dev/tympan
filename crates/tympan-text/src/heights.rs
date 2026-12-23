//! The lines the letters of a cut share, and which letters are moved to them ([type RFC,
//! "Fitted heights"]).
//!
//! [type RFC, "Fitted heights"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-type-on-the-grid.md#fitted-heights

use tympan_model::geom::PathCommand;
use tympan_model::text::{Glyph, Lines, Outline};

/// How far from the lowercase line a point may lie and be on it: the outlines of a variable
/// font are rounded one by one, and its letters differ by a unit or two at some weights.
const NEAR: i32 = 3;

/// The least that a round letter is taken to reach past the lowercase line.
const ROUND: i32 = 16;

/// The heights of an outline's points, on the curve and off it.
fn heights(outline: &Outline) -> impl Iterator<Item = i32> {
    outline
        .commands
        .iter()
        .flat_map(|command| match *command {
            PathCommand::MoveTo(p) | PathCommand::LineTo(p) => [Some(p), None, None],
            PathCommand::QuadTo(c, p) => [Some(c), Some(p), None],
            PathCommand::CubicTo(a, b, p) => [Some(a), Some(b), Some(p)],
            PathCommand::Close => [None, None, None],
        })
        .flatten()
        .map(|p| p.y)
}

/// The lines of a cut from the outlines of its `x`, `H` and `o`. What a font states of its own
/// heights is not asked: it need not be true of the cut in use.
pub(crate) fn lines(x: &Outline, capital: &Outline, round: &Outline) -> Option<Lines> {
    let x = heights(x).max()?;
    Some(Lines {
        x,
        cap: heights(capital).max()?,
        over: heights(round).max()?.saturating_sub(x).max(0),
    })
}

/// Whether two or more points of an outline lie on the lowercase line or as little above it as
/// a round letter reaches.
pub(crate) fn reaches(outline: &Outline, lines: &Lines) -> bool {
    let from = lines.x.saturating_sub(NEAR);
    let to = lines
        .x
        .saturating_add(lines.over.max(ROUND))
        .saturating_add(NEAR);
    heights(outline)
        .filter(|y| (from..=to).contains(y))
        .nth(1)
        .is_some()
}

/// Whether the character at `cluster` is one that stands on the lowercase line: a small letter,
/// or a colon, whose upper dot does. In a capital, a figure or another mark, a point at that
/// height is chance, such as the waist of a `B`, and moving it would bend the shape.
pub(crate) fn may_reach(text: &str, cluster: usize) -> bool {
    text.get(cluster..)
        .and_then(|rest| rest.chars().next())
        .is_some_and(|c| c.is_lowercase() || matches!(c, ':' | ';'))
}

/// Gives the glyphs of one cluster the same lines, so that an accent moves with its letter.
pub(crate) fn share(glyphs: &mut [Glyph]) {
    for cluster in glyphs.chunk_by_mut(|a, b| a.cluster == b.cluster) {
        let x = cluster.iter().any(|glyph| glyph.takes.x);
        for glyph in cluster {
            glyph.takes.x = x;
        }
    }
}
