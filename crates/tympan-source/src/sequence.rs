//! A figure that is one sequence: `[sequence]`, the participants' `[box.<id>]` tables and the
//! lines of `steps` ([sequence RFC]).
//!
//! [sequence RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-sequence.md#source

mod balance;
mod lines;

use std::collections::{BTreeMap, BTreeSet};

use toml::Spanned;
use toml::de::{DeTable, DeValue};
use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{Body, BoxDecl, Figure, FigureParts};
use tympan_model::id::Name;
use tympan_model::sequence::Sequence;
use tympan_model::span::{Located, Span};

use crate::inside::{Repair, Spelling, Text};
use crate::read::{Node, Table, bad_name, entries, kind};
use crate::sink::{Sink, list, quote};
use crate::{boxes, structure};

/// The most participants of a sequence.
pub const MAX_PARTICIPANTS: usize = 32;
/// The most steps of a sequence.
pub const MAX_STEPS: usize = 400;
/// The most groups one inside another.
pub const MAX_NESTING: usize = 4;

/// The keys of a participant's table: those of a box that mean something on a lifeline.
const PARTICIPANT_KEYS: [&str; 6] = ["label", "note", "color", "shape", "symbol", "wrap"];

/// The findings and the repairs of one reading.
pub(crate) struct Found {
    pub(crate) sink: Sink,
    pub(crate) repairs: Vec<Repair>,
}

impl Found {
    /// A finding about a place in `steps`.
    fn error(&mut self, code: Code, id: &str, span: Span, message: String) {
        self.sink
            .error(code, Some(id), Some("sequence.steps"), span, || message);
    }
}

/// Reads a figure that has a `[sequence]` table.
pub(crate) fn figure(
    sink: Sink,
    parts: FigureParts,
    source: &str,
    root: &Spanned<DeTable<'_>>,
    node: Node<'_, '_>,
) -> Result<Figure, Vec<Diagnostic>> {
    let (found, built) = read(sink, parts, source, root, node);
    match built {
        Some(figure) if found.sink.is_empty() => Ok(figure),
        _ => {
            let mut sink = found.sink;
            if sink.is_empty() {
                let message = "The sequence was refused; this is a bug.".to_owned();
                sink.whole_file(Code::I001, message);
            }
            Err(sink.finish())
        }
    }
}

/// Reads the sequence, gathering every finding and repair, and the figure if it can be built.
pub(crate) fn read(
    sink: Sink,
    mut parts: FigureParts,
    source: &str,
    root: &Spanned<DeTable<'_>>,
    node: Node<'_, '_>,
) -> (Found, Option<Figure>) {
    let mut found = Found {
        sink,
        repairs: Vec::new(),
    };
    let whole = Table::new(root.get_ref(), String::new(), None, Span::default());
    whole.known_keys(
        &mut found.sink,
        &["figure", "sequence", "box", "colors"],
        |key, _| {
            matches!(key, "edge" | "chart" | "allow" | "key")
                .then(|| ": a sequence takes none; take this out.".to_owned())
        },
    );
    let top = entries(root.get_ref());
    let section = |key: &str| top.iter().find(|(k, _, _)| *k == key).map(|(_, _, n)| *n);
    parts.style.colors = structure::colors(&mut found.sink, section("colors"));
    structure::plain_figure(&mut found.sink, &mut parts, section("figure"));
    let Some(table) = node.value.as_table() else {
        found
            .sink
            .error(Code::S004, None, Some("sequence"), node.span, || {
                format!(
                    "sequence must be a table [sequence], not {}.",
                    kind(node.value)
                )
            });
        return (found, None);
    };
    let table = Table::new(table, "sequence".to_owned(), None, node.span);
    table.known_keys(&mut found.sink, &["lifelines", "steps"], |_, _| None);
    let names = lifelines(&mut found.sink, &table);
    let participants = participants(&mut found.sink, section("box"), &names);
    let (Some(names), Some(written)) = (
        names,
        table.require(&mut found.sink, "steps", "one step to a line"),
    ) else {
        return (found, None);
    };
    if written.text(&mut found.sink).is_none() {
        return (found, None);
    }
    let text = Text::of(source, written.node.span);
    let ids: Vec<&str> = names.iter().map(|n| n.value.as_str()).collect();
    let lines = lines::read(&mut found, source, &text, &ids, parts.settings.math);
    let (steps, bars) = balance::resolve(&mut found, &text, &ids, lines);
    let sequence = Sequence {
        participants,
        steps,
        bars,
    };
    (
        found,
        Figure::new(parts)
            .ok()
            .map(|f| f.with_body(Body::Sequence(Box::new(sequence)))),
    )
}

/// `lifelines`: the participants' names, left to right. `None` when there is no list to read.
fn lifelines(sink: &mut Sink, table: &Table<'_, '_>) -> Option<Vec<Located<Name>>> {
    let field = table.require(sink, "lifelines", "the participants, left to right")?;
    let elements = field.array(sink, "a list of names, left to right")?;
    if elements.is_empty() {
        field.error(sink, Code::S004, || {
            "`lifelines` is empty: name at least one participant.".to_owned()
        });
    }
    let mut seen = BTreeSet::new();
    let mut names = Vec::new();
    for element in &elements {
        let Some(name) = element.name(sink) else {
            continue;
        };
        if !seen.insert(name.value.clone()) {
            element.error(sink, Code::S011, || {
                format!(
                    "{} is in lifelines twice; keep one.",
                    quote(name.value.as_str())
                )
            });
            continue;
        }
        names.push(name);
    }
    if names.len() > MAX_PARTICIPANTS {
        let count = names.len();
        field.error(sink, Code::S016, || {
            format!("{count} participants; a sequence takes at most {MAX_PARTICIPANTS}.")
        });
        names.truncate(MAX_PARTICIPANTS);
    }
    Some(names)
}

/// A box for each name, from its `[box.<id>]` table or, with none, labelled by the name.
fn participants(
    sink: &mut Sink,
    node: Option<Node<'_, '_>>,
    names: &Option<Vec<Located<Name>>>,
) -> Vec<BoxDecl> {
    let mut declared = BTreeMap::new();
    if let Some(node) = node {
        match node.value.as_table() {
            Some(table) => {
                for (key, span, node) in entries(table) {
                    declared.insert(key, (span, node));
                }
            }
            None => sink.error(Code::S004, None, Some("box"), node.span, || {
                format!(
                    "box must be a table of [box.<id>] tables, not {}.",
                    kind(node.value)
                )
            }),
        }
    }
    let names = names.as_deref().unwrap_or_default();
    let boxes: Vec<BoxDecl> = names
        .iter()
        .map(|name| {
            let id = name.value.as_str();
            let path = format!("box.{id}");
            let label = Located::new(id.to_owned(), name.span, format!("{path}.label"));
            let plain = BoxDecl::new(name.clone(), label);
            match declared.remove(id) {
                Some((_, node)) => participant(sink, node, path, plain),
                None => plain,
            }
        })
        .collect();
    for (key, (span, _)) in declared {
        let path = format!("box.{key}");
        if Name::new(key).is_none() {
            sink.error(Code::S005, Some(key), Some(&path), span, || {
                bad_name(&path, key)
            });
        } else if !names.is_empty() {
            sink.error(Code::S010, Some(key), Some(&path), span, || {
                format!(
                    "{path} is declared and lifelines does not name {}; add it or remove the \
                     table.",
                    quote(key)
                )
            });
        }
    }
    boxes
}

fn participant(sink: &mut Sink, node: Node<'_, '_>, path: String, mut decl: BoxDecl) -> BoxDecl {
    let Some(table) = node.value.as_table() else {
        sink.error(Code::S004, None, Some(&path), node.span, || {
            format!("{path} must be a table, not {}.", kind(node.value))
        });
        return decl;
    };
    let id = decl.name.value.as_str().to_owned();
    let table = Table::new(table, path, Some(id), node.span);
    table.known_keys(sink, &PARTICIPANT_KEYS, |key, _: &DeValue<'_>| {
        Some(format!(
            ": a participant takes fewer keys than a box; take `{key}` out. Valid keys: {}.",
            list(PARTICIPANT_KEYS)
        ))
    });
    decl.name = Located::new(decl.name.value, node.span, table.path.clone());
    if let Some(label) = table.string(sink, "label") {
        decl.label = label;
    } else {
        decl.label = Located::new(
            decl.name.value.as_str().to_owned(),
            node.span,
            table.path.clone(),
        );
    }
    decl.note = table.string(sink, "note");
    decl.look.symbol = table.optional_name(sink, "symbol");
    decl.look.color = table.color_key(sink, "color");
    decl.wrap = table.boolean(sink, "wrap");
    boxes::shape(sink, &table, &mut decl, &std::collections::BTreeMap::new());
    if decl.asks_words()
        && let Some(field) = table.get("shape")
    {
        field.error(sink, Code::S013, || {
            "A participant stands over its lifeline as a box: `shape = \"text\"` is for the \
             boxes of a figure."
                .to_owned()
        });
    }
    decl
}

/// Builds the Mermaid `participant`/`actor` repair spelling for `lines::Reader`.
pub(super) fn participant_spelling(
    source: &str,
    names: &[&str],
    declared: &[(String, Option<String>, bool, Span)],
) -> Option<Spelling> {
    let &(_, _, _, first) = declared.first()?;
    let mut edits = Vec::new();
    let mut tables = String::new();
    let mut advice = Vec::new();
    let mut whole = declared.len() <= MAX_PARTICIPANTS;
    for (name, label, actor, span) in declared.iter().take(MAX_PARTICIPANTS) {
        let mut table = Vec::new();
        if let Some(label) = label {
            let quoted = label.replace('\\', "\\\\").replace('"', "\\\"");
            table.push(format!("label = \"{quoted}\""));
        }
        if *actor {
            table.push("shape = \"person\"".to_owned());
        }
        let headed = !table.is_empty() && source.contains(&format!("[box.{name}]"));
        whole &= names.contains(&name.as_str()) && !headed;
        if advice.is_empty() {
            let keys = if table.is_empty() {
                String::new()
            } else {
                format!(", and [box.{name}] with {}", table.join(" and "))
            };
            advice.push(format!(
                "Participants are named in lifelines: put \"{name}\" there{keys}, and delete \
                 this line."
            ));
        }
        if !table.is_empty() {
            tables.push_str(&format!("\n[box.{name}]\n{}\n", table.join("\n")));
        }
        edits.push((*span, String::new()));
    }
    if !tables.is_empty() {
        let end = source.len();
        let lead = if source.ends_with('\n') { "" } else { "\n" };
        edits.push((Span::new(end, end), format!("{lead}{tables}")));
    }
    Some(Spelling {
        count: declared.len(),
        first,
        advice: advice.concat(),
        title: "Name the participants in lifelines and [box] tables",
        edits: if whole { edits } else { Vec::new() },
        whole,
    })
}
