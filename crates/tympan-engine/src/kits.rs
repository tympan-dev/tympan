//! Which files the kit of a run is read from, and the fixes of a kit's faults ([kit format,
//! "Which kit draws a figure"]).
//!
//! [kit format, "Which kit draws a figure"]: https://github.com/tympan-dev/tympan/blob/main/docs/spec/kit.md#which-kit-draws-a-figure

use tympan_kit::{BUILTIN_NAME, Builtin, KIT_FILE, KitFiles};
use tympan_model::chart::DataFiles;
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::Figure;

/// The files a run reads its kit from: given with `--kit`, named by the figure, or built in.
#[derive(Clone, Copy)]
pub(crate) enum Files<'a> {
    Given(&'a dyn KitFiles),
    Named {
        data: &'a dyn DataFiles,
        directory: &'a str,
    },
    Builtin,
}

impl KitFiles for Files<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        match self {
            Files::Given(files) => files.read(path),
            Files::Named { data, directory } => data.kit_file(directory, path),
            Files::Builtin => Builtin.read(path),
        }
    }

    fn name_of(&self, path: &str) -> String {
        match self {
            Files::Given(files) => files.name_of(path),
            Files::Named { data, directory } => data.kit_file_name(directory, path),
            Files::Builtin => path.to_owned(),
        }
    }
}

/// A path of `[figure] kit` as it may be written.
fn relative(path: &str) -> bool {
    !path.contains('\\') && path.split('/').all(|part| !part.is_empty())
}

/// The files of the run's kit: `--kit` first, then the figure's, then the built-in one.
pub(crate) fn files<'a>(
    figure: &'a Figure,
    given: Option<&'a dyn KitFiles>,
    data: &'a dyn DataFiles,
) -> Result<Files<'a>, Vec<Diagnostic>> {
    if let Some(given) = given {
        return Ok(Files::Given(given));
    }
    let Some(declared) = figure
        .style
        .kit
        .as_ref()
        .filter(|k| k.value != BUILTIN_NAME)
    else {
        return Ok(Files::Builtin);
    };
    let directory = declared.value.as_str();
    let opened = if relative(directory) {
        data.kit(directory)
    } else {
        Err("a kit's path is relative to the figure, with / between its parts.".to_owned())
    };
    match opened {
        Ok(()) => Ok(Files::Named { data, directory }),
        Err(why) => {
            let mut diagnostic = Diagnostic::new(
                Code::K001,
                format!("The figure names the kit '{directory}', and {why}"),
            );
            diagnostic
                .subjects
                .push(figure.subject(None, &declared.path, declared.span));
            Err(vec![diagnostic])
        }
    }
}

/// A kit whose `kit.toml` is another text: how a fix of it is tried.
pub(crate) struct Changed<'a> {
    pub(crate) files: Files<'a>,
    pub(crate) text: &'a [u8],
}

impl KitFiles for Changed<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        if path == KIT_FILE {
            Some(self.text.to_vec())
        } else {
            self.files.read(path)
        }
    }

    fn name_of(&self, path: &str) -> String {
        self.files.name_of(path)
    }
}
