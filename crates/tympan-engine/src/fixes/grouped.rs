//! Errors grouped by their cause, each group offered the fixes tried for it.

use super::*;

/// One error's group: the override it follows from, if one was found.
pub(super) struct Group {
    pub(super) members: Vec<usize>,
    pub(super) knobs: Vec<usize>,
}

/// The order in which the errors of one group are taken to cause one another.
pub(super) fn basic(code: Code) -> u8 {
    let order = [
        Code::G010,
        Code::G012,
        Code::S017,
        Code::S013,
        Code::G003,
        Code::G004,
        Code::G002,
        Code::G006,
        Code::G009,
        Code::G008,
        Code::G007,
        Code::G001,
        Code::G005,
    ];
    let at = order.iter().position(|&c| c == code);
    at.and_then(|n| u8::try_from(n).ok()).unwrap_or(u8::MAX)
}

/// Which errors follow from which override. Each override that bears on an error is run
/// without; those that leave something gone and nothing new explain it.
pub(super) fn grouped(
    trial: &mut Trial<'_>,
    figure: &Figure,
    knobs: &[Knob],
    found: &[Diagnostic],
    open: &[usize],
) -> (Vec<Group>, Vec<Option<Outcome>>) {
    let mut ranked: Vec<(u8, usize)> = knobs
        .iter()
        .enumerate()
        .filter_map(|(n, knob)| {
            let rank = open
                .iter()
                .filter_map(|&i| found.get(i))
                .map(|d| bears(figure, knob, d))
                .max()?;
            // An override that seems to bear on nothing is tried last: a wide box can leave
            // another box's loop without room.
            Some((rank, n))
        })
        .collect();
    ranked.sort_by_key(|&(rank, n)| (std::cmp::Reverse(rank), n));
    let mut without: Vec<Option<Outcome>> = knobs.iter().map(|_| None).collect();
    trial.limit = MAX_CAUSE_RUNS.min(trial.most.div_euclid(3));
    for &(_, n) in &ranked {
        let Some(edit) = knobs.get(n).and_then(|k| removal(trial, k)) else {
            continue;
        };
        let Some((outcome, _)) = trial.run(&[edit]) else {
            break;
        };
        if let Some(slot) = without.get_mut(n) {
            *slot = Some(outcome);
        }
    }
    let explains = |n: usize, i: usize| {
        without.get(n).and_then(Option::as_ref).is_some_and(|o| {
            o.clean && found.get(i).is_some_and(|d| !o.after.contains_key(&key(d)))
        })
    };
    let preference = |n: usize| knobs.get(n).map_or(u8::MAX, |k| k.kind.preference());
    let mut left: Vec<usize> = open.to_vec();
    let mut groups = Vec::new();
    loop {
        let best = ranked
            .iter()
            .map(|&(rank, n)| {
                let count = left.iter().filter(|&&i| explains(n, i)).count();
                (
                    count,
                    std::cmp::Reverse(preference(n)),
                    rank,
                    std::cmp::Reverse(n),
                )
            })
            .filter(|&(count, ..)| count > 0)
            .max();
        let Some((.., std::cmp::Reverse(n))) = best else {
            break;
        };
        let (members, rest): (Vec<usize>, Vec<usize>) = left.iter().partition(|&&i| explains(n, i));
        left = rest;
        // The others that would remove the whole group are alternatives.
        let mut all = vec![n];
        let mut others: Vec<usize> = ranked
            .iter()
            .map(|&(_, m)| m)
            .filter(|&m| m != n && members.iter().all(|&i| explains(m, i)))
            .collect();
        others.sort_by_key(|&m| preference(m));
        all.extend(others);
        groups.push(Group {
            members,
            knobs: all,
        });
    }
    groups.extend(left.into_iter().map(|i| {
        Group {
            members: vec![i],
            knobs: ranked
                .iter()
                .filter(|&&(rank, _)| rank > 1)
                .map(|&(_, n)| n)
                .filter(|&n| {
                    found
                        .get(i)
                        .is_some_and(|d| knobs.get(n).is_some_and(|k| bears(figure, k, d) > 1))
                })
                .collect(),
        }
    }));
    (groups, without)
}

/// The figure drawn without the trunks of the edges a group is about, as separate lines, where
/// that leaves no error at all. It takes out what the author asked for, so it comes after a fix
/// that keeps it.
pub(super) fn unbundled(
    trial: &mut Trial<'_>,
    figure: &Figure,
    group: &[&Diagnostic],
) -> Option<Found> {
    let routed = [Code::G005, Code::G007, Code::G008, Code::G012];
    let trunks: BTreeSet<&Name> = group
        .iter()
        .filter(|d| routed.contains(&d.code()))
        .flat_map(|d| about(figure, d).1)
        .filter_map(|n| figure.edges.get(n)?.routing.trunk.as_ref())
        .map(|trunk| &trunk.value)
        .collect();
    if trunks.is_empty() {
        return None;
    }
    let mut edits = Vec::new();
    let mut seen_trunks = BTreeSet::new();
    for trunk in figure
        .edges
        .iter()
        .filter_map(|edge| edge.routing.trunk.as_ref())
    {
        if trunks.contains(&trunk.value) && seen_trunks.insert(trunk.span) {
            let removal = trial.remove(&trunk.path, trunk.span);
            edits.push(removal.or_else(|| trial.remove_after(&trunk.path, trunk.span))?);
        }
    }
    let (outcome, _) = trial.run(&edits)?;
    (outcome.errors == 0).then_some((edits, outcome))
}

/// Says which override an error follows from, where its message does not.
pub(super) fn name_cause(figure: &Figure, source: &str, knob: &Knob, diagnostic: &mut Diagnostic) {
    let name = knob.path.rsplit('.').next().unwrap_or(&knob.path);
    let said = diagnostic.message.contains(&format!("{name} = "))
        || diagnostic.message.contains(&knob.path);
    if said {
        return;
    }
    let value = source
        .get(knob.span.start()..knob.span.end())
        .unwrap_or_default();
    diagnostic.message = format!(
        "{} It goes away without {} = {value}.",
        diagnostic.message, knob.path
    );
    let item = match &knob.owner {
        Owner::Grid(name) => name.clone().map(ItemRef::Box),
        Owner::Box(name) => Some(ItemRef::Box(name.clone())),
        Owner::Edge(n) => Some(ItemRef::Edge(*n)),
    };
    diagnostic
        .subjects
        .push(figure.subject(item.as_ref(), &knob.path, knob.span));
}
