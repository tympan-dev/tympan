//! Path data, the basic shapes and transforms, in floating point before they are rounded to
//! sub-units.

use std::f64::consts::{FRAC_PI_2, TAU};

/// The most steps all the shapes of one symbol may have.
pub(super) const MOST_STEPS: usize = 4096;
/// The largest number a file may write: far beyond any figure, far inside `f64`.
const MOST_NUMBER: f64 = 1e6;
/// The control distance of a cubic quarter circle, as a fraction of the radius.
const KAPPA: f64 = 0.552_284_749_830_793_4;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct P {
    pub(super) x: f64,
    pub(super) y: f64,
}

pub(super) fn p(x: f64, y: f64) -> P {
    P { x, y }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Step {
    Move(P),
    Line(P),
    Quad(P, P),
    Cubic(P, P, P),
    Close,
}

/// An affine map: `x' = a x + c y + e`, `y' = b x + d y + f`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Affine {
    pub(super) a: f64,
    pub(super) b: f64,
    pub(super) c: f64,
    pub(super) d: f64,
    pub(super) e: f64,
    pub(super) f: f64,
}

impl Affine {
    pub(super) const IDENTITY: Affine = Affine {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    pub(super) fn point(self, q: P) -> P {
        p(
            self.a * q.x + self.c * q.y + self.e,
            self.b * q.x + self.d * q.y + self.f,
        )
    }

    /// `self` applied after `inner`.
    pub(super) fn then(self, inner: Affine) -> Affine {
        let origin = self.point(p(inner.e, inner.f));
        Affine {
            a: self.a * inner.a + self.c * inner.b,
            b: self.b * inner.a + self.d * inner.b,
            c: self.a * inner.c + self.c * inner.d,
            d: self.b * inner.c + self.d * inner.d,
            e: origin.x,
            f: origin.y,
        }
    }

    /// The factor every length is multiplied by, when the map is a turn, mirror, move and
    /// one scale; `None` when it shears or stretches, which a stroke of one width cannot follow.
    pub(super) fn uniform_scale(self) -> Option<f64> {
        let x = self.a * self.a + self.b * self.b;
        let y = self.c * self.c + self.d * self.d;
        let slack = 1e-6 * x.max(y);
        let square = (x - y).abs() <= slack;
        let right = (self.a * self.c + self.b * self.d).abs() <= slack;
        (square && right).then(|| x.sqrt())
    }
}

/// A cursor over a list of numbers as SVG writes them: separated by spaces or one comma, or by
/// nothing where the next number's sign or point ends the last.
pub(super) struct Numbers<'a> {
    rest: &'a str,
}

impl<'a> Numbers<'a> {
    pub(super) fn new(text: &'a str) -> Numbers<'a> {
        Numbers {
            rest: text.trim_ascii_start(),
        }
    }

    pub(super) fn done(&self) -> bool {
        self.rest.is_empty()
    }

    fn comma(&mut self) {
        self.rest = self.rest.trim_ascii_start();
        if let Some(after) = self.rest.strip_prefix(',') {
            self.rest = after.trim_ascii_start();
        }
    }

    fn take(&mut self, length: usize) -> Option<&'a str> {
        let (taken, rest) = self.rest.split_at_checked(length)?;
        self.rest = rest;
        Some(taken)
    }

    pub(super) fn number(&mut self) -> Option<f64> {
        let bytes = self.rest.as_bytes();
        let digits = |from: usize| {
            bytes
                .iter()
                .skip(from)
                .take_while(|b| b.is_ascii_digit())
                .count()
        };
        let sign = |at: usize| usize::from(matches!(bytes.get(at), Some(b'+' | b'-')));
        let mut end = sign(0);
        let whole = digits(end);
        end = end.saturating_add(whole);
        let mut fraction = 0;
        if bytes.get(end) == Some(&b'.') {
            end = end.saturating_add(1);
            fraction = digits(end);
            end = end.saturating_add(fraction);
        }
        if whole == 0 && fraction == 0 {
            return None;
        }
        if matches!(bytes.get(end), Some(b'e' | b'E')) {
            let mut after = end.saturating_add(1);
            after = after.saturating_add(sign(after));
            let exponent = digits(after);
            if exponent > 0 {
                end = after.saturating_add(exponent);
            }
        }
        let value: f64 = self.take(end)?.parse().ok()?;
        self.comma();
        (value.abs() <= MOST_NUMBER).then_some(value)
    }

    /// An arc's flag, one character that needs no separator.
    fn flag(&mut self) -> Option<bool> {
        let flag = match self.rest.as_bytes().first() {
            Some(b'0') => false,
            Some(b'1') => true,
            _ => return None,
        };
        self.take(1)?;
        self.comma();
        Some(flag)
    }

    fn command(&mut self) -> Option<char> {
        let letter = self.rest.chars().next().filter(char::is_ascii_alphabetic)?;
        self.take(1)?;
        self.rest = self.rest.trim_ascii_start();
        Some(letter)
    }

    /// Exactly `N` numbers.
    fn array<const N: usize>(&mut self) -> Option<[f64; N]> {
        let mut out = [0.0; N];
        for slot in &mut out {
            *slot = self.number()?;
        }
        Some(out)
    }
}

/// The steps of a path's `d`. All of SVG's commands, absolute and relative.
pub(super) fn data(text: &str) -> Option<Vec<Step>> {
    let mut input = Numbers::new(text);
    let mut out = Vec::new();
    let (mut at, mut start) = (P::default(), P::default());
    // The last control point, for `S` and `T`, with whether it was a cubic's.
    let mut control: Option<(P, bool)> = None;
    let mut command = None;
    while !input.done() {
        if let Some(letter) = input.command() {
            command = Some(letter);
        } else if matches!(command, None | Some('z' | 'Z')) {
            return None;
        }
        let letter = command?;
        if out.is_empty() && !matches!(letter, 'M' | 'm') {
            return None;
        }
        let base = if letter.is_ascii_lowercase() {
            at
        } else {
            P::default()
        };
        let to = |x: f64, y: f64| p(base.x + x, base.y + y);
        // A step after `Z` starts a new contour where the last one started.
        if !matches!(letter, 'M' | 'm' | 'Z' | 'z') && matches!(out.last(), Some(Step::Close)) {
            out.push(Step::Move(at));
        }
        let mut next_control = None;
        match letter.to_ascii_uppercase() {
            'M' => {
                let [x, y] = input.array()?;
                at = to(x, y);
                start = at;
                out.push(Step::Move(at));
                // Further pairs are lines.
                command = Some(if letter == 'm' { 'l' } else { 'L' });
            }
            'L' => {
                let [x, y] = input.array()?;
                at = to(x, y);
                out.push(Step::Line(at));
            }
            'H' => {
                let [x] = input.array()?;
                at = p(base.x + x, at.y);
                out.push(Step::Line(at));
            }
            'V' => {
                let [y] = input.array()?;
                at = p(at.x, base.y + y);
                out.push(Step::Line(at));
            }
            'C' => {
                let [x1, y1, x2, y2, x, y] = input.array()?;
                let (a, b, end) = (to(x1, y1), to(x2, y2), to(x, y));
                out.push(Step::Cubic(a, b, end));
                next_control = Some((b, true));
                at = end;
            }
            'S' => {
                let [x2, y2, x, y] = input.array()?;
                let a = reflected(control, true, at);
                let (b, end) = (to(x2, y2), to(x, y));
                out.push(Step::Cubic(a, b, end));
                next_control = Some((b, true));
                at = end;
            }
            'Q' => {
                let [x1, y1, x, y] = input.array()?;
                let (c, end) = (to(x1, y1), to(x, y));
                out.push(Step::Quad(c, end));
                next_control = Some((c, false));
                at = end;
            }
            'T' => {
                let [x, y] = input.array()?;
                let c = reflected(control, false, at);
                let end = to(x, y);
                out.push(Step::Quad(c, end));
                next_control = Some((c, false));
                at = end;
            }
            'A' => {
                let [rx, ry, turn] = input.array()?;
                let (large, sweep) = (input.flag()?, input.flag()?);
                let [x, y] = input.array()?;
                let end = to(x, y);
                arc(&mut out, at, p(rx, ry), turn, large, sweep, end);
                at = end;
            }
            'Z' => {
                out.push(Step::Close);
                at = start;
            }
            _ => return None,
        }
        control = next_control;
        if out.len() > MOST_STEPS {
            return None;
        }
    }
    Some(out)
}

fn reflected(control: Option<(P, bool)>, cubic: bool, at: P) -> P {
    match control {
        Some((c, was)) if was == cubic => p(2.0 * at.x - c.x, 2.0 * at.y - c.y),
        _ => at,
    }
}

/// An elliptical arc as cubics of at most a quarter turn each, by the endpoint to centre
/// conversion of SVG 1.1, appendix F.6.
fn arc(out: &mut Vec<Step>, from: P, radii: P, turn: f64, large: bool, sweep: bool, to: P) {
    let (mut rx, mut ry) = (radii.x.abs(), radii.y.abs());
    if from == to {
        return;
    }
    if rx < 1e-9 || ry < 1e-9 {
        out.push(Step::Line(to));
        return;
    }
    let (sin, cos) = libm::sincos(turn.to_radians());
    let (dx, dy) = ((from.x - to.x) / 2.0, (from.y - to.y) / 2.0);
    let (x, y) = (cos * dx + sin * dy, -sin * dx + cos * dy);
    let lambda = (x / rx).powi(2) + (y / ry).powi(2);
    if lambda > 1.0 {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    let below = (rx * y).powi(2) + (ry * x).powi(2);
    let above = ((rx * ry).powi(2) - below).max(0.0);
    let sign = if large == sweep { -1.0 } else { 1.0 };
    let k = if below > 0.0 {
        sign * (above / below).sqrt()
    } else {
        0.0
    };
    let (cx, cy) = (k * rx * y / ry, -k * ry * x / rx);
    let centre = p(
        cos * cx - sin * cy + f64::midpoint(from.x, to.x),
        sin * cx + cos * cy + f64::midpoint(from.y, to.y),
    );
    let first = libm::atan2((y - cy) / ry, (x - cx) / rx);
    let last = libm::atan2((-y - cy) / ry, (-x - cx) / rx);
    let mut span = (last - first).rem_euclid(TAU);
    if !sweep {
        span -= TAU;
    }
    let parts: u8 = if span.abs() > 3.0 * FRAC_PI_2 {
        4
    } else if span.abs() > 2.0 * FRAC_PI_2 {
        3
    } else if span.abs() > FRAC_PI_2 {
        2
    } else {
        1
    };
    let each = span / f64::from(parts);
    let handle = 4.0 / 3.0 * libm::tan(each / 4.0);
    let place = |u: f64, v: f64| {
        p(
            centre.x + cos * rx * u - sin * ry * v,
            centre.y + sin * rx * u + cos * ry * v,
        )
    };
    for i in 0..parts {
        let a = first + each * f64::from(i);
        let (sa, ca) = libm::sincos(a);
        let (sb, cb) = libm::sincos(a + each);
        let end = if i.saturating_add(1) == parts {
            to
        } else {
            place(cb, sb)
        };
        out.push(Step::Cubic(
            place(ca - handle * sa, sa + handle * ca),
            place(cb + handle * sb, sb - handle * cb),
            end,
        ));
    }
}

/// A rectangle with elliptical corners, clockwise; radii at most half a side.
pub(super) fn rect(x: f64, y: f64, w: f64, h: f64, rx: f64, ry: f64) -> Vec<Step> {
    let (rx, ry) = (rx.min(w / 2.0), ry.min(h / 2.0));
    let (r, b) = (x + w, y + h);
    if rx <= 0.0 || ry <= 0.0 {
        return vec![
            Step::Move(p(x, y)),
            Step::Line(p(r, y)),
            Step::Line(p(r, b)),
            Step::Line(p(x, b)),
            Step::Close,
        ];
    }
    let (cx, cy) = (rx * (1.0 - KAPPA), ry * (1.0 - KAPPA));
    let mut out = vec![Step::Move(p(x + rx, y))];
    let line = |out: &mut Vec<Step>, to: P| {
        // A side of no length, between two corners that meet, is left out.
        if !matches!(out.last(), Some(Step::Move(q) | Step::Cubic(_, _, q)) if *q == to) {
            out.push(Step::Line(to));
        }
    };
    line(&mut out, p(r - rx, y));
    out.push(Step::Cubic(p(r - cx, y), p(r, y + cy), p(r, y + ry)));
    line(&mut out, p(r, b - ry));
    out.push(Step::Cubic(p(r, b - cy), p(r - cx, b), p(r - rx, b)));
    line(&mut out, p(x + rx, b));
    out.push(Step::Cubic(p(x + cx, b), p(x, b - cy), p(x, b - ry)));
    line(&mut out, p(x, y + ry));
    out.push(Step::Cubic(p(x, y + cy), p(x + cx, y), p(x + rx, y)));
    out.push(Step::Close);
    out
}

pub(super) fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64) -> Vec<Step> {
    rect(cx - rx, cy - ry, 2.0 * rx, 2.0 * ry, rx, ry)
}

/// The points of a `polyline` or `polygon`.
pub(super) fn points(text: &str, close: bool) -> Option<Vec<Step>> {
    let mut input = Numbers::new(text);
    let mut out = Vec::new();
    while !input.done() {
        let [x, y] = input.array()?;
        out.push(if out.is_empty() {
            Step::Move(p(x, y))
        } else {
            Step::Line(p(x, y))
        });
        if out.len() > MOST_STEPS {
            return None;
        }
    }
    if close && !out.is_empty() {
        out.push(Step::Close);
    }
    Some(out)
}

/// A `transform` attribute: its functions, applied right to left.
pub(super) fn transform(text: &str) -> Option<Affine> {
    let mut out = Affine::IDENTITY;
    let mut rest = text.trim_ascii();
    let mut count = 0_u8;
    while !rest.is_empty() {
        count = count.checked_add(1).filter(|n| *n <= 16)?;
        let (name, after) = rest.split_once('(')?;
        let (inside, after) = after.split_once(')')?;
        let mut input = Numbers::new(inside);
        let mut values = Vec::new();
        while !input.done() {
            values.push(input.number()?);
            if values.len() > 6 {
                return None;
            }
        }
        let next = match (name.trim_ascii_end(), values.as_slice()) {
            ("matrix", &[a, b, c, d, e, f]) => Affine { a, b, c, d, e, f },
            ("translate", &[x]) => moved(x, 0.0),
            ("translate", &[x, y]) => moved(x, y),
            ("scale", &[s]) => scaled(s, s),
            ("scale", &[x, y]) => scaled(x, y),
            ("rotate", &[a]) => turned(a),
            ("rotate", &[a, x, y]) => moved(x, y).then(turned(a)).then(moved(-x, -y)),
            ("skewX", &[a]) => Affine {
                c: libm::tan(a.to_radians()),
                ..Affine::IDENTITY
            },
            ("skewY", &[a]) => Affine {
                b: libm::tan(a.to_radians()),
                ..Affine::IDENTITY
            },
            _ => return None,
        };
        out = out.then(next);
        rest = after.trim_ascii_start();
        rest = rest.strip_prefix(',').unwrap_or(rest).trim_ascii_start();
    }
    Some(out)
}

fn moved(x: f64, y: f64) -> Affine {
    Affine {
        e: x,
        f: y,
        ..Affine::IDENTITY
    }
}

fn scaled(x: f64, y: f64) -> Affine {
    Affine {
        a: x,
        d: y,
        ..Affine::IDENTITY
    }
}

fn turned(degrees: f64) -> Affine {
    let (sin, cos) = libm::sincos(degrees.to_radians());
    Affine {
        a: cos,
        b: sin,
        c: -sin,
        d: cos,
        e: 0.0,
        f: 0.0,
    }
}
