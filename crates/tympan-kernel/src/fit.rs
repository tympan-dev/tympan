//! Fitted heights: where the heights of a line of text stand on a grid of whole pixels.
//!
//! Heights are font units above the baseline. Results are sub-units of the grid fitted to,
//! [`SUBUNITS_PER_UNIT`](crate::SUBUNITS_PER_UNIT) to a unit of the scene or to a device pixel.
//! The baseline is at zero and stays there; the top of the lowercase and the top of the
//! capitals go to the nearest pixel edge; a height between two of these lines keeps its
//! proportion between them, and one above the last or below the baseline its distance.
//!
//! Every point of a fitted outline goes through [`fit`], and the rectangle the checker is
//! given through [`fit_top`] and [`fit_bottom`], so that what is drawn cannot reach past what
//! was checked (T8, `docs/spec/kernel.md`).

use crate::snap::{floor_div, narrow, times};

/// The heights of a cut, in font units: the flat top of the lowercase, the flat top of the
/// capitals, and how far a round letter reaches past the former.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lines {
    /// The flat top of the lowercase, in font units above the baseline.
    pub x: i32,
    /// The flat top of the capitals, in font units above the baseline.
    pub cap: i32,
    /// How far a round letter reaches past the top of the lowercase, in font units.
    pub over: i32,
}

/// Which of the two lines a letter reaches, and so is moved to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Takes {
    /// The letter reaches the line of the lowercase.
    pub x: bool,
    /// The letter reaches the line of the capitals.
    pub cap: bool,
}

/// A cut at a size, ready to fit. Only [`fit_lines`] makes one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fit {
    /// The line of the lowercase, in font units.
    x: i64,
    /// The line of the capitals, in font units.
    cap: i64,
    /// How far past a line a height is levelled onto it, in font units; zero levels nothing.
    band: i64,
    /// The em, in sub-units.
    size: i64,
    /// Font units to the em.
    upem: i64,
    /// Where the line of the lowercase goes, in sub-units.
    x_to: i64,
    /// Where the line of the capitals goes, in sub-units.
    cap_to: i64,
}

/// The fit of a cut with `upem` font units to the em, set `size` sub-units to the em. With
/// `level`, an overshoot of under half a pixel is levelled onto its line.
///
/// `None`, and the text is drawn as it is, unless `0 < x`, `0 <= over`, `x + over < cap`,
/// `cap <= 65536`, `0 < upem <= 16384`, `0 < size <= 2^24` and the capitals are at most 2^30
/// sub-units high.
#[must_use]
pub fn fit_lines(lines: &Lines, size: i32, upem: i32, level: bool) -> Option<Fit> {
    let x = i64::from(lines.x);
    let cap = i64::from(lines.cap);
    let over = i64::from(lines.over);
    let em = i64::from(size);
    let per_em = i64::from(upem);
    let lines_stand = x > 0 && over >= 0 && x.saturating_add(over) < cap && cap <= 65_536;
    let sizes_stand = per_em > 0 && per_em <= 16_384 && em > 0 && em <= 16_777_216;
    if !lines_stand {
        return None;
    }
    if !sizes_stand {
        return None;
    }
    let cap_high = floor_div(times(cap, em), per_em);
    if cap_high > 1_073_741_824 {
        return None;
    }
    let x_near = nearest_pixel(floor_div(times(x, em), per_em));
    let x_to = higher(x_near, 1024);
    let cap_to = higher(nearest_pixel(cap_high), x_to.saturating_add(1024));
    let under_half = times(floor_div(times(over, em), per_em), 2) < 1024;
    let band = if level && under_half { over } else { 0 };
    Some(Fit {
        x,
        cap,
        band,
        size: em,
        upem: per_em,
        x_to,
        cap_to,
    })
}

/// Where a point `height` of a letter that takes `takes` is drawn. It never reverses two
/// heights, and it rounds down.
#[must_use]
pub fn fit(height: i32, on: &Fit, takes: Takes) -> i32 {
    let h = i64::from(height);
    if takes.x {
        if takes.cap {
            narrow(both_lines(h, on))
        } else {
            narrow(one_line(h, on.x, on.x_to, on))
        }
    } else if takes.cap {
        narrow(one_line(h, on.cap, on.cap_to, on))
    } else {
        narrow(scaled(h, on))
    }
}

/// The highest that [`fit`] puts `height`, over every letter.
#[must_use]
pub fn fit_top(height: i32, on: &Fit) -> i32 {
    let neither = fit(
        height,
        on,
        Takes {
            x: false,
            cap: false,
        },
    );
    let lowercase = fit(
        height,
        on,
        Takes {
            x: true,
            cap: false,
        },
    );
    let capital = fit(
        height,
        on,
        Takes {
            x: false,
            cap: true,
        },
    );
    let all = fit(height, on, Takes { x: true, cap: true });
    greater(greater(neither, lowercase), greater(capital, all))
}

/// The lowest that [`fit`] puts `height`, over every letter.
#[must_use]
pub fn fit_bottom(height: i32, on: &Fit) -> i32 {
    let neither = fit(
        height,
        on,
        Takes {
            x: false,
            cap: false,
        },
    );
    let lowercase = fit(
        height,
        on,
        Takes {
            x: true,
            cap: false,
        },
    );
    let capital = fit(
        height,
        on,
        Takes {
            x: false,
            cap: true,
        },
    );
    let all = fit(height, on, Takes { x: true, cap: true });
    lesser(lesser(neither, lowercase), lesser(capital, all))
}

/// A height as the size alone puts it, in sub-units, rounded down.
fn scaled(h: i64, on: &Fit) -> i64 {
    floor_div(times(h, on.size), on.upem)
}

/// A height of a letter that takes one line, `line`, which goes to `to`.
fn one_line(h: i64, line: i64, to: i64, on: &Fit) -> i64 {
    if h <= 0 {
        under(h, on)
    } else if h < line {
        between(h, 0, line, 0, to)
    } else {
        past(h, line, to, on)
    }
}

/// A height of a letter that takes both lines.
fn both_lines(h: i64, on: &Fit) -> i64 {
    if h <= 0 {
        under(h, on)
    } else if h < on.x {
        between(h, 0, on.x, 0, on.x_to)
    } else if h <= on.x.saturating_add(on.band) {
        on.x_to
    } else if h < on.cap {
        between(h, on.x.saturating_add(on.band), on.cap, on.x_to, on.cap_to)
    } else {
        past(h, on.cap, on.cap_to, on)
    }
}

/// At or below the baseline: levelled onto it within the band, and else as the size puts it.
fn under(h: i64, on: &Fit) -> i64 {
    if h >= 0_i64.saturating_sub(on.band) {
        0
    } else {
        scaled(h, on)
    }
}

/// At or above `line`: on it within the band, and else at its own distance above it.
fn past(h: i64, line: i64, to: i64, on: &Fit) -> i64 {
    if h <= line.saturating_add(on.band) {
        to
    } else {
        to.saturating_add(scaled(h.saturating_sub(line), on))
    }
}

/// A height between `low` and `high`, which go to `low_to` and `high_to`, in proportion.
fn between(h: i64, low: i64, high: i64, low_to: i64, high_to: i64) -> i64 {
    let rise = times(h.saturating_sub(low), high_to.saturating_sub(low_to));
    low_to.saturating_add(floor_div(rise, high.saturating_sub(low)))
}

/// The whole pixel nearest to `v` sub-units, ties upward.
fn nearest_pixel(v: i64) -> i64 {
    times(floor_div(v.saturating_add(512), 1024), 1024)
}

fn higher(a: i64, b: i64) -> i64 {
    if a < b { b } else { a }
}

fn greater(a: i32, b: i32) -> i32 {
    if a < b { b } else { a }
}

fn lesser(a: i32, b: i32) -> i32 {
    if b < a { b } else { a }
}
