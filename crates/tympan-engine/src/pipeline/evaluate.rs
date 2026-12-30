//! One whole run over a source: the report, the fixes it offers and the file it draws.

use super::*;

mod finish;
mod offers;

/// An outcome, and the figure as it was laid out, when it could be.
pub(crate) struct Run {
    pub(crate) outcome: Outcome,
    pub(crate) laid: Option<(Figure, Placed)>,
    pub(crate) kit: Option<Kit>,
    pub(super) work: u64,
    pub(super) allows: Option<usize>,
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
    let asked = Asked {
        file_name,
        source,
        kit_files,
        data,
        options,
    };
    let mut run = evaluated(&asked, every_frame, also);
    let report = &mut run.outcome.report;
    let fixes = report
        .findings()
        .diagnostics
        .iter()
        .any(|d| !d.fixes.is_empty());
    // A source that does not parse may hold exceptions all the same.
    let excepting = fixes && std::str::from_utf8(source).is_ok_and(|s| s.contains("allow"));
    let Some(text) = std::str::from_utf8(source).ok().filter(|_| excepting) else {
        return run;
    };
    // The exceptions that are unused as the source stands are not a fix's doing.
    let unused = |report: &Report| -> Vec<Option<String>> {
        let found = report.findings().diagnostics.iter();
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
    report.amend(|found| {
        found.retain_fixes(|fix| {
            // A fix of a kit's own file leaves the figure as it is.
            if fix.edits().iter().any(|edit| edit.file.is_some()) {
                return true;
            }
            let Some(fixed) = fixes::apply(text, fix.edits()) else {
                return true;
            };
            let retried = Asked {
                source: fixed.as_bytes(),
                options: &plain,
                ..asked
            };
            let after = evaluated(&retried, false, Vec::new());
            unused(&after.outcome.report)
                .iter()
                .all(|path| had.contains(path))
        })
    });
    run
}

/// What one run was given.
#[derive(Clone, Copy)]
pub(super) struct Asked<'a> {
    pub(super) file_name: &'a str,
    pub(super) source: &'a [u8],
    pub(super) kit_files: Option<&'a dyn KitFiles>,
    pub(super) data: &'a dyn DataFiles,
    pub(super) options: &'a Options<'a>,
}

impl<'a> Asked<'a> {
    fn parse(&self, text: &[u8]) -> Result<Figure, Vec<Diagnostic>> {
        tympan_source::parse_with(self.file_name, text, self.data)
    }

    /// The source as text, which every offer of a fix needs.
    fn text(&self) -> Option<&'a str> {
        std::str::from_utf8(self.source).ok()
    }

    /// What the pipeline says of a figure's source that has no kit of this run's yet.
    fn candidate(&self, text: &[u8]) -> Ran {
        candidate(self.parse(text), self.kit_files, self.data, self.options)
    }
}

/// A figure that was read, with the kit and fonts it is judged with.
pub(super) struct Case<'a> {
    pub(super) asked: &'a Asked<'a>,
    pub(super) figure: &'a Figure,
    pub(super) kit: &'a Kit,
    pub(super) fonts: &'a Fonts,
    /// What the run is to produce, and whether on a paper of its own.
    pub(super) want: Want,
    pub(super) paper: bool,
}

impl Case<'_> {
    /// Another arrangement of the figure, judged with this run's kit. A change of
    /// arrangement reads the same kit but can change the snapped drawing.
    fn tried(&self, figure: &Figure) -> Judged {
        let asked = self.asked;
        trial(figure, self.kit, self.want, asked.kit_files, asked.data)
    }

    /// What the pipeline says of an edited source.
    fn ran(&self, text: &[u8]) -> Ran {
        match self.asked.parse(text) {
            Ok(figure) => ran(self.tried(&figure)),
            Err(found) => unplaced(found),
        }
    }
}

/// A run that never laid its figure out.
struct Unlaid {
    found: Vec<Diagnostic>,
    kit: Option<KitInfo>,
    canvas: Option<Size>,
    work: u64,
    /// How many exceptions the figure states, where it was read.
    allows: Option<usize>,
    texts: Option<Vec<TextEntry>>,
}

impl Unlaid {
    fn run(mut self, asked: &Asked, also: Vec<Diagnostic>) -> Run {
        self.found.extend(also);
        let mut info = run_info(asked.file_name);
        info.kit = self.kit;
        info.canvas = self.canvas;
        let mut outcome = failed(info, self.found);
        texts::attach(&mut outcome.report, self.texts);
        if asked.options.want.plan() {
            outcome.report.set_plan(None);
        }
        Run {
            outcome,
            laid: None,
            kit: None,
            work: self.work,
            allows: self.allows,
        }
    }
}

/// [`run`], with diagnostics of the run that are not of the figure.
pub(super) fn evaluated(asked: &Asked, every_frame: bool, also: Vec<Diagnostic>) -> Run {
    let unread = |found| Unlaid {
        found,
        kit: None,
        canvas: None,
        work: 0,
        allows: None,
        texts: None,
    };
    let figure = match asked.parse(asked.source) {
        Ok(figure) => figure,
        Err(mut found) => {
            offers::unread(asked, &mut found);
            return unread(found).run(asked, also);
        }
    };
    let drawn_texts = texts::collect(&figure);
    let shape_diags = audit_shapes(&figure);
    if !shape_diags.is_empty() {
        let stopped = Unlaid {
            texts: Some(drawn_texts),
            ..unread(shape_diags)
        };
        return stopped.run(asked, also);
    }
    let allows_count = Some(
        figure
            .allows
            .geometry
            .len()
            .saturating_add(figure.allows.warnings.len()),
    );
    let kit = match kit_of(&figure, asked.kit_files, asked.data, asked.options.theme) {
        Ok(kit) => kit,
        Err(mut found) => {
            offers::without_kit(asked, &figure, &mut found);
            let stopped = Unlaid {
                allows: allows_count,
                texts: Some(drawn_texts),
                ..unread(found)
            };
            return stopped.run(asked, also);
        }
    };
    let kit_info = KitInfo {
        name: kit.identity.name.clone(),
        theme: kit.identity.theme.clone(),
        digest: kit.identity.digest.clone(),
    };
    let fonts = fonts_of(&figure, &kit);
    let (want, paper) = asked.options.want.on_paper();
    let case = Case {
        asked,
        figure: &figure,
        kit: &kit,
        fonts: &fonts,
        want,
        paper,
    };
    let Judged {
        placed,
        embedded,
        mut found,
        excused,
        work,
    } = judged(&figure, &kit);
    let canvas = placed.as_ref().map(canvas_of);
    let passed = found.iter().all(|d| d.severity() != Severity::Error);
    let review = themes::review(
        &figure,
        &kit,
        placed.as_ref().filter(|_| passed),
        want,
        asked.kit_files,
        asked.data,
        &mut found,
    );
    let judgement = offers::Judgement {
        passed,
        placed: placed.as_ref(),
        work,
    };
    offers::of_errors(&case, &judgement, &mut found);
    let Some(placed) = placed else {
        let stopped = Unlaid {
            kit: Some(kit_info),
            canvas,
            work,
            allows: allows_count,
            texts: Some(drawn_texts),
            ..unread(found)
        };
        return stopped.run(asked, also);
    };
    offers::of_placed(&case, passed, &placed, work, &mut found);

    let mut info = run_info(asked.file_name);
    info.kit = Some(kit_info);
    info.canvas = canvas;
    let laid_out = finish::LaidOut {
        info,
        placed: &placed,
        embedded: &embedded,
        review,
        found,
        excused,
        passed,
        texts: drawn_texts,
    };
    let outcome = finish::finish(&case, laid_out, every_frame, also);
    Run {
        outcome,
        laid: Some((figure, placed)),
        kit: Some(kit),
        work,
        allows: allows_count,
    }
}

/// Kernel-audit every imported declarative parametric shape (`K011`/`K012`, `#427`, `#233`).
fn audit_shapes(figure: &Figure) -> Vec<Diagnostic> {
    let mut shape_diags = Vec::new();
    for tmpl in figure.imports.shapes.values() {
        shape_diags.extend(tympan_model::shape_pack::audit_template(tmpl));
    }
    shape_diags
}

/// A figure drawn in one theme, for what W011 and its fix ask.
pub(super) fn drawn_in(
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
            .palette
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
