//! Boxes whose outline asks more than the rectangle of their words.

use tympan_kernel::scene::CANVAS_LIMIT;
use tympan_model::cloud;
use tympan_model::diag::{Code, Diagnostic, Measurements, Units};
use tympan_model::id::ItemRef;
use tympan_model::outline::BoxShape;

use super::sizing::Sizer;
use super::{MeasuredBox, Size, needed, written};
use crate::block::{add, even_up, floor_whole, half, sub, to_i32, up_whole};

impl Sizer<'_, '_> {
    /// A cloud keeps its proportion: what the author fixes or raises of one side takes the other
    /// with it, and words too long for the widest cloud are refused.
    pub(super) fn clouded(&mut self, b: &MeasuredBox<'_>, content: (i64, i64), size: Size) -> Size {
        let fixed = (&b.decl.geometry.width, &b.decl.geometry.height);
        let (width, tall) = match fixed {
            (None, None) => {
                // The least height that is not wider than a cloud gets.
                let flat = up_whole(size.height.max(cloud::size(content).1).max(
                    if b.decl.geometry.min_width.is_some() {
                        cloud::tall_for_widest(size.width)
                    } else {
                        0
                    },
                ));
                (size.width.max(cloud::width(flat, content.0)), flat)
            }
            (Some(_), None) => (size.width, floor_whole(cloud::tall_for_usual(size.width))),
            (None, Some(_)) => (
                size.width.max(cloud::width(size.height, content.0)),
                size.height,
            ),
            (Some(_), Some(_)) => (size.width, size.height),
        };
        let fits =
            cloud::holds((width, tall), content) && width <= add(cloud::widest(tall), even_up(1));
        if fits {
            return Size {
                width: up_whole(width),
                height: tall,
            };
        }
        let name = &b.decl.name.value;
        let (message, path, span) = match fixed.0.as_ref().or(fixed.1.as_ref()) {
            Some(at) => {
                let least = holding(BoxShape::Cloud, content);
                (
                    format!(
                        "'{name}' is a cloud, 1.7 to 2.6 times as wide as high, and its words do \
                         not fit one of the size it is fixed at: it needs {} by {} (set here: {} \
                         = {}).",
                        needed(least.0),
                        needed(least.1),
                        at.path,
                        written(floor_whole(i64::from(at.value).max(0))),
                    ),
                    at.path.clone(),
                    at.span,
                )
            }
            None => (
                format!(
                    "The words of '{name}' are too long for a cloud, which grows no wider than 2.6 \
                     times its height: break them into more lines."
                ),
                b.decl.label.path.clone(),
                b.decl.label.span,
            ),
        };
        let mut diagnostic = Diagnostic::new(Code::G010, message);
        let item = ItemRef::Box(name.clone());
        diagnostic
            .subjects
            .push(self.measured.figure.subject(Some(&item), &path, span));
        let measurements = &mut diagnostic.measurements;
        measurements.set("content", Units(to_i32(content.0)));
        measurements.set("fixed", Units(to_i32(width)));
        measurements.set(
            "shortfall",
            Units(to_i32(sub(width, cloud::widest(tall)).max(0))),
        );
        if fixed.0.is_some() && fixed.1.is_some() {
            needs(measurements, holding(BoxShape::Cloud, content));
        }
        self.found.push(diagnostic);
        size
    }

    /// The size of a box of a shape that asks more than its words' rectangle: a circle is as
    /// wide as high, a side the author left free grows until the outline holds the words, and
    /// a box whose fixed sides cannot hold them is refused.
    pub(super) fn shaped(&mut self, b: &MeasuredBox<'_>, content: (i64, i64), size: Size) -> Size {
        let shape = b.style.shape;
        if shape == BoxShape::Cloud {
            return self.clouded(b, content, size);
        }
        let fixed = (&b.decl.geometry.width, &b.decl.geometry.height);
        let mut size = size;
        if shape == BoxShape::Circle {
            let across = size.width.max(size.height);
            if fixed.0.is_none() {
                size.width = across;
            }
            if fixed.1.is_none() {
                size.height = across;
            }
        }
        let holds = |size: Size| shape.holds((size.width, size.height), content);
        // Outlines that are their own rectangle are left to the checker, as ever.
        if shape.size(content) == content || holds(size) {
            return size;
        }
        let grown = |size: Size, by: i64| match fixed {
            (Some(_), None) => Size {
                height: add(size.height, by),
                ..size
            },
            (None, Some(_)) => Size {
                width: add(size.width, by),
                ..size
            },
            _ => size,
        };
        // Larger holds whatever smaller does, so the least growth is found by halving.
        let (mut short, mut enough) = (0, floor_whole(i64::from(CANVAS_LIMIT)));
        if holds(grown(size, enough)) {
            while sub(enough, short) > even_up(1) {
                let middle = even_up(half(add(short, enough)));
                if holds(grown(size, middle)) {
                    enough = middle;
                } else {
                    short = middle;
                }
            }
            return grown(size, enough);
        }
        let Some(side) = fixed.0.as_ref().or(fixed.1.as_ref()) else {
            return size;
        };
        let (key, at) = if fixed.0.is_some() {
            ("width", side)
        } else {
            ("height", side)
        };
        let least = holding(shape, content);
        let name = &b.decl.name.value;
        let message = format!(
            "The words of '{name}' do not fit inside its {} at the size it is fixed at: it \
             needs {} by {} (set here: {} = {}).",
            shape.name(),
            needed(least.0),
            needed(least.1),
            at.path,
            written(floor_whole(i64::from(at.value).max(0))),
        );
        let mut diagnostic = Diagnostic::new(Code::G010, message);
        let item = ItemRef::Box(name.clone());
        diagnostic
            .subjects
            .push(self.measured.figure.subject(Some(&item), &at.path, at.span));
        let measurements = &mut diagnostic.measurements;
        let of = |(w, h): (i64, i64)| if key == "width" { w } else { h };
        measurements.set("content", Units(to_i32(of(least))));
        measurements.set("fixed", Units(to_i32(of((size.width, size.height)))));
        if fixed.0.is_some() && fixed.1.is_some() {
            needs(measurements, least);
        }
        self.found.push(diagnostic);
        size
    }
}

/// A size in whole units that does hold `content`. The least size of an outline need not, once
/// both sides are whole numbers: a taller pill loses of its width, and a cloud for long words
/// must be higher than the words ask, or it would be wider than a cloud gets.
fn holding(shape: BoxShape, content: (i64, i64)) -> (i64, i64) {
    let (width, height) = shape.size(content);
    let (mut width, mut height) = (up_whole(width), up_whole(height));
    for _ in 0..4096 {
        if shape == BoxShape::Cloud {
            width = up_whole(cloud::width(height, content.0));
            if width <= cloud::widest(height) {
                break;
            }
            height = add(height, up_whole(1));
        } else {
            if shape.holds((width, height), content) {
                break;
            }
            width = add(width, up_whole(1));
        }
    }
    (width, height)
}

/// What a box fixed at both sizes would have to be: both, for the fix that sets both at once.
pub(super) fn needs(measurements: &mut Measurements, (width, height): (i64, i64)) {
    measurements.set("width_needed", Units(to_i32(up_whole(width))));
    measurements.set("height_needed", Units(to_i32(up_whole(height))));
}
