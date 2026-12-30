//! Judge the other themes on the same terms as the selected one. Keep only the selected
//! snapped drawing, not a copy of every theme's scene.

use tympan_model::diag::Contrast;

use super::{
    DataFiles, Diagnostic, Figure, JudgedSize, Kit, KitFiles, Placed, Severity, Want, colors,
    contrast, judged, kit_of, raster,
};

#[derive(Default)]
pub(super) struct Review {
    pub(super) sizes: Vec<JudgedSize>,
    pub(super) contrast: Vec<Contrast>,
    pub(super) snapped: Option<raster::Snapped>,
    // Held apart until warning exceptions have been matched, even on a failing pixel grid.
    pub(super) errors: Vec<Diagnostic>,
}

impl Review {
    fn inspect(
        &mut self,
        figure: &Figure,
        placed: &Placed,
        kit: &Kit,
        theme: &str,
        want: Want,
        found: &mut Vec<Diagnostic>,
    ) -> Vec<Diagnostic> {
        self.contrast
            .push(contrast::measured(figure, placed, kit, theme));
        found.extend(contrast::findings(figure, placed, kit, theme));
        let Some(grid) = want.grid(figure, placed) else {
            return Vec::new();
        };
        let result = raster::snap(figure, placed, grid);
        let selected = self.sizes.is_empty();
        self.sizes.push(JudgedSize {
            width_px: grid.width_px,
            scale: grid.scale,
            theme: theme.to_owned(),
            ok: result.is_ok(),
        });
        match result {
            Ok(drawing) => {
                if selected {
                    self.snapped = Some(drawing);
                }
                Vec::new()
            }
            Err(errors) => errors,
        }
    }
}

/// Keep a shared error once, word for word. Name the theme of an error peculiar to it,
/// even when it is the theme the caller selected.
fn merge(primary: &mut Vec<Diagnostic>, selected: &str, mut others: Vec<(&str, Vec<Diagnostic>)>) {
    if others.iter().all(|(_, more)| more == primary) {
        return;
    }
    // Preserve order and cause indices for the selected scene. A partially shared fault
    // keeps a named occurrence for each theme it occurs in.
    for error in primary
        .iter_mut()
        .filter(|d| d.severity() == Severity::Error)
    {
        if others.iter().all(|(_, more)| more.contains(error)) {
            for (_, more) in &mut others {
                more.retain(|d| d != error);
            }
        } else {
            error.message = format!("In the {selected} theme: {}", error.message);
        }
    }
    for (theme, errors) in others {
        for mut error in errors {
            error.message = format!("In the {theme} theme: {}", error.message);
            error.cause = None;
            primary.push(error);
        }
    }
}

pub(super) fn review(
    figure: &Figure,
    kit: &Kit,
    placed: Option<&Placed>,
    want: Want,
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    found: &mut Vec<Diagnostic>,
) -> Review {
    let mut review = Review::default();
    // On a geometry failure we still need to know which themes have the fault. No
    // drawing is snapped and no contrast is reported until the selected scene is sound.
    if let Some(placed) = placed {
        review.errors = review.inspect(figure, placed, kit, &kit.identity.theme, want, found);
    }
    let mut failures: Vec<(&str, Vec<Diagnostic>)> = Vec::new();
    for theme in kit
        .identity
        .themes
        .iter()
        .filter(|t| **t != kit.identity.theme)
    {
        // Use the placement already needed for contrast. Colours are resolved in the drawing,
        // and even a colour role that exists in one theme can be missing in another.
        let other = match kit_of(figure, kit_files, data, theme) {
            Ok(other) => other,
            Err(errors) => {
                failures.push((theme, errors));
                continue;
            }
        };
        let mut checked = judged(figure, &other);
        let errors = if placed.is_some()
            && let Some(placed) = &checked.placed
            && checked
                .found
                .iter()
                .all(|d| d.severity() != Severity::Error)
        {
            colors::add_alike(found, checked.found, theme);
            review.inspect(figure, placed, &other, theme, want, found)
        } else {
            checked.found.retain(|d| d.severity() == Severity::Error);
            checked.found
        };
        failures.push((theme, errors));
    }
    if placed.is_none() {
        merge(found, &kit.identity.theme, failures);
    } else {
        merge(&mut review.errors, &kit.identity.theme, failures);
    }
    review
}
