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
                format!("{line} comes within 1 unit of {other}, which it does not join")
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
            Rule::CurveBroken => self.broken(finding.a, &line),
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

    fn broken(&self, item: usize, line: &str) -> String {
        let ends = self
            .scene
            .curved
            .curves
            .iter()
            .find(|c| c.item == item)
            .map(|c| [c.from, c.to]);
        let named = |i: usize| {
            self.reference(i)
                .map(|what| format!("'{}'", self.figure.report_id(what)))
        };
        let ends: Vec<String> = ends.into_iter().flatten().filter_map(named).collect();
        format!(
            "{line} does not join {}: it has to leave each outline outward, in one piece, and \
             may not run back over its own arrowhead",
            listed(&ends)
        )
    }
}
