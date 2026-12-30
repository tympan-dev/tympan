//! Sizes the author fixed that do not hold what is in them.

use tympan_model::diag::{Code, Diagnostic, Units};
use tympan_model::id::ItemRef;

use super::sizing::{Sizer, asked};
use super::{MeasuredBox, Size, needed, written};
use crate::block::{floor_whole, sub, to_i32};

impl Sizer<'_, '_> {
    /// The size of a table: a side fixed too short for its rows is refused, and grown to them.
    pub(super) fn tabled(&mut self, b: &MeasuredBox<'_>, natural: Size) -> Size {
        let size = asked(self.demand, b.decl, natural);
        let name = &b.decl.name.value;
        for (key, fixed, has, needs) in [
            ("width", &b.decl.geometry.width, size.width, natural.width),
            (
                "height",
                &b.decl.geometry.height,
                size.height,
                natural.height,
            ),
        ] {
            let Some(fixed) = fixed.as_ref().filter(|_| has < needs) else {
                continue;
            };
            let short = sub(needs, has);
            let message = format!(
                "The {key} of '{name}' is fixed {} units short of its rows, which need {} (set \
                 here: {} = {}).",
                needed(short),
                needed(needs),
                fixed.path,
                written(has),
            );
            let mut diagnostic = Diagnostic::new(Code::G010, message);
            let item = ItemRef::Box(name.clone());
            diagnostic.subjects.push(self.measured.figure.subject(
                Some(&item),
                &fixed.path,
                fixed.span,
            ));
            let measurements = &mut diagnostic.measurements;
            measurements.set("content", Units(to_i32(needs)));
            measurements.set("fixed", Units(to_i32(has)));
            measurements.set("shortfall", Units(to_i32(short)));
            self.found.push(diagnostic);
        }
        Size {
            width: size.width.max(natural.width),
            height: size.height.max(natural.height),
        }
    }

    /// Padding the author gave a container is room its fixed size may not eat into.
    pub(super) fn padded(&mut self, b: &MeasuredBox<'_>, natural: Size) {
        let grid = b.decl.inside.container.as_ref().map(|c| &c.grid);
        let Some(padding) = grid.and_then(|g| g.padding.as_ref()) else {
            return;
        };
        let name = &b.decl.name.value;
        let sizes = [
            ("width", &b.decl.geometry.width, natural.width),
            ("height", &b.decl.geometry.height, natural.height),
        ];
        for (key, fixed, needs) in sizes {
            let Some(fixed) = fixed else { continue };
            let size = floor_whole(i64::from(fixed.value).max(0));
            let short = sub(needs, size);
            if short <= 0 {
                continue;
            }
            let message = format!(
                "The {key} of '{name}' is fixed {} units short of its grid and padding, which \
                 need {} (set here: {} = {}, {}).",
                needed(short),
                needed(needs),
                fixed.path,
                written(size),
                padding.path,
            );
            let mut diagnostic = Diagnostic::new(Code::G010, message);
            let item = ItemRef::Box(name.clone());
            diagnostic.subjects.push(self.measured.figure.subject(
                Some(&item),
                &fixed.path,
                fixed.span,
            ));
            diagnostic.subjects.push(self.measured.figure.subject(
                Some(&item),
                &padding.path,
                padding.span,
            ));
            let measurements = &mut diagnostic.measurements;
            measurements.set("content", Units(to_i32(needs)));
            measurements.set("fixed", Units(to_i32(size)));
            measurements.set("shortfall", Units(to_i32(short)));
            self.found.push(diagnostic);
        }
    }
}
