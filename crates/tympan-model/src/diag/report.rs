//! Building a report and what may be added to it afterwards.

use crate::diag_fix::FixOutcome;
use crate::plan::Plan;
use crate::texts::TextEntry;

use super::{
    AppliedFix, ArrangedSummary, Artifact, ChartSummary, Code, ColorMove, Comparison, Contrast,
    Counts, Diagnostic, Excused, Fix, FrameSummary, Geometry, JudgedSize, KitInfo, NotKeptFix,
    Reading, Report, RunInfo, SCHEMA, SequenceSummary, Severity, Size,
};

/// By severity, source position and code, each diagnostic followed by those it causes.
fn sort(diagnostics: &mut Vec<Diagnostic>) {
    let root = |i: usize| {
        diagnostics
            .get(i)
            .and_then(|d| d.cause)
            .filter(|&c| c != i && diagnostics.get(c).is_some_and(|c| c.cause.is_none()))
    };
    let key = |i: usize| {
        let at = root(i).unwrap_or(i);
        (
            diagnostics.get(at).map(Diagnostic::order),
            at,
            root(i).is_some(),
            diagnostics.get(i).map(Diagnostic::order),
        )
    };
    let mut order: Vec<usize> = (0..diagnostics.len()).collect();
    order.sort_by(|&a, &b| key(a).cmp(&key(b)));
    let causes: Vec<Option<usize>> = order
        .iter()
        .map(|&old| root(old).and_then(|c| order.iter().position(|&o| o == c)))
        .collect();
    let mut left: Vec<Option<Diagnostic>> = diagnostics.drain(..).map(Some).collect();
    for (old, cause) in order.into_iter().zip(causes) {
        if let Some(mut diagnostic) = left.get_mut(old).and_then(Option::take) {
            diagnostic.cause = cause;
            diagnostics.push(diagnostic);
        }
    }
}

impl Report {
    /// Builds a report: names each diagnostic from the catalogue, sorts them by severity,
    /// source position and code, counts them, and decides `ok`.
    ///
    /// `ok` is true only when there is no error **and** a scene was computed with a kit. A run
    /// that computed a scene must have put every finding of `check` into `diagnostics`.
    pub fn new(
        run: RunInfo,
        mut diagnostics: Vec<Diagnostic>,
        slug: impl Fn(Code) -> String,
    ) -> Report {
        for diagnostic in &mut diagnostics {
            diagnostic.slug = slug(diagnostic.code);
            if diagnostic.severity() == Severity::Error {
                diagnostic.blocks = true;
            }
        }
        sort(&mut diagnostics);
        let error = diagnostics
            .iter()
            .filter(|d| d.severity() == Severity::Error)
            .count();
        let counts = Counts {
            error,
            warning: diagnostics.len().saturating_sub(error),
            excused: 0,
        };
        let mut report = Report {
            schema: SCHEMA,
            tympan: run.tympan,
            ok: false,
            sound: false,
            clean: false,
            figure: run.figure,
            kit: run.kit,
            canvas: run.canvas,
            counts,
            diagnostics,
            excused: Vec::new(),
            artifacts: Vec::new(),
            reading: None,
            judged: Vec::new(),
            geometry: None,
            charts: None,
            sequence: None,
            frames: None,
            colors: Vec::new(),
            contrast: Vec::new(),
            changes: Comparison::NotAsked,
            fix: FixOutcome::default(),
            arranged: None,
            texts: None,
            plan: None,
        };
        report.refresh();
        report
    }

    fn refresh(&mut self) {
        self.sound = self.counts.error == 0 && self.canvas.is_some() && self.kit.is_some();
        let has_blocking = self.diagnostics.iter().any(|d| d.blocks);
        self.ok = self.sound && !has_blocking;
        let has_reading = self.diagnostics.iter().any(|d| d.code.is_reading_rule())
            || self
                .excused
                .iter()
                .any(|e| e.finding.code.is_reading_rule());
        self.clean = self.sound && !has_reading;
    }

    /// Whether the figure passed: `sound`, with no unexcused finding of a promoted rule.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.ok
    }

    /// Whether the figure has no error and a scene was computed with a kit.
    #[must_use]
    pub fn sound(&self) -> bool {
        self.sound
    }

    /// Whether the figure is `sound` and has no finding of a reading rule, excused or not.
    #[must_use]
    pub fn clean(&self) -> bool {
        self.clean
    }

    /// The counts by severity.
    #[must_use]
    pub fn counts(&self) -> Counts {
        self.counts
    }

    /// The diagnostics, in report order.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// What the figure's exceptions excuse, in the order of the diagnostics.
    #[must_use]
    pub fn excused(&self) -> &[Excused] {
        &self.excused
    }

    /// Says what the figure's exceptions excuse: names each from the catalogue, sorts them and
    /// counts them. Updates `clean`, while changing neither `sound` nor `ok`.
    pub fn set_excused(&mut self, mut excused: Vec<Excused>, slug: impl Fn(Code) -> String) {
        for entry in &mut excused {
            entry.finding.slug = slug(entry.finding.code);
        }
        excused.sort_by(|a, b| a.finding.order().cmp(&b.finding.order()));
        self.counts.excused = excused.len();
        self.excused = excused;
        self.refresh();
    }

    /// The figure's file.
    #[must_use]
    pub fn figure(&self) -> &str {
        &self.figure
    }

    /// Tympan's version.
    #[must_use]
    pub fn tympan(&self) -> &str {
        &self.tympan
    }

    /// The kit, when one was resolved.
    #[must_use]
    pub fn kit(&self) -> Option<&KitInfo> {
        self.kit.as_ref()
    }

    /// The canvas, when a scene was computed.
    #[must_use]
    pub fn canvas(&self) -> Option<Size> {
        self.canvas
    }

    /// The files written.
    #[must_use]
    pub fn artifacts(&self) -> &[Artifact] {
        &self.artifacts
    }

    /// Records a written file. A report that is not `ok` takes none and returns `false`: a
    /// failed run writes nothing (hard rule 1).
    #[must_use]
    pub fn add_artifact(&mut self, artifact: Artifact) -> bool {
        if self.ok {
            self.artifacts.push(artifact);
        }
        self.ok
    }

    /// Says what the figure's charts hold.
    pub fn set_charts(&mut self, charts: Vec<ChartSummary>) {
        self.charts = Some(charts);
    }

    /// Says what the figure's sequence holds.
    pub fn set_sequence(&mut self, sequence: SequenceSummary) {
        self.sequence = Some(sequence);
    }

    /// Says what each frame of the figure adds.
    pub fn set_frames(&mut self, frames: Vec<FrameSummary>) {
        self.frames = Some(frames);
    }

    /// What each frame adds, for a figure with `reveal`.
    #[must_use]
    pub fn frames(&self) -> Option<&[FrameSummary]> {
        self.frames.as_deref()
    }

    /// Drops the warnings that `keep` does not; errors stay.
    pub fn retain_warnings(&mut self, keep: impl Fn(&Diagnostic) -> bool) {
        self.diagnostics
            .retain(|d| d.severity() == Severity::Error || keep(d));
        self.counts.warning = self.diagnostics.len().saturating_sub(self.counts.error);
        self.refresh();
    }

    /// Adds the warnings of the same figure in another theme, each one that no diagnostic here
    /// is about already: by its code and subjects. `theme` is named in a message that names none.
    /// Errors are left to the report of their own theme.
    pub fn add_warnings(&mut self, more: &[Diagnostic], theme: &str) {
        for diagnostic in more {
            let known = self
                .diagnostics
                .iter()
                .any(|d| d.code == diagnostic.code && d.subjects == diagnostic.subjects);
            if diagnostic.severity() != Severity::Warning || known {
                continue;
            }
            let mut diagnostic = diagnostic.clone();
            diagnostic.cause = None;
            if !diagnostic.message.contains(" theme") {
                diagnostic.message = format!("In the {theme} theme: {}", diagnostic.message);
            }
            self.diagnostics.push(diagnostic);
            self.counts.warning = self.counts.warning.saturating_add(1);
        }
        sort(&mut self.diagnostics);
        self.refresh();
    }

    /// Adds what the exceptions excuse in another theme, each entry that none here is about
    /// already, as [`Report::add_warnings`] does with warnings.
    pub fn add_excused(&mut self, more: &[Excused], theme: &str) {
        for entry in more {
            let (finding, had) = (&entry.finding, &self.excused);
            let known = had
                .iter()
                .any(|d| d.finding.code == finding.code && d.finding.subjects == finding.subjects);
            if finding.severity() != Severity::Warning || known {
                continue;
            }
            let mut entry = entry.clone();
            if !entry.finding.message.contains(" theme") {
                let message = &entry.finding.message;
                entry.finding.message = format!("In the {theme} theme: {message}");
            }
            self.excused.push(entry);
        }
        self.excused
            .sort_by(|a, b| a.finding.order().cmp(&b.finding.order()));
        self.counts.excused = self.excused.len();
        self.refresh();
    }

    /// Takes away each fix that `keep` refuses.
    pub fn retain_fixes(&mut self, mut keep: impl FnMut(&Fix) -> bool) {
        for diagnostic in &mut self.diagnostics {
            diagnostic.fixes.retain(&mut keep);
        }
    }

    /// The stated colours drawn other than written.
    #[must_use]
    pub fn colors(&self) -> &[ColorMove] {
        &self.colors
    }

    /// Says which stated colours are drawn other than written.
    pub fn set_colors(&mut self, colors: Vec<ColorMove>) {
        self.colors = colors;
    }

    /// The sizes and themes checked on the pixel grid.
    #[must_use]
    pub fn judged(&self) -> &[JudgedSize] {
        &self.judged
    }

    /// Records the attempted sizes. A failed attempt also has its error in the diagnostics.
    pub fn set_judged(&mut self, judged: Vec<JudgedSize>) {
        self.judged = judged;
    }

    /// The contrast measured in each kit theme, selected theme first.
    #[must_use]
    pub fn contrast(&self) -> &[Contrast] {
        &self.contrast
    }

    /// Says what contrast was measured.
    pub fn set_contrast(&mut self, contrast: Vec<Contrast>) {
        self.contrast = contrast;
    }

    /// The comparison with an earlier version.
    #[must_use]
    pub fn changes(&self) -> &Comparison {
        &self.changes
    }

    /// Records the comparison an author asked for. It says nothing about the figure: `ok`, the
    /// counts and the diagnostics stay as they are.
    pub fn set_changes(&mut self, changes: Comparison) {
        self.changes = changes;
    }

    /// Fixes applied and kept by `tympan fix`; `None` outside a `fix` run.
    #[must_use]
    pub fn applied(&self) -> Option<&[AppliedFix]> {
        self.fix.applied.as_deref()
    }

    /// Fixes tried by `tympan fix` and not kept; `None` outside a `fix` run.
    #[must_use]
    pub fn not_kept(&self) -> Option<&[NotKeptFix]> {
        self.fix.not_kept.as_deref()
    }

    /// Records the `tympan fix` outcomes (`applied`, `not_kept`, and optional `--dry-run` source).
    pub fn set_fix_outcomes(
        &mut self,
        applied: Vec<AppliedFix>,
        not_kept: Vec<NotKeptFix>,
        fixed_source: Option<Option<String>>,
    ) {
        self.fix = FixOutcome {
            applied: Some(applied),
            not_kept: Some(not_kept),
            fixed_source,
        };
    }

    /// The rewritten figure source under `tympan fix --dry-run` or `tympan arrange --dry-run`:
    /// `None` outside `--dry-run`, `Some(None)` when unchanged, `Some(Some(text))` when changed.
    #[must_use]
    pub fn fixed_source(&self) -> Option<Option<&str>> {
        self.fix.fixed_source.as_ref().map(Option::as_deref)
    }

    /// Summary of a `tympan arrange` run; `None` outside `arrange`.
    #[must_use]
    pub fn arranged(&self) -> Option<&ArrangedSummary> {
        self.arranged.as_ref()
    }

    /// Records the summary of a `tympan arrange` run and optional `--dry-run` source.
    pub fn set_arranged(&mut self, summary: ArrangedSummary, fixed_source: Option<Option<String>>) {
        self.arranged = Some(summary);
        self.fix.fixed_source = fixed_source;
    }

    /// Every text drawn by the figure (plus `figure.alt`), when the figure parsed.
    #[must_use]
    pub fn texts(&self) -> Option<&[TextEntry]> {
        self.texts.as_deref()
    }

    /// Records the drawn texts collected from the parsed figure.
    pub fn set_texts(&mut self, texts: Vec<TextEntry>) {
        self.texts = Some(texts);
    }

    /// The drawing plan: `None` when none was asked for, `Some(None)` when there is none.
    #[must_use]
    pub fn plan(&self) -> Option<Option<&Plan>> {
        self.plan.as_ref().map(Option::as_deref)
    }

    /// Records the drawing plan that was asked for ([plan RFC]). A report that is not `ok`
    /// takes none and says `null`.
    ///
    /// [plan RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-24-drawing-plan.md
    pub fn set_plan(&mut self, plan: Option<Plan>) {
        self.plan = Some(plan.filter(|_| self.ok).map(Box::new));
    }

    /// The figure in words, when a scene was placed.
    #[must_use]
    pub fn reading(&self) -> Option<&Reading> {
        self.reading.as_ref()
    }

    /// Records the placed figure in words ([figure in words RFC]).
    ///
    /// [figure in words RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-figure-in-words.md
    pub fn set_reading(&mut self, reading: Reading) {
        self.reading = Some(reading);
    }

    /// Adds the geometry an author asked for.
    pub fn set_geometry(&mut self, geometry: Geometry) {
        self.geometry = Some(geometry);
    }
}
