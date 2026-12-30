//! Fixes a finding states itself: a repair, a name or a suggestion, tried before it is offered.

use super::*;

/// Fixes for a source that does not parse, or a kit that has no theme of the name: a misspelt key
/// or name, put as the message suggests, and a lane or a port that cannot be read.
pub fn offer_for_source(
    source: &str,
    file: &str,
    pipeline: &Pipeline<'_>,
    found: &mut [Diagnostic],
) {
    suggestions(source, Some(file), pipeline, true, found);
}

/// The rewrites that the source proposes, each tried: one is offered
/// when its finding is gone and it brought no other.
pub fn offer_repairs(
    source: &str,
    pipeline: &Pipeline<'_>,
    repairs: &[tympan_source::Repair],
    found: &mut [Diagnostic],
) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_RUNS,
        most: MAX_RUNS,
        work: 0,
        stopped: true,
        uncovering: false,
    };
    for repair in repairs {
        let Some(diagnostic) = found.iter_mut().find(|d| {
            d.code() == repair.code
                && d.subjects.first().is_some_and(|s| {
                    subject_key(repair.code, s) == Some(repair.id.as_str())
                        && s.path.as_deref() == Some(repair.path.as_str())
                })
        }) else {
            continue;
        };
        let edits: Vec<Edit> = repair
            .edits
            .iter()
            .enumerate()
            .map(|(n, (span, text))| {
                let path = repair.keys.get(n).unwrap_or(&repair.path);
                let op = if span.start() == span.end() {
                    EditOp::Add
                } else if text.is_empty() {
                    EditOp::Remove
                } else {
                    EditOp::Set
                };
                let value = (op != EditOp::Remove).then(|| text.clone());
                trial.edit(path, op, *span, value, text.clone())
            })
            .collect();
        let target = [key(diagnostic)];
        let Some((outcome, _)) = trial.run(&edits) else {
            break;
        };
        if outcome.solves(&target) {
            let title = repair.title.clone();
            diagnostic.fixes = vec![Fix::tried(title, edits, outcome.errors, outcome.canvas)];
        }
    }
}

/// For a colour value written where a name goes (S005): the value put in `[colors]`, under the
/// name that already has it or a new one, and the name written instead, tried.
pub fn offer_named(source: &str, pipeline: &Pipeline<'_>, found: &mut [Diagnostic]) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_CAUSE_RUNS,
        most: MAX_CAUSE_RUNS,
        work: 0,
        stopped: true,
        uncovering: false,
    };
    for i in 0..found.len() {
        let Some(diagnostic) = found.get(i) else {
            continue;
        };
        let Some(edits) = named_edits(&trial, diagnostic) else {
            continue;
        };
        let target = [key(diagnostic)];
        let Some((outcome, ran)) = trial.run(&edits) else {
            break;
        };
        let new_fault = edits
            .iter()
            .any(|e| caused(&ran.found, &trial.before, &e.path));
        if (outcome.solves(&target) || outcome.gone(&target) && !new_fault)
            && let Some(diagnostic) = found.get_mut(i)
        {
            diagnostic.fixes = offered(vec![(edits, outcome)]);
        }
    }
}

pub(super) fn named_edits(trial: &Trial<'_>, diagnostic: &Diagnostic) -> Option<Vec<Edit>> {
    let subject = diagnostic.subjects.first()?;
    let path = subject.path.as_deref()?;
    if diagnostic.code() != Code::S005 || path.rsplit('.').next() != Some("color") {
        return None;
    }
    let span = subject.location?.span();
    let written = trial.source.get(span.start()..span.end())?;
    let value = written.trim_matches(['"', '\'']);
    let value = match value.strip_prefix('#') {
        Some(hex) if hex.len() == 3 => {
            let long: String = hex.chars().flat_map(|c| [c, c]).collect();
            format!("#{}", long.to_ascii_uppercase())
        }
        Some(_) => value.to_owned(),
        None if value.starts_with("oklch(") => value.to_owned(),
        None => return None,
    };
    let tympan_source::Written { entries, after } = tympan_source::stated_colors(trial.source)?;
    let known = entries
        .iter()
        .find(|(_, had)| had.eq_ignore_ascii_case(&value))
        .map(|(name, _)| name.clone());
    let new = known.is_none();
    let name = known.or_else(|| {
        let taken = |name: &str| entries.iter().any(|(had, _)| had == name);
        std::iter::once("custom".to_owned())
            .chain((2..=entries.len().saturating_add(2)).map(|n| format!("custom-{n}")))
            .find(|name| !taken(name))
    })?;
    let mut edits = vec![trial.set(path, span, format!("\"{name}\""))];
    if new {
        let entry = format!("colors.{name}");
        let quoted = format!("\"{value}\"");
        edits.push(match after {
            Some(after) => trial.add(&entry, after, quoted)?,
            None => {
                let end = trial.source.len();
                let gap = if trial.source.ends_with('\n') {
                    "\n"
                } else {
                    "\n\n"
                };
                let text = format!("{gap}[colors]\n{name} = {quoted}\n");
                trial.edit(&entry, EditOp::Add, Span::new(end, end), Some(quoted), text)
            }
        });
    }
    Some(edits)
}

/// The repairs of a figure's math, each tried, and the switch for a figure that lacks it.
pub(crate) fn offer_math(
    figure: &Figure,
    source: &str,
    pipeline: &Pipeline<'_>,
    repairs: &[Repair],
    stopped: bool,
    found: &mut [Diagnostic],
) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_CAUSE_RUNS,
        most: MAX_CAUSE_RUNS,
        work: 0,
        stopped,
        uncovering: false,
    };
    // Where `math = true` would go: after the last value the figure's table is known to hold.
    let last = [
        &figure.header.title,
        &figure.header.alt,
        &figure.style.kit,
        &figure.style.theme,
    ]
    .into_iter()
    .flatten()
    .map(|text| text.span.end())
    .chain(
        figure
            .charts()
            .standalone()
            .is_none()
            .then(|| figure.grid.areas.span.end()),
    )
    .max();
    for diagnostic in found.iter_mut() {
        if !diagnostic.fixes.is_empty() {
            continue;
        }
        let code = diagnostic.code();
        let path = diagnostic.subjects.first().and_then(|s| s.path.as_deref());
        let span = diagnostic
            .subjects
            .first()
            .and_then(|s| s.location)
            .map(|l| l.span());
        let edits: Vec<Edit> = if code == Code::W013 {
            last.and_then(|last| trial.add("figure.math", last, "true".to_owned()))
                .into_iter()
                .collect()
        } else {
            repairs
                .iter()
                .filter(|r| {
                    r.code == code
                        && Some(r.path.as_str()) == path
                        && span.is_none_or(|s| s == r.span)
                })
                .map(|r| trial.set(&r.path, r.span, r.value.clone()))
                .collect()
        };
        let target = key(diagnostic);
        let mut worked = Vec::new();
        for edit in edits {
            let Some((outcome, ran)) = trial.run(std::slice::from_ref(&edit)) else {
                break;
            };
            // A warning is not counted among the errors, so what is left is read itself.
            let gone = ran.found.iter().all(|d| key(d) != target);
            let hidden = trial.stopped && !caused(&ran.found, &trial.before, &edit.path);
            if gone && (outcome.clean || hidden) {
                worked.push((vec![edit], outcome));
            }
        }
        if !worked.is_empty() {
            diagnostic.fixes = offered(worked);
        }
    }
}

/// Whether an edit at `path` itself made one of the errors that were not there `before`: one at
/// the very value it wrote, or a fault of the source in the table it wrote to. Anything else was
/// hidden behind what stopped the first run.
pub(super) fn caused(found: &[Diagnostic], before: &BTreeMap<Key, usize>, path: &str) -> bool {
    let table = path.rsplit_once('.').map_or(path, |(table, _)| table);
    found
        .iter()
        .filter(|d| d.severity() == Severity::Error && !before.contains_key(&key(d)))
        .any(|d| {
            let at = d.subjects.first().and_then(|s| s.path.as_deref());
            at.is_some_and(|at| {
                at == path
                    || d.code().class() == Class::Source
                        && at
                            .strip_prefix(table)
                            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
            })
        })
}

/// The edits a finding's own words ask for.
struct Written {
    edits: Vec<Edit>,
    /// The path they edit.
    path: String,
    /// Whether the first is the name the finding says was meant.
    names: bool,
}

fn written_edits(trial: &Trial<'_>, source: &str, diagnostic: &Diagnostic) -> Option<Written> {
    let message = &diagnostic.message;
    let word = suggested(message, "did you mean `")
        .or_else(|| suggested(message, "; write `"))
        .or_else(|| {
            let its = message.split_once("; its ")?.1;
            suggested(its, " is `")
        });
    let span = diagnostic
        .subjects
        .first()
        .and_then(|s| s.location)
        .map(|l| l.span());
    let path = diagnostic.subjects.first().and_then(|s| s.path.clone());
    let (Some(span), Some(path)) = (span, path) else {
        return None;
    };
    // A key that is left out is added under the header of its table.
    let added = suggested(message, "; add `sha256 = \"")
        .filter(|_| diagnostic.code() == Code::K005)
        .map(|digest| digest.trim_end_matches('"'))
        .and_then(|digest| trial.add(&path, span.end(), format!("\"{digest}\"")));
    let quoted = source
        .get(span.start()..span.end())
        .is_some_and(|old| old.starts_with(['"', '\'']));
    // A lane or a port that cannot be read is one of four.
    let choices: &[&str] = match (diagnostic.code(), path.rsplit('.').next()) {
        (Code::S014, Some("lane")) => &["above", "below", "left", "right"],
        (Code::S014, Some("from_port" | "to_port")) => &["n", "e", "s", "w"],
        _ => &[],
    };
    let names = word.is_some();
    let mut edits: Vec<Edit> = word
        .into_iter()
        .chain(choices.iter().copied())
        .map(|word| {
            let value = if quoted {
                format!("\"{word}\"")
            } else {
                word.to_owned()
            };
            trial.set(&path, span, value)
        })
        .collect();
    // A style that was a box before `text` was a shape stays one.
    if diagnostic.code() == Code::K010 {
        edits.extend(trial.add(&path, span.end(), "\"rectangle\"".to_owned()));
    }
    if !choices.is_empty() {
        edits.extend(trial.remove(&path, span));
    }
    edits.extend(added);
    Some(Written { edits, path, names })
}

/// The fixes that a diagnostic's own words suggest, each tried. `stopped` says that the run
/// computed no scene.
/// Tries what a message suggests at the value or key it points to. With `file`, only for the
/// diagnostics about that file, which `source` is.
pub(super) fn suggestions(
    source: &str,
    file: Option<&str>,
    pipeline: &Pipeline<'_>,
    stopped: bool,
    found: &mut [Diagnostic],
) {
    let mut trial = Trial {
        source,
        pipeline,
        before: errors(found),
        lines: LineIndex::new(source),
        runs: 0,
        limit: MAX_CAUSE_RUNS,
        most: MAX_CAUSE_RUNS,
        work: 0,
        stopped,
        uncovering: false,
    };
    for i in 0..found.len() {
        let Some(diagnostic) = found.get(i) else {
            continue;
        };
        if diagnostic.cause.is_some() || diagnostic.severity() != Severity::Error {
            continue;
        }
        // A command of math is part of a text, not the whole value: `offer_math` writes it.
        if diagnostic.code().class() == Class::Text {
            continue;
        }
        if file.is_some_and(|f| diagnostic.subjects.first().is_none_or(|s| s.file != f)) {
            continue;
        }
        let Some(written) = written_edits(&trial, source, diagnostic) else {
            continue;
        };
        let Written { edits, path, names } = written;
        let target = [key(diagnostic)];
        let mut worked = Vec::new();
        for (n, edit) in edits.into_iter().enumerate() {
            if worked.len() >= MAX_OFFERED {
                break;
            }
            let Some((outcome, ran)) = trial.run(std::slice::from_ref(&edit)) else {
                break;
            };
            // A suggested name is what the author meant to write, whatever a run that goes
            // further then finds.
            let meant = n == 0 && names;
            let hidden = meant && trial.stopped && outcome.gone(&target);
            if outcome.solves(&target) || (hidden && !caused(&ran.found, &trial.before, &path)) {
                worked.push((vec![edit], outcome));
            }
        }
        let Some((_, outcome)) = worked.first().cloned() else {
            continue;
        };
        // What the same edit removes follows from this.
        for (j, other) in found.iter_mut().enumerate() {
            if j != i && other.cause.is_none() && !outcome.after.contains_key(&key(other)) {
                other.cause = Some(i);
            }
        }
        if let Some(diagnostic) = found.get_mut(i) {
            diagnostic.fixes = offered(worked);
        }
    }
}

/// A subject of the figure's own theme, for a theme the kit does not have.
#[must_use]
pub fn theme_subject(figure: &Figure) -> Option<Subject> {
    let theme = figure.style.theme.as_ref()?;
    Some(figure.subject(None, &theme.path, theme.span))
}
