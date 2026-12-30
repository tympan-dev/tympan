//! `fix`: a figure's tried fixes applied until none is left.

use super::*;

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
        report.edits.changes = Comparison::Impossible;
        report.edits.fix = FixOutcome {
            applied: Some(Vec::new()),
            not_kept: Some(Vec::new()),
            fixed_source: options.dry_run.then_some(None),
        };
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

    report.edits.changes = changes;
    let dry = options.dry_run.then(|| fixed_text.clone());
    report.edits.fix = FixOutcome {
        applied: Some(applied),
        not_kept: Some(not_kept),
        fixed_source: dry,
    };
    Fixed {
        report,
        source: fixed_text,
    }
}

/// Files read through `files`, noting which file each data path is.
pub(super) struct Recording<'a> {
    pub(super) files: &'a dyn DataFiles,
    pub(super) read: RefCell<Vec<(String, String)>>,
}

impl<'a> Recording<'a> {
    pub(super) fn of(files: &'a dyn DataFiles) -> Recording<'a> {
        Recording {
            files,
            read: RefCell::new(Vec::new()),
        }
    }

    /// The data files of `self`, as it names them, that `other` read too.
    pub(super) fn shared_with(&self, other: &Recording<'_>) -> Vec<String> {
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
pub(super) enum Kind {
    Graph,
    Chart,
    Sequence,
    Timeline,
}

impl Kind {
    pub(super) fn of(figure: &Figure) -> Kind {
        if figure.timeline().is_some() {
            return Kind::Timeline;
        }
        match (figure.charts().standalone(), figure.sequence()) {
            (Some(_), _) => Kind::Chart,
            (None, Some(_)) => Kind::Sequence,
            (None, None) => Kind::Graph,
        }
    }

    pub(super) fn said(self) -> &'static str {
        match self {
            Kind::Graph => "a diagram of boxes",
            Kind::Chart => "a chart",
            Kind::Sequence => "a sequence",
            Kind::Timeline => "a timeline",
        }
    }
}

/// The earlier version laid out, or the end of the sentence that says why it cannot be.
pub(super) fn earlier<'a>(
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
    let placed = match (
        figure.charts().standalone(),
        figure.sequence(),
        figure.timeline(),
    ) {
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
