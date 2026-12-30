//! What a failing report is offered: the fixes of its errors, tried before they are offered.

use super::*;

/// The most items of a plan that is run again to try a fix: each run of a large one takes
/// seconds, and there its message says what to change.
pub(super) const MOST_TRIED_ITEMS: usize = 60;

/// The most candidates tried for one plan.
pub(super) const MOST_PLAN_RUNS: usize = 8;

/// A plan with an arrow that finds no way, words that find no place, or an arrow of too many
/// corners is tried a quarter and a half wider, then with each two neighbouring lanes the other
/// way about, and the first that clears them all is offered.
pub fn offer_timeline(
    source: &str,
    pipeline: &Pipeline<'_>,
    timeline: &Timeline,
    found: &mut [Diagnostic],
) {
    let failed = found.iter().any(|d| d.severity() == Severity::Error);
    let crowded = |d: &Diagnostic| {
        if failed {
            matches!(d.code(), Code::G004 | Code::G018)
        } else {
            d.code() == Code::W021
        }
    };
    let target: Vec<Key> = found.iter().filter(|d| crowded(d)).map(key).collect();
    // A label broken into lines, where that cures, is offered before this is tried.
    let offered = found.iter().any(|d| crowded(d) && !d.fixes.is_empty());
    if target.is_empty() || offered || timeline.items.len() > MOST_TRIED_ITEMS {
        return;
    }
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MOST_PLAN_RUNS,
        most: MOST_PLAN_RUNS,
        work: 0,
        stopped: false,
        uncovering: false,
    };
    let name = &timeline.name.value;
    let mut candidates = Vec::new();
    let path = format!("chart.{name}.size");
    let units = |v: i32| v >> 10;
    // Without a stated size any height that holds the lanes will do.
    let (width, height) = timeline
        .size
        .as_ref()
        .map_or((830, 2000), |s| (units(s.value.0), units(s.value.1)));
    for quarters in [5, 6] {
        let larger = width.saturating_mul(quarters) >> 2;
        let value = format!("[{larger}, {height}]");
        let edit = match &timeline.size {
            Some(stated) => Some(trial.set(&path, stated.span, value.clone())),
            None => trial.add(&path, timeline.name.span.end(), value.clone()),
        };
        if let Some(edit) = edit {
            candidates.push((format!("Set {path} to {value}"), vec![edit]));
        }
    }
    for (i, pair) in timeline.lanes.windows(2).enumerate() {
        let [a, b] = pair else { continue };
        // A lane with a colour of its own is a table, which is not moved by its name.
        if a.color.is_some() || b.color.is_some() {
            continue;
        }
        let written = |span: Span| source.get(span.start()..span.end());
        let (Some(first), Some(second)) = (written(a.name.span), written(b.name.span)) else {
            continue;
        };
        let lane = |n: usize| format!("chart.{name}.lanes[{n}]");
        let next = i.saturating_add(1);
        let edits = vec![
            trial.set(&lane(i), a.name.span, second.to_owned()),
            trial.set(&lane(next), b.name.span, first.to_owned()),
        ];
        let what = format!("Swap the lanes {first} and {second}");
        candidates.push((what, edits));
    }
    for (what, edits) in candidates {
        let Some((outcome, ran)) = trial.run(&edits) else {
            return;
        };
        let cleared = if failed {
            outcome.solves(&target)
        } else {
            outcome.clean && !ran.found.iter().any(&crowded)
        };
        if !cleared {
            continue;
        }
        if let Some(diagnostic) = found.iter_mut().find(|d| crowded(d)) {
            let fix = Fix::tried(what, edits, outcome.errors, outcome.canvas);
            diagnostic.fixes.push(fix);
        }
        return;
    }
}

/// [`wrap::labels`] of the figure, for the paths given.
pub(crate) type Broken<'a> = dyn Fn(&BTreeSet<&str>) -> Vec<wrap::Label> + 'a;

/// What the run of the figure as it stands has found, beside its diagnostics.
pub(crate) struct First<'a> {
    /// The width and height of each box as placed.
    pub boxes: &'a BTreeMap<Name, (i64, i64)>,
    /// The routing work it took.
    pub work: u64,
    /// It computed no scene.
    pub stopped: bool,
    /// The labels at these paths that can be broken, measured and broken only where a fix asks.
    pub labels: &'a Broken<'a>,
}

/// Marks what each error follows from and adds the fixes that work to `found`, the diagnostics
/// of `source`.
pub(crate) fn offer(
    figure: &Figure,
    source: &str,
    pipeline: &Pipeline<'_>,
    first: &First<'_>,
    found: &mut [Diagnostic],
) {
    let First {
        boxes,
        work,
        stopped,
        labels,
    } = *first;
    suggestions(source, None, pipeline, stopped, found);
    if let Some(chart) = figure.charts().standalone() {
        widen(source, pipeline, &tympan_chart::widenings(chart), found);
        from_zero(source, pipeline, chart, found);
        lie_down(source, pipeline, chart, found);
        enlarge(source, pipeline, chart, found);
        return;
    }
    for chart in figure.charts().embedded() {
        widen(source, pipeline, &tympan_chart::widenings(chart), found);
        from_zero(source, pipeline, chart, found);
        lie_down(source, pipeline, chart, found);
        enlarge(source, pipeline, chart, found);
    }
    centred(figure, source, pipeline, work, found);
    // Only what the arrangement causes is worth another run.
    let open: Vec<usize> = found
        .iter()
        .enumerate()
        .filter(|(_, d)| basic(d.code()) != u8::MAX)
        .map(|(i, _)| i)
        .collect();
    if open.is_empty() {
        return;
    }
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_RUNS,
        most: budget(figure),
        work,
        stopped,
        uncovering: false,
    };
    let size = Sizes { boxes, labels };
    let knobs = knobs(figure);
    let (mut groups, without) = grouped(&mut trial, figure, &knobs, found, &open);
    let roots: Vec<usize> = groups
        .iter()
        .map(|group| root_of(figure, &knobs, found, group))
        .collect();
    // In the order of the report, so that the budget goes to what is read first.
    let mut ordered: Vec<(usize, Group)> = roots.into_iter().zip(groups.drain(..)).collect();
    ordered.sort_by_key(|(root, _)| *root);
    let mut done = Vec::new();
    let mut left = ordered.len();
    for (root, group) in &ordered {
        let free = trial.most.saturating_sub(trial.runs);
        let share = free.checked_div(left).unwrap_or(free);
        trial.limit = trial.runs.saturating_add(share.clamp(8, MAX_GROUP_RUNS));
        left = left.saturating_sub(1);
        done.push((
            *root,
            fixes_of(&mut trial, figure, &knobs, &without, group, found, &size),
        ));
    }
    for ((root, group), (_, fixes)) in ordered.iter().zip(done) {
        let explained = group.knobs.first().and_then(|&n| knobs.get(n)).filter(|_| {
            let first = group.knobs.first().and_then(|&n| without.get(n));
            first.and_then(Option::as_ref).is_some_and(|o| o.clean)
        });
        for &i in &group.members {
            let Some(diagnostic) = found.get_mut(i) else {
                continue;
            };
            if i != *root {
                diagnostic.cause = Some(*root);
                continue;
            }
            diagnostic.fixes.clone_from(&fixes);
            if let Some(knob) = explained {
                name_causes(figure, source, &knobs, group, knob, diagnostic);
            }
        }
    }
    // Last: no override accounts for a label, so what the groups found for it is nothing.
    broken(figure, source, pipeline, found);
    both_sizes(figure, source, pipeline, found);
}

/// The member of a group that carries its fixes: the most basic, one that names the override
/// before one that does not.
fn root_of(figure: &Figure, knobs: &[Knob], found: &[Diagnostic], group: &Group) -> usize {
    let first = group.knobs.first().and_then(|&n| knobs.get(n));
    group
        .members
        .iter()
        .copied()
        .min_by_key(|&i| {
            let Some(d) = found.get(i) else {
                return (u8::MAX, true, i);
            };
            let named = first.is_some_and(|k| bears(figure, k, d) == 3);
            (basic(d.code()), !named, i)
        })
        .unwrap_or_default()
}

/// Says on `diagnostic` which overrides of its group are at fault.
fn name_causes(
    figure: &Figure,
    source: &str,
    knobs: &[Knob],
    group: &Group,
    knob: &Knob,
    diagnostic: &mut Diagnostic,
) {
    for &n in &group.knobs {
        if let Some(other) = knobs.get(n)
            && (other.span == knob.span || matches!(other.kind, Kind::Nudge(_)))
        {
            name_cause(figure, source, other, diagnostic);
        }
    }
}

/// The word a message offers: what is between the backticks after `lead`.
pub(super) fn suggested<'a>(message: &'a str, lead: &str) -> Option<&'a str> {
    message.split_once(lead)?.1.split('`').next()
}
