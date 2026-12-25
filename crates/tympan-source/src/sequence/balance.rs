//! Groups that close, bars that a reply or a mark closes, and the ids of the steps.

use std::collections::BTreeMap;

use tympan_model::diag::Code;
use tympan_model::sequence::{Bar, Group, Message, Step, StepKind};
use tympan_model::span::Span;

use super::lines::{Arrow, Line, What};
use super::{Found, MAX_NESTING, MAX_STEPS};
use crate::inside::{Repair, Text};

/// The most bars the branches of a sequence give.
const MAX_BARS: usize = 2 * MAX_STEPS;

/// A call not yet answered, or a bar marked open and not yet closed.
#[derive(Clone, Copy)]
struct Open {
    /// The step that made it, which names it through the branches of a group.
    key: usize,
    /// Who has the bar.
    who: usize,
    /// Who answers to: the caller.
    caller: usize,
    /// The step the bar starts at; a later branch moves it to the branch's top.
    from: usize,
    marked: bool,
    /// Some branch of an `alt` has closed it, and another left it open.
    answered: bool,
}

/// A group not yet ended.
struct Frame {
    group: Option<Group>,
    line: Span,
    number: usize,
    /// What was open at the `alt`.
    before: Vec<Open>,
    /// For each branch of an `alt`: where it starts and ends, and what it left open.
    branches: Vec<(usize, usize, Vec<usize>)>,
    start: usize,
}

struct Resolver<'a> {
    found: &'a mut Found,
    text: &'a Text,
    open: Vec<Open>,
    frames: Vec<Frame>,
    bars: Vec<Bar>,
}

/// The steps and bars of the lines, with what does not balance reported.
pub(super) fn resolve(
    found: &mut Found,
    text: &Text,
    names: &[&str],
    lines: Vec<Line>,
) -> (Vec<Step>, Vec<Bar>) {
    let mut resolver = Resolver {
        found,
        text,
        open: Vec::new(),
        frames: Vec::new(),
        bars: Vec::new(),
    };
    for (at, line) in lines.iter().enumerate() {
        resolver.line(&lines, at, line);
    }
    resolver.unended(&lines);
    let mut bars = resolver.bars;
    level(&mut bars);
    (steps(names, lines), bars)
}

impl Resolver<'_> {
    fn line(&mut self, lines: &[Line], at: usize, line: &Line) {
        match &line.what {
            What::Message(arrow) => self.message(lines, at, line, arrow),
            What::Open(group, _) => self.enter(at, line, Some(*group)),
            What::Unknown => self.enter(at, line, None),
            What::Else(_) => self.otherwise(lines, at, line),
            What::End => self.end(lines, at, line),
            What::Note(..) | What::Gap(_) => {}
        }
    }

    fn error(&mut self, number: usize, span: Span, message: String, repair: Option<Repaired>) {
        let id = format!("steps:{number}");
        self.found.error(Code::S026, &id, span, message);
        if let Some((title, edits)) = repair {
            self.found.repairs.push(Repair {
                keys: Vec::new(),
                path: "sequence.steps".to_owned(),
                code: Code::S026,
                id,
                title: title.to_owned(),
                edits,
            });
        }
    }

    fn enter(&mut self, at: usize, line: &Line, group: Option<Group>) {
        if self.frames.len() == MAX_NESTING {
            let message = format!("Groups nest at most {MAX_NESTING} deep.");
            let id = format!("steps:{}", line.number);
            self.found.error(Code::S016, &id, line.span, message);
        }
        self.frames.push(Frame {
            group,
            line: line.span,
            number: line.number,
            before: self.open.clone(),
            branches: Vec::new(),
            start: at,
        });
    }

    /// The end of a branch or of a group, at the line `at`: a bar marked open in it closes in it,
    /// or is reported and dropped.
    fn close_scope(&mut self, lines: &[Line], at: usize, place: &str) {
        let Some(frame) = self.frames.last() else {
            return;
        };
        let outside: Vec<usize> = frame.before.iter().map(|o| o.key).collect();
        let inside: Vec<Open> = self
            .open
            .iter()
            .filter(|o| o.marked && !outside.contains(&o.key))
            .copied()
            .collect();
        for open in inside {
            // One that a branch of an `alt` further in has closed has its bar.
            if !open.answered {
                self.never_closed(lines, open, at, place);
            }
            self.open.retain(|o| o.key != open.key);
        }
    }

    fn otherwise(&mut self, lines: &[Line], at: usize, line: &Line) {
        let in_alt = self
            .frames
            .last()
            .is_some_and(|f| f.group == Some(Group::Alt));
        if !in_alt {
            let message = "`else` belongs inside `alt`.".to_owned();
            self.error(line.number, line.span, message, None);
            return;
        }
        self.close_scope(lines, at, "in its branch");
        let left: Vec<usize> = self.open.iter().map(|o| o.key).collect();
        let Some(frame) = self.frames.last_mut() else {
            return;
        };
        frame.branches.push((frame.start, at, left));
        frame.start = at;
        self.open = frame
            .before
            .iter()
            .map(|o| Open { from: at, ..*o })
            .collect();
    }

    fn end(&mut self, lines: &[Line], at: usize, line: &Line) {
        self.close_scope(lines, at, "inside its group");
        let Some(mut frame) = self.frames.pop() else {
            let message = "`end` with no group to end.".to_owned();
            let edit = (line.span, String::new());
            let repair = Some(("Delete the end", vec![edit]));
            self.error(line.number, line.span, message, repair);
            return;
        };
        if frame.group != Some(Group::Alt) {
            return;
        }
        let left = self.open.iter().map(|o| o.key).collect();
        frame.branches.push((frame.start, at, left));
        let mut open = Vec::new();
        for entry in &frame.before {
            let still: Vec<usize> = (0..frame.branches.len())
                .filter(|&b| {
                    frame
                        .branches
                        .get(b)
                        .is_some_and(|(_, _, left)| left.contains(&entry.key))
                })
                .collect();
            if still.is_empty() {
                continue;
            }
            if still.len() == frame.branches.len() {
                open.push(*entry);
                continue;
            }
            // Open in some branches: the bar runs through those, and on from the end. Many
            // branches times many calls would be many bars, so there is a most.
            if self.bars.len().saturating_add(still.len()) > MAX_BARS {
                let message = format!("These branches give more than {MAX_BARS} bars.");
                let id = format!("steps:{}", line.number);
                self.found.error(Code::S016, &id, line.span, message);
                break;
            }
            for branch in still {
                if let Some(&(start, stop, _)) = frame.branches.get(branch) {
                    self.bars.push(Bar {
                        who: entry.who,
                        from: if branch == 0 { entry.from } else { start },
                        to: stop,
                        level: 0,
                    });
                }
            }
            open.push(Open {
                from: at,
                answered: true,
                ..*entry
            });
        }
        // What was opened inside a branch and not answered there is dropped.
        self.open = open;
    }

    fn close(&mut self, place: usize, at: usize) {
        if place < self.open.len() {
            let open = self.open.remove(place);
            self.bars.push(Bar {
                who: open.who,
                from: open.from,
                to: at,
                level: 0,
            });
        }
    }

    fn message(&mut self, lines: &[Line], at: usize, line: &Line, arrow: &Arrow) {
        if arrow.closes {
            let marked = self
                .open
                .iter()
                .rposition(|o| o.marked && o.who == arrow.from);
            match marked {
                Some(place) => self.close(place, at),
                None => self.closes_nothing(lines, line, arrow),
            }
        }
        if arrow.opens {
            self.open.push(Open {
                key: at,
                who: arrow.to,
                caller: arrow.from,
                from: at,
                marked: true,
                answered: false,
            });
        }
        if arrow.opens || arrow.closes || arrow.from == arrow.to {
            return;
        }
        if arrow.reply {
            let call = self
                .open
                .iter()
                .rposition(|o| !o.marked && o.who == arrow.from && o.caller == arrow.to);
            if let Some(place) = call {
                self.close(place, at);
            }
        } else {
            self.open.push(Open {
                key: at,
                who: arrow.to,
                caller: arrow.from,
                from: at,
                marked: false,
                answered: false,
            });
        }
    }

    fn closes_nothing(&mut self, lines: &[Line], line: &Line, arrow: &Arrow) {
        let call = self
            .open
            .iter()
            .rev()
            .find(|o| !o.marked && o.who == arrow.from)
            .and_then(|o| lines.get(o.key));
        let repair = call.and_then(|call| match &call.what {
            What::Message(a) => Some(("Open the bar on the call", vec![(a.after, "+".to_owned())])),
            What::Open(..)
            | What::Unknown
            | What::Else(_)
            | What::End
            | What::Note(..)
            | What::Gap(_) => None,
        });
        let message = "`-` closes a bar, and the sender has none open: write `+` on the message \
                       that opens it, or take the `-` out."
            .to_owned();
        self.error(line.number, line.span, message, repair);
    }

    /// A `+` with no `-`: the fix closes it on the reply that answers it, or takes it out.
    fn never_closed(&mut self, lines: &[Line], open: Open, until: usize, place: &str) {
        let Some(line) = lines.get(open.key) else {
            return;
        };
        let reply = lines
            .iter()
            .take(until)
            .skip(open.key.saturating_add(1))
            .find_map(|l| match &l.what {
                What::Message(a)
                    if a.reply
                        && !a.opens
                        && !a.closes
                        && a.from == open.who
                        && a.to == open.caller =>
                {
                    Some(a.after)
                }
                What::Message(_)
                | What::Open(..)
                | What::Unknown
                | What::Else(_)
                | What::End
                | What::Note(..)
                | What::Gap(_) => None,
            });
        let repair = match (reply, &line.what) {
            (Some(after), _) => Some(("Close the bar on the reply", vec![(after, "-".to_owned())])),
            (None, What::Message(a)) => Some(("Take the + out", vec![(a.mark, String::new())])),
            (
                None,
                What::Open(..)
                | What::Unknown
                | What::Else(_)
                | What::End
                | What::Note(..)
                | What::Gap(_),
            ) => None,
        };
        let space = if place.is_empty() { "" } else { " " };
        let message = format!(
            "`+` opens a bar that no `-` closes{space}{place}: write `-` on the arrow that ends \
             it, or take the `+` out."
        );
        self.error(line.number, line.span, message, repair);
    }

    fn unended(&mut self, lines: &[Line]) {
        for frame in std::mem::take(&mut self.frames) {
            if frame.group.is_none() {
                continue;
            }
            let end = self.text.span(self.text.meant.len(), self.text.meant.len());
            let added = if self.text.meant.ends_with('\n') {
                "end\n"
            } else {
                "\nend"
            };
            let repair = Some(("Add the end", vec![(end, added.to_owned())]));
            let message = "This group is never ended: write `end` after its last step.".to_owned();
            self.error(frame.number, frame.line, message, repair);
        }
        // One closed in some branch of an `alt` and left open by the others is not never closed.
        let marked: Vec<Open> = self
            .open
            .iter()
            .filter(|o| o.marked && !o.answered)
            .copied()
            .collect();
        for open in marked {
            self.never_closed(lines, open, lines.len(), "");
        }
    }
}

type Repaired = (&'static str, Vec<(Span, String)>);

/// Each bar stands one level above the highest of its participant's still running where it
/// begins, so that the latest call is the one on top, whatever order they are answered in.
fn level(bars: &mut Vec<Bar>) {
    bars.sort_by_key(|b| (b.who, b.from, std::cmp::Reverse(b.to)));
    let mut placed: Vec<Bar> = Vec::with_capacity(bars.len());
    for bar in bars.iter() {
        let level = placed
            .iter()
            .filter(|p| p.who == bar.who && p.to > bar.from && p.from < bar.to)
            .map(|p| p.level.saturating_add(1))
            .max()
            .unwrap_or(0);
        placed.push(Bar { level, ..*bar });
    }
    *bars = placed;
}

/// The lines as steps, each with its id.
fn steps(names: &[&str], lines: Vec<Line>) -> Vec<Step> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    lines
        .into_iter()
        .filter_map(|line| {
            let kind = match line.what {
                What::Message(a) => StepKind::Message(Message {
                    from: a.from,
                    to: a.to,
                    reply: a.reply,
                    words: a.words,
                }),
                What::Open(group, words) => StepKind::Open { group, words },
                What::Else(words) => StepKind::Else { words },
                What::End => StepKind::End,
                What::Note(first, last, words) => StepKind::Note { first, last, words },
                What::Gap(words) => StepKind::Gap { words },
                What::Unknown => return None,
            };
            let id = id(&kind, names, &mut seen);
            Some(Step {
                id,
                span: line.span,
                kind,
            })
        })
        .collect()
}

/// A name from what the step says.
fn id(kind: &StepKind, names: &[&str], seen: &mut BTreeMap<String, usize>) -> String {
    let who = |place: usize| names.get(place).copied().unwrap_or_default();
    let (stem, words) = match kind {
        StepKind::Message(m) => (format!("{}>{}", who(m.from), who(m.to)), m.words.as_str()),
        StepKind::Open { group, words } => (group.word().to_owned(), words.as_str()),
        StepKind::Else { words } => ("else".to_owned(), words.as_str()),
        StepKind::End => ("end".to_owned(), ""),
        StepKind::Note { words, .. } => ("note".to_owned(), words.as_str()),
        StepKind::Gap { words } => ("gap".to_owned(), words.as_str()),
    };
    let slug = slug(words);
    let name = if slug.is_empty() {
        stem
    } else {
        format!("{stem}.{slug}")
    };
    let n = seen.entry(name.clone()).or_default();
    *n = n.saturating_add(1);
    if *n == 1 { name } else { format!("{name}~{n}") }
}

/// Words as part of a name: lower case, anything but letters and digits one hyphen, at most 32
/// characters.
fn slug(words: &str) -> String {
    let mut out = String::new();
    for c in words.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let short: String = out.chars().take(32).collect();
    short.trim_end_matches('-').to_owned()
}
