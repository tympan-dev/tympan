//! Collects every text a parsed [`Figure`] draws (plus `figure.alt`), with exact source spans
//! ([texts in the report RFC]).
//!
//! # Anti-drift invariant
//!
//! Every figure-model container and item AST type is destructured **without** `..` struct
//! wildcards or `_` catch-all enum arms. Adding any field or variant in `tympan-model` fails to
//! compile here until it is explicitly classified as either drawn text or non-text.
//!
//! [texts in the report RFC]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-30-texts-in-the-report.md

mod charts;

use tympan_model::diag::{Location, Report};
use tympan_model::figure::{
    BoxContentKind, BoxDecl, CalloutDecl, EdgeDecl, Figure, FigureParts, KeyCard, KeyDecl, SlotRow,
    SlotsCard, ZoneDecl,
};
use tympan_model::id::ItemRef;
use tympan_model::sequence::{Message, Sequence, Step, StepKind};
use tympan_model::span::{LineIndex, Located, Span};
use tympan_model::table::{Row, Table, TableLine};
use tympan_model::texts::{
    BoxTextRole, CalloutTextRole, EdgeTextRole, FigureTextRole, KeyTextRole, SequenceTextRole,
    SlotTextRole, TableTextRole, TextEntry, TextRole, ZoneTextRole,
};

/// Attaches collected texts to `report` when present.
pub(crate) fn attach(report: &mut Report, texts: Option<Vec<TextEntry>>) {
    if let Some(texts) = texts {
        report.texts = Some(texts);
    }
}

/// Collects every drawn text (and `figure.alt`) of a parsed `figure` in deterministic source order.
#[tauten::pure]
pub(crate) fn collect(figure: &Figure) -> Vec<TextEntry> {
    let FigureParts {
        file: _,
        lines,
        title,
        subtitle,
        alt,
        kit: _,
        theme: _,
        edge_color: _,
        grid: _,
        boxes,
        edges,
        zones,
        callouts,
        key,
        key_card,
        allows: _,
        warning_allows: _,
        target: _,
        math: _,
        colors: _,
        wrap: _,
        flow: _,
        imports: _,
        shapes: _,
        imports_digest: _,
    } = &**figure;

    let mut ctx = Collector {
        lines,
        out: Vec::new(),
    };
    ctx.push_opt(
        title.as_ref(),
        TextRole::Figure(FigureTextRole::Title),
        "figure",
    );
    ctx.push_opt(
        subtitle.as_ref(),
        TextRole::Figure(FigureTextRole::Subtitle),
        "figure",
    );
    ctx.push_opt(
        alt.as_ref(),
        TextRole::Figure(FigureTextRole::Alt),
        "figure",
    );

    for decl in boxes {
        collect_box(&mut ctx, decl);
    }
    for (idx, edge) in edges.iter().enumerate() {
        let subject = figure.report_id(&ItemRef::Edge(idx));
        collect_edge(&mut ctx, edge, &subject);
    }
    for zone in zones {
        collect_zone(&mut ctx, zone);
    }
    for callout in callouts {
        collect_callout(&mut ctx, callout);
    }
    collect_key_card(&mut ctx, key_card);
    for (idx, decl) in key.iter().enumerate() {
        collect_key(&mut ctx, idx, decl);
    }
    if let Some(sequence) = figure.sequence() {
        collect_sequence(&mut ctx, sequence);
    }
    if let Some(timeline) = figure.timeline() {
        charts::collect_timeline(&mut ctx, timeline);
    }
    for chart in figure.charts().all() {
        charts::collect_chart(&mut ctx, chart);
    }
    ctx.out
}

pub(super) struct Collector<'a> {
    lines: &'a LineIndex,
    out: Vec<TextEntry>,
}

impl Collector<'_> {
    pub(super) fn push(
        &mut self,
        text: &str,
        role: TextRole,
        subject: impl Into<String>,
        path: &str,
        span: Span,
        fallback: bool,
    ) {
        if text.is_empty() {
            return;
        }
        let loc = Location::new(self.lines, span);
        self.out.push(TextEntry {
            text: text.to_owned(),
            role,
            subject: subject.into(),
            path: path.to_owned(),
            line: loc.line(),
            column: loc.column(),
            span: loc.span(),
            fallback,
        });
    }

    pub(super) fn push_loc(
        &mut self,
        loc: &Located<String>,
        role: TextRole,
        subject: impl Into<String>,
    ) {
        self.push(&loc.value, role, subject, &loc.path, loc.span, false);
    }

    pub(super) fn push_opt(
        &mut self,
        loc: Option<&Located<String>>,
        role: TextRole,
        subject: impl Into<String>,
    ) {
        if let Some(loc) = loc {
            self.push_loc(loc, role, subject);
        }
    }
}

fn collect_box(ctx: &mut Collector<'_>, decl: &BoxDecl) {
    let BoxDecl {
        name,
        label,
        note,
        symbol: _,
        color: _,
        style: _,
        by_shape: _,
        border: _,
        role: _,
        surface: _,
        accent: _,
        heading_mode: _,
        footer,
        copies: _,
        kind,
        slots,
        custom_shape: _,
        text: _,
        container: _,
        table,
        width: _,
        height: _,
        min_width: _,
        min_height: _,
        align: _,
        align_with: _,
        offset: _,
        reveal: _,
        wrap: _,
        rank: _,
        holds: _,
        holds_span: _,
        is_chart,
        is_key,
    } = decl;

    if *is_chart || *is_key {
        return;
    }
    let box_id = name.value.as_str();
    let fallback = label.span == name.span;
    if !(fallback && matches!(kind, BoxContentKind::Ellipsis)) {
        let path = if !fallback {
            label.path.as_str()
        } else if name.path.starts_with("box.") {
            name.path.as_str()
        } else {
            "sequence.lifelines"
        };
        ctx.push(
            &label.value,
            TextRole::Box(BoxTextRole::Label),
            box_id,
            path,
            label.span,
            fallback,
        );
    }
    ctx.push_opt(note.as_ref(), TextRole::Box(BoxTextRole::Note), box_id);
    ctx.push_opt(footer.as_ref(), TextRole::Box(BoxTextRole::Footer), box_id);
    if let Some(slots) = slots {
        collect_slots(ctx, box_id, slots);
    }
    if let Some(table) = table {
        collect_table(ctx, box_id, table);
    }
}

fn collect_slots(ctx: &mut Collector<'_>, box_id: &str, slots: &SlotsCard) {
    let SlotsCard { span: _, rows } = slots;
    for (idx, row) in rows.iter().enumerate() {
        match &row.value {
            SlotRow::Item {
                id,
                label,
                meta,
                color: _,
                surface: _,
            } => {
                let subject = id.as_deref().map_or_else(
                    || format!("{box_id}.slot[{idx}]"),
                    |s| format!("{box_id}.{s}"),
                );
                ctx.push_loc(label, TextRole::Slot(SlotTextRole::Label), subject.as_str());
                if let Some(meta) = meta
                    && !meta.value.trim().is_empty()
                {
                    ctx.push_loc(meta, TextRole::Slot(SlotTextRole::Meta), subject);
                }
            }
            SlotRow::Ellipsis(text) if text.value.trim() != "…" => {
                ctx.push_loc(
                    text,
                    TextRole::Slot(SlotTextRole::Ellipsis),
                    format!("{box_id}.slot[{idx}]"),
                );
            }
            SlotRow::Ellipsis(_) | SlotRow::Divider => {}
        }
    }
}

fn collect_table(ctx: &mut Collector<'_>, box_id: &str, table: &Table) {
    let Table { lines } = table;
    for line in lines {
        match line {
            TableLine::Row(Row {
                name,
                kind,
                primary: _,
                unique: _,
                refers: _,
            }) => {
                let subject = format!("{box_id}.{}", name.value);
                ctx.push_loc(name, TextRole::Table(TableTextRole::Row), subject.as_str());
                ctx.push_loc(kind, TextRole::Table(TableTextRole::Type), subject);
            }
            TableLine::Rest(words) => {
                let trimmed = words.value.trim();
                if trimmed != "…" && trimmed != "..." {
                    ctx.push_loc(
                        words,
                        TextRole::Table(TableTextRole::Ellipsis),
                        format!("{box_id}.\"...\""),
                    );
                }
            }
        }
    }
}

fn collect_edge(ctx: &mut Collector<'_>, edge: &EdgeDecl, subject: &str) {
    let EdgeDecl {
        span: _,
        id: _,
        from: _,
        to: _,
        from_row: _,
        to_row: _,
        by_row: _,
        label,
        from_label,
        to_label,
        color: _,
        style: _,
        text: _,
        from_port: _,
        to_port: _,
        from_head: _,
        to_head: _,
        lane: _,
        trunk: _,
        via: _,
        label_at: _,
        label_offset: _,
        reveal: _,
        wrap: _,
        route: _,
        join: _,
        quiet: _,
    } = edge;
    ctx.push_opt(label.as_ref(), TextRole::Edge(EdgeTextRole::Label), subject);
    ctx.push_opt(
        from_label.as_ref(),
        TextRole::Edge(EdgeTextRole::FromLabel),
        subject,
    );
    ctx.push_opt(
        to_label.as_ref(),
        TextRole::Edge(EdgeTextRole::ToLabel),
        subject,
    );
}

fn collect_zone(ctx: &mut Collector<'_>, zone: &ZoneDecl) {
    let ZoneDecl {
        name,
        over: _,
        shape: _,
        surface: _,
        color: _,
        border: _,
        label,
        note,
        heading: _,
        heading_mode: _,
        footer,
        reveal: _,
    } = zone;
    let subject = format!("zone.{}", name.value);
    if let Some(l) = label.as_ref().filter(|l| !l.value.trim().is_empty()) {
        ctx.push_loc(l, TextRole::Zone(ZoneTextRole::Label), subject.as_str());
    }
    if let Some(n) = note.as_ref().filter(|n| !n.value.trim().is_empty()) {
        ctx.push_loc(n, TextRole::Zone(ZoneTextRole::Note), subject.as_str());
    }
    if let Some(f) = footer.as_ref().filter(|f| !f.value.trim().is_empty()) {
        ctx.push_loc(f, TextRole::Zone(ZoneTextRole::Footer), subject);
    }
}

fn collect_callout(ctx: &mut Collector<'_>, callout: &CalloutDecl) {
    let CalloutDecl {
        name,
        to: _,
        side: _,
        label,
        note,
        color: _,
        gap: _,
        leader: _,
        reveal: _,
    } = callout;
    let subject = format!("callout.{}", name.value);
    ctx.push_loc(
        label,
        TextRole::Callout(CalloutTextRole::Label),
        subject.as_str(),
    );
    ctx.push_opt(
        note.as_ref(),
        TextRole::Callout(CalloutTextRole::Note),
        subject,
    );
}

fn collect_key_card(ctx: &mut Collector<'_>, card: &KeyCard) {
    let KeyCard {
        title,
        surface: _,
        columns: _,
        in_grid: _,
    } = card;
    ctx.push_opt(title.as_ref(), TextRole::Key(KeyTextRole::Title), "key");
}

fn collect_key(ctx: &mut Collector<'_>, idx: usize, decl: &KeyDecl) {
    let KeyDecl {
        span: _,
        label,
        color: _,
        style: _,
        border: _,
        shape: _,
        role: _,
        surface: _,
    } = decl;
    ctx.push_loc(
        label,
        TextRole::Key(KeyTextRole::Label),
        format!("key[{idx}]"),
    );
}

fn collect_sequence(ctx: &mut Collector<'_>, sequence: &Sequence) {
    let Sequence {
        participants,
        steps,
        bars: _,
    } = sequence;
    for decl in participants {
        collect_box(ctx, decl);
    }
    for Step {
        id,
        span,
        words_span,
        kind,
    } in steps
    {
        let (role, words) = match kind {
            StepKind::Message(Message {
                from: _,
                to: _,
                reply: _,
                words,
            }) => (
                TextRole::Sequence(SequenceTextRole::Message),
                words.as_str(),
            ),
            StepKind::Open { group: _, words } | StepKind::Else { words } => {
                (TextRole::Sequence(SequenceTextRole::Group), words.as_str())
            }
            StepKind::Note {
                first: _,
                last: _,
                words,
            } => (TextRole::Sequence(SequenceTextRole::Note), words.as_str()),
            StepKind::Gap { words } => (TextRole::Sequence(SequenceTextRole::Gap), words.as_str()),
            StepKind::End => continue,
        };
        ctx.push(
            words,
            role,
            id.as_str(),
            "sequence.steps",
            words_span.unwrap_or(*span),
            false,
        );
    }
}
