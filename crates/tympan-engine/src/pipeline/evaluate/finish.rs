//! A laid-out figure carried to its end: exceptions of warnings, the file and the report.

use super::*;

/// A figure that was judged and laid out, with what was found so far.
pub(super) struct LaidOut<'a> {
    pub(super) info: RunInfo,
    pub(super) placed: &'a Placed,
    pub(super) embedded: &'a [(Name, Placed)],
    pub(super) review: themes::Review,
    pub(super) found: Vec<Diagnostic>,
    pub(super) excused: Vec<Excused>,
    /// Whether judging found no error.
    pub(super) passed: bool,
    pub(super) texts: Vec<TextEntry>,
}

/// The file a run drew, and what is said of it.
#[derive(Default)]
struct Filed {
    artifact: Option<Vec<u8>>,
    size: Option<Size>,
    /// The files of the frames before the last.
    earlier: Vec<Vec<u8>>,
}

pub(super) fn finish(
    case: &Case,
    laid_out: LaidOut,
    every_frame: bool,
    also: Vec<Diagnostic>,
) -> Outcome {
    let LaidOut {
        info,
        placed,
        embedded,
        review,
        mut found,
        mut excused,
        passed,
        texts,
    } = laid_out;
    let grid = case.want.grid(case.figure, placed);
    if passed {
        let pixels = grid.map_or_else(
            || raster::whole_width(placed.drawing().width),
            |g| u32::try_from(g.pixels()).unwrap_or(u32::MAX),
        );
        crowded(case.figure, placed, embedded, pixels, &mut found);
    }

    // Whether the figure has no error, so that warnings are given.
    let warned = passed;

    // Exceptions of warnings are judged where warnings are given, and before any file is drawn:
    // what the command line asks for does not decide whether one is used.
    if passed && found.iter().all(|d| d.severity() != Severity::Error) {
        excuse(case, &mut found, &mut excused);
    }
    let passed = passed
        && found
            .iter()
            .all(|d| d.severity() != Severity::Error && catalogue::promoted(d.code()).is_none());

    // The requested width replaces the default, not a page the author stated. Decide this
    // after matching exceptions so an exception for the default never goes stale on export.
    if asked_width(case.want).is_some() {
        found.retain(|d| !legible::default_page(d));
    }
    // Type too small for where the figure is shown, after what else was offered for it.
    narrower(case, None, &mut found);

    // A check and a size-bound file judge the same drawing. Only the latter encodes it.
    let snapped = review.snapped;
    let passed = passed && review.errors.is_empty() && (grid.is_none() || snapped.is_some());
    found.extend(review.errors);
    let shown = snapped
        .as_ref()
        .map(|s| legible::shown(case.figure, placed, &s.drawing));
    let mut filed = Filed::default();
    if passed && case.want.is_file() {
        filed = file(case, placed, snapped, every_frame, &mut found);
    }
    if passed
        && (!case.want.is_file() || filed.artifact.is_some())
        && let Some(asked) = asked_width(case.want)
        && let Some(mut warned) =
            narrow(asked, case.figure, case.kit, placed, &found, shown.as_ref())
    {
        narrower(
            case,
            Some(page_units(asked)),
            std::slice::from_mut(&mut warned),
        );
        found.push(warned);
    }
    let Filed {
        artifact,
        size,
        mut earlier,
    } = filed;
    let clamped_from = asked_width(case.want)
        .filter(|&asked| artifact.is_some() && grid.is_some_and(|g| g.width_px < asked));
    let left_out = (!case.paper && artifact.is_some()).then(|| LeftOut {
        paper: NoPaper::None,
        theme_paper: hex_color(case.kit.palette.paper),
    });
    let wants_plan = case.asked.options.want.plan();
    let mut drawn = None;
    if passed && wants_plan {
        match plan::build(case.figure, case.kit, placed, case.fonts, VERSION) {
            Ok(plan) => drawn = Some(plan),
            Err(why) => found.push(*why),
        }
    }
    found.extend(also);
    let mut report = build(info, found);
    report.texts = Some(texts);
    report.content.reading = Some(words::words(case.figure, placed));
    report.content.judged = review.sizes;
    report.amend(|found| found.excuse(excused, |code| catalogue::slug(code).to_owned()));
    if wants_plan {
        report.set_plan(drawn);
    }
    describe(case, placed, embedded, &mut report);
    // Where warnings are given and no other: a ratio under what it needs never stands without
    // its W002.
    if warned {
        report.looks.contrast = review.contrast;
    }
    if let Some(summary) = frames::summary(case.figure) {
        report.content.frames = Some(summary);
    }
    if case.asked.options.geometry {
        report.content.geometry = Some(geometry(case.figure, placed));
    }
    let artifact = artifact.filter(|_| report.ok());
    earlier.truncate(if artifact.is_some() { earlier.len() } else { 0 });
    let size = size.filter(|_| artifact.is_some());
    let shown = shown.filter(|_| artifact.is_some());
    Outcome {
        report,
        artifact,
        size,
        shown,
        left_out,
        clamped_from,
        earlier,
    }
}

/// W warnings of charts too crowded for the pixels they are shown at.
fn crowded(
    figure: &Figure,
    placed: &Placed,
    embedded: &[(Name, Placed)],
    pixels: u32,
    found: &mut Vec<Diagnostic>,
) {
    if let Some(chart) = figure.charts().standalone() {
        found.extend(tympan_chart::crowded(
            figure,
            chart,
            placed.drawing(),
            pixels,
        ));
        return;
    }
    for (chart, (_, cp)) in figure.charts().embedded().iter().zip(embedded) {
        found.extend(tympan_chart::crowded_in(
            figure,
            chart,
            cp.drawing(),
            placed.drawing().width,
            pixels,
        ));
    }
}

/// The figure's exceptions of warnings, matched, and those that no longer apply.
fn excuse(case: &Case, found: &mut Vec<Diagnostic>, excused: &mut Vec<Excused>) {
    let (figure, kit, asked) = (case.figure, case.kit, case.asked);
    let elsewhere = || {
        let others = kit
            .identity
            .themes
            .iter()
            .filter(|t| **t != kit.identity.theme);
        let source = std::str::from_utf8(asked.source).unwrap_or_default();
        others
            .filter_map(|theme| kit_of(figure, asked.kit_files, asked.data, theme).ok())
            .flat_map(|other| {
                // W002 and W008 have already been collected across the kit. Only W011
                // (a colour moved in another theme) can still use an exception.
                let drawn = |text: &[u8], theme: &str| {
                    let figure = asked.parse(text).ok()?;
                    drawn_in(&figure, asked.kit_files, asked.data, theme, case.want)
                };
                colors::warnings(figure, source, &other, &drawn)
            })
            .collect()
    };
    let retry = |fixed: &[u8]| {
        let after = asked.parse(fixed).ok()?;
        let result = case.tried(&after);
        if result.found.iter().any(|d| {
            d.severity() == Severity::Error && !matches!(d.code(), Code::X001 | Code::X002)
        }) {
            return None;
        }
        Some((canvas_of(result.placed.as_ref()?), result.found))
    };
    let text = asked.text();
    allows::excuse_warnings(figure, text, found, excused, elsewhere, retry);
    if let Some(text) = text {
        allows::retired(figure, text, found, retry);
    }
}

/// The fixes of type too small for where the figure is shown: a label over two lines. `asked`
/// is the width in units the figure is asked for, where that is what is too narrow.
fn narrower(case: &Case, asked: Option<i32>, found: &mut [Diagnostic]) {
    if !found.iter().any(|d| fixes::too_small(d.code())) {
        return;
    }
    let Some(text) = case.asked.text() else {
        return;
    };
    let (figure, kit) = (case.figure, case.kit);
    let pipeline = |text: &[u8]| match case.asked.parse(text) {
        Ok(figure) => {
            let judged = case.tried(&figure);
            let said = asked.and_then(|width| {
                let placed = judged.placed.as_ref()?;
                let small = legible::small(
                    &figure,
                    placed,
                    width.min(placed.drawing().width),
                    kit.typography.min_px,
                )?;
                Some(small.said(Code::W014, false))
            });
            let mut run = ran(judged);
            run.found.extend(said);
            run
        }
        Err(found) => unplaced(found),
    };
    let labels = || wrap::labels(figure, kit, case.fonts, text, None);
    fixes::offer_wrapped(figure, text, &pipeline, &labels, found);
}

/// The file asked for. What stops it from being written is added to `found`.
fn file(
    case: &Case,
    placed: &Placed,
    snapped: Option<raster::Snapped>,
    every_frame: bool,
    found: &mut Vec<Diagnostic>,
) -> Filed {
    let asked = (case.want, case.paper, every_frame);
    let source = case.asked.source;
    match output(
        asked,
        case.figure,
        case.kit,
        source,
        placed,
        case.fonts,
        snapped,
    ) {
        Ok(Written {
            bytes,
            size,
            earlier,
        }) => Filed {
            artifact: Some(bytes),
            size: Some(size),
            earlier,
        },
        Err(more) => {
            found.extend(more);
            Filed::default()
        }
    }
}

/// What the report says of the figure's charts, sequence and colours.
fn describe(case: &Case, placed: &Placed, embedded: &[(Name, Placed)], report: &mut Report) {
    let figure = case.figure;
    if let Some(chart) = figure.charts().standalone() {
        report.content.charts = Some(vec![tympan_chart::summary(chart, placed)]);
    } else if !figure.charts().embedded().is_empty() {
        let summaries: Vec<_> = figure
            .charts()
            .embedded()
            .iter()
            .zip(embedded)
            .map(|(chart, (_, cp))| tympan_chart::summary(chart, cp))
            .collect();
        report.content.charts = Some(summaries);
    }
    if let Some(sequence) = figure.sequence() {
        report.content.sequence = Some(SequenceSummary {
            participants: sequence.participants.len(),
            steps: sequence.steps.len(),
            tested_only: Vec::new(),
        });
    }
    report.looks.colors = colors::moves(figure, case.kit);
}
