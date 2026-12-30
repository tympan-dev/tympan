//! The fixes a run offers, and the warnings that are found by trying a change.

use super::*;

/// What judging the figure said, for the offers.
pub(super) struct Judgement<'a> {
    /// Whether the figure has no error.
    pub(super) passed: bool,
    pub(super) placed: Option<&'a Placed>,
    pub(super) work: u64,
}

/// The fixes of a source that could not be read.
pub(super) fn unread(asked: &Asked, found: &mut [Diagnostic]) {
    let Some(text) = asked.text() else {
        return;
    };
    let pipeline = |text: &[u8]| asked.candidate(text);
    fixes::offer_for_source(text, asked.file_name, &pipeline, found);
    fixes::offer_named(text, &pipeline, found);
    let repairs = tympan_source::repairs(asked.file_name, asked.source);
    fixes::offer_repairs(text, &pipeline, &repairs, found);
}

/// The fixes of a figure whose kit could not be had.
pub(super) fn without_kit(asked: &Asked, figure: &Figure, found: &mut [Diagnostic]) {
    if let Some(text) = asked.text() {
        let pipeline = |text: &[u8]| asked.candidate(text);
        fixes::offer_for_source(text, asked.file_name, &pipeline, found);
    }
    offer_for_kit(figure, asked.kit_files, asked.data, asked.options, found);
}

/// The fixes of what judging found: of the errors, of a chart's or a timeline's data and of
/// the labels' own language.
pub(super) fn of_errors(case: &Case, judgement: &Judgement, found: &mut [Diagnostic]) {
    let Some(text) = case.asked.text() else {
        return;
    };
    let pipeline = |text: &[u8]| case.ran(text);
    if !judgement.passed {
        of_failed(case, text, judgement, found);
    }
    if judgement.passed {
        for chart in case.figure.charts().all() {
            fixes::offer_left_out(text, &pipeline, chart, found);
            fixes::offer_unix_time(text, &pipeline, chart, found);
        }
    }
    if let Some(timeline) = case.figure.timeline() {
        fixes::offer_timeline(text, &pipeline, timeline, found);
    }
    let (said, mut repairs) = math::check(case.figure, case.kit);
    let (markup_said, markup_repairs) = markup::check(case.figure, case.kit);
    repairs.extend(markup_repairs);
    if !said.is_empty() || !markup_said.is_empty() {
        let stopped = judgement.placed.is_none();
        fixes::offer_math(case.figure, text, &pipeline, &repairs, stopped, found);
    }
}

/// The fixes of a figure with an error: a change of arrangement, a label over two lines or a
/// key removed.
fn of_failed(case: &Case, text: &str, judgement: &Judgement, found: &mut [Diagnostic]) {
    let pipeline = |text: &[u8]| case.ran(text);
    let boxes = judgement.placed.map(box_sizes).unwrap_or_default();
    let stopped = judgement.placed.is_none();
    let labels =
        |only: &BTreeSet<&str>| wrap::labels(case.figure, case.kit, case.fonts, text, Some(only));
    let first = fixes::First {
        boxes: &boxes,
        work: judgement.work,
        stopped,
        labels: &labels,
    };
    fixes::offer(case.figure, text, &pipeline, &first, found);
    keys::offer_removals(case.figure, text, &pipeline, found);
}

/// What needs the figure laid out: type too small for its page, and the warnings of colour and
/// of taste.
pub(super) fn of_placed(
    case: &Case,
    passed: bool,
    placed: &Placed,
    work: u64,
    found: &mut Vec<Diagnostic>,
) {
    let Some(text) = case.asked.text() else {
        return;
    };
    if found.iter().any(legible::of_page) {
        of_small_type(case, text, found);
    }
    if passed {
        warnings(case, text, placed, work, found);
    }
}

fn of_small_type(case: &Case, text: &str, found: &mut [Diagnostic]) {
    // Laid out, and whether it then has neither an error nor type too small for its page.
    let legible = |text: &[u8]| {
        let judged = case.tried(&case.asked.parse(text).ok()?);
        let holds = !judged
            .found
            .iter()
            .any(|d| d.severity() == Severity::Error || legible::of_page(d));
        Some((judged.placed?, holds))
    };
    legible::offer(case.figure, case.kit, text, &legible, found);
}

fn warnings(case: &Case, text: &str, placed: &Placed, work: u64, found: &mut Vec<Diagnostic>) {
    let asked = case.asked;
    let pipeline = |text: &[u8]| {
        let after = asked.parse(text).ok()?;
        let tested = case.tried(&after);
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
    let drawn = |text: &[u8], theme: &str| {
        let figure = asked.parse(text).ok()?;
        drawn_in(&figure, asked.kit_files, asked.data, theme, case.want)
    };
    found.extend(colors::warnings(case.figure, text, case.kit, &drawn));
    found.extend(taste::warnings(
        case.figure,
        case.kit,
        text.as_bytes(),
        placed,
        &pipeline,
        work,
    ));
}
