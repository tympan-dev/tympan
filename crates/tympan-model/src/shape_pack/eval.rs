//! The templates' path language: coordinates that are expressions in the width and height.

use tympan_kernel::curve::{CurveKind, CurvePiece};
use tympan_kernel::{Point, Rect};

use crate::geom::PathCommand;

use super::{U, narrow};

pub(super) fn commands_to_pieces(cmds: &[PathCommand]) -> (Vec<CurvePiece>, bool) {
    let mut pieces = Vec::new();
    let mut closed = false;
    let mut start = Point { x: 0, y: 0 };
    let mut cur = Point { x: 0, y: 0 };
    for &cmd in cmds {
        match cmd {
            PathCommand::MoveTo(p) => {
                start = p;
                cur = p;
            }
            PathCommand::LineTo(p) => {
                pieces.push(CurvePiece {
                    p0: cur,
                    p3: p,
                    kind: CurveKind::Line,
                    half: 768,
                });
                cur = p;
            }
            PathCommand::QuadTo(c, p) => {
                pieces.push(CurvePiece {
                    p0: cur,
                    p3: p,
                    kind: CurveKind::Quad { ctrl: c },
                    half: 768,
                });
                cur = p;
            }
            PathCommand::CubicTo(c1, c2, p) => {
                pieces.push(CurvePiece {
                    p0: cur,
                    p3: p,
                    kind: CurveKind::Cubic { c1, c2 },
                    half: 768,
                });
                cur = p;
            }
            PathCommand::Close => {
                closed = true;
                if cur != start {
                    pieces.push(CurvePiece {
                        p0: cur,
                        p3: start,
                        kind: CurveKind::Line,
                        half: 768,
                    });
                    cur = start;
                }
            }
        }
    }
    (pieces, closed)
}

/// Tokenizes and evaluates a parametric SVG path string (`M`, `L`, `Q`, `C`, `Z`).
pub(super) fn eval_path(
    src: &str,
    rect: Rect,
    w: i64,
    h: i64,
    normalized_1000: bool,
) -> Option<Vec<PathCommand>> {
    let tokens = tokenize_path(src)?;
    let mut out = Vec::new();
    let mut i = 0;
    let mut cmd = '\0';

    let next_coord = |idx: &mut usize, is_x: bool| -> Option<i32> {
        let tok = tokens.get(*idx)?;
        *idx += 1;
        let rel = if normalized_1000 {
            let v = parse_scaled_1000(tok)?;
            let span = if is_x { w } else { h };
            // v is in milli-units of 1000 (i.e. 1000 * 1000 = 1_000_000)
            round_div(v.saturating_mul(span), 1_000_000)
        } else {
            eval_expr(tok, w, h)?
        };
        let base = if is_x {
            i64::from(rect.x0)
        } else {
            i64::from(rect.y0)
        };
        Some(narrow(base.saturating_add(rel)))
    };

    while i < tokens.len() {
        let tok = tokens.get(i)?;
        if tok.len() == 1
            && let Some(ch) = tok.chars().next()
            && matches!(ch, 'M' | 'L' | 'Q' | 'C' | 'Z' | 'z')
        {
            cmd = ch;
            i += 1;
            if cmd == 'Z' || cmd == 'z' {
                out.push(PathCommand::Close);
                continue;
            }
        }
        match cmd {
            'M' => {
                let x = next_coord(&mut i, true)?;
                let y = next_coord(&mut i, false)?;
                out.push(PathCommand::MoveTo(Point { x, y }));
                // Subsequent coordinate pairs after M are implicit L.
                cmd = 'L';
            }
            'L' => {
                let x = next_coord(&mut i, true)?;
                let y = next_coord(&mut i, false)?;
                out.push(PathCommand::LineTo(Point { x, y }));
            }
            'Q' => {
                let cx = next_coord(&mut i, true)?;
                let cy = next_coord(&mut i, false)?;
                let x = next_coord(&mut i, true)?;
                let y = next_coord(&mut i, false)?;
                out.push(PathCommand::QuadTo(Point { x: cx, y: cy }, Point { x, y }));
            }
            'C' => {
                let c1x = next_coord(&mut i, true)?;
                let c1y = next_coord(&mut i, false)?;
                let c2x = next_coord(&mut i, true)?;
                let c2y = next_coord(&mut i, false)?;
                let x = next_coord(&mut i, true)?;
                let y = next_coord(&mut i, false)?;
                out.push(PathCommand::CubicTo(
                    Point { x: c1x, y: c1y },
                    Point { x: c2x, y: c2y },
                    Point { x, y },
                ));
            }
            _ => return None,
        }
    }
    Some(out)
}

fn tokenize_path(src: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() || b == b',' {
            i += 1;
            continue;
        }
        if b == b'{' {
            let start = i;
            let mut close = None;
            while i < bytes.len() {
                if bytes[i] == b'}' {
                    close = Some(i);
                    i += 1;
                    break;
                }
                i += 1;
            }
            let end = close?;
            out.push(&src[start..=end]);
            continue;
        }
        if matches!(b, b'M' | b'L' | b'Q' | b'C' | b'Z' | b'z') {
            out.push(&src[i..=i]);
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b','
            && bytes[i] != b'{'
            && !matches!(bytes[i], b'M' | b'L' | b'Q' | b'C' | b'Z' | b'z')
        {
            i += 1;
        }
        if i == start {
            return None;
        }
        out.push(&src[start..i]);
    }
    Some(out)
}

/// Evaluates an expression token in scene sub-units (`16`, `{W}`, `{W - 16}`, `{H / 2}`).
pub(super) fn eval_expr(tok: &str, w: i64, h: i64) -> Option<i64> {
    let inner = tok
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .map(str::trim);
    let Some(expr) = inner else {
        return parse_scene_units(tok);
    };
    if expr == "W" {
        return Some(w);
    }
    if expr == "H" {
        return Some(h);
    }
    // Support simple binary expressions `TERM op CONST` where TERM is W, H, W / 2, H / 2.
    if let Some((lhs, rhs)) = expr.split_once(" - ") {
        return Some(eval_term(lhs.trim(), w, h)?.saturating_sub(eval_term(rhs.trim(), w, h)?));
    }
    if let Some((lhs, rhs)) = expr.split_once(" + ") {
        return Some(eval_term(lhs.trim(), w, h)?.saturating_add(eval_term(rhs.trim(), w, h)?));
    }
    eval_term(expr, w, h)
}

pub(super) fn eval_term(term: &str, w: i64, h: i64) -> Option<i64> {
    if term == "W" {
        return Some(w);
    }
    if term == "H" {
        return Some(h);
    }
    if let Some((lhs, rhs)) = term.split_once(" / ") {
        let num = eval_term(lhs.trim(), w, h)?;
        let den: i64 = rhs.trim().parse().ok()?;
        if den <= 0 {
            return None;
        }
        return Some(round_div(num, den));
    }
    if let Some((lhs, rhs)) = term.split_once(" * ") {
        let a = eval_term(lhs.trim(), w, h)?;
        let b: i64 = rhs.trim().parse().ok()?;
        return Some(a.saturating_mul(b));
    }
    parse_scene_units(term)
}

/// Parses a number in scene units (`16`, `12.5`) into sub-units (`* 1024`).
pub(super) fn parse_scene_units(s: &str) -> Option<i64> {
    let s = s.trim();
    let (neg, body) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let (whole, frac) = match body.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (body, None),
    };
    let int_part: i64 = whole.parse().ok()?;
    let mut sub = int_part.saturating_mul(U);
    if let Some(f) = frac {
        if f.is_empty() || f.len() > 4 {
            return None;
        }
        let scale = 10i64.pow(u32::try_from(f.len()).ok()?);
        let frac_part: i64 = f.parse().ok()?;
        sub = sub.saturating_add(round_div(frac_part.saturating_mul(U), scale));
    }
    Some(if neg { -sub } else { sub })
}

/// Parses a `[0..1000]` coordinate into fixed-point `1_000_000`ths (`* 1000`).
pub(super) fn parse_scaled_1000(s: &str) -> Option<i64> {
    let s = s.trim();
    let (neg, body) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let (whole, frac) = match body.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (body, None),
    };
    let int_part: i64 = whole.parse().ok()?;
    let mut val = int_part.saturating_mul(1000);
    if let Some(f) = frac {
        if f.is_empty() || f.len() > 3 {
            return None;
        }
        let scale = 10i64.pow(u32::try_from(f.len()).ok()?);
        let frac_part: i64 = f.parse().ok()?;
        val = val.saturating_add(round_div(frac_part.saturating_mul(1000), scale));
    }
    Some(if neg { -val } else { val })
}

pub(super) fn floor_div(num: i64, den: i64) -> i64 {
    num.div_euclid(den)
}

pub(super) fn ceil_div(num: i64, den: i64) -> i64 {
    num.saturating_add(den.saturating_sub(1)).div_euclid(den)
}

pub(super) fn round_div(num: i64, den: i64) -> i64 {
    num.saturating_add(den >> 1).div_euclid(den)
}
