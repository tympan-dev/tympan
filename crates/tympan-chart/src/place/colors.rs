//! The colour role of each series, line and band.

use tympan_model::chart::Chart;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;
use tympan_model::id::Name;
use tympan_model::kit::{ColorRole, Kit, Rgb8};
use tympan_model::span::Located;

use crate::place::geometry::mix;
use crate::place::look::{HUES, QUIET};

#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
/// The colours of each series: the one it names, else the next of the kit's in a fixed order
/// that no series names.
pub(super) fn colors(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
) -> Result<Vec<ColorRole>, Diagnostic> {
    let role = |name: &str| {
        kit.palette
            .colors
            .iter()
            .find(|(n, _)| n.as_str() == name)
            .map(|(_, role)| *role)
    };
    let named: Vec<&str> = chart
        .series
        .iter()
        .filter_map(|s| s.color.as_ref().map(|c| c.value.as_str()))
        .collect();
    let mut free = HUES.iter().filter(|h| !named.contains(h));
    chart
        .series
        .iter()
        .map(|series| {
            let (name, path, span) = match &series.color {
                Some(c) => (Some(c.value.as_str()), c.path.as_str(), c.span),
                None => (
                    free.next().copied(),
                    series.column.path.as_str(),
                    series.column.span,
                ),
            };
            name.and_then(role).ok_or_else(|| {
                let message = match name {
                    Some(name) => no_colour(kit, path, name),
                    None => format!(
                        "{path}: there are {} series colours, all taken; name a `color` for \
                         this series.",
                        HUES.len()
                    ),
                };
                let mut diagnostic = Diagnostic::new(Code::K003, message);
                diagnostic.subjects.push(figure.subject(None, path, span));
                diagnostic
            })
        })
        .collect()
}

/// One series as it will be drawn.
/// The colours of a reference line or band.
#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
pub(super) fn role(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    color: Option<&Located<Name>>,
) -> Result<ColorRole, Diagnostic> {
    let name = color.map_or(QUIET, |c| c.value.as_str());
    let found = kit.palette.colors.iter().find(|(n, _)| n.as_str() == name);
    found.map(|(_, role)| *role).ok_or_else(|| {
        let (path, span) = color.map_or((chart.name.path.as_str(), chart.span), |c| {
            (c.path.as_str(), c.span)
        });
        let message = no_colour(kit, path, name);
        let mut diagnostic = Diagnostic::new(Code::K003, message);
        diagnostic.subjects.push(figure.subject(None, path, span));
        diagnostic
    })
}

/// The colour of a band or a span: the one it names, or else the accent, the first of the hues.
#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
pub(super) fn band_role(
    figure: &Figure,
    chart: &Chart,
    kit: &Kit,
    color: Option<&Located<Name>>,
) -> Result<ColorRole, Diagnostic> {
    let accent = || {
        let first = HUES.first().copied()?;
        let found = kit.palette.colors.iter().find(|(n, _)| n.as_str() == first);
        found.map(|(_, role)| *role)
    };
    match (color, accent()) {
        (None, Some(accent)) => Ok(accent),
        (color, _) => role(figure, chart, kit, color),
    }
}

/// The light tint of `hue` behind a band or a span. A dark paper takes a little more of it.
pub(super) fn wash(kit: &Kit, hue: Rgb8) -> Rgb8 {
    let paper = kit.palette.paper;
    let lightness = u32::from(paper.r)
        .saturating_add(u32::from(paper.g))
        .saturating_add(u32::from(paper.b));
    mix(paper, hue, if lightness < 384 { 11 } else { 8 })
}

pub(super) fn no_colour(kit: &Kit, path: &str, name: &str) -> String {
    format!(
        "{path}: the kit has no colour `{name}`{}",
        kit.color_ending(name)
    )
}
