//! `reveal` ([frames RFC]): a stated number may not say less than what follows from what holds or
//! joins the thing, and no frame may show nothing new.
//!
//! One rewrite answers all of them at once, so that it can be tried as a whole: each number that
//! says too little becomes the least that holds, and the numbers then run from 1 without a gap.
//!
//! [frames RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-25-frames.md

use std::collections::{BTreeMap, BTreeSet};

use tympan_model::diag::Code;
use tympan_model::figure::{Figure, Frames};
use tympan_model::id::ItemRef;
use tympan_model::span::{Located, Span};

use crate::inside::Repair;
use crate::sink::{Sink, quote};

/// One stated number: who states it, what it says and what holds.
struct Stated<'a> {
    id: String,
    reveal: &'a Located<u8>,
    least: u8,
    /// Why it says too little, if it does.
    early: Option<String>,
}

pub(crate) fn check(sink: &mut Sink, figure: &Figure, repairs: &mut Vec<Repair>) {
    let Some(frames) = Frames::in_figure(figure) else {
        return;
    };
    let stated = stated(figure, &frames);
    // The numbers in use once each says at least what holds: theirs, and 1 of what states none
    // and follows nothing.
    let used: BTreeSet<u8> = frames
        .boxes
        .values()
        .chain(&frames.edges)
        .copied()
        .collect();
    let rank = |n: u8| {
        let below = used.range(..n).count();
        u8::try_from(below).unwrap_or(u8::MAX).saturating_add(1)
    };
    let gap = (1..=frames.count()).find(|n| !used.contains(n));
    let early = stated.iter().any(|s| s.early.is_some());
    if !early && gap.is_none() {
        return;
    }

    // Several expanded edges from one list share a single `reveal` key: keep the highest `least`.
    let mut by_span: BTreeMap<Span, (&Stated<'_>, u8)> = BTreeMap::new();
    for s in &stated {
        by_span
            .entry(s.reveal.span)
            .and_modify(|(_, least)| *least = (*least).max(s.least))
            .or_insert((s, s.least));
    }
    let edits: Vec<(&Stated<'_>, u8)> = by_span
        .into_values()
        .map(|(s, least)| (s, rank(least)))
        .filter(|(s, number)| s.reveal.value != *number)
        .collect();
    let title = match edits.as_slice() {
        [(s, number)] => format!("Set {} from {} to {number}", s.reveal.path, s.reveal.value),
        _ => format!(
            "Number the frames from 1: change {} values of `reveal`",
            edits.len()
        ),
    };
    let mut report = |sink: &mut Sink, s: &Stated<'_>, message: String| {
        let path = s.reveal.path.as_str();
        sink.error(Code::S030, Some(&s.id), Some(path), s.reveal.span, || {
            message
        });
        repairs.push(Repair {
            code: Code::S030,
            id: s.id.clone(),
            path: path.to_owned(),
            title: title.clone(),
            keys: edits.iter().map(|(s, _)| s.reveal.path.clone()).collect(),
            edits: edits
                .iter()
                .map(|(s, number)| (s.reveal.span, number.to_string()))
                .collect(),
        });
    };
    for s in &stated {
        if let Some(why) = &s.early {
            report(sink, s, why.clone());
        }
    }
    // A number that says too little is put right first: the gaps are those that are left.
    if let Some(gap) = gap.filter(|_| !early)
        && let Some(after) = stated
            .iter()
            .filter(|s| s.reveal.value > gap)
            .min_by_key(|s| s.reveal.value)
    {
        let message = format!(
            "Nothing new appears in frame {gap}: the next thing is in frame {}. Number the \
             frames from 1 without a gap.",
            after.reveal.value
        );
        report(sink, after, message);
    }
}

/// Every `reveal` the figure states, the boxes' and then the edges', in the order written.
fn stated<'a>(figure: &'a Figure, frames: &Frames) -> Vec<Stated<'a>> {
    let mut found = Vec::new();
    for decl in &figure.boxes {
        let Some(reveal) = &decl.reveal else { continue };
        let name = &decl.name.value;
        let least = frames.boxes.get(name).copied().unwrap_or(reveal.value);
        let early = (reveal.value < least)
            .then(|| figure.parent_of(name))
            .flatten()
            .map(|holder| {
                format!(
                    "`reveal = {}` on {} is before {}, which holds it, appears, in frame {least}: \
                     what a container holds appears no earlier than the container. Write {least}, \
                     or take it out.",
                    reveal.value,
                    quote(name.as_str()),
                    quote(holder.as_str()),
                )
            });
        found.push(Stated {
            id: name.as_str().to_owned(),
            reveal,
            least,
            early,
        });
    }
    for (n, edge) in figure.edges.iter().enumerate() {
        let Some(reveal) = &edge.reveal else { continue };
        let id = figure.report_id(&ItemRef::Edge(n));
        let least = frames.edges.get(n).copied().unwrap_or(reveal.value);
        let early = (reveal.value < least).then(|| {
            let of = |name| frames.boxes.get(name).copied().unwrap_or(1);
            let (from, to) = (&edge.from.value, &edge.to.value);
            let late = if of(from) >= of(to) { from } else { to };
            format!(
                "`reveal = {}` on {} is before {} appears, in frame {least}: an edge appears no \
                 earlier than both its ends. Write {least}, or take it out.",
                reveal.value,
                quote(&id),
                quote(late.as_str()),
            )
        });
        found.push(Stated {
            id,
            reveal,
            least,
            early,
        });
    }
    found
}
