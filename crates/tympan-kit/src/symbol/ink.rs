//! Where a shape paints, so that a symbol cannot reach outside the bounds it declares: the
//! checker knows a symbol only by those bounds.

use super::path::{P, Step, p};

/// SVG's default: a join sharper than this, as miter length over stroke width, is bevelled.
const MITER_LIMIT: f64 = 4.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct Box2 {
    pub(super) min: P,
    pub(super) max: P,
}

impl Box2 {
    const EMPTY: Box2 = Box2 {
        min: P {
            x: f64::MAX,
            y: f64::MAX,
        },
        max: P {
            x: f64::MIN,
            y: f64::MIN,
        },
    };

    fn add(&mut self, q: P) {
        self.min = p(self.min.x.min(q.x), self.min.y.min(q.y));
        self.max = p(self.max.x.max(q.x), self.max.y.max(q.y));
    }
}

/// The rectangle of the fill of `steps` and, with `half` above zero, of a stroke of twice that
/// width with butt caps and miter joins. Empty (`min` above `max`) for no steps.
pub(super) fn extent(steps: &[Step], half: f64) -> Box2 {
    let mut out = Box2::EMPTY;
    let (mut at, mut start) = (P::default(), P::default());
    // The directions a contour began and last went in, for its joins.
    let (mut first, mut last): (Option<P>, Option<P>) = (None, None);
    for step in steps {
        let (controls, end) = match *step {
            Step::Move(to) => {
                (at, start) = (to, to);
                (first, last) = (None, None);
                continue;
            }
            Step::Line(to) => ([at, to, to], to),
            Step::Quad(c, to) => {
                // The same curve as a cubic.
                let third = |from: P| {
                    p(
                        from.x + (c.x - from.x) * 2.0 / 3.0,
                        from.y + (c.y - from.y) * 2.0 / 3.0,
                    )
                };
                ([third(at), third(to), to], to)
            }
            Step::Cubic(a, b, to) => ([a, b, to], to),
            Step::Close => ([at, start, start], start),
        };
        let [a, b, to] = controls;
        let line = matches!(step, Step::Line(_) | Step::Close);
        let (into, out_of) = if line {
            (direction(at, &[end]), direction(at, &[end]))
        } else {
            (
                direction(at, &[a, b, to]),
                direction(to, &[b, a, at]).map(|d| p(-d.x, -d.y)),
            )
        };
        // The curve's point, and both edges of its stroke there, square to its direction.
        let mut ink = |q: P, along: Option<P>| {
            let across = along.map_or(p(0.0, 0.0), |d| p(-d.y * half, d.x * half));
            out.add(p(q.x + across.x, q.y + across.y));
            out.add(p(q.x - across.x, q.y - across.y));
        };
        ink(at, into);
        ink(end, out_of);
        if !line {
            // Where one coordinate turns back the curve runs along the other axis.
            for t in turns(at.x, a.x, b.x, to.x).into_iter().flatten() {
                ink(point(at, a, b, to, t), Some(p(0.0, 1.0)));
            }
            for t in turns(at.y, a.y, b.y, to.y).into_iter().flatten() {
                ink(point(at, a, b, to, t), Some(p(1.0, 0.0)));
            }
        }
        if let Some(into) = into {
            if let Some(before) = last {
                miter(&mut out, at, before, into, half);
            }
            first = first.or(Some(into));
            last = out_of;
        }
        if matches!(step, Step::Close) {
            if let (Some(before), Some(after)) = (last, first) {
                miter(&mut out, start, before, after, half);
            }
            (first, last) = (None, None);
        }
        at = end;
    }
    out
}

/// The unit direction from `from` to the first of `to` that is elsewhere.
fn direction(from: P, to: &[P]) -> Option<P> {
    to.iter().find_map(|q| {
        let (x, y) = (q.x - from.x, q.y - from.y);
        let length = libm::hypot(x, y);
        (length > 1e-9).then(|| p(x / length, y / length))
    })
}

/// The tip of the miter where a stroke arrives going `into` and leaves going `out_of`.
fn miter(out: &mut Box2, at: P, into: P, out_of: P, half: f64) {
    if half <= 0.0 {
        return;
    }
    // Half the angle inside the corner: its sine is what the limit is about.
    let inside = -(into.x * out_of.x + into.y * out_of.y);
    let sine = ((1.0 - inside) / 2.0).max(0.0).sqrt();
    let (x, y) = (into.x - out_of.x, into.y - out_of.y);
    let length = libm::hypot(x, y);
    if sine * MITER_LIMIT < 1.0 || length < 1e-9 {
        return;
    }
    let reach = half / sine / length;
    out.add(p(at.x + x * reach, at.y + y * reach));
}

/// The parameters inside (0, 1) where one coordinate of a cubic turns back.
fn turns(p0: f64, p1: f64, p2: f64, p3: f64) -> [Option<f64>; 2] {
    // The derivative is a t^2 + b t + c, up to the factor three.
    let a = p3 - p0 + 3.0 * (p1 - p2);
    let b = 2.0 * (p0 - 2.0 * p1 + p2);
    let c = p1 - p0;
    let within = |t: f64| (t > 0.0 && t < 1.0).then_some(t);
    if a.abs() < 1e-9 {
        return [(b.abs() > 1e-9).then(|| -c / b).and_then(within), None];
    }
    let square = b * b - 4.0 * a * c;
    if square < 0.0 {
        return [None, None];
    }
    let root = square.sqrt();
    [
        within((-b + root) / (2.0 * a)),
        within((-b - root) / (2.0 * a)),
    ]
}

fn point(p0: P, p1: P, p2: P, p3: P, t: f64) -> P {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    p(
        a * p0.x + b * p1.x + c * p2.x + d * p3.x,
        a * p0.y + b * p1.y + c * p2.y + d * p3.y,
    )
}
