//! The kit and fonts a figure is read with.

use super::*;

/// The kit's fonts as this figure reads its text: with math where it says so.
pub(super) fn fonts_of(figure: &Figure, kit: &Kit) -> Fonts {
    Fonts::new(&kit.typography.fonts)
        .with_math(kit.typography.math.filter(|_| figure.settings.math))
}

/// The kit of a run: its files (`kits::files`) with the figure's `[colors]` added.
pub(super) fn kit_of(
    figure: &Figure,
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    theme: &str,
) -> Result<Kit, Vec<Diagnostic>> {
    let theme = match (theme, &figure.style.theme) {
        ("", Some(declared)) => declared.value.as_str(),
        ("", None) => DEFAULT_THEME,
        (given, _) => given,
    };
    let files = kits::files(figure, kit_files, data)?;
    let stated: Vec<(&Name, &str)> = figure
        .style
        .colors
        .iter()
        .map(|c| (&c.name.value, c.value.value.as_str()))
        .collect();
    let (kit, refused) =
        resolve_with(&files, theme, &stated).map_err(|found| themed(figure, found))?;
    let found: Vec<Diagnostic> = refused
        .into_iter()
        .filter_map(|(at, why)| colors::refused(figure, figure.style.colors.get(at)?, &why))
        .collect();
    if found.is_empty() {
        Ok(kit)
    } else {
        Err(found)
    }
}

/// The fixes of a kit's own faults: edits of its `kit.toml`, each tried like a figure's, and
/// named with the file they edit.
pub(super) fn offer_for_kit(
    figure: &Figure,
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    options: &Options,
    found: &mut [Diagnostic],
) {
    let Ok(files) = kits::files(figure, kit_files, data) else {
        return;
    };
    let name = files.name_of(KIT_FILE);
    let text = files.read(KIT_FILE);
    let Some(Ok(text)) = text.as_deref().map(std::str::from_utf8) else {
        return;
    };
    let pipeline = |text: &[u8]| {
        let changed = kits::Changed { files, text };
        candidate(Ok(figure.clone()), Some(&changed), data, options)
    };
    fixes::offer_for_source(text, &name, &pipeline, found);
    for diagnostic in found {
        if diagnostic.subjects.first().is_some_and(|s| s.file == name) {
            for fix in &mut diagnostic.fixes {
                fix.edit_file(&name);
            }
        }
    }
}

/// An unknown theme that the figure names is pointed at in the figure.
pub(super) fn themed(figure: &Figure, mut found: Vec<Diagnostic>) -> Vec<Diagnostic> {
    for diagnostic in found.iter_mut().filter(|d| d.code() == Code::K006) {
        let mut letters = diagnostic.message.chars();
        if let Some(first) = letters.next() {
            let rest = letters.as_str();
            let stop = if rest.ends_with('?') { "" } else { "." };
            diagnostic.message = format!("{}{rest}{stop}", first.to_uppercase());
        }
        if let Some(subject) = fixes::theme_subject(figure) {
            diagnostic.subjects.insert(0, subject);
        }
    }
    found
}
