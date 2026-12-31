//! A figure judged: laid out, checked and its exceptions applied, without its warnings.

use super::*;
use tympan_model::figure::Frames;

/// A figure placed, if it could be, and everything said of it.
pub(super) struct Judged {
    pub(super) placed: Option<Placed>,
    /// Standalone-frame placements of embedded charts, in `figure.charts().embedded()` order.
    pub(super) embedded: Vec<(Name, Placed)>,
    pub(super) found: Vec<Diagnostic>,
    pub(super) excused: Vec<Excused>,
    pub(super) work: u64,
}

/// A fix may leave the scene sound but introduce a finding on the requested pixel grid.
pub(super) fn trial(
    figure: &Figure,
    kit: &Kit,
    want: Want,
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
) -> Judged {
    let mut result = trial_in(figure, kit, want);
    if result.found.iter().all(|d| d.severity() != Severity::Error) {
        for theme in kit
            .identity
            .themes
            .iter()
            .filter(|t| **t != kit.identity.theme)
        {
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

pub(super) fn trial_in(figure: &Figure, kit: &Kit, want: Want) -> Judged {
    let mut result = judged(figure, kit);
    if let Some(placed) = &result.placed
        && result.found.iter().all(|d| d.severity() != Severity::Error)
        && let Err(more) = trial_grid(figure, placed, want)
    {
        result.found.extend(more);
    }
    result
}

pub(super) fn trial_grid(
    figure: &Figure,
    placed: &Placed,
    want: Want,
) -> Result<(), Vec<Diagnostic>> {
    if let Some(grid) = want.grid(figure, placed) {
        raster::snap(figure, placed, grid)?;
    }
    Ok(())
}

/// Lays the figure out and judges its scene before snapping.
pub(super) fn judged(figure: &Figure, kit: &Kit) -> Judged {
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
    let (placed, work, embedded, extra_findings) =
        match (figure.charts().standalone(), figure.sequence()) {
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
    if passed
        && let Some(entry) = covered::uncovered(placed.drawing(), placed.scene(), placed.backdrops)
    {
        let message = covered::message(entry, None);
        return refused(
            found,
            vec![of_file(&figure.source.name, Code::I001, message)],
        );
    }
    found.extend(taste::target(figure, &placed));
    found.extend(taste::screen(figure, kit, &placed));
    found.extend(checked);
    found.extend(outlines::findings(figure, &placed));
    found.extend(keys::findings(figure, kit));
    found.extend(extra_findings);
    if let Some(chart) = figure.charts().standalone() {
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

pub(crate) fn canvas_of(placed: &Placed) -> Size {
    let canvas = placed.scene().canvas;
    Size {
        width: Units(canvas.x1),
        height: Units(canvas.y1),
    }
}

/// The width and height of each box, in whole units rounded up.
pub(super) fn box_sizes(placed: &Placed) -> BTreeMap<Name, (i64, i64)> {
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
            | ItemRef::Figure(_)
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

pub(super) fn ran(judged: Judged) -> Ran {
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
pub(super) fn candidate(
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
            return (
                vec![of_file(&figure.source.name, Code::I001, message)],
                Vec::new(),
            );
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
pub(super) fn in_frames(
    figure: &Figure,
    scene: &Scene,
    items: &ItemTable,
    findings: &[Finding],
) -> Vec<Diagnostic> {
    let Some(revealed) = Frames::in_figure(figure) else {
        return Vec::new();
    };
    let of: Vec<u8> = items.iter().map(|item| revealed.of(item)).collect();
    let mut run = |part: Scene| admit(part).ok().map(|admitted| check(&admitted));
    let Some(more) = frames::earlier(scene, &of, revealed.count(), findings, &mut run) else {
        let message = "The scene of a frame was not admitted by the checker.".to_owned();
        return vec![of_file(&figure.source.name, Code::I001, message)];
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
