//! Fixes by writing a label over two lines, and the fix of text too small to read.

use super::*;

/// Runs one candidate that breaks labels and says what it did where it cures: `None` when no
/// more may be run.
pub(super) type Cured<'a> = dyn Fn(&mut Trial<'_>, &[Edit]) -> Option<Option<Outcome>> + 'a;

/// A fix that breaks labels into lines: the edits of the fewest breaks that `cured` accepts,
/// each label named once, the widest first.
pub(super) fn wrapped(
    trial: &mut Trial<'_>,
    labels: &[&wrap::Label],
    cured: &Cured<'_>,
) -> Option<Found> {
    let mut last = None;
    wrap::search(labels, &mut |chosen| {
        let edits: Vec<Edit> = chosen
            .iter()
            .filter_map(|&(label, more)| {
                let new = label.broken.get(more.checked_sub(1)?)?;
                Some(trial.set(&label.path, label.span, new.clone()))
            })
            .collect();
        let outcome = cured(trial, &edits)?;
        let cures = outcome.is_some();
        if let Some(outcome) = outcome {
            last = Some((edits, outcome));
        }
        Some(cures)
    })?;
    last
}

/// [`Trial::solved`] for [`wrapped`]: `None` when the budget is spent.
pub(super) fn tried(
    trial: &mut Trial<'_>,
    edits: &[Edit],
    target: &[Key],
) -> Option<Option<Outcome>> {
    let (outcome, _) = trial.run(edits)?;
    Some(outcome.solves(target).then_some(outcome))
}

/// A label too long for its place, G004, is tried broken into lines.
pub(super) fn rewrapped(
    trial: &mut Trial<'_>,
    group: &[&Diagnostic],
    target: &[Key],
    labels: &Broken<'_>,
) -> Option<Found> {
    let long: BTreeSet<&str> = group
        .iter()
        .filter(|d| d.code() == Code::G004)
        .flat_map(|d| d.subjects.iter().filter_map(|s| s.path.as_deref()))
        .collect();
    // Nothing to measure where nothing is too long, or where no candidate may be run.
    if long.is_empty() || trial.spent() {
        return None;
    }
    let labels = labels(&long);
    let labels: Vec<&wrap::Label> = labels.iter().collect();
    wrapped(trial, &labels, &|trial, edits| tried(trial, edits, target))
}

pub(super) fn wrap_title(edits: &[Edit]) -> String {
    let parts: Vec<String> = edits
        .iter()
        .map(|edit| {
            let new = edit.value.as_deref().unwrap_or_default();
            format!("{} to {new}", edit.path)
        })
        .collect();
    format!("Set {}", parts.join(" and "))
}

/// Type too small for where the figure is shown, W014 or G011, is tried with the widest
/// labels broken into lines. It comes after a fix that is there already, and `run`'s findings
/// say whether this one is gone.
pub(crate) fn offer_wrapped(
    figure: &Figure,
    source: &str,
    pipeline: &Pipeline<'_>,
    labels: &dyn Fn() -> Vec<wrap::Label>,
    found: &mut [Diagnostic],
) {
    let open = |d: &Diagnostic| too_small(d.code()) && d.fixes.len() < MAX_OFFERED && within(d);
    if !found.iter().any(open) {
        return;
    }
    let before = errors(found);
    let labels = labels();
    if labels.is_empty() {
        return;
    }
    let labels: Vec<&wrap::Label> = labels.iter().collect();
    // Where each run costs much, the narrowest candidate there is goes first: where that does
    // not cure, none does, and one run has said so.
    let large = budget(figure) < MAX_RUNS;
    for diagnostic in found.iter_mut().filter(|d| open(d)) {
        let target = key(diagnostic);
        let mut trial = Trial {
            source,
            pipeline,
            before: before.clone(),
            lines: LineIndex::new(source),
            runs: 0,
            limit: budget(figure),
            most: budget(figure),
            work: 0,
            stopped: false,
            uncovering: false,
        };
        let cured = |trial: &mut Trial<'_>, edits: &[Edit]| {
            let (outcome, ran) = trial.run(edits)?;
            let gone = outcome.clean && ran.found.iter().all(|d| key(d) != target);
            Some(gone.then_some(outcome))
        };
        if large {
            let narrowest: Vec<Edit> = labels
                .iter()
                .filter_map(|l| Some(trial.set(&l.path, l.span, l.broken.last()?.clone())))
                .collect();
            if !matches!(cured(&mut trial, &narrowest), Some(Some(_))) {
                continue;
            }
        }
        let fix = wrapped(&mut trial, &labels, &cured);
        if let Some((edits, outcome)) = fix {
            let name = wrap_title(&edits);
            diagnostic
                .fixes
                .push(Fix::tried(name, edits, outcome.errors, outcome.canvas));
        }
    }
}

/// Whether breaks could cure `diagnostic` at all. A label of one line with [`wrap::MORE`] breaks
/// is no narrower than a part in one more than that of what it was, and nothing else of a canvas
/// shrinks: a canvas that many times too wide stays too wide.
pub(super) fn within(diagnostic: &Diagnostic) -> bool {
    let measured = |name| diagnostic.measurements.get(name).map(|u| i64::from(u.0));
    let widest = measured("widest_canvas").unwrap_or(i64::MAX);
    let parts = i64::try_from(wrap::MORE).map_or(i64::MAX, |more| more.saturating_add(1));
    measured("canvas_width").is_none_or(|canvas| canvas <= widest.saturating_mul(parts))
}

/// Whether `code` says that type is too small for where the figure is shown.
pub(crate) fn too_small(code: Code) -> bool {
    matches!(code, Code::W014 | Code::G011)
}

/// What a group's fixes go by besides its errors: each box as placed, and each label.
pub(super) struct Sizes<'a> {
    pub(super) boxes: &'a BTreeMap<Name, (i64, i64)>,
    pub(super) labels: &'a Broken<'a>,
}

/// The fixes of one group of errors.
pub(super) fn fixes_of(
    trial: &mut Trial<'_>,
    figure: &Figure,
    knobs: &[Knob],
    without: &[Option<Outcome>],
    group: &Group,
    found: &[Diagnostic],
    size: &Sizes<'_>,
) -> Vec<Fix> {
    let members: Vec<&Diagnostic> = group.members.iter().filter_map(|&i| found.get(i)).collect();
    let target: Vec<Key> = members.iter().map(|d| key(d)).collect();
    // Run first, so that the search below cannot spend the group's runs before it.
    let apart = unbundled(trial, figure, &members);
    let broken = rewrapped(trial, &members, &target, size.labels);
    let mut all = Vec::new();
    for &n in group.knobs.iter().take(3) {
        if all.len() >= MAX_OFFERED {
            break;
        }
        let Some(knob) = knobs.get(n) else { continue };
        let natural = match (&knob.owner, &knob.kind) {
            (Owner::Box(name), Kind::Size { x, .. }) => {
                size.boxes.get(name).map(|&(w, h)| if *x { w } else { h })
            }
            _ => None,
        };
        all.extend(corrected(trial, figure, knob, &target, &members, natural));
        if all.len() < MAX_OFFERED
            && let Some(edit) = removal(trial, knob)
            && let Some(Some(outcome)) = without.get(n)
            && outcome.solves(&target)
        {
            all.push((vec![edit], outcome.clone()));
        }
    }
    if all.is_empty() {
        for edits in additions(trial, figure, &members) {
            if all.len() >= MAX_OFFERED {
                break;
            }
            if let Some(outcome) = trial.solved(&edits, &target) {
                all.push((edits, outcome));
            }
        }
    }
    // Two ports that only go together.
    if all.is_empty() {
        let ports: Vec<Edit> = group
            .knobs
            .iter()
            .filter_map(|&n| knobs.get(n))
            .filter(|k| matches!(k.kind, Kind::Port(_)))
            .filter_map(|k| removal(trial, k))
            .collect();
        if ports.len() > 1
            && let Some(outcome) = trial.solved(&ports, &target)
        {
            all.push((ports, outcome));
        }
    }
    // Nothing mends it without more being met: what was there before is better mended first.
    if all.is_empty() && trial.stopped {
        trial.uncovering = true;
        for &n in group.knobs.iter().take(3) {
            let Some(knob) = knobs.get(n) else { continue };
            all.extend(corrected(trial, figure, knob, &target, &members, None));
            if all.len() >= MAX_OFFERED {
                break;
            }
        }
        trial.uncovering = false;
    }
    // Each of these has one of the two places a list holds, after the best fix that keeps the
    // trunk and the words' lines as they are.
    let second = match (broken, apart) {
        (Some(broken), _) => Some((wrap_title(&broken.0), broken)),
        (None, Some(apart)) => Some((title(&apart.0), apart)),
        (None, None) => None,
    };
    let Some((name, (edits, outcome))) = second else {
        return offered(all);
    };
    all.truncate(MAX_OFFERED.saturating_sub(1));
    let mut fixes = offered(all);
    fixes.push(Fix::tried(name, edits, outcome.errors, outcome.canvas));
    fixes
}
