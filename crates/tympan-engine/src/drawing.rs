//! In-process checked display-list export (`#437`).
//!
//! Companion tools (such as `frisket`) embed verified Tympan figures directly into native
//! vector PDFs without re-parsing SVG. [`run_drawing`] runs the exact same checked pipeline
//! as [`crate::run_with`] and returns the verified [`Drawing`] alongside its resolved [`Kit`]
//! only when `Outcome::report.ok()` holds.

use tympan_kit::KitFiles;
use tympan_model::chart::DataFiles;
use tympan_model::drawing::Drawing;
use tympan_model::kit::Kit;

use crate::pipeline::{Options, Outcome, Run, carried_out};

/// A verified figure's display list and resolved kit, returned by [`run_drawing`] only when
/// [`Outcome::report`] passes (`report.ok()`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CheckedDrawing {
    /// The checked display list in scene sub-units (`1024` per scene unit).
    pub drawing: Drawing,
    /// The resolved kit whose `fonts` table matches every [`tympan_model::text::FontInstance`].
    pub kit: Kit,
}

/// Checks a figure and, only if it passes (`outcome.report.ok()`), returns both the [`Outcome`]
/// and its verified [`CheckedDrawing`] for in-process vector embedding.
#[must_use]
#[tauten::pure]
pub fn run_drawing(
    file_name: &str,
    source: &[u8],
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    options: &Options,
) -> (Outcome, Option<CheckedDrawing>) {
    let Run {
        outcome, laid, kit, ..
    } = carried_out(
        file_name,
        source,
        kit_files,
        data,
        options,
        false,
        Vec::new(),
    );
    let checked = if outcome.report.ok() {
        laid.zip(kit).map(|((_, placed), kit)| CheckedDrawing {
            drawing: placed.drawing().clone(),
            kit,
        })
    } else {
        None
    };
    (outcome, checked)
}

#[cfg(test)]
mod tests {
    use tympan_model::chart::NoData;

    use crate::{Options, Want, run_drawing};

    #[test]
    fn run_drawing_returns_checked_display_list_only_when_ok() {
        let valid = b"[figure]\nareas = \"a b\"\n\n[box.a]\nlabel = \"Alpha\"\n\n[box.b]\nlabel = \"Beta\"\n\n[[edge]]\nfrom = \"a\"\nto = \"b\"\n";
        let options = Options {
            theme: "light",
            want: Want::ReportOnly,
            geometry: false,
        };
        let (outcome, checked) = run_drawing("demo.toml", valid, None, &NoData, &options);
        assert!(
            outcome.report.ok(),
            "{:?}",
            outcome.report.findings().diagnostics.as_slice()
        );
        let checked = checked.expect("passing figure returns CheckedDrawing");
        assert!(checked.drawing.width > 0 && checked.drawing.height > 0);
        assert!(!checked.drawing.ops.is_empty());
        assert!(!checked.kit.typography.fonts.is_empty());

        let invalid = b"not valid toml [[[";
        let (bad_outcome, bad_checked) = run_drawing("bad.toml", invalid, None, &NoData, &options);
        assert!(!bad_outcome.report.ok());
        assert!(bad_checked.is_none());
    }
}
