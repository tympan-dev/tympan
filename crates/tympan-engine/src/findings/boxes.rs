//! Boxes out of place: outside the canvas or their container, or on one another.

use super::*;

/// The findings about where boxes are.
pub(super) struct Boxes<'r, 'a> {
    pub(super) run: &'r Run<'a>,
}

impl Boxes<'_, '_> {
    pub(super) fn outside_canvas(&self, finding: Finding) -> Option<Diagnostic> {
        let item = self.run.item(finding.a)?;
        let canvas = self.run.scene.canvas;
        let out = excess(canvas, room(item));
        let cause = Cause::Placement {
            x: finding.dx > 0,
            y: finding.dy > 0,
        };
        let party = Party::at_index(self.run, finding.a, cause)?;
        let message = format!(
            "{} reaches outside the {} x {} canvas by {}{}",
            Lines { run: self.run }
                .painted(finding.a, &party)
                .unwrap_or_else(|| party.name.clone()),
            down(geom::width(canvas)),
            down(geom::height(canvas)),
            sides(out)?,
            set_here(&[&party])
        );
        let mut diagnostic = self.run.diagnostic(finding, &message, &[&party]);
        record_sides(&mut diagnostic, finding, out);
        diagnostic
            .measurements
            .set("canvas_width", Units(geom::width(canvas)));
        diagnostic
            .measurements
            .set("canvas_height", Units(geom::height(canvas)));
        Some(diagnostic)
    }

    pub(super) fn outside_parent(&self, finding: Finding) -> Option<Diagnostic> {
        let outer = finding.b?;
        // The parent's slot is the inside of its border.
        let container = self.run.item(outer)?;
        let out = excess(container.slot, room(self.run.item(finding.a)?));
        let reaches = if container.slot == container.rect {
            "reaches outside"
        } else {
            "reaches onto or past the border of"
        };
        let cause = Cause::Placement {
            x: finding.dx > 0,
            y: finding.dy > 0,
        };
        let mut child = Party::at_index(self.run, finding.a, cause)?;
        let mut parent = Party::at_index(self.run, outer, cause)?;
        parent.fixed_padding(self.run);
        // A box's own text moves with it: only the box's size can have pushed it out.
        if let Some(sized) =
            Party::owner_size(self.run, &child.item, finding.dx > 0, finding.dy > 0)
            && sized.item == parent.item
        {
            (child.set_here, parent) = (None, sized);
        }
        let message = format!(
            "{} {reaches} its enclosing {} by {}{}",
            child.name,
            parent.name,
            sides(out)?,
            set_here(&[&child, &parent])
        );
        let mut diagnostic = self.run.diagnostic(finding, &message, &[&child, &parent]);
        record_sides(&mut diagnostic, finding, out);
        Some(diagnostic)
    }

    pub(super) fn box_overlap(&self, finding: Finding) -> Option<Diagnostic> {
        let second = finding.b?;
        let a = self.run.item(finding.a)?.rect;
        let b = self.run.item(second)?.rect;
        let clearance = self.run.scene.clearance;
        let cause = Cause::Placement { x: true, y: true };
        let mut first = Party::at_index(self.run, finding.a, cause)?;
        let other = Party::at_index(self.run, second, cause)?;
        if first.set_here.is_none()
            && other.set_here.is_none()
            && let (ItemRef::Box(a), ItemRef::Box(b)) = (&first.item, &other.item)
        {
            let (a, b) = (a.clone(), b.clone());
            first.fixed_gap(self.run, &a, &b);
        }
        let common = geom::intersection(a, b);
        let state = match common {
            Some(common) => format!("overlap in a {}", area(common)),
            None => {
                let (gap_x, gap_y) = (geom::gap_x(a, b), geom::gap_y(a, b));
                let apart = gap_x.max(gap_y).max(0);
                if apart == 0 {
                    "touch".to_owned()
                } else {
                    format!("are only {} apart", plural(apart, down(apart)))
                }
            }
        };
        let wanted = if clearance > 0 {
            format!(" but need {} between them", units(clearance))
        } else {
            String::new()
        };
        let message = format!(
            "{} and {} {state}{wanted}, and to separate them '{}' ({} '{}') would have to move \
             {}{}",
            first.name,
            other.name,
            self.run.figure.report_id(&other.item),
            direction(a, b),
            self.run.figure.report_id(&first.item),
            moves(way_out(b, a, clearance)),
            set_here(&[&first, &other])
        );
        let mut diagnostic = self.run.diagnostic(finding, &message, &[&first, &other]);
        let m = &mut diagnostic.measurements;
        m.set("clearance", Units(clearance));
        m.set("missing_x", Units(finding.dx));
        m.set("missing_y", Units(finding.dy));
        if let Some(common) = common {
            m.set("overlap_x", Units(geom::width(common)));
            m.set("overlap_y", Units(geom::height(common)));
        }
        Some(diagnostic)
    }
}
