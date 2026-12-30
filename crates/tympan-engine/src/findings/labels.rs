//! Labels too big for their room, or in the way of one another.

use super::*;

/// The findings about labels.
pub(super) struct Labels<'r, 'a> {
    pub(super) run: &'r Run<'a>,
}

impl Labels<'_, '_> {
    pub(super) fn overflow(&self, finding: Finding) -> Option<Diagnostic> {
        let item = self.run.item(finding.a)?;
        if item.role != Role::Label {
            return None;
        }
        let out = excess(item.slot, item.rect);
        let label = Party::at_index(self.run, finding.a, Cause::Obstacle)?;
        let (ink_w, ink_h) = (geom::width(item.rect), geom::height(item.rect));
        let (slot_w, slot_h) = (geom::width(item.slot), geom::height(item.slot));
        let wider = ink_w.saturating_sub(slot_w);
        let taller = ink_h.saturating_sub(slot_h);
        let owner = Party::owner_size(self.run, &label.item, wider > 0, taller > 0);
        let mut larger = Vec::new();
        if wider > 0 {
            larger.push(format!("{} wider", units(wider)));
        }
        if taller > 0 {
            larger.push(format!("{} taller", units(taller)));
        }
        let fit = if larger.is_empty() {
            "is out of place in".to_owned()
        } else {
            format!("is {} than", listed(&larger))
        };
        let parties: Vec<&Party> = owner.iter().chain([&label]).collect();
        let room = if slot_w <= 0 || slot_h <= 0 {
            let none = match (slot_w <= 0, slot_h <= 0) {
                (true, false) => "no width",
                (false, true) => "no height",
                _ => "no room",
            };
            format!(
                "is {} x {} units and is left {none}: it",
                up(ink_w),
                up(ink_h)
            )
        } else {
            format!(
                "{fit} the room reserved for it ({} x {} against {} x {}) and",
                up(ink_w),
                up(ink_h),
                down(slot_w),
                down(slot_h)
            )
        };
        let message = format!(
            "{} {room} sticks out by {}{}",
            label.name,
            sides(out)?,
            set_here(&parties)
        );
        let mut diagnostic = self.run.diagnostic(finding, &message, &parties);
        let m = &mut diagnostic.measurements;
        m.set("ink_width", Units(ink_w));
        m.set("slot_width", Units(slot_w));
        m.set("ink_height", Units(ink_h));
        m.set("slot_height", Units(slot_h));
        record_sides(&mut diagnostic, finding, out);
        Some(diagnostic)
    }

    pub(super) fn collision(&self, finding: Finding) -> Option<Diagnostic> {
        let second = finding.b?;
        let a = room(self.run.item(finding.a)?);
        let b = room(self.run.item(second)?);
        let common = geom::intersection(a, b)?;
        let label = Party::at_index(self.run, finding.a, Cause::Obstacle)?;
        let other = Party::at_index(self.run, second, Cause::Obstacle)?;
        let message = format!(
            "{} overlaps {} ({} the label) in a {}, and to clear it {} would have to move {}{}",
            label.name,
            other.name,
            direction(a, b),
            area(common),
            if self.run.item(second)?.role == Role::Label {
                "the first label"
            } else {
                "the label"
            },
            moves(way_out(a, b, 0)),
            set_here(&[&label, &other])
        );
        let mut diagnostic = self.run.diagnostic(finding, &message, &[&label, &other]);
        diagnostic.measurements.set("overlap_x", Units(finding.dx));
        diagnostic.measurements.set("overlap_y", Units(finding.dy));
        Some(diagnostic)
    }
}
