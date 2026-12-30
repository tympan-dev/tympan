//! The ways into the pipeline, and what each gives back.

use super::*;

/// How to run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Options<'a> {
    /// The kit theme. Empty: the figure's `theme`, else `light`.
    pub theme: &'a str,
    /// What to produce.
    pub want: Want,
    /// Whether the report says where everything is.
    pub geometry: bool,
}

/// The result of a run.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Outcome {
    /// The report. Its `artifacts` are empty: whoever writes a file records it.
    pub report: Report,
    /// The file's bytes, `None` unless they were asked for and the report is `ok`.
    pub artifact: Option<Vec<u8>>,
    /// The artifact's size: scene units, or device pixels for a size-bound output.
    pub size: Option<Size>,
    /// A requested width that would have enlarged the figure, before device scaling.
    pub clamped_from: Option<u32>,
    /// What a reader of the artifact gets, when its size is in pixels.
    pub shown: Option<Shown>,
    /// What the report says of an artifact that was drawn without its paper.
    pub left_out: Option<LeftOut>,
    /// The files of the frames before the last, which is `artifact`: only of [`run_frames`] and
    /// a figure with `reveal`.
    pub earlier: Vec<Vec<u8>>,
}

/// A report of a run that could not start, such as for an unreadable file: not `ok`, with one
/// diagnostic of the whole `file_name`.
#[must_use]
pub fn failure(file_name: &str, code: Code, message: String) -> Report {
    build(run_info(file_name), vec![of_file(file_name, code, message)])
}

/// Checks a figure and, when asked and only if it passes, draws it.
///
/// `file_name` is how diagnostics name the source. `kit_files` are the files of the kit to use
/// instead of the built-in one; a figure that names another kit than the built-in one is refused
/// without them. A chart that names a data file is refused: give its files to [`run_with`].
#[must_use]
#[tauten::pure]
pub fn run(
    file_name: &str,
    source: &[u8],
    kit_files: Option<&dyn KitFiles>,
    options: &Options,
) -> Outcome {
    run_with(file_name, source, kit_files, &NoData, options)
}

/// [`run`], reading the data files a chart names through `data`.
#[must_use]
#[tauten::pure]
pub fn run_with(
    file_name: &str,
    source: &[u8],
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    options: &Options,
) -> Outcome {
    carried_out(
        file_name,
        source,
        kit_files,
        data,
        options,
        false,
        Vec::new(),
    )
    .outcome
}

/// [`run_with`], and of a figure with `reveal` also the file of each frame before the last
/// ([frames RFC]), in order. An SVG, snapped or not, or a PNG; `artifact` is the last frame,
/// the same bytes as without frames.
///
/// [frames RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-frames.md
#[must_use]
#[tauten::pure]
pub fn run_frames(
    file_name: &str,
    source: &[u8],
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    options: &Options,
) -> Outcome {
    carried_out(
        file_name,
        source,
        kit_files,
        data,
        options,
        true,
        Vec::new(),
    )
    .outcome
}

/// An earlier version of a figure, to compare with.
#[derive(Clone, Copy, Debug)]
pub struct Before<'a> {
    /// How the report names it.
    pub name: &'a str,
    /// Its source, or why it could not be read.
    pub source: Result<&'a [u8], &'a str>,
}

/// [`run`], and in the report's `changes` what differs from an earlier version of the figure
/// ([diagnostics RFC, "What changed since an earlier version"]). The comparison changes nothing
/// else of the report. An earlier version that cannot be laid out is S023.
///
/// [diagnostics RFC, "What changed since an earlier version"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-diagnostics-and-cli.md#what-changed-since-an-earlier-version
#[must_use]
#[tauten::pure]
pub fn run_against(
    file_name: &str,
    source: &[u8],
    before: Before,
    kit_files: Option<&dyn KitFiles>,
    options: &Options,
) -> Outcome {
    run_against_with(
        file_name, source, before, kit_files, &NoData, &NoData, options,
    )
}

/// [`run_against`], reading the data files a chart names, and the kit a figure names, through
/// `data` for this version and through `data_before` for the earlier one.
#[must_use]
#[tauten::pure]
pub fn run_against_with(
    file_name: &str,
    source: &[u8],
    before: Before,
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    data_before: &dyn DataFiles,
    options: &Options,
) -> Outcome {
    let reading = Recording::of(data);
    let kind = tympan_source::parse_with(file_name, source, &reading)
        .ok()
        .map(|figure| Kind::of(&figure));
    let reading_before = Recording::of(data_before);
    let earlier = earlier(before, kind, kit_files, &reading_before, options.theme);
    let shared = reading.shared_with(&reading_before);
    let mut also = Vec::new();
    let earlier = match earlier {
        Ok(earlier) => Some(earlier),
        Err(why) => {
            let message = format!("Nothing was compared: the earlier version {why}");
            also.push(of_file(before.name, Code::S023, message));
            None
        }
    };
    let Run {
        mut outcome, laid, ..
    } = carried_out(file_name, source, kit_files, data, options, false, also);
    let changes = match (earlier, laid, std::str::from_utf8(source)) {
        (Some((figure, placed, text)), Some((now, at)), Ok(source)) => {
            let old = Laid {
                figure: &figure,
                placed: &placed,
                source: text,
            };
            let new = Laid {
                figure: &now,
                placed: &at,
                source,
            };
            let mut changes = changes::compare(before.name, old, new, routes);
            if let Some(chart) = &mut changes.chart {
                chart.shared_files = shared;
            } else if !shared.is_empty() {
                for chart in changes.charts.values_mut() {
                    chart.shared_files.clone_from(&shared);
                }
            }
            Comparison::Made(Box::new(changes))
        }
        _ => Comparison::Impossible,
    };
    outcome.report.edits.changes = changes;
    outcome
}

pub(super) fn run_info(file_name: &str) -> RunInfo {
    RunInfo {
        tympan: VERSION.to_owned(),
        figure: file_name.to_owned(),
        kit: None,
        canvas: None,
    }
}

pub(super) fn failed(info: RunInfo, found: Vec<Diagnostic>) -> Outcome {
    Outcome {
        report: build(info, found),
        artifact: None,
        size: None,
        shown: None,
        left_out: None,
        clamped_from: None,
        earlier: Vec::new(),
    }
}

/// A diagnostic about a whole file.
pub(super) fn of_file(file_name: &str, code: Code, message: String) -> Diagnostic {
    let mut diagnostic = Diagnostic::new(code, message);
    diagnostic.subjects.push(Subject {
        id: None,
        path: None,
        file: file_name.to_owned(),
        location: None,
    });
    diagnostic
}
