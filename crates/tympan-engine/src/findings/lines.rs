//! What the lines of edges meet, and routes that do not hold together.

use super::*;

/// The findings about the lines of edges.
pub(super) struct Lines<'r, 'a> {
    pub(super) run: &'r Run<'a>,
}

impl Lines<'_, '_> {
    /// Whether the item is a rounded corner: a mark that stands for the line itself.
    fn is_bend(&self, index: usize) -> bool {
        self.run
            .item(index)
            .is_some_and(|item| item.role == Role::Mark)
            && matches!(self.run.reference(index), Some(ItemRef::Edge(_)))
    }

    /// "leg 2 of 3 (horizontal) of edge[1] ('a' to 'b')", a bend of it, or the arrowhead.
    pub(super) fn painted(&self, index: usize, party: &Party) -> Option<String> {
        let item = self.run.item(index)?;
        match item.role {
            Role::Segment => {
                let (leg, count) = self.run.leg(index)?;
                let way = if horizontal(item.rect) {
                    "horizontal"
                } else {
                    "vertical"
                };
                Some(format!("leg {leg} of {count} ({way}) of {}", party.name))
            }
            Role::Mark if self.is_bend(index) => Some(format!("a bend of {}", party.name)),
            Role::Mark => Some(party.name.clone()),
            Role::Curve => Some(format!("the curve of {}", party.name)),
            Role::Box | Role::Label => None,
        }
    }

    /// A line or arrowhead that meets something it must not: G006 and G008.
    pub(super) fn meets(&self, finding: Finding, verb: &str) -> Option<Diagnostic> {
        let second = finding.b?;
        let item = self.run.item(finding.a)?;
        if self.holds_an_end(second, self.run.edge_at(finding.a)?) {
            return self.runs_along(finding, second);
        }
        let ink = item.rect;
        let hit = room(self.run.item(second)?);
        let common = geom::intersection(ink, hit);
        let least = least_between(finding, ink, hit);
        let edge = Party::at_index(self.run, finding.a, Cause::Route)?;
        let other = Party::at_index(self.run, second, Cause::Obstacle)?;
        let ends = self.run.edge_at(finding.a)?;
        let own = if second == ends.from {
            "its own source "
        } else if second == ends.to {
            "its own target "
        } else {
            ""
        };
        // A leg clears what it crosses by moving at right angles to itself; a bend or an
        // arrowhead may go any way.
        let [left, right, up, down] = ways_past(ink, hit).map(|way| way.saturating_add(least));
        let segment = item.role == Role::Segment;
        let sideways = !segment || !horizontal(ink);
        let vertically = !segment || horizontal(ink);
        let mut ways = Vec::new();
        if sideways {
            ways.push(format!("{} to the left", units(left)));
            ways.push(format!("{} to the right", units(right)));
        }
        if vertically {
            ways.push(format!("{} upwards", units(up)));
            ways.push(format!("{} downwards", units(down)));
        }
        let other_name = if self.run.reference(second) == Some(&own_label(&edge.item)) {
            format!("its own label {}", other.quoted)
        } else {
            format!("{own}{}", other.name)
        };
        let met = match (common, nearness(ink, hit)) {
            (Some(common), _) => format!("{verb} {other_name} in a {}", area(common)),
            (None, Some(apart)) => format!("comes within {apart} of {other_name}"),
            (None, None) => format!("touches {other_name}"),
        };
        let keep = if least > 0 {
            format!(" (keeping {} from it)", units(least))
        } else {
            String::new()
        };
        let message = format!(
            "{} {met}, and to clear it{keep} the {} would have to move {}{}",
            self.painted(finding.a, &edge)?,
            if segment {
                "leg"
            } else if self.is_bend(finding.a) {
                "bend"
            } else {
                "arrowhead"
            },
            ways.join(" or "),
            set_here(&[&edge, &other])
        );
        let mut diagnostic = self.run.diagnostic(finding, &message, &[&edge, &other]);
        let m = &mut diagnostic.measurements;
        // What the two share, and how far one has to move on each axis alone to be clear.
        m.set("overlap_x", Units(common.map_or(0, geom::width)));
        m.set("overlap_y", Units(common.map_or(0, geom::height)));
        if sideways {
            m.set("past_left", Units(left));
            m.set("past_right", Units(right));
        }
        if vertically {
            m.set("past_top", Units(up));
            m.set("past_bottom", Units(down));
        }
        Some(diagnostic)
    }

    /// Whether box `outer` is around either box of an edge.
    fn holds_an_end(&self, outer: usize, edge: Edge) -> bool {
        [edge.from, edge.to].into_iter().any(|end| {
            std::iter::successors(self.run.item(end).and_then(|item| item.parent), |&p| {
                self.run.item(p).and_then(|item| item.parent)
            })
            .any(|p| p == outer)
        })
    }

    /// G006 for a box the route belongs in: a leg lies along its border.
    fn runs_along(&self, finding: Finding, second: usize) -> Option<Diagnostic> {
        let edge = Party::at_index(self.run, finding.a, Cause::Route)?;
        let other = Party::at_index(self.run, second, Cause::Obstacle)?;
        let level = horizontal(self.run.item(finding.a)?.rect);
        let (amount, way) = if level {
            (finding.dy, "vertically")
        } else {
            (finding.dx, "horizontally")
        };
        let message = format!(
            "{} runs along the border of its container, {}, which it may only cross, and to clear it the leg \
             would have to move {} {way}{}",
            self.painted(finding.a, &edge)?,
            other.name,
            units(amount),
            set_here(&[&edge, &other])
        );
        let mut diagnostic = self.run.diagnostic(finding, &message, &[&edge, &other]);
        let name = if level { "clear_y" } else { "clear_x" };
        diagnostic.measurements.set(name, Units(amount));
        Some(diagnostic)
    }

    pub(super) fn overlap(&self, finding: Finding) -> Option<Diagnostic> {
        let second = finding.b?;
        let a = self.run.item(finding.a)?;
        let b = self.run.item(second)?;
        let common = geom::intersection(a.rect, b.rect);
        let least = least_between(finding, a.rect, b.rect);
        let first = Party::at_index(self.run, finding.a, Cause::Route)?;
        let other = Party::at_index(self.run, second, Cause::Route)?;
        let both_legs = a.role == Role::Segment && b.role == Role::Segment;
        let level = both_legs && horizontal(a.rect) && horizontal(b.rect);
        let upright = both_legs && !horizontal(a.rect) && !horizontal(b.rect);
        // Two parallel legs: the way they run, how far side by side, and what is between them.
        let side_by_side = if level {
            let along = geom::gap_x(a.rect, b.rect).saturating_neg();
            Some(("horizontally", along, geom::gap_y(a.rect, b.rect)))
        } else if upright {
            let along = geom::gap_y(a.rect, b.rect).saturating_neg();
            Some(("vertically", along, geom::gap_x(a.rect, b.rect)))
        } else {
            None
        };
        let state = match (common, side_by_side) {
            (Some(common), _) if level => format!(
                "run along each other horizontally for {}",
                units(geom::width(common))
            ),
            (Some(common), _) if upright => format!(
                "run along each other vertically for {}",
                units(geom::height(common))
            ),
            (Some(common), _) => format!(
                "touch other than in a clean crossing, in a {}",
                area(common)
            ),
            (None, Some((way, along, between))) if along > 0 => {
                let between = if between > 0 {
                    format!("only {} apart", plural(between, down(between)))
                } else {
                    "with nothing between them".to_owned()
                };
                format!("run side by side {way} for {}, {between}", units(along))
            }
            (None, _) => match nearness(a.rect, b.rect) {
                Some(apart) => format!("come within {apart} of each other"),
                None => "touch".to_owned(),
            },
        };
        // Legs side by side part across their length; anything else along either axis.
        let [across, downwards] = way_out(b.rect, a.rect, least);
        let part = match side_by_side {
            Some((_, along, _)) if along > 0 && level => {
                format!("{} {}", units(downwards.0), downwards.1)
            }
            Some((_, along, _)) if along > 0 => format!("{} {}", units(across.0), across.1),
            _ => moves([across, downwards]),
        };
        let message = format!(
            "{} and {} {state}, and to part them the second would have to move {part}{}",
            self.painted(finding.a, &first)?,
            self.painted(second, &other)?,
            set_here(&[&first, &other])
        );
        let mut diagnostic = self.run.diagnostic(finding, &message, &[&first, &other]);
        let m = &mut diagnostic.measurements;
        m.set("overlap_x", Units(common.map_or(0, geom::width)));
        m.set("overlap_y", Units(common.map_or(0, geom::height)));
        m.set("clear_x", Units(finding.dx));
        m.set("clear_y", Units(finding.dy));
        Some(diagnostic)
    }

    pub(super) fn route_broken(&self, finding: Finding) -> Option<Diagnostic> {
        let item = self.run.item(finding.a)?;
        let edge = Party::at_index(self.run, finding.a, Cause::Route)?;
        let what = self.painted(finding.a, &edge)?;
        let Some(second) = finding.b else {
            // Only a mark is reported alone.
            if item.role != Role::Mark {
                return None;
            }
            let message = format!("{what} touches no leg of its route{}", set_here(&[&edge]));
            return Some(self.run.diagnostic(finding, &message, &[&edge]));
        };
        if item.role == Role::Mark {
            let other = self.run.item(second)?;
            let state = match other.role {
                Role::Segment => {
                    let (leg, _) = self.run.leg(second)?;
                    match geom::intersection(item.rect, other.rect) {
                        Some(common) => {
                            format!("runs into leg {leg} of its own route in a {}", area(common))
                        }
                        None => format!("touches leg {leg} of its own route"),
                    }
                }
                Role::Mark => match geom::intersection(item.rect, other.rect) {
                    Some(common) => format!(
                        "runs into a bend or mark of its own route in a {}",
                        area(common)
                    ),
                    None => "touches a bend or mark of its own route".to_owned(),
                },
                Role::Box | Role::Label | Role::Curve => return None,
            };
            let message = format!("{what} {state}{}", set_here(&[&edge]));
            let mut diagnostic = self.run.diagnostic(finding, &message, &[&edge]);
            diagnostic.measurements.set("overlap_x", Units(finding.dx));
            diagnostic.measurements.set("overlap_y", Units(finding.dy));
            return Some(diagnostic);
        }
        if item.role != Role::Segment {
            return None;
        }
        let other = self.run.item(second)?;
        match other.role {
            Role::Segment => {
                let (leg, _) = self.run.leg(second)?;
                let (gap_x, gap_y) = (
                    geom::gap_x(item.rect, other.rect).max(0),
                    geom::gap_y(item.rect, other.rect).max(0),
                );
                let common = geom::intersection(item.rect, other.rect);
                let next = second == finding.a.saturating_add(1);
                let state = match common {
                    Some(common) if !next => format!(
                        "meets leg {leg} of the same route again in a {}, so the route crosses \
                         itself or doubles back",
                        area(common)
                    ),
                    Some(_) => format!("does not turn into leg {leg} at a clean corner"),
                    None if gap_x > 0 || gap_y > 0 => format!(
                        "does not reach leg {leg}: there are {} between them",
                        gaps(gap_x, gap_y)
                    ),
                    None => format!("touches leg {leg} without turning into it"),
                };
                let message = format!("{what} {state}{}", set_here(&[&edge]));
                let mut diagnostic = self.run.diagnostic(finding, &message, &[&edge]);
                let m = &mut diagnostic.measurements;
                if next {
                    m.set("gap_x", Units(gap_x));
                    m.set("gap_y", Units(gap_y));
                } else {
                    m.set("overlap_x", Units(finding.dx));
                    m.set("overlap_y", Units(finding.dy));
                }
                Some(diagnostic)
            }
            Role::Box => {
                let ends = self.run.edge_at(finding.a)?;
                let (leg, count) = self.run.leg(finding.a)?;
                let (verb, end) = if leg == 1 && second == ends.from {
                    ("start on", "its source")
                } else if leg == count && second == ends.to {
                    ("end on", "its target")
                } else {
                    return None;
                };
                let target = Party::at_index(self.run, second, Cause::Obstacle)?;
                let gap_x = geom::gap_x(item.rect, other.rect).max(0);
                let gap_y = geom::gap_y(item.rect, other.rect).max(0);
                let state = if gap_x > 0 || gap_y > 0 {
                    format!(": there are {} between them", gaps(gap_x, gap_y))
                } else if let Some(common) = geom::intersection(item.rect, other.rect) {
                    format!(": it runs into the box by a {}", area(common))
                } else {
                    ": it touches the box but not squarely on a side".to_owned()
                };
                let message = format!(
                    "{what} does not {verb} {end} {}{state}{}",
                    target.name,
                    set_here(&[&edge, &target])
                );
                let mut diagnostic = self.run.diagnostic(finding, &message, &[&edge, &target]);
                diagnostic.measurements.set("gap_x", Units(gap_x));
                diagnostic.measurements.set("gap_y", Units(gap_y));
                Some(diagnostic)
            }
            Role::Label | Role::Mark | Role::Curve => None,
        }
    }
}
