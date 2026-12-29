//! The pipeline: bytes to a report and, only when the figure passes, an artifact
//! ([architecture RFC, "Pipeline"]).
//!
//! [`run`] is pure: it takes the source and the kit's files and returns bytes. Writing them is
//! the caller's work.
//!
//! [architecture RFC, "Pipeline"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-architecture.md#pipeline

mod themes;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use tympan_export::{PngOptions, SvgOptions, hex_color, svg};
use tympan_kernel::{Finding, Item, Rect, Role, Scene, admit, check};
use tympan_kit::{KIT_FILE, KitFiles, resolve_with};
use tympan_model::chart::{DataFiles, NoData};
use tympan_model::diag::{
    Bounds, Code, Comparison, Diagnostic, Excused, Geometry, JudgedSize, KitInfo, LeftOut, NoPaper,
    PlacedBorder, PlacedGrid, PlacedItem, PlacedRoute, Report, RunInfo, SequenceSummary, Severity,
    Shown, Size, Subject, Units,
};
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::figure::{Figure, Frames};
use tympan_model::id::{ItemRef, ItemTable, Name};
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;
use tympan_model::span::Located;
use tympan_text::Fonts;

use crate::allows;
use crate::apply::{self, LoopOutcome, Step};
use crate::catalogue;
use crate::changes::{self, Laid};
use crate::chart_embed;
use crate::colors;
use crate::contrast;
use crate::corners;
use crate::findings::from_findings;
use crate::fixes::{self, Ran};
use crate::frames;
use crate::keys;
use crate::kits;
use crate::legible;
use crate::markup;
use crate::math;
use crate::outlines;
use crate::plan;
use crate::raster;
use crate::report::build;
use crate::taste;
use crate::words;
use crate::wrap;

/// The version a report states.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The theme of a run that neither the caller nor the figure names one for.
const DEFAULT_THEME: &str = "light";

/// What a run is to produce.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Want {
    /// The report alone, checked at the figure's page width and scale 1.
    ReportOnly,
    /// Like [`Want::ReportOnly`], with the options of `check`.
    Check {
        /// The width before scaling. Absent: the figure's screen page, else 830.
        width: Option<u32>,
        /// Device pixels to one of `width`, at least 1.
        scale: u32,
        /// Allow the page to enlarge the figure before device scaling.
        upscale: bool,
        /// Include a drawing plan, as for [`Want::Plan`].
        plan: bool,
    },
    /// The report and, if the figure passes, its SVG.
    Svg,
    /// The report and, if the figure passes, its SVG with selectable `<text>` and embedded
    /// subsetted WOFF2 fonts (`--selectable-text`).
    SelectableSvg,
    /// The report and, if the figure passes at this size, its PNG.
    Png {
        /// Its width before the scale; `None` is one pixel to a scene unit.
        width: Option<u32>,
        /// Device pixels to one of `width`, at least 1.
        scale: u32,
        /// Allow a width greater than the canvas.
        upscale: bool,
    },
    /// The animated GIF of the edges in their stated order, snapped as the PNG is.
    Gif {
        /// The width before the scale; the canvas's own when absent.
        width: Option<u32>,
        /// Device pixels to one of `width`.
        scale: u32,
        /// Allow a width greater than the canvas.
        upscale: bool,
    },
    /// The report and, if the figure passes at this width, its SVG snapped for it.
    SnappedSvg {
        /// The device pixels across.
        width: u32,
        /// Allow a width greater than the canvas.
        upscale: bool,
    },
    /// As [`Want::SnappedSvg`], with selectable `<text>` and embedded subsetted WOFF2 fonts.
    SelectableSnappedSvg {
        /// The device pixels across.
        width: u32,
        /// Allow a width greater than the canvas.
        upscale: bool,
    },
    /// The report and, if the figure passes, a file without its paper ([export RFC, "Without
    /// the paper"]).
    ///
    /// [export RFC, "Without the paper"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#without-the-paper
    Bare(Bare),
    /// The report, and in it, if the figure passes, how to draw it in another app
    /// ([plan RFC]).
    ///
    /// [plan RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-drawing-plan.md
    Plan,
}

/// A file that can be had without the paper. A GIF cannot: its pixels are opaque or clear, so
/// every soft edge would be fringed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bare {
    /// As [`Want::Svg`].
    Svg,
    /// As [`Want::SelectableSvg`].
    SelectableSvg,
    /// As [`Want::SnappedSvg`].
    SnappedSvg {
        /// The device pixels across.
        width: u32,
        /// Allow a width greater than the canvas.
        upscale: bool,
    },
    /// As [`Want::SelectableSnappedSvg`].
    SelectableSnappedSvg {
        /// The device pixels across.
        width: u32,
        /// Allow a width greater than the canvas.
        upscale: bool,
    },
    /// As [`Want::Png`].
    Png {
        /// Its width before the scale; `None` is one pixel to a scene unit.
        width: Option<u32>,
        /// Device pixels to one of `width`, at least 1.
        scale: u32,
        /// Allow a width greater than the canvas.
        upscale: bool,
    },
}

impl Want {
    /// The same file with its paper, and whether this one has it. The two differ in nothing
    /// but paint: they are laid out, checked, snapped and warned of alike.
    pub(crate) fn on_paper(self) -> (Want, bool) {
        match self {
            Want::Bare(Bare::Svg) => (Want::Svg, false),
            Want::Bare(Bare::SelectableSvg) => (Want::SelectableSvg, false),
            Want::Bare(Bare::SnappedSvg { width, upscale }) => {
                (Want::SnappedSvg { width, upscale }, false)
            }
            Want::Bare(Bare::SelectableSnappedSvg { width, upscale }) => {
                (Want::SelectableSnappedSvg { width, upscale }, false)
            }
            Want::Bare(Bare::Png {
                width,
                scale,
                upscale,
            }) => (
                Want::Png {
                    width,
                    scale,
                    upscale,
                },
                false,
            ),
            Want::ReportOnly
            | Want::Check { .. }
            | Want::Svg
            | Want::SelectableSvg
            | Want::Png { .. }
            | Want::Gif { .. }
            | Want::SnappedSvg { .. }
            | Want::SelectableSnappedSvg { .. }
            | Want::Plan => (self, true),
        }
    }

    /// Whether there is a file to write.
    pub(crate) fn is_file(self) -> bool {
        !matches!(self, Want::ReportOnly | Want::Plan | Want::Check { .. })
    }

    fn plan(self) -> bool {
        matches!(self, Want::Plan | Want::Check { plan: true, .. })
    }

    /// The pixel grid to judge. Only a plain SVG has none.
    fn grid(self, figure: &Figure, placed: &Placed) -> Option<PngOptions> {
        let page = || {
            figure
                .target
                .as_ref()
                .and_then(|t| t.screen.as_ref())
                .map_or(taste::PAGE, |s| raster::whole_width(s.width_px.value))
        };
        let natural = raster::whole_width(placed.drawing().width);
        let (width_px, scale, upscale) = match self {
            Want::ReportOnly | Want::Plan => (page(), 1, false),
            Want::Check {
                width,
                scale,
                upscale,
                ..
            } => (width.unwrap_or_else(page), scale, upscale),
            Want::Png {
                width,
                scale,
                upscale,
            }
            | Want::Gif {
                width,
                scale,
                upscale,
            } => (width.unwrap_or(natural), scale, upscale),
            Want::SnappedSvg { width, upscale } | Want::SelectableSnappedSvg { width, upscale } => {
                (width, 1, upscale)
            }
            Want::Svg | Want::SelectableSvg | Want::Bare(_) => return None,
        };
        Some(PngOptions { width_px, scale }.fit(natural, upscale))
    }
}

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
    outcome.report.set_changes(changes);
    outcome
}

pub use crate::apply::{FixOptions, Fixed};

/// Applies tried fixes to `source` one after another, checking after each and keeping a fix only
/// when its target diagnostic is gone and the figure is strictly better ([fix command RFC]).
///
/// The returned report is that of the final figure, with `applied`, `not_kept`, `changes` against
/// the original source, and (when `options.dry_run`) `fixed_source`. `Fixed::source` is `Some`
/// only when at least one fix was kept.
///
/// [fix command RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-fix-command.md
#[must_use]
#[tauten::pure]
pub fn fix(
    file_name: &str,
    source: &[u8],
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    options: &FixOptions<'_>,
) -> Fixed {
    const BEFORE_NAME: &str = "the file as it was";
    if let Some(pick) = options.pick
        && (pick == 0 || options.codes.len() != 1)
    {
        return Fixed {
            report: failure(
                file_name,
                Code::S019,
                "'--fix' needs one '--code', such as --code G004 --fix 2.".to_owned(),
            ),
            source: None,
        };
    }

    let initial_reading = Recording::of(data);
    let initial = carried_out(
        file_name,
        source,
        kit_files,
        &initial_reading,
        &options.check,
        false,
        Vec::new(),
    );

    let Ok(initial_text) = std::str::from_utf8(source) else {
        let mut report = initial.outcome.report;
        report.set_changes(Comparison::Impossible);
        report.set_applied(Vec::new());
        report.set_not_kept(Vec::new());
        if options.dry_run {
            report.set_fixed_source(None);
        }
        return Fixed {
            report,
            source: None,
        };
    };

    let initial_laid = initial.laid;
    let initial_step = Step {
        report: initial.outcome.report,
        work: initial.work,
        allows: initial.allows,
    };

    let looped = apply::loop_fixes(initial_text, initial_step, options, |candidate_text| {
        let reading = Recording::of(data);
        let run = carried_out(
            file_name,
            candidate_text.as_bytes(),
            kit_files,
            &reading,
            &options.check,
            false,
            Vec::new(),
        );
        let step = Step {
            report: run.outcome.report,
            work: run.work,
            allows: run.allows,
        };
        (step, (run.laid, reading))
    });

    let LoopOutcome {
        final_step,
        final_payload,
        fixed_text,
        applied,
        not_kept,
    } = match looped {
        Ok(outcome) => outcome,
        Err(message) => {
            return Fixed {
                report: failure(file_name, Code::S019, message),
                source: None,
            };
        }
    };

    let mut report = final_step.report;
    let changes = match (&initial_laid, &final_payload, fixed_text.as_deref()) {
        (
            Some((old_fig, old_placed)),
            Some((Some((new_fig, new_placed)), final_reading)),
            Some(new_text),
        ) if Kind::of(old_fig) == Kind::of(new_fig) => {
            let old = Laid {
                figure: old_fig,
                placed: old_placed,
                source: initial_text,
            };
            let new = Laid {
                figure: new_fig,
                placed: new_placed,
                source: new_text,
            };
            let mut compared = changes::compare(BEFORE_NAME, old, new, routes);
            if let Some(chart) = &mut compared.chart {
                chart.shared_files = final_reading.shared_with(&initial_reading);
            }
            Comparison::Made(Box::new(compared))
        }
        (Some((fig, placed)), None, None) => {
            let same = Laid {
                figure: fig,
                placed,
                source: initial_text,
            };
            let mut compared = changes::compare(BEFORE_NAME, same, same, routes);
            if let Some(chart) = &mut compared.chart {
                chart.shared_files = initial_reading.shared_with(&initial_reading);
            }
            Comparison::Made(Box::new(compared))
        }
        _ => Comparison::Impossible,
    };

    report.set_changes(changes);
    report.set_applied(applied);
    report.set_not_kept(not_kept);
    if options.dry_run {
        report.set_fixed_source(fixed_text.clone());
    }
    Fixed {
        report,
        source: fixed_text,
    }
}

/// Files read through `files`, noting which file each data path is.
struct Recording<'a> {
    files: &'a dyn DataFiles,
    read: RefCell<Vec<(String, String)>>,
}

impl<'a> Recording<'a> {
    fn of(files: &'a dyn DataFiles) -> Recording<'a> {
        Recording {
            files,
            read: RefCell::new(Vec::new()),
        }
    }

    /// The data files of `self`, as it names them, that `other` read too.
    fn shared_with(&self, other: &Recording<'_>) -> Vec<String> {
        let theirs = other.read.borrow();
        self.read
            .borrow()
            .iter()
            .filter(|(_, file)| theirs.iter().any(|(_, f)| f == file))
            .map(|(path, _)| path.clone())
            .collect()
    }
}

impl DataFiles for Recording<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let bytes = self.files.read(path);
        if let (Some(_), Some(file)) = (&bytes, self.files.identity(path)) {
            self.read.borrow_mut().push((path.to_owned(), file));
        }
        bytes
    }

    fn identity(&self, path: &str) -> Option<String> {
        self.files.identity(path)
    }

    fn kit(&self, directory: &str) -> Result<(), String> {
        self.files.kit(directory)
    }

    fn kit_file(&self, directory: &str, path: &str) -> Option<Vec<u8>> {
        self.files.kit_file(directory, path)
    }

    fn kit_file_name(&self, directory: &str, path: &str) -> String {
        self.files.kit_file_name(directory, path)
    }
}

/// What a figure is; only two of one kind are compared.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Graph,
    Chart,
    Sequence,
    Timeline,
}

impl Kind {
    fn of(figure: &Figure) -> Kind {
        if figure.timeline().is_some() {
            return Kind::Timeline;
        }
        match (figure.chart(), figure.sequence()) {
            (Some(_), _) => Kind::Chart,
            (None, Some(_)) => Kind::Sequence,
            (None, None) => Kind::Graph,
        }
    }

    fn said(self) -> &'static str {
        match self {
            Kind::Graph => "a diagram of boxes",
            Kind::Chart => "a chart",
            Kind::Sequence => "a sequence",
            Kind::Timeline => "a timeline",
        }
    }
}

/// The earlier version laid out, or the end of the sentence that says why it cannot be.
fn earlier<'a>(
    before: Before<'a>,
    now: Option<Kind>,
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    theme: &str,
) -> Result<(Figure, Placed, &'a str), String> {
    let source = before
        .source
        .map_err(|why| format!("could not be read: {why}."))?;
    if source.iter().all(u8::is_ascii_whitespace) {
        return Err("is empty.".to_owned());
    }
    let because = |found: Vec<Diagnostic>| {
        let first = found.first();
        let place = first
            .and_then(|d| d.subjects.first())
            .and_then(|s| s.location)
            .map_or_else(String::new, |l| format!(" at its line {}", l.line()));
        let said = first.map_or_else(String::new, |d| {
            format!("{}{place}: {}", d.code(), d.message)
        });
        format!("cannot be laid out. {said}")
    };
    let figure = tympan_source::parse_with(before.name, source, data).map_err(because)?;
    // It parsed, so it is UTF-8.
    let text = std::str::from_utf8(source).map_err(|error| format!("is not UTF-8: {error}."))?;
    let kind = Kind::of(&figure);
    if let Some(now) = now.filter(|&now| now != kind) {
        return Err(format!(
            "is {}, and this figure is {}.",
            kind.said(),
            now.said()
        ));
    }
    let kit = kit_of(&figure, kit_files, data, theme).map_err(because)?;
    let fonts = fonts_of(&figure, &kit);
    let placed = match (figure.chart(), figure.sequence(), figure.timeline()) {
        (Some(chart), _, _) => tympan_chart::place(&figure, chart, &kit, &fonts),
        (None, Some(sequence), _) => tympan_sequence::place(&figure, sequence, &kit, &fonts),
        (None, None, Some(timeline)) => {
            tympan_chart::place_timeline(&figure, timeline, &kit, &fonts)
        }
        (None, None, None) => chart_embed::place_and_merge(&figure, &kit, &fonts)
            .map(|e| e.placed)
            .map_err(|(found, _)| found),
    }
    .map_err(because)?;
    Ok((figure, placed, text))
}

/// The kit's fonts as this figure reads its text: with math where it says so.
fn fonts_of(figure: &Figure, kit: &Kit) -> Fonts {
    Fonts::new(&kit.fonts).with_math(kit.math.filter(|_| figure.math))
}

/// An outcome, and the figure as it was laid out, when it could be.
pub(crate) struct Run {
    pub(crate) outcome: Outcome,
    pub(crate) laid: Option<(Figure, Placed)>,
    pub(crate) kit: Option<Kit>,
    work: u64,
    allows: Option<usize>,
}

/// [`evaluated`], and of its fixes only those that leave every exception used: one whose
/// application would be A001 is not a fix.
pub(crate) fn carried_out(
    file_name: &str,
    source: &[u8],
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    options: &Options,
    every_frame: bool,
    also: Vec<Diagnostic>,
) -> Run {
    let mut run = evaluated(
        file_name,
        source,
        kit_files,
        data,
        options,
        every_frame,
        also,
    );
    let report = &mut run.outcome.report;
    let fixes = report.diagnostics().iter().any(|d| !d.fixes.is_empty());
    // A source that does not parse may hold exceptions all the same.
    let excepting = fixes && std::str::from_utf8(source).is_ok_and(|s| s.contains("allow"));
    let Some(text) = std::str::from_utf8(source).ok().filter(|_| excepting) else {
        return run;
    };
    // The exceptions that are unused as the source stands are not a fix's doing.
    let unused = |report: &Report| -> Vec<Option<String>> {
        let found = report.diagnostics().iter();
        found
            .filter(|d| d.code() == Code::A001)
            .filter_map(|d| d.subjects.first().map(|s| s.path.clone()))
            .collect()
    };
    let had = unused(report);
    let plain = Options {
        theme: options.theme,
        want: Want::ReportOnly,
        geometry: false,
    };
    report.retain_fixes(|fix| {
        // A fix of a kit's own file leaves the figure as it is.
        if fix.edits().iter().any(|edit| edit.file.is_some()) {
            return true;
        }
        let Some(fixed) = fixes::apply(text, fix.edits()) else {
            return true;
        };
        let after = evaluated(
            file_name,
            fixed.as_bytes(),
            kit_files,
            data,
            &plain,
            false,
            Vec::new(),
        );
        unused(&after.outcome.report)
            .iter()
            .all(|path| had.contains(path))
    });
    run
}

/// [`run`], with diagnostics of the run that are not of the figure.
fn evaluated(
    file_name: &str,
    source: &[u8],
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    options: &Options,
    every_frame: bool,
    also: Vec<Diagnostic>,
) -> Run {
    let unlaid = |info: RunInfo,
                  mut found: Vec<Diagnostic>,
                  also: Vec<Diagnostic>,
                  work: u64,
                  allows: Option<usize>| {
        found.extend(also);
        let mut outcome = failed(info, found);
        if options.want.plan() {
            outcome.report.set_plan(None);
        }
        Run {
            outcome,
            laid: None,
            kit: None,
            work,
            allows,
        }
    };
    let (want, paper) = options.want.on_paper();
    let mut info = run_info(file_name);
    let parse = |text: &[u8]| tympan_source::parse_with(file_name, text, data);
    let figure = match parse(source) {
        Ok(figure) => figure,
        Err(mut found) => {
            if let Ok(text) = std::str::from_utf8(source) {
                let pipeline = |text: &[u8]| candidate(parse(text), kit_files, data, options);
                fixes::offer_for_source(text, file_name, &pipeline, &mut found);
                fixes::offer_named(text, &pipeline, &mut found);
                let repairs = tympan_source::repairs(file_name, source);
                fixes::offer_repairs(text, &pipeline, &repairs, &mut found);
            }
            return unlaid(info, found, also, 0, None);
        }
    };
    // Kernel-audit every imported declarative parametric shape (`K011`/`K012`, `#427`, `#233`).
    if !figure.shapes.is_empty() {
        let mut shape_diags = Vec::new();
        for tmpl in figure.shapes.values() {
            shape_diags.extend(tympan_model::shape_pack::audit_template(tmpl));
        }
        if !shape_diags.is_empty() {
            return unlaid(info, shape_diags, also, 0, None);
        }
    }
    let allows_count = Some(
        figure
            .allows
            .len()
            .saturating_add(figure.warning_allows.len()),
    );
    let kit = match kit_of(&figure, kit_files, data, options.theme) {
        Ok(kit) => kit,
        Err(more) => {
            let mut found = more;
            if let Ok(text) = std::str::from_utf8(source) {
                let pipeline = |text: &[u8]| candidate(parse(text), kit_files, data, options);
                fixes::offer_for_source(text, file_name, &pipeline, &mut found);
            }
            offer_for_kit(&figure, kit_files, data, options, &mut found);
            return unlaid(info, found, also, 0, allows_count);
        }
    };
    info.kit = Some(KitInfo {
        name: kit.name.clone(),
        theme: kit.theme.clone(),
        digest: kit.digest.clone(),
    });
    let fonts = fonts_of(&figure, &kit);
    let Judged {
        placed,
        embedded,
        mut found,
        mut excused,
        work,
    } = judged(&figure, &kit);
    info.canvas = placed.as_ref().map(canvas_of);
    let passed = found.iter().all(|d| d.severity() != Severity::Error);
    let review = themes::review(
        &figure,
        &kit,
        placed.as_ref().filter(|_| passed),
        want,
        kit_files,
        data,
        &mut found,
    );
    // A change of arrangement reads the same kit but can change the snapped drawing.
    let tried = |figure: &Figure| trial(figure, &kit, want, kit_files, data);
    let pipeline = |text: &[u8]| match parse(text) {
        Ok(figure) => ran(tried(&figure)),
        Err(found) => unplaced(found),
    };
    if !passed && let Ok(text) = std::str::from_utf8(source) {
        let boxes = placed.as_ref().map(box_sizes).unwrap_or_default();
        let stopped = placed.is_none();
        let labels = |only: &BTreeSet<&str>| wrap::labels(&figure, &kit, &fonts, text, Some(only));
        let first = fixes::First {
            boxes: &boxes,
            work,
            stopped,
            labels: &labels,
        };
        fixes::offer(&figure, text, &pipeline, &first, &mut found);
        keys::offer_removals(&figure, text, &pipeline, &mut found);
    }
    if passed
        && !figure.charts().is_empty()
        && let Ok(text) = std::str::from_utf8(source)
    {
        for chart in figure.charts() {
            fixes::offer_left_out(text, &pipeline, chart, &mut found);
            fixes::offer_unix_time(text, &pipeline, chart, &mut found);
        }
    }
    if let Some(timeline) = figure.timeline()
        && let Ok(text) = std::str::from_utf8(source)
    {
        fixes::offer_timeline(text, &pipeline, timeline, &mut found);
    }
    let (said, mut repairs) = math::check(&figure, &kit);
    let (markup_said, markup_repairs) = markup::check(&figure, &kit);
    repairs.extend(markup_repairs);
    if (!said.is_empty() || !markup_said.is_empty())
        && let Ok(text) = std::str::from_utf8(source)
    {
        let stopped = placed.is_none();
        fixes::offer_math(&figure, text, &pipeline, &repairs, stopped, &mut found);
    }
    let Some(placed) = placed else {
        return unlaid(info, found, also, work, allows_count);
    };
    if found.iter().any(legible::of_page)
        && let Ok(text) = std::str::from_utf8(source)
    {
        // Laid out, and whether it then has neither an error nor type too small for its page.
        let legible = |text: &[u8]| {
            let judged = tried(&parse(text).ok()?);
            let holds = !judged
                .found
                .iter()
                .any(|d| d.severity() == Severity::Error || legible::of_page(d));
            Some((judged.placed?, holds))
        };
        legible::offer(&figure, &kit, text, &legible, &mut found);
    }
    if passed && let Ok(text) = std::str::from_utf8(source) {
        let pipeline = |text: &[u8]| {
            let after = parse(text).ok()?;
            let tested = tried(&after);
            let mut grid_ok = true;
            for error in tested
                .found
                .iter()
                .filter(|d| d.severity() == Severity::Error)
            {
                if !matches!(error.code(), Code::X001 | Code::X002) {
                    return None;
                }
                grid_ok = false;
            }
            Some((tested.placed?, grid_ok))
        };
        let drawn =
            |text: &[u8], theme: &str| drawn_in(&parse(text).ok()?, kit_files, data, theme, want);
        found.extend(colors::warnings(&figure, text, &kit, &drawn));
        found.extend(taste::warnings(
            &figure,
            &kit,
            text.as_bytes(),
            &placed,
            &pipeline,
            work,
        ));
    }

    let grid = want.grid(&figure, &placed);
    if passed {
        let pixels = grid.map_or_else(
            || raster::whole_width(placed.drawing().width),
            |g| g.width_px.saturating_mul(g.scale),
        );
        if let Some(chart) = figure.chart() {
            found.extend(tympan_chart::crowded(
                &figure,
                chart,
                placed.drawing(),
                pixels,
            ));
        } else {
            for (chart, (_, cp)) in figure.embedded_charts().iter().zip(&embedded) {
                found.extend(tympan_chart::crowded_in(
                    &figure,
                    chart,
                    cp.drawing(),
                    placed.drawing().width,
                    pixels,
                ));
            }
        }
    }

    // Whether the figure has no error, so that warnings are given.
    let warned = passed;

    // Exceptions of warnings are judged where warnings are given, and before any file is drawn:
    // what the command line asks for does not decide whether one is used.
    if passed && found.iter().all(|d| d.severity() != Severity::Error) {
        let elsewhere = || {
            let others = kit.themes.iter().filter(|t| **t != kit.theme);
            let source = std::str::from_utf8(source).unwrap_or_default();
            others
                .filter_map(|theme| kit_of(&figure, kit_files, data, theme).ok())
                .flat_map(|other| {
                    // W002 and W008 have already been collected across the kit. Only W011
                    // (a colour moved in another theme) can still use an exception.
                    let drawn = |text: &[u8], theme: &str| {
                        drawn_in(&parse(text).ok()?, kit_files, data, theme, want)
                    };
                    colors::warnings(&figure, source, &other, &drawn)
                })
                .collect()
        };
        let retry = |fixed: &[u8]| {
            let after = parse(fixed).ok()?;
            let result = tried(&after);
            if result.found.iter().any(|d| {
                d.severity() == Severity::Error && !matches!(d.code(), Code::X001 | Code::X002)
            }) {
                return None;
            }
            Some((canvas_of(result.placed.as_ref()?), result.found))
        };
        let text = std::str::from_utf8(source).ok();
        allows::excuse_warnings(&figure, text, &mut found, &mut excused, elsewhere, retry);
        if let Some(text) = text {
            allows::retired(&figure, text, &mut found, retry);
        }
    }
    let passed = passed
        && found
            .iter()
            .all(|d| d.severity() != Severity::Error && catalogue::promoted(d.code()).is_none());

    // The requested width replaces the default, not a page the author stated. Decide this
    // after matching exceptions so an exception for the default never goes stale on export.
    if asked_width(want).is_some() {
        found.retain(|d| !legible::default_page(d));
    }
    // Type too small for where the figure is shown, after what else was offered for it.
    let narrower = |asked: Option<i32>, found: &mut [Diagnostic]| {
        if !found.iter().any(|d| fixes::too_small(d.code())) {
            return;
        }
        let Ok(text) = std::str::from_utf8(source) else {
            return;
        };
        let pipeline = |text: &[u8]| match parse(text) {
            Ok(figure) => {
                let judged = tried(&figure);
                let said = asked.and_then(|width| {
                    let placed = judged.placed.as_ref()?;
                    let small = legible::small(
                        &figure,
                        placed,
                        width.min(placed.drawing().width),
                        kit.min_px,
                    )?;
                    Some(small.said(Code::W014, false))
                });
                let mut run = ran(judged);
                run.found.extend(said);
                run
            }
            Err(found) => unplaced(found),
        };
        let labels = || wrap::labels(&figure, &kit, &fonts, text, None);
        fixes::offer_wrapped(&figure, text, &pipeline, &labels, found);
    };
    narrower(None, &mut found);

    // A check and a size-bound file judge the same drawing. Only the latter encodes it.
    let snapped = review.snapped;
    let passed = passed && review.errors.is_empty() && (grid.is_none() || snapped.is_some());
    found.extend(review.errors);
    let shown = snapped
        .as_ref()
        .map(|s| legible::shown(&figure, &placed, &s.drawing));
    let (mut artifact, mut size) = (None, None);
    let mut earlier = Vec::new();
    if passed && want.is_file() {
        let asked = (want, paper, every_frame);
        match output(asked, &figure, &kit, source, &placed, &fonts, snapped) {
            Ok(Written {
                bytes,
                size: of,
                earlier: before,
            }) => {
                earlier = before;
                (artifact, size) = (Some(bytes), Some(of));
            }
            Err(more) => found.extend(more),
        }
    }
    if passed
        && (!want.is_file() || artifact.is_some())
        && let Some(asked) = asked_width(want)
        && let Some(mut warned) = narrow(asked, &figure, &kit, &placed, &found, shown.as_ref())
    {
        narrower(Some(page_units(asked)), std::slice::from_mut(&mut warned));
        found.push(warned);
    }
    let clamped_from = asked_width(want)
        .filter(|&asked| artifact.is_some() && grid.is_some_and(|g| g.width_px < asked));
    let left_out = (!paper && artifact.is_some()).then(|| LeftOut {
        paper: NoPaper::None,
        theme_paper: hex_color(kit.paper),
    });
    let mut drawn = None;
    if passed && options.want.plan() {
        match plan::build(&figure, &kit, &placed, &fonts, VERSION) {
            Ok(plan) => drawn = Some(plan),
            Err(why) => found.push(*why),
        }
    }
    found.extend(also);
    let mut report = build(info, found);
    report.set_reading(words::words(&figure, &placed));
    report.set_judged(review.sizes);
    report.set_excused(excused, |code| catalogue::slug(code).to_owned());
    if options.want.plan() {
        report.set_plan(drawn);
    }
    if let Some(chart) = figure.chart() {
        report.set_charts(vec![tympan_chart::summary(chart, &placed)]);
    } else if !figure.embedded_charts().is_empty() {
        let summaries: Vec<_> = figure
            .embedded_charts()
            .iter()
            .zip(&embedded)
            .map(|(chart, (_, cp))| tympan_chart::summary(chart, cp))
            .collect();
        report.set_charts(summaries);
    }
    if let Some(sequence) = figure.sequence() {
        report.set_sequence(SequenceSummary {
            participants: sequence.participants.len(),
            steps: sequence.steps.len(),
            tested_only: Vec::new(),
        });
    }
    report.set_colors(colors::moves(&figure, &kit));
    // Where warnings are given and no other: a ratio under what it needs never stands without
    // its W002.
    if warned {
        report.set_contrast(review.contrast);
    }
    if let Some(summary) = frames::summary(&figure) {
        report.set_frames(summary);
    }
    if options.geometry {
        report.set_geometry(geometry(&figure, &placed));
    }
    let artifact = artifact.filter(|_| report.ok());
    earlier.truncate(if artifact.is_some() { earlier.len() } else { 0 });
    let size = size.filter(|_| artifact.is_some());
    let shown = shown.filter(|_| artifact.is_some());
    Run {
        outcome: Outcome {
            report,
            artifact,
            size,
            shown,
            left_out,
            clamped_from,
            earlier,
        },
        laid: Some((figure, placed)),
        kit: Some(kit),
        work,
        allows: allows_count,
    }
}

/// A figure drawn in one theme, for what W011 and its fix ask.
fn drawn_in(
    figure: &Figure,
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    theme: &str,
    want: Want,
) -> Option<colors::Drawn> {
    let kit = kit_of(figure, kit_files, data, theme).ok()?;
    // The colour trial itself visits each theme.
    let judged = trial_in(figure, &kit, want);
    let placed = judged.placed.as_ref()?;
    Some(colors::Drawn {
        passed: judged.found.iter().all(|d| d.severity() != Severity::Error),
        lines: kit
            .colors
            .iter()
            .map(|(name, role)| (name.clone(), role.line))
            .collect(),
        moved: colors::moved(figure, &kit)
            .into_iter()
            .map(|(name, _)| name.clone())
            .collect(),
        faint: contrast::findings(figure, placed, &kit, theme).len(),
        canvas: Some(canvas_of(placed)),
    })
}

/// A figure placed, if it could be, and everything said of it.
struct Judged {
    placed: Option<Placed>,
    /// Standalone-frame placements of embedded charts, in `figure.embedded_charts()` order.
    embedded: Vec<(Name, Placed)>,
    found: Vec<Diagnostic>,
    excused: Vec<Excused>,
    work: u64,
}

/// A fix may leave the scene sound but introduce a finding on the requested pixel grid.
fn trial(
    figure: &Figure,
    kit: &Kit,
    want: Want,
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
) -> Judged {
    let mut result = trial_in(figure, kit, want);
    if result.found.iter().all(|d| d.severity() != Severity::Error) {
        for theme in kit.themes.iter().filter(|t| **t != kit.theme) {
            let mut errors = match kit_of(figure, kit_files, data, theme) {
                Ok(other) => trial_in(figure, &other, want).found,
                Err(errors) => errors,
            };
            errors.retain(|d| d.severity() == Severity::Error);
            if !errors.is_empty() {
                result.found.extend(errors);
                break;
            }
        }
    }
    result
}

fn trial_in(figure: &Figure, kit: &Kit, want: Want) -> Judged {
    let mut result = judged(figure, kit);
    if let Some(placed) = &result.placed
        && result.found.iter().all(|d| d.severity() != Severity::Error)
        && let Err(more) = trial_grid(figure, placed, want)
    {
        result.found.extend(more);
    }
    result
}

fn trial_grid(figure: &Figure, placed: &Placed, want: Want) -> Result<(), Vec<Diagnostic>> {
    if let Some(grid) = want.grid(figure, placed) {
        raster::snap(figure, placed, grid)?;
    }
    Ok(())
}

/// Lays the figure out and judges its scene before snapping.
fn judged(figure: &Figure, kit: &Kit) -> Judged {
    let (mut found, _) = math::check(figure, kit);
    let (markup_found, _) = markup::check(figure, kit);
    found.extend(markup_found);
    // Math or inline markup that cannot be set is not drawn at all, never half drawn.
    if found.iter().any(|d| d.severity() == Severity::Error) {
        return Judged {
            placed: None,
            embedded: Vec::new(),
            found,
            excused: Vec::new(),
            work: 0,
        };
    }
    // Each figure that is judged reads its text by its own switch, a repaired one too.
    let fonts = &fonts_of(figure, kit);
    // A chart and a sequence are placed by their own stages; a diagram by layout, which
    // counts its work (pre-placing and merging any embedded charts).
    let (placed, work, embedded, extra_findings) = match (figure.chart(), figure.sequence()) {
        (Some(chart), _) => (
            tympan_chart::place(figure, chart, kit, fonts),
            0,
            Vec::new(),
            Vec::new(),
        ),
        (None, Some(sequence)) => (
            tympan_sequence::place(figure, sequence, kit, fonts),
            0,
            Vec::new(),
            Vec::new(),
        ),
        (None, None) => match figure.timeline() {
            Some(timeline) => (
                tympan_chart::place_timeline(figure, timeline, kit, fonts),
                0,
                Vec::new(),
                Vec::new(),
            ),
            None => match chart_embed::place_and_merge(figure, kit, fonts) {
                Ok(ep) => (Ok(ep.placed), ep.work, ep.charts, ep.extra_findings),
                Err((more, work)) => (Err(more), work, Vec::new(), Vec::new()),
            },
        },
    };
    let placed = match placed {
        Ok(placed) => placed,
        Err(more) => {
            found.extend(more);
            return Judged {
                placed: None,
                embedded: Vec::new(),
                found,
                excused: Vec::new(),
                work,
            };
        }
    };
    let placed = outlines::dressed(figure, kit, placed);
    let crossing = corners::crossed(figure, kit, &placed);
    let refused = |mut found: Vec<Diagnostic>, crossing: Vec<Diagnostic>| {
        found.extend(crossing);
        Judged {
            placed: None,
            embedded: Vec::new(),
            found,
            excused: Vec::new(),
            work,
        }
    };
    if !crossing.own.is_empty() {
        return refused(found, crossing.own);
    }
    let (checked, excused) = judge_excusing(figure, placed.scene(), placed.items());
    // What a neighbour paints over a corner is for the checker to say; where it lets the figure
    // pass, the corner is still not painted across.
    let passed = checked.iter().all(|d| d.severity() != Severity::Error);
    if passed && !crossing.foreign.is_empty() {
        return refused(found, crossing.foreign);
    }
    found.extend(taste::target(figure, &placed));
    found.extend(taste::screen(figure, kit, &placed));
    found.extend(checked);
    found.extend(check_curves(figure, &placed));
    found.extend(outlines::findings(figure, &placed));
    found.extend(keys::findings(figure, kit));
    found.extend(extra_findings);
    if let Some(chart) = figure.chart() {
        found.extend(tympan_chart::findings(
            figure,
            chart,
            placed.scene(),
            placed.items(),
            placed.drawing(),
        ));
    }
    if let Some(timeline) = figure.timeline() {
        let drawing = placed.drawing();
        found.extend(tympan_chart::timeline_findings(figure, timeline, drawing));
    }
    Judged {
        placed: Some(placed),
        embedded,
        found,
        excused,
        work,
    }
}

/// Verifies every certified curved/direct route (`OpKind::Curve`) with the proved Lean 4 kernel
/// predicates (`curve_in_rect`, `pieces_meet`) and checks curve heads and zone/callout overlays
/// stay within the figure's canvas, enforcing Hard Rule 1 (`#428`).
fn check_curves(figure: &Figure, placed: &Placed) -> Vec<Diagnostic> {
    use tympan_kernel::curve::{curve_in_rect, pieces_meet};
    use tympan_kernel::geom;
    let mut out = Vec::new();
    let scene = placed.scene();
    let canvas = scene.canvas;
    for op in &placed.drawing().ops {
        match &op.kind {
            OpKind::Curve { pieces, .. } => {
                if pieces.iter().any(|p| !curve_in_rect(*p, canvas)) {
                    out.push(of_file(
                        &figure.file,
                        Code::G001,
                        "A curved route leaves the figure's canvas.".to_owned(),
                    ));
                }
                if pieces.windows(2).any(|w| !pieces_meet(w[0], w[1])) {
                    out.push(of_file(
                        &figure.file,
                        Code::G009,
                        "A curved route's pieces do not join cleanly.".to_owned(),
                    ));
                }
            }
            OpKind::Polygon { points, .. }
                if scene
                    .items
                    .get(op.item)
                    .is_some_and(|i| i.role == Role::Box) =>
            {
                if let Some(r) = points_rect(points)
                    && !geom::contains(canvas, r)
                {
                    out.push(of_file(
                        &figure.file,
                        Code::G001,
                        "A curved route's arrowhead leaves the figure's canvas.".to_owned(),
                    ));
                }
            }
            OpKind::Rule {
                from, to, width, ..
            } if op.item == 0 && scene.items.first().is_some_and(|i| i.role != Role::Box) => {
                let half = width.saturating_add(1) / 2;
                let r = Rect {
                    x0: from.x.min(to.x).saturating_sub(half),
                    y0: from.y.min(to.y).saturating_sub(half),
                    x1: from.x.max(to.x).saturating_add(half),
                    y1: from.y.max(to.y).saturating_add(half),
                };
                if !geom::contains(canvas, r) {
                    out.push(of_file(
                        &figure.file,
                        Code::G001,
                        "A callout leader leaves the figure's canvas.".to_owned(),
                    ));
                }
            }
            _ => {}
        }
    }
    out
}

fn points_rect(points: &[tympan_model::geom::Point]) -> Option<Rect> {
    let first = *points.first()?;
    let mut r = Rect {
        x0: first.x,
        y0: first.y,
        x1: first.x,
        y1: first.y,
    };
    for p in points.iter().skip(1) {
        r.x0 = r.x0.min(p.x);
        r.y0 = r.y0.min(p.y);
        r.x1 = r.x1.max(p.x);
        r.y1 = r.y1.max(p.y);
    }
    Some(r)
}

pub(crate) fn canvas_of(placed: &Placed) -> Size {
    let canvas = placed.scene().canvas;
    Size {
        width: Units(canvas.x1),
        height: Units(canvas.y1),
    }
}

/// The width and height of each box, in whole units rounded up.
fn box_sizes(placed: &Placed) -> BTreeMap<Name, (i64, i64)> {
    let up = |v: i32| i64::from(v).saturating_add(1023).div_euclid(1024);
    let items = placed.scene().items.iter().zip(placed.items().iter());
    items
        .filter_map(|(item, what)| match what {
            // A container's symbol goes by its name too.
            ItemRef::Box(name) if item.role == Role::Box => {
                let r = item.rect;
                let size = (up(r.x1.saturating_sub(r.x0)), up(r.y1.saturating_sub(r.y0)));
                Some((name.clone(), size))
            }
            ItemRef::Box(_)
            | ItemRef::Figure
            | ItemRef::BoxLabel(_)
            | ItemRef::BoxNote(_)
            | ItemRef::Row(..)
            | ItemRef::Edge(_)
            | ItemRef::EdgeLabel(_)
            | ItemRef::EndLabel(..)
            | ItemRef::EdgeMark(_)
            | ItemRef::Chart(..)
            | ItemRef::Step(_)
            | ItemRef::Sequence
            | ItemRef::Key(..) => None,
        })
        .collect()
}

fn ran(judged: Judged) -> Ran {
    Ran {
        canvas: judged.placed.as_ref().map(canvas_of),
        boxes: judged.placed.as_ref().map(box_sizes).unwrap_or_default(),
        found: judged.found,
        work: judged.work,
    }
}

pub(crate) fn unplaced(found: Vec<Diagnostic>) -> Ran {
    Ran {
        found,
        canvas: None,
        boxes: BTreeMap::new(),
        work: 0,
    }
}

/// A run from the text alone, for a candidate of a figure that did not parse.
fn candidate(
    parsed: Result<Figure, Vec<Diagnostic>>,
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    options: &Options,
) -> Ran {
    let figure = match parsed {
        Ok(figure) => figure,
        Err(found) => return unplaced(found),
    };
    match kit_of(&figure, kit_files, data, options.theme) {
        Ok(kit) => ran(trial(
            &figure,
            &kit,
            options.want.on_paper().0,
            kit_files,
            data,
        )),
        Err(found) => unplaced(found),
    }
}

/// What the checker says of a figure's scene, with the figure's exceptions applied: a diagnostic
/// for each finding that no `[[allow]]` excuses and for each `[[allow]]` that excuses nothing.
/// `items` says what each scene item stands for; any exception already in `scene` is replaced.
#[must_use]
#[tauten::pure]
pub fn judge(figure: &Figure, scene: &Scene, items: &ItemTable) -> Vec<Diagnostic> {
    judge_excusing(figure, scene, items).0
}

/// [`judge`], and what the figure's exceptions excuse: the findings that `check` gives without
/// them and not with them, each described as if it had been reported.
#[must_use]
#[tauten::pure]
pub fn judge_excusing(
    figure: &Figure,
    scene: &Scene,
    items: &ItemTable,
) -> (Vec<Diagnostic>, Vec<Excused>) {
    let mut scene = scene.clone();
    scene.allows.clear();
    let admitted = match admit(scene) {
        Ok(admitted) => admitted,
        Err(refusal) => {
            let message = format!("The scene was not admitted by the checker: {refusal:?}.");
            return (vec![of_file(&figure.file, Code::I001, message)], Vec::new());
        }
    };
    let violations = check(&admitted);
    let resolved = allows::resolve(figure, items, &violations);
    let mut scene = admitted.scene().clone();
    scene.allows = resolved.allows;
    // Without an exception there is one run of `check`. With exceptions the only reason to
    // refuse the scene is that they are more than the kernel's `ALLOW_LIMIT`, since they name
    // items of violations just found. Every violation then stands, so the figure fails.
    let allowed = (!scene.allows.is_empty())
        .then(|| admit(scene.clone()).ok().map(|admitted| check(&admitted)));
    let findings = allowed.flatten().unwrap_or_else(|| violations.clone());
    let mut found = from_findings(&findings, &scene, items, figure);
    found.extend(resolved.unused);
    found.extend(in_frames(figure, &scene, items, &findings));
    let excused: Vec<_> = violations
        .iter()
        .filter(|violation| !findings.contains(violation))
        .filter_map(|&violation| Some((violation, allows::excuse(figure, items, violation)?)))
        .collect();
    let (violations, excuses): (Vec<_>, Vec<_>) = excused.into_iter().unzip();
    let excused = from_findings(&violations, &scene, items, figure)
        .into_iter()
        .zip(excuses)
        .map(|(finding, allow)| Excused { finding, allow })
        .collect();
    (found, excused)
}

/// Every earlier frame is checked too: what one of them alone would find.
fn in_frames(
    figure: &Figure,
    scene: &Scene,
    items: &ItemTable,
    findings: &[Finding],
) -> Vec<Diagnostic> {
    let Some(revealed) = figure.frames() else {
        return Vec::new();
    };
    let of: Vec<u8> = items.iter().map(|item| revealed.of(item)).collect();
    let mut run = |part: Scene| admit(part).ok().map(|admitted| check(&admitted));
    let Some(more) = frames::earlier(scene, &of, revealed.count(), findings, &mut run) else {
        let message = "The scene of a frame was not admitted by the checker.".to_owned();
        return vec![of_file(&figure.file, Code::I001, message)];
    };
    let said = more.into_iter().flat_map(|(frame, finding)| {
        let found = from_findings(&[finding], scene, items, figure);
        found.into_iter().map(move |mut diagnostic| {
            diagnostic.message = format!("In frame {frame}: {}", diagnostic.message);
            diagnostic
        })
    });
    said.collect()
}

fn run_info(file_name: &str) -> RunInfo {
    RunInfo {
        tympan: VERSION.to_owned(),
        figure: file_name.to_owned(),
        kit: None,
        canvas: None,
    }
}

fn failed(info: RunInfo, found: Vec<Diagnostic>) -> Outcome {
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
fn of_file(file_name: &str, code: Code, message: String) -> Diagnostic {
    let mut diagnostic = Diagnostic::new(code, message);
    diagnostic.subjects.push(Subject {
        id: None,
        path: None,
        file: file_name.to_owned(),
        location: None,
    });
    diagnostic
}

/// The kit of a run: its files (`kits::files`) with the figure's `[colors]` added.
fn kit_of(
    figure: &Figure,
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    theme: &str,
) -> Result<Kit, Vec<Diagnostic>> {
    let theme = match (theme, &figure.theme) {
        ("", Some(declared)) => declared.value.as_str(),
        ("", None) => DEFAULT_THEME,
        (given, _) => given,
    };
    let files = kits::files(figure, kit_files, data)?;
    let stated: Vec<(&Name, &str)> = figure
        .colors
        .iter()
        .map(|c| (&c.name.value, c.value.value.as_str()))
        .collect();
    let (kit, refused) =
        resolve_with(&files, theme, &stated).map_err(|found| themed(figure, found))?;
    let found: Vec<Diagnostic> = refused
        .into_iter()
        .filter_map(|(at, why)| colors::refused(figure, figure.colors.get(at)?, &why))
        .collect();
    if found.is_empty() {
        Ok(kit)
    } else {
        Err(found)
    }
}

/// The fixes of a kit's own faults: edits of its `kit.toml`, each tried like a figure's, and
/// named with the file they edit.
fn offer_for_kit(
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
fn themed(figure: &Figure, mut found: Vec<Diagnostic>) -> Vec<Diagnostic> {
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

/// The width in pixels the command line asks for.
fn asked_width(want: Want) -> Option<u32> {
    match want {
        Want::Check { width, .. } | Want::Png { width, .. } | Want::Gif { width, .. } => width,
        Want::SnappedSvg { width, .. } | Want::SelectableSnappedSvg { width, .. } => Some(width),
        Want::Svg | Want::SelectableSvg | Want::Bare(_) | Want::ReportOnly | Want::Plan => None,
    }
}

/// Even a page wider than the range of scene units can fit the canvas at its own size.
fn page_units(asked: u32) -> i32 {
    i32::try_from(asked)
        .unwrap_or(i32::MAX)
        .saturating_mul(1024)
}

/// W014 for a width asked on the command line, unless the figure's own page has said it.
fn narrow(
    asked: u32,
    figure: &Figure,
    kit: &Kit,
    placed: &Placed,
    found: &[Diagnostic],
    shown: Option<&Shown>,
) -> Option<Diagnostic> {
    if found.iter().any(|d| d.code() == Code::W014) {
        return None;
    }
    let width = page_units(asked);
    let small = legible::small(
        figure,
        placed,
        width.min(placed.drawing().width),
        kit.min_px,
    )?;
    // Routes are meant to read as the stronger line.
    let thin = kit.edge.stroke > kit.plain.stroke
        && shown.is_some_and(|s| s.route_px.is_some() && s.route_px <= s.border_px);
    Some(small.said(Code::W014, thin))
}

/// A file of a run, and what goes with it.
struct Written {
    bytes: Vec<u8>,
    size: Size,
    /// The files of the frames before the last, when they were asked for.
    earlier: Vec<Vec<u8>>,
}

/// The file asked for and, with it, that of each earlier frame: one layout and one snapping
/// serve them all, so that nothing moves from one to the next.
fn output(
    (want, paper, every_frame): (Want, bool, bool),
    figure: &Figure,
    kit: &Kit,
    source: &[u8],
    placed: &Placed,
    fonts: &Fonts,
    snapped: Option<raster::Snapped>,
) -> Result<Written, Vec<Diagnostic>> {
    let selectable_text = matches!(
        want,
        Want::SelectableSvg | Want::SelectableSnappedSvg { .. }
    );
    // A snapped or selectable file draws something else than the plain one, so its ids are its own.
    let ids = match want {
        Want::SnappedSvg { .. } => {
            let width = snapped.as_ref().map_or(0, |s| s.size.width.0 >> 10);
            format!("{}@{width}", kit.theme)
        }
        Want::SelectableSnappedSvg { .. } => {
            let width = snapped.as_ref().map_or(0, |s| s.size.width.0 >> 10);
            format!("{}@{width}+selectable", kit.theme)
        }
        Want::SelectableSvg => format!("{}+selectable", kit.theme),
        Want::Svg
        | Want::Bare(_)
        | Want::Png { .. }
        | Want::Gif { .. }
        | Want::ReportOnly
        | Want::Check { .. }
        | Want::Plan => kit.theme.clone(),
    };
    let svg = |drawing: &Drawing, ids: &str| {
        draw(
            figure,
            kit,
            source,
            ids,
            (drawing, paper, selectable_text),
            fonts,
        )
        .map_err(|why| vec![of_file(&figure.file, Code::I001, why)])
    };
    // The frames before the last: what of the whole drawing has appeared by each.
    let stated = figure.frames();
    let of: Vec<u8> = stated.as_ref().map_or_else(Vec::new, |revealed| {
        placed
            .items()
            .iter()
            .map(|item| revealed.of(item))
            .collect()
    });
    let count = stated.as_ref().map_or(1, Frames::count);
    let part = |whole: &Drawing, frame| (frame, frames::drawing_of(whole, &of, frame));
    let before = |whole: &Drawing| -> Vec<(u8, Drawing)> {
        let count = if every_frame { count } else { 1 };
        (1..count).map(|frame| part(whole, frame)).collect()
    };
    let drawn = |whole: &Drawing, size: Size| {
        // Their ids are their own, so that the frames can stand in one page.
        let earlier = before(whole)
            .iter()
            .map(|(frame, part)| svg(part, &format!("{ids}#{frame}")))
            .collect::<Result<_, _>>()?;
        Ok(Written {
            bytes: svg(whole, &ids)?,
            size,
            earlier,
        })
    };
    let canvas = placed.scene().canvas;
    match (want, snapped) {
        (Want::Png { .. }, Some(mut snapped)) => {
            let bytes = raster::raster(figure, placed, (&snapped, paper), fonts)?;
            let mut earlier = Vec::new();
            for (_, part) in before(&snapped.drawing) {
                snapped.drawing = part;
                earlier.push(raster::raster(figure, placed, (&snapped, paper), fonts)?);
            }
            Ok(Written {
                bytes,
                size: snapped.size,
                earlier,
            })
        }
        (Want::Gif { .. }, Some(snapped)) => {
            let bytes = if stated.is_some() {
                let frames: Vec<Drawing> = (1..=count)
                    .map(|frame| part(&snapped.drawing, frame).1)
                    .collect();
                raster::stepped(figure, &frames, fonts)?
            } else {
                raster::animation(figure, placed, &snapped, fonts)?
            };
            Ok(Written {
                bytes,
                size: snapped.size,
                earlier: Vec::new(),
            })
        }
        (Want::SnappedSvg { .. } | Want::SelectableSnappedSvg { .. }, Some(snapped)) => {
            drawn(&snapped.drawing, snapped.size)
        }
        (Want::Svg | Want::SelectableSvg, None) => {
            let size = Size {
                width: Units(canvas.x1),
                height: Units(canvas.y1),
            };
            drawn(placed.drawing(), size)
        }
        _ => Err(vec![of_file(
            &figure.file,
            Code::I001,
            "The checked drawing does not match the requested file.".to_owned(),
        )]),
    }
}

/// A drawing of the figure as SVG.
fn draw(
    figure: &Figure,
    kit: &Kit,
    source: &[u8],
    variant: &str,
    (drawing, paper, selectable_text): (&Drawing, bool, bool),
    fonts: &Fonts,
) -> Result<Vec<u8>, String> {
    // A chart's picture depends on its data too.
    let mut of = source.to_vec();
    for chart in figure.charts() {
        of.extend(format!("{:?}{:?}", chart.x, chart.series).into_bytes());
    }
    let prefix = id_prefix(&of, &kit.digest, variant);
    let options = SvgOptions {
        title: written(figure.title.as_ref()),
        desc: written(figure.alt.as_ref()),
        id_prefix: &prefix,
        paper,
        selectable_text,
    };
    svg(drawing, fonts, &options).map_err(|error| format!("The SVG could not be written: {error}."))
}

/// The text of an optional value, empty when absent.
fn written(value: Option<&Located<String>>) -> &str {
    value.map_or("", |v| v.value.as_str())
}

/// A prefix for the ids of the SVG, from what is drawn: FNV-1a over the source, the kit's
/// digest and the theme, with the width of a snapped file.
fn id_prefix(source: &[u8], digest: &str, theme: &str) -> String {
    let parts = [source, digest.as_bytes(), theme.as_bytes()];
    let hash = parts
        .iter()
        .flat_map(|part| part.iter().chain([&0]))
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    format!("t{hash:016x}")
}

/// The drawn line stops under its arrowheads, but an author reasons about where the edge leaves
/// and arrives: the borders of the boxes, which is where the route's first and last segment items
/// end.
fn reach_the_border(points: &mut [[Units; 2]], first: usize, items: &[Item]) {
    let Some(last) = points.len().checked_sub(2) else {
        return;
    };
    let leg = |number: usize| {
        let item = items.get(first.saturating_add(number))?;
        (item.role == Role::Segment).then_some(item.rect)
    };
    if let ([.., next, end], Some(leg)) = (&mut *points, leg(last)) {
        stretch(end, *next, leg);
    }
    if let ([end, next, ..], Some(leg)) = (points, leg(0)) {
        stretch(end, *next, leg);
    }
}

/// Moves the end of a line, away from the point before it, to where its leg ends.
fn stretch(end: &mut [Units; 2], next: [Units; 2], leg: Rect) {
    let (axis, low, high) = if next[1].0 == end[1].0 {
        (0, leg.x0, leg.x1)
    } else {
        (1, leg.y0, leg.y1)
    };
    if let (Some(&Units(start)), Some(end)) = (next.get(axis), end.get_mut(axis)) {
        *end = Units(if end.0 >= start { high } else { low });
    }
}

/// For every edge that runs as one line with others, the first of those edges in the file.
pub(crate) fn stems(placed: &Placed) -> BTreeMap<usize, usize> {
    let mut sharing: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for edge in &placed.scene().edges {
        let what = placed.items().get(edge.first);
        if let (Some(trunk), Some(&ItemRef::Edge(number))) = (edge.trunk, what) {
            sharing.entry(trunk).or_default().push(number);
        }
    }
    let mut stems = BTreeMap::new();
    for numbers in sharing.into_values() {
        if let (Some(&first), true) = (numbers.iter().min(), numbers.len() > 1) {
            stems.extend(numbers.into_iter().map(|number| (number, first)));
        }
    }
    stems
}

/// The border of item `item` as it is drawn: `None` where it is no box, or one that names none.
fn border(figure: &Figure, placed: &Placed, what: &ItemRef, item: usize) -> Option<PlacedBorder> {
    let ItemRef::Box(name) = what else {
        return None;
    };
    figure.box_named(name)?.border.as_ref()?;
    let mut own = placed.drawing().ops.iter().filter(|op| op.item == item);
    own.find_map(|op| match &op.kind {
        OpKind::Rect { stroke, dash, .. } | OpKind::Outline { stroke, dash, .. } => {
            Some(PlacedBorder {
                stroke: Units((*stroke)?.width),
                dash: dash.as_ref().map(|b| [Units(b.dash.on), Units(b.dash.off)]),
            })
        }
        OpKind::Route { .. }
        | OpKind::Head { .. }
        | OpKind::Polygon { .. }
        | OpKind::Area { .. }
        | OpKind::Glyphs { .. }
        | OpKind::Rule { .. }
        | OpKind::Line { .. }
        | OpKind::Dot { .. }
        | OpKind::Curve { .. }
        | OpKind::Symbol { .. } => None,
    })
}

/// Every item and route of a placed figure, by the ids an author knows.
fn geometry(figure: &Figure, placed: &Placed) -> Geometry {
    let items = placed
        .scene()
        .items
        .iter()
        .zip(placed.items().iter())
        .enumerate()
        .map(|(n, (item, what))| PlacedItem {
            id: match (what, item.role) {
                (ItemRef::Box(_), Role::Label) => format!("{}.symbol", figure.report_id(what)),
                _ => figure.report_id(what),
            },
            role: match item.role {
                Role::Box => "box",
                Role::Label => "label",
                Role::Segment => "segment",
                Role::Mark => "mark",
            },
            rect: Bounds::from(item.rect),
            slot: (item.role == Role::Label).then(|| Bounds::from(item.slot)),
            border: border(figure, placed, what, n).filter(|_| item.role == Role::Box),
        })
        .collect();
    let stems = stems(placed);
    let routes = routes(placed)
        .into_iter()
        .map(|(edge, points)| PlacedRoute {
            id: figure.report_id(&ItemRef::Edge(edge)),
            points,
            stem: stems
                .get(&edge)
                .map(|&first| figure.report_id(&ItemRef::Edge(first))),
        })
        .collect();
    let sizes = |list: &[i32]| list.iter().map(|&size| Units(size)).collect();
    let grids = placed
        .grids()
        .iter()
        .map(|grid| PlacedGrid {
            id: grid
                .container
                .as_ref()
                .map(|name| figure.report_id(&ItemRef::Box(name.clone()))),
            columns: sizes(&grid.columns),
            column_gaps: sizes(&grid.column_gaps),
            rows: sizes(&grid.rows),
            row_gaps: sizes(&grid.row_gaps),
        })
        .collect();
    Geometry {
        items,
        routes,
        grids,
    }
}

/// Each edge's corners, from the border it leaves to the border it reaches.
pub(crate) fn routes(placed: &Placed) -> Vec<(usize, Vec<[Units; 2]>)> {
    placed
        .drawing()
        .ops
        .iter()
        .filter_map(|op| {
            let OpKind::Route { points, .. } = &op.kind else {
                return None;
            };
            let &ItemRef::Edge(edge) = placed.items().get(op.item)? else {
                return None;
            };
            let mut points: Vec<_> = points.iter().map(|p| [Units(p.x), Units(p.y)]).collect();
            reach_the_border(&mut points, op.item, &placed.scene().items);
            Some((edge, points))
        })
        .collect()
}
