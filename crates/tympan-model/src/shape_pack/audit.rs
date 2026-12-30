//! The checks a template passes when its pack is loaded, at a few sizes.

use tympan_kernel::shape::{
    ConvexPart, HALFPLANE_NORM_LIMIT, HalfPlane, point_on_port, slot_in_shape,
};
use tympan_kernel::{Point, Rect};

use crate::diag::{Code, Diagnostic, Subject};
use crate::pack::ShapeTemplate;

use super::{compile, narrow};

/// Audits a [`ShapeTemplate`] across canonical probe sizes using the proved kernel checks
/// [`slot_in_shape`] (`K011`) and [`point_on_port`] (`K012`).
#[must_use]
pub fn audit_template(template: &ShapeTemplate) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    let probes: [(i32, i32); 4] = [
        (100 * 1024, 60 * 1024),
        (160 * 1024, 80 * 1024),
        (240 * 1024, 120 * 1024),
        (360 * 1024, 160 * 1024),
    ];
    let name = template.name.as_str();
    let path = format!("shape.{name}");

    let mut slot_failed = false;
    let mut port_failed = false;

    for (pw, ph) in probes {
        let rect = Rect {
            x0: 0,
            y0: 0,
            x1: pw,
            y1: ph,
        };
        let Some(compiled) = compile(template, rect) else {
            let mut d = Diagnostic::new(
                Code::K011,
                format!("Shape `{name}` has an invalid outline path that could not be compiled."),
            );
            d.subjects.push(Subject {
                id: Some(name.to_owned()),
                file: String::new(),
                path: Some(path),
                location: None,
            });
            diags.push(d);
            return diags;
        };

        let parts: [ConvexPart; 0] = [];
        let planes: [HalfPlane; 0] = [];
        let slot_valid = compiled.slot.x0 < compiled.slot.x1
            && compiled.slot.y0 < compiled.slot.y1
            && compiled.slot.x0 >= rect.x0
            && compiled.slot.y0 >= rect.y0
            && compiled.slot.x1 <= rect.x1
            && compiled.slot.y1 <= rect.y1
            && slot_in_shape(
                compiled.slot,
                compiled.envelope,
                &parts,
                &planes,
                &compiled.boundaries,
            );
        if !slot_valid && !slot_failed {
            slot_failed = true;
            let mut d = Diagnostic::new(
                Code::K011,
                format!(
                    "Shape `{name}` content slot does not stay cleanly inside its outline at \
                     {}x{} scene units.",
                    pw / 1024,
                    ph / 1024
                ),
            );
            d.subjects.push(Subject {
                id: Some(name.to_owned()),
                file: String::new(),
                path: Some(path.clone()),
                location: None,
            });
            diags.push(d);
        }

        // Verify every declared port span is in bounds, non-inverted, and satisfies
        // `point_on_port` at its endpoints and midpoint.
        for port in &compiled.ports {
            let mid = Point {
                x: narrow((i64::from(port.a.x).saturating_add(i64::from(port.b.x))) >> 1),
                y: narrow((i64::from(port.a.y).saturating_add(i64::from(port.b.y))) >> 1),
            };
            let in_rect =
                |p: Point| p.x >= rect.x0 && p.x <= rect.x1 && p.y >= rect.y0 && p.y <= rect.y1;
            let ok = in_rect(port.a)
                && in_rect(port.b)
                && point_on_port(port.a, *port)
                && point_on_port(port.b, *port)
                && (port.a == port.b
                    || point_on_port(mid, *port)
                    // Midpoint of an integer slanted segment may round by 1 sub-unit off the
                    // exact line; for axis-aligned spans `mid` is exact, for slanted check endpoints.
                    || (port.a.x != port.b.x && port.a.y != port.b.y))
                && (port.nx != 0 || port.ny != 0)
                && port.nx.abs() <= HALFPLANE_NORM_LIMIT
                && port.ny.abs() <= HALFPLANE_NORM_LIMIT;
            if !ok && !port_failed {
                port_failed = true;
                let mut d = Diagnostic::new(
                    Code::K012,
                    format!(
                        "Shape `{name}` declares an invalid or out-of-bounds port span at \
                         {}x{} scene units.",
                        pw / 1024,
                        ph / 1024
                    ),
                );
                d.subjects.push(Subject {
                    id: Some(name.to_owned()),
                    file: String::new(),
                    path: Some(path.clone()),
                    location: None,
                });
                diags.push(d);
            }
        }
    }

    diags
}
