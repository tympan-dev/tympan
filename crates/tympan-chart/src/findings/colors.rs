//! W008: colours the author stated that look alike.

use super::bars::bars;
use super::common::{SHOWN, UNIT};
use crate::apart;
use crate::place;
use tympan_model::chart::{Chart, Kind};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::figure::Figure;
use tympan_model::kit::Rgb8;

/// The least distance, in tenths of an `OKLab` hundredth, between two colours an author gives two
/// series. The kit's own hues are at least 150 apart.
pub(super) const APART: u32 = 100;

/// Whether two colours look nearly alike: nearer than W008 lets two series be.
#[must_use]
pub fn alike_to_the_eye(a: Rgb8, b: Rgb8) -> bool {
    apart::tenths(a, b) < APART
}

/// W008: two series (or waffle parts) whose colours the author stated, and which are the same
/// or look nearly so. The colours Tympan gives never warn.
pub(super) fn alike(figure: &Figure, chart: &Chart, drawing: &Drawing) -> Vec<Diagnostic> {
    // Panels share a hue on purpose: each has its heading.
    if chart.layout.panels || chart.kind == Kind::Heatmap {
        return Vec::new();
    }
    if chart.kind == Kind::Waffle {
        return alike_waffle(figure, chart, drawing);
    }
    let drawn = |n: usize| {
        drawing.ops.iter().find_map(|op| match &op.kind {
            OpKind::Line {
                width,
                color,
                group,
                ..
            } if *width > UNIT && *group == n.saturating_add(1) => Some(*color),
            // A layer of a stack is its fill alone.
            OpKind::Area { fill, group, .. }
                if chart.bars.stack && *group == n.saturating_add(1) =>
            {
                Some(*fill)
            }
            OpKind::Line { .. }
            | OpKind::Rule { .. }
            | OpKind::Dot { .. }
            | OpKind::Rect { .. }
            | OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Outline { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => None,
        })
    };
    let drawn = |n: usize| {
        if place::scatter::is(chart) {
            place::scatter::color_of(&drawing.ops, n.saturating_add(1))
        } else {
            drawn(n)
        }
    };
    let filled: Vec<_> = bars(chart, drawing).collect();
    let stated: Vec<_> = chart
        .series
        .iter()
        .enumerate()
        .filter_map(|(n, s)| {
            let color = drawn(n).or_else(|| {
                let bar = filled.iter().find(|(of, _, _)| of.0 == n);
                bar.map(|b| b.2)
            });
            Some((n, s.color.as_ref()?, color?))
        })
        .collect();
    let mut found = Vec::new();
    for (at, (n, second, color)) in stated.iter().enumerate() {
        let near = stated.iter().take(at).find_map(|(m, first, other)| {
            // The layers of a stack are named in place: only two that touch are confused.
            if place::stack::is(chart) && n.abs_diff(*m) > 1 {
                return None;
            }
            let distance = apart::tenths(*color, *other);
            (distance < APART).then_some((first, distance))
        });
        let Some((first, distance)) = near else {
            continue;
        };
        let how = if distance == 0 {
            "are the same colour".to_owned()
        } else {
            format!(
                "look nearly alike ({}.{} apart, under {})",
                distance.div_euclid(10),
                distance.rem_euclid(10),
                APART.div_euclid(10)
            )
        };
        let mut diagnostic = Diagnostic::new(
            Code::W008,
            format!(
                "{} ({}) and {} ({}) {how}. Give one another colour, or remove `color` and \
                 Tympan picks colours that differ.",
                first.path, first.value, second.path, second.value
            ),
        );
        for color in [first, second] {
            diagnostic
                .subjects
                .push(figure.subject(None, &color.path, color.span));
        }
        found.push(diagnostic);
    }
    figure.keep_most(&mut found, SHOWN);
    found
}

/// W008 for waffle parts whose colours the author stated.
pub(super) fn alike_waffle(figure: &Figure, chart: &Chart, drawing: &Drawing) -> Vec<Diagnostic> {
    let Some(spec) = &chart.waffle else {
        return Vec::new();
    };
    let swatch_fills: Vec<Rgb8> = drawing
        .ops
        .iter()
        .filter_map(|op| match &op.kind {
            OpKind::Rect {
                fill: Some(color),
                stroke: None,
                ..
            } => Some(*color),
            OpKind::Rect { .. }
            | OpKind::Line { .. }
            | OpKind::Rule { .. }
            | OpKind::Dot { .. }
            | OpKind::Route { .. }
            | OpKind::Head { .. }
            | OpKind::Polygon { .. }
            | OpKind::Area { .. }
            | OpKind::Glyphs { .. }
            | OpKind::Outline { .. }
            | OpKind::Curve { .. }
            | OpKind::Symbol { .. } => None,
        })
        .collect();
    // Swatch rects follow the filled cells, one per part.
    let total_filled: usize = spec
        .parts
        .iter()
        .fold(0_usize, |acc, p| acc.saturating_add(p.count.value));
    let stated: Vec<_> = spec
        .parts
        .iter()
        .enumerate()
        .filter_map(|(n, p)| {
            let color = swatch_fills.get(total_filled.saturating_add(n)).copied()?;
            Some((p.color.as_ref()?, color))
        })
        .collect();
    let mut found = Vec::new();
    for (at, (second, color)) in stated.iter().enumerate() {
        let near = stated.iter().take(at).find_map(|(first, other)| {
            let distance = apart::tenths(*color, *other);
            (distance < APART).then_some((first, distance))
        });
        let Some((first, distance)) = near else {
            continue;
        };
        let how = if distance == 0 {
            "are the same colour".to_owned()
        } else {
            format!(
                "look nearly alike ({}.{} apart, under {})",
                distance.div_euclid(10),
                distance.rem_euclid(10),
                APART.div_euclid(10)
            )
        };
        let mut diagnostic = Diagnostic::new(
            Code::W008,
            format!(
                "{} ({}) and {} ({}) {how}. Give one another colour, or remove `color` and \
                 Tympan picks colours that differ.",
                first.path, first.value, second.path, second.value
            ),
        );
        for color in [first, second] {
            diagnostic
                .subjects
                .push(figure.subject(None, &color.path, color.span));
        }
        found.push(diagnostic);
    }
    figure.keep_most(&mut found, SHOWN);
    found
}
