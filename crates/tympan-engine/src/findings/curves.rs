//! What a line that does not follow the axes meets, and where a line and a drawn outline part.
//!
//! The kernel gives no amounts for these: the move that clears a curve needs division, and the
//! author steers a curve by its ends and its boxes, not by a distance.

use super::*;

impl Run<'_> {
    /// The finding of a rule for curves and outlines.
    pub(super) fn curved(&self, finding: Finding) -> Option<Diagnostic> {
        let first = Party::at_index(self, finding.a, Cause::Route)?;
        let second = match finding.b {
            Some(b) => Some(Party::at_index(self, b, Cause::Obstacle)?),
            None => None,
        };
        let line = format!("the curve of {}", first.name);
        let other = second.as_ref().map_or(String::new(), |p| p.name.clone());
        let message = match finding.rule {
            Rule::CurveThroughBox => {
                Joins { run: self }.onto_box(finding.a, finding.b?, &line, &other)
            }
            Rule::CurveOverRoute => {
                let index = finding.b?;
                let route = Lines { run: self }.painted(index, second.as_ref()?)?;
                format!("{line} runs along {route} and does not cross it at 30 degrees or more")
            }
            Rule::CurveOverLabel => format!("{line} comes within 1 unit of {other}"),
            Rule::CurvesMeet => format!(
                "{line} and the curve of {other} run into each other: they do not cross at 30 \
                 degrees or more all along, nor part near a port they share"
            ),
            Rule::RouteOffOutline => format!(
                "the line of {} stops at the rectangle of {other}, short of the outline that is \
                 drawn",
                first.name
            ),
            Rule::CurveBroken => Joins { run: self }.broken(finding.a, &line),
            Rule::ShapeOverflow => format!(
                "the outline of {} runs through the room for its own contents, so the box is \
                 too small for its shape",
                first.name
            ),
            Rule::OutsideCanvas
            | Rule::OutsideParent
            | Rule::BoxOverlap
            | Rule::LabelOverflow
            | Rule::LabelCollision
            | Rule::EdgeThroughBox
            | Rule::EdgeOverlap
            | Rule::EdgeOverLabel
            | Rule::RouteBroken
            | Rule::StrokeOutsideCanvas
            | Rule::StrokeOutsideParent
            | Rule::LabelOnStroke
            | Rule::StrokeThroughBox
            | Rule::StrokeBroken
            | Rule::UnusedAllow => return None,
        };
        let mut parties = vec![&first];
        parties.extend(second.as_ref());
        let message = format!("{message}{}", set_here(&parties));
        Some(self.diagnostic(finding, &message, &parties))
    }
}

/// What a curve joins, and how a message says so.
struct Joins<'r, 'a> {
    run: &'r Run<'a>,
}

impl Joins<'_, '_> {
    /// The two items a curve joins, from its own item.
    fn curve_ends(&self, item: usize) -> Option<[usize; 2]> {
        let curves = &self.run.scene.curved.curves;
        curves
            .iter()
            .find(|c| c.item == item)
            .map(|c| [c.from, c.to])
    }

    /// Whether box `outer` holds item `inner`, at any depth.
    fn is_around(&self, outer: usize, inner: usize) -> bool {
        let up = |i: usize| self.run.item(i).and_then(|item| item.parent);
        std::iter::successors(up(inner), |&i| up(i)).any(|i| i == outer)
    }

    /// G006, by what box `b` is to the line: one it joins from outside, one it goes into, one round
    /// an end of it, or none of these.
    fn onto_box(&self, item: usize, b: usize, line: &str, other: &str) -> String {
        let ends = self.curve_ends(item).unwrap_or([item; 2]);
        let around = ends.iter().any(|&end| self.is_around(b, end));
        match (ends.contains(&b), around) {
            (true, false) => format!(
                "{line} comes back to {other}, which it joins: past the piece that meets the box \
                 it has to stay clear of it, and another port may do that"
            ),
            (true, true) => format!(
                "{line} goes from {other} to something in it, and comes onto its border or out of \
                 it on the way"
            ),
            (false, true) => format!(
                "{line} runs along the border of its container, {other}, which it may only cross, \
                 at 30 degrees or more"
            ),
            (false, false) => {
                format!("{line} comes within 1 unit of {other}, which it does not join")
            }
        }
    }

    fn broken(&self, item: usize, line: &str) -> String {
        let ends = self.curve_ends(item);
        let named = |i: usize| {
            self.run
                .reference(i)
                .map(|what| format!("'{}'", self.run.figure.report_id(what)))
        };
        let ends: Vec<String> = ends.into_iter().flatten().filter_map(named).collect();
        format!(
            "{line} does not join {}: it has to leave each outline outward, in one piece, and \
             may not run back over its own arrowhead",
            listed(&ends)
        )
    }
}
