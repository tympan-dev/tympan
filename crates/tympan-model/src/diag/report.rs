//! Building a report, what it says beside its findings, and what may be added to it afterwards.

use serde::Serialize;

use crate::plan::Plan;

use super::standing::{Verdict, sort};
use super::{
    Amendment, ArrangedSummary, Artifact, ChartSummary, Code, ColorMove, Comparison, Contrast,
    Counts, Diagnostic, Findings, FixOutcome, FrameSummary, Geometry, JudgedSize, Reading, Report,
    Run, RunInfo, SCHEMA, SequenceSummary, Severity,
};

/// What the placed figure holds, as far as it was placed. None of it bears on the verdict.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize)]
pub struct Content {
    /// The figure in words ([figure in words RFC]), when a scene was placed.
    ///
    /// [figure in words RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-27-the-figure-in-words.md
    pub reading: Option<Reading>,
    /// The sizes and themes checked on the pixel grid. A failed attempt also has its error in
    /// the diagnostics.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub judged: Vec<JudgedSize>,
    /// Where everything is, when an author asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geometry: Option<Geometry>,
    /// What the figure's charts hold.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charts: Option<Vec<ChartSummary>>,
    /// What the figure's sequence holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sequence: Option<SequenceSummary>,
    /// What each frame adds, for a figure with `reveal`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frames: Option<Vec<FrameSummary>>,
}

/// What the figure's colours came to.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize)]
pub struct Looks {
    /// The stated colours drawn other than written.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<ColorMove>,
    /// The contrast measured in each kit theme, selected theme first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub contrast: Vec<Contrast>,
}

/// What changed, or was tried, in the figure's source. It says nothing about the figure: `ok`,
/// the counts and the diagnostics stay as they are.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize)]
pub struct Edits {
    /// The comparison with an earlier version.
    #[serde(skip_serializing_if = "Comparison::not_asked")]
    pub changes: Comparison,
    /// What `tympan fix` did.
    #[serde(flatten)]
    pub fix: FixOutcome,
    /// Summary of a `tympan arrange` run; `None` outside `arrange`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arranged: Option<ArrangedSummary>,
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
        let findings = Findings {
            counts,
            diagnostics,
            excused: Vec::new(),
        };
        let tympan = run.tympan;
        let run = Run {
            figure: run.figure,
            kit: run.kit,
            canvas: run.canvas,
        };
        Report {
            schema: SCHEMA,
            tympan,
            verdict: Verdict::of(&run, &findings),
            run,
            findings,
            artifacts: Vec::new(),
            content: Content::default(),
            looks: Looks::default(),
            edits: Edits::default(),
            texts: None,
            plan: None,
        }
    }

    /// Whether the figure passed: `sound`, with no unexcused finding of a promoted rule.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.verdict.ok
    }

    /// Whether the figure has no error and a scene was computed with a kit.
    #[must_use]
    pub fn sound(&self) -> bool {
        self.verdict.sound
    }

    /// Whether the figure is `sound` and has no finding of a reading rule, excused or not.
    #[must_use]
    pub fn clean(&self) -> bool {
        self.verdict.clean
    }

    /// The figure, its kit and its canvas.
    #[must_use]
    pub fn run(&self) -> &Run {
        &self.run
    }

    /// The diagnostics, what is excused and their counts.
    #[must_use]
    pub fn findings(&self) -> &Findings {
        &self.findings
    }

    /// Changes the findings, and decides `ok`, `sound` and `clean` again.
    pub fn amend(&mut self, change: impl FnOnce(&mut Amendment<'_>)) {
        change(&mut Amendment(&mut self.findings));
        self.verdict = Verdict::of(&self.run, &self.findings);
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
        if self.verdict.ok {
            self.artifacts.push(artifact);
        }
        self.verdict.ok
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
        self.plan = Some(plan.filter(|_| self.verdict.ok).map(Box::new));
    }
}
