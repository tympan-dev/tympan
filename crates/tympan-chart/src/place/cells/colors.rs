//! Which kit colours a cell grid takes, and what is said when they will not do.

use tympan_model::chart::{Chart, HeatmapSpec, WaffleSpec};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;
use tympan_model::id::Name;
use tympan_model::kit::{ColorRole, Kit, Rgb8};
use tympan_model::span::{Located, Span};

use super::ramp::{MIN_STEP_APART, diverging_ramp, sequential_ramp};
use crate::place::colors::no_colour;
use crate::place::look::HUES;

/// Default colour role for a sequential heat map.
pub(super) const DEFAULT_HEATMAP_COLOR: &str = "blue";

/// Default low and high colour roles for a diverging heat map.
pub(super) const DEFAULT_LOW_COLOR: &str = "blue";
pub(super) const DEFAULT_HIGH_COLOR: &str = "orange";

/// Resolves a named kit colour role, returning `K003` when absent.
#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
pub(super) fn lookup_role(
    figure: &Figure,
    kit: &Kit,
    stated: Option<&Located<Name>>,
    default: &str,
    fallback: (&str, Span),
) -> Result<(String, ColorRole), Diagnostic> {
    let (name, path, span) = match stated {
        Some(c) => (c.value.as_str(), c.path.as_str(), c.span),
        None => (default, fallback.0, fallback.1),
    };
    let found = kit.palette.colors.iter().find(|(n, _)| n.as_str() == name);
    found
        .map(|(_, role)| (name.to_owned(), *role))
        .ok_or_else(|| {
            let mut diagnostic = Diagnostic::new(Code::K003, no_colour(kit, path, name));
            diagnostic.subjects.push(figure.subject(None, path, span));
            diagnostic
        })
}

/// Resolves the colour role for each part of a waffle chart.
#[expect(
    clippy::result_large_err,
    reason = "a diagnostic is what a run returns"
)]
pub(crate) fn waffle_colors(
    figure: &Figure,
    spec: &WaffleSpec,
    kit: &Kit,
) -> Result<Vec<ColorRole>, Diagnostic> {
    let role = |name: &str| {
        kit.palette
            .colors
            .iter()
            .find(|(n, _)| n.as_str() == name)
            .map(|(_, role)| *role)
    };
    let named: Vec<&str> = spec
        .parts
        .iter()
        .filter_map(|p| p.color.as_ref().map(|c| c.value.as_str()))
        .collect();
    let mut free = HUES.iter().filter(|h| !named.contains(h));
    spec.parts
        .iter()
        .map(|part| {
            let (name, path, span) = match &part.color {
                Some(c) => (Some(c.value.as_str()), c.path.as_str(), c.span),
                None => (
                    free.next().copied(),
                    part.label.path.as_str(),
                    part.label.span,
                ),
            };
            name.and_then(role).ok_or_else(|| {
                let message = match name {
                    Some(name) => no_colour(kit, path, name),
                    None => format!(
                        "{path}: there are {} automatic colours, all taken; name a `color` for \
                         this part.",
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

/// Builds the verified perceptual ramp for `spec`, returning `S012` if neighbouring steps fall
/// below [`MIN_STEP_APART`].
pub(super) fn resolve_ramp(
    figure: &Figure,
    chart: &Chart,
    spec: &HeatmapSpec,
    kit: &Kit,
) -> Result<Vec<Rgb8>, Vec<Diagnostic>> {
    if spec.mid.is_some() {
        diverging(figure, chart, spec, kit)
    } else {
        sequential(figure, chart, spec, kit)
    }
}

pub(super) fn diverging(
    figure: &Figure,
    chart: &Chart,
    spec: &HeatmapSpec,
    kit: &Kit,
) -> Result<Vec<Rgb8>, Vec<Diagnostic>> {
    let one = |d: Diagnostic| vec![d];
    let steps = spec.steps.value;
    let fallback = (chart.name.path.as_str(), chart.span);
    let avoid_dead = spec.values;

    let (low_name, low_role) = lookup_role(
        figure,
        kit,
        spec.low_color.as_ref(),
        DEFAULT_LOW_COLOR,
        fallback,
    )
    .map_err(one)?;
    let (high_name, high_role) = lookup_role(
        figure,
        kit,
        spec.high_color.as_ref(),
        DEFAULT_HIGH_COLOR,
        fallback,
    )
    .map_err(one)?;
    diverging_ramp(kit, low_role, high_role, steps, avoid_dead).map_err(|(dist, max_steps)| {
        let mut diagnostic = Diagnostic::new(
            Code::S012,
            format!(
                "{}: {steps} diverging ramp steps between `{low_name}` and `{high_name}` in \
                 the {} theme have neighbouring colours {}.{} apart in OKLab (under {}.0); \
                 the maximum separable step count for this pair is {max_steps}.",
                spec.steps.path,
                kit.identity.theme,
                dist.div_euclid(10),
                dist.rem_euclid(10),
                MIN_STEP_APART.div_euclid(10),
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(None, &spec.steps.path, spec.steps.span));
        vec![diagnostic]
    })
}

pub(super) fn sequential(
    figure: &Figure,
    chart: &Chart,
    spec: &HeatmapSpec,
    kit: &Kit,
) -> Result<Vec<Rgb8>, Vec<Diagnostic>> {
    let one = |d: Diagnostic| vec![d];
    let steps = spec.steps.value;
    let fallback = (chart.name.path.as_str(), chart.span);
    let avoid_dead = spec.values;

    let (role_name, hue) = lookup_role(
        figure,
        kit,
        spec.color.as_ref(),
        DEFAULT_HEATMAP_COLOR,
        fallback,
    )
    .map_err(one)?;
    sequential_ramp(kit, hue, steps, avoid_dead).map_err(|(dist, max_steps)| {
        let mut diagnostic = Diagnostic::new(
            Code::S012,
            format!(
                "{}: {steps} ramp steps for colour `{role_name}` in the {} theme have \
                 neighbouring colours {}.{} apart in OKLab (under {}.0); the maximum \
                 separable step count for `{role_name}` is {max_steps}.",
                spec.steps.path,
                kit.identity.theme,
                dist.div_euclid(10),
                dist.rem_euclid(10),
                MIN_STEP_APART.div_euclid(10),
            ),
        );
        diagnostic
            .subjects
            .push(figure.subject(None, &spec.steps.path, spec.steps.span));
        vec![diagnostic]
    })
}
