//! Kernel findings as diagnostics an author can act on ([diagnostics RFC, "The report"];
//! [kernel RFC, "Checker semantics"]).
//!
//! A message is one sentence that names things by the author's ids, gives exact numbers and
//! says which side is at fault where the scene tells. The subjects point at what the author
//! would edit: an override that moves or sizes an item if there is one, else its declaration.
//! Every finding gives exactly one diagnostic; one that cannot be described gives `I001`.
//!
//! [diagnostics RFC, "The report"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#the-report-tympanreportv1
//! [kernel RFC, "Checker semantics"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-kernel-and-checker.md#checker-semantics

mod boxes;
mod curves;
mod labels;
mod lines;
mod measure;
mod party;
mod phrase;
mod timed;

use boxes::Boxes;
use labels::Labels;
use lines::Lines;

use measure::{
    direction, excess, gaps, horizontal, least_between, moves, nearness, record_sides, room, sides,
    way_out, ways_past,
};
use party::{Cause, Party, own_label, set_here};
pub(crate) use phrase::number;
use phrase::{area, down, listed, plural, quoted, sentence, units, up};
pub(crate) use timed::timed;

use tympan_kernel::{Edge, Finding, Item, Rect, Role, Rule, Scene, geom};
use tympan_model::diag::{Code, Diagnostic, Subject, Units};
use tympan_model::figure::{BoxDecl, EdgeDecl, Figure, Lane, Port, PortAt, Side, TrackSpec};
use tympan_model::geom::Point;
use tympan_model::id::{ChartPart, FigurePart, ItemRef, ItemTable, KeyPart, Name, RowPart};
use tympan_model::span::{Located, Span};

/// The diagnostics of the findings of `check` on `scene`, one each and in the same order (the
/// report sorts them). `items` says what each scene item stands for.
#[must_use]
pub fn from_findings(
    findings: &[Finding],
    scene: &Scene,
    items: &ItemTable,
    figure: &Figure,
) -> Vec<Diagnostic> {
    let run = Run {
        scene,
        items,
        figure,
    };
    findings
        .iter()
        .map(|finding| {
            run.describe(*finding)
                .unwrap_or_else(|| run.undescribed(*finding))
        })
        .collect()
}

/// The code of a finding as a message writes it.
fn code_of(finding: Finding) -> Code {
    Code::of_rule(finding.rule)
}

/// What the findings are described from.
struct Run<'a> {
    scene: &'a Scene,
    items: &'a ItemTable,
    figure: &'a Figure,
}

impl Run<'_> {
    fn item(&self, index: usize) -> Option<Item> {
        self.scene.items.get(index).copied()
    }

    fn reference(&self, index: usize) -> Option<&ItemRef> {
        self.items.get(index)
    }

    fn box_decl(&self, name: &Name) -> Option<&BoxDecl> {
        self.figure.box_named(name)
    }

    /// The edge of a segment or mark.
    fn edge_at(&self, index: usize) -> Option<Edge> {
        self.scene.edges.get(self.item(index)?.edge?).copied()
    }

    /// The number of a segment in its route, from 1, and how many the route has.
    fn leg(&self, index: usize) -> Option<(usize, usize)> {
        let edge = self.edge_at(index)?;
        let n = index.checked_sub(edge.first)?;
        (n < edge.count).then_some((n.saturating_add(1), edge.count))
    }

    /// A box and everything that holds it, inside out.
    fn chain<'n>(&'n self, name: &'n Name) -> Vec<&'n Name> {
        std::iter::successors(Some(name), |n| self.figure.parent_of(n)).collect()
    }

    /// A diagnostic about these parties; those with an override come first, so that the first
    /// subject is what the author would edit.
    fn diagnostic(&self, finding: Finding, message: &str, parties: &[&Party]) -> Diagnostic {
        let mut diagnostic = Diagnostic::new(code_of(finding), sentence(message));
        let overridden = parties.iter().filter(|p| p.set_here.is_some());
        let plain = parties.iter().filter(|p| p.set_here.is_none());
        diagnostic.subjects = overridden.chain(plain).map(|p| p.subject(self)).collect();
        diagnostic
    }

    fn undescribed(&self, finding: Finding) -> Diagnostic {
        let second = finding
            .b
            .map_or_else(|| "none".to_owned(), |b| b.to_string());
        let mut diagnostic = Diagnostic::new(
            Code::I001,
            format!(
                "Tympan could not describe a {} finding (items {} and {second}), which is a bug \
                 in Tympan; the figure did not pass.",
                code_of(finding),
                finding.a
            ),
        );
        diagnostic.subjects.push(Subject {
            id: None,
            path: None,
            file: self.figure.source.name.clone(),
            location: None,
        });
        diagnostic.measurements.set("dx", Units(finding.dx));
        diagnostic.measurements.set("dy", Units(finding.dy));
        diagnostic
    }

    fn describe(&self, finding: Finding) -> Option<Diagnostic> {
        match finding.rule {
            Rule::OutsideCanvas => Boxes { run: self }.outside_canvas(finding),
            Rule::OutsideParent => Boxes { run: self }.outside_parent(finding),
            Rule::BoxOverlap => Boxes { run: self }.box_overlap(finding),
            Rule::LabelOverflow => Labels { run: self }.overflow(finding),
            Rule::LabelCollision => Labels { run: self }.collision(finding),
            Rule::EdgeThroughBox => Lines { run: self }.meets(finding, "goes through"),
            Rule::EdgeOverlap => Lines { run: self }.overlap(finding),
            Rule::EdgeOverLabel => Lines { run: self }.meets(finding, "runs through"),
            Rule::RouteBroken => Lines { run: self }.route_broken(finding),
            // Strokes are a chart's or sequence's, and their stage words what they break.
            Rule::StrokeOutsideCanvas
            | Rule::StrokeOutsideParent
            | Rule::LabelOnStroke
            | Rule::StrokeThroughBox
            | Rule::StrokeBroken => {
                if let Some(sequence) = self.figure.sequence() {
                    return tympan_sequence::stroke_finding(
                        self.figure,
                        sequence,
                        self.scene,
                        self.items,
                        finding,
                    );
                }
                if let Some(timeline) = self.figure.timeline() {
                    let what = self.items.get(finding.a)?;
                    return tympan_chart::timeline_stroke_finding(
                        self.figure,
                        timeline,
                        what,
                        finding.b?,
                    );
                }
                let group = match finding.rule {
                    Rule::LabelOnStroke | Rule::StrokeThroughBox => finding.b?,
                    Rule::StrokeOutsideCanvas | Rule::StrokeOutsideParent | Rule::StrokeBroken => {
                        finding.a
                    }
                    Rule::OutsideCanvas
                    | Rule::OutsideParent
                    | Rule::BoxOverlap
                    | Rule::LabelOverflow
                    | Rule::LabelCollision
                    | Rule::EdgeThroughBox
                    | Rule::EdgeOverlap
                    | Rule::EdgeOverLabel
                    | Rule::RouteBroken
                    | Rule::CurveThroughBox
                    | Rule::CurveOverRoute
                    | Rule::CurveOverLabel
                    | Rule::CurvesMeet
                    | Rule::RouteOffOutline
                    | Rule::CurveBroken
                    | Rule::ShapeOverflow
                    | Rule::UnusedAllow => return None,
                };
                self.figure
                    .charts()
                    .for_group(group)
                    .and_then(|(chart, local_group)| {
                        tympan_chart::stroke_finding_in_group(
                            self.figure,
                            chart,
                            self.scene,
                            self.items,
                            finding,
                            local_group,
                        )
                    })
            }
            Rule::CurveThroughBox
            | Rule::CurveOverRoute
            | Rule::CurveOverLabel
            | Rule::CurvesMeet
            | Rule::RouteOffOutline
            | Rule::CurveBroken
            | Rule::ShapeOverflow => self.curved(finding),
            Rule::UnusedAllow => self.unused_allow(finding),
        }
    }

    /// The `[[allow]]` that one of the scene's exceptions came from, matched by its rule and
    /// items, since the scene may hold several exceptions for one declaration.
    fn unused_allow(&self, finding: Finding) -> Option<Diagnostic> {
        let allow = self.scene.allows.get(finding.a)?;
        let a = self.reference(allow.a)?;
        let b = match allow.b {
            Some(b) => Some(self.reference(b)?),
            None => None,
        };
        let (n, decl) = self
            .figure
            .allows
            .geometry
            .iter()
            .enumerate()
            .find(|(_, decl)| {
                let first = &decl.first.value;
                let second = decl.second.as_ref().map(|s| &s.value);
                let straight = first == a && second == b;
                let swapped = Some(first) == b && second == Some(a);
                decl.rule.value.excuses(allow.rule) && (straight || swapped)
            })?;
        let mut named = vec![format!("'{}'", self.figure.report_id(&decl.first.value))];
        if let Some(second) = &decl.second {
            named.push(format!("'{}'", self.figure.report_id(&second.value)));
        }
        let code = Code::of_rule(allow.rule);
        let message = format!(
            "the exception allow[{n}] excuses nothing: there is no {code} finding on {}",
            listed(&named)
        );
        let mut diagnostic = Diagnostic::new(Code::A001, sentence(&message));
        diagnostic.subjects.push(self.figure.subject(
            Some(&decl.first.value),
            &format!("allow[{n}]"),
            decl.span,
        ));
        Some(diagnostic)
    }
}
