//! Span-tracked `edges = '''...'''` line grammar ([Surface v2 RFC], #425).
//!
//! Each non-empty, non-comment (`#`) line states one connection, chain, or fan-out:
//!
//! ```text
//! a -> b: "label" [route = "curve", style = "dashed", color = "orange", lane = "below"]
//! a -> b -> c
//! a -- b                                  # quiet headless structural tie
//! a <-> b: "sync"                         # bidirectional
//! a.slot ~> b: "excursion" [lane = "below"]
//! hub -> v1, v2, v3: "replicate" [join = "whisker"]
//! ```
//!

mod attrs;
mod scan;

use tympan_model::diag::Code;
use tympan_model::figure::EdgeDecl;
use tympan_model::figure::RouteStyle;
use tympan_model::head::HeadKind;
use tympan_model::id::Name;
use tympan_model::span::{Located, Span};

use self::attrs::EdgeAttrs;
use self::scan::{Endpoint, Op, split_attrs, split_chain, split_label, strip_comment};
use crate::inside::Text;
use crate::sink::{Sink, quote};

/// The block being read: where its findings are placed, and the edges so far.
struct Block<'a> {
    text: &'a Text,
    path: &'a str,
    /// The number of the next edge.
    next: usize,
    out: Vec<(usize, EdgeDecl)>,
}

/// One line of the block: its text, and the span of the whole statement.
struct Statement {
    span: Span,
    attrs: EdgeAttrs,
    label: Option<Located<String>>,
}

/// Parses a top-level or `[figure]` `edges = '''...'''` block into [`EdgeDecl`]s.
pub(crate) fn parse_edges_block(
    sink: &mut Sink,
    source: &str,
    whole: Span,
    path: &str,
    start_index: usize,
) -> Vec<(usize, EdgeDecl)> {
    let text = Text::of(source, whole);
    let mut block = Block {
        text: &text,
        path,
        next: start_index,
        out: Vec::new(),
    };
    let mut offset = 0usize;
    for raw_line in text.meant.split('\n') {
        let line_len = raw_line.len();
        let line_start = offset;
        offset = offset.saturating_add(line_len).saturating_add(1);
        let stripped = strip_comment(raw_line);
        let trimmed = stripped.trim();
        if trimmed.is_empty() {
            continue;
        }
        let trim_lead = stripped.len().saturating_sub(stripped.trim_start().len());
        block.statement(sink, trimmed, line_start.saturating_add(trim_lead));
    }
    block.out
}

impl Block<'_> {
    /// One statement, which starts at byte `stmt_start` of the block.
    fn statement(&mut self, sink: &mut Sink, trimmed: &str, stmt_start: usize) {
        let path = self.path;
        let stmt_end = stmt_start.saturating_add(trimmed.len());
        let stmt_span = self.text.span(stmt_start, stmt_end);

        // 1. Extract optional trailing `[key = value, ...]` attribute block.
        let (before_attrs, attrs_part) = split_attrs(trimmed, stmt_start);
        let mut attrs = EdgeAttrs::default();
        if let Some((attr_str, attr_offset)) = attrs_part {
            attrs::parse(sink, self.text, path, attr_str, attr_offset, &mut attrs);
        }

        // 2. Extract optional `: "label"` after endpoints (ignoring `:` inside quotes).
        let (expr_str, label_loc) = split_label(sink, self.text, path, before_attrs, stmt_start);

        // 3. Tokenize endpoint groups separated by operators (`<->`, `->`, `~>`, `--`).
        let parts = split_chain(expr_str, stmt_start);
        if parts.len() < 2 {
            sink.error(Code::S013, None, Some(path), stmt_span, || {
                format!(
                    "Expected an edge like `a -> b`, `a -- b`, `a <-> b` or `a ~> b`, found {}.",
                    quote(trimmed)
                )
            });
            return;
        }

        let statement = Statement {
            span: stmt_span,
            attrs,
            label: label_loc,
        };
        // Walk each hop `(lhs, op, rhs)` in the chain.
        for window in parts.windows(2) {
            let Some((lhs_str, lhs_off, Some(op))) = window.first() else {
                continue;
            };
            let Some((rhs_str, rhs_off, _)) = window.get(1) else {
                continue;
            };
            self.hop(
                sink,
                &statement,
                (lhs_str, *lhs_off),
                *op,
                (rhs_str, *rhs_off),
            );
        }
    }

    /// The edges from each source of one hop to each of its targets.
    fn hop(
        &mut self,
        sink: &mut Sink,
        statement: &Statement,
        (lhs_str, lhs_off): (&str, usize),
        op: Op,
        (rhs_str, rhs_off): (&str, usize),
    ) {
        let path = self.path;
        let stmt_span = statement.span;
        let lhs_list = scan::endpoints(sink, self.text, path, lhs_str, lhs_off);
        let rhs_list = scan::endpoints(sink, self.text, path, rhs_str, rhs_off);
        if lhs_list.is_empty() || rhs_list.is_empty() {
            return;
        }
        if lhs_list.len() > 1 && rhs_list.len() > 1 {
            sink.error(Code::S013, None, Some(path), stmt_span, || {
                "An edge line may list multiple sources or multiple targets, not both.".to_owned()
            });
            return;
        }
        let total_pairs = lhs_list.len().saturating_mul(rhs_list.len());
        let mut pair_idx = 0usize;
        for src in &lhs_list {
            for dst in &rhs_list {
                // Attach label on single-edge hops, or on the first leg of a whisker/fan.
                let labelled = total_pairs == 1 || pair_idx == 0;
                let decl = self.edge(statement, src, op, dst, labelled);
                self.out.push((self.next, decl));
                self.next = self.next.saturating_add(1);
                pair_idx = pair_idx.saturating_add(1);
            }
        }
    }

    /// One edge of a statement, with what its operator and attributes say.
    fn edge(
        &self,
        statement: &Statement,
        src: &Endpoint,
        op: Op,
        dst: &Endpoint,
        labelled: bool,
    ) -> EdgeDecl {
        let path = self.path;
        let stmt_span = statement.span;
        let attrs = &statement.attrs;
        let mut decl = EdgeDecl::new(stmt_span, src.box_name.clone(), dst.box_name.clone());
        decl.from_end.row.clone_from(&src.row);
        decl.to_end.row.clone_from(&dst.row);
        if labelled && let Some(lbl) = &statement.label {
            decl.labels.main = Some(lbl.clone());
        }
        match op {
            Op::Arrow => {}
            Op::Tie => {
                decl.to_end.head = Some(Located::new(None, stmt_span, path.to_owned()));
                decl.look.quiet = true;
            }
            Op::Bidi => {
                decl.from_end.head = Some(Located::new(
                    Some(HeadKind::Triangle),
                    stmt_span,
                    path.to_owned(),
                ));
            }
            Op::CurveDashed => {
                decl.routing.style =
                    Some(Located::new(RouteStyle::Curve, stmt_span, path.to_owned()));
                if !attrs.styled()
                    && let Some(dashed) = Name::new("dashed")
                {
                    decl.look.style = Some(Located::new(dashed, stmt_span, path.to_owned()));
                }
            }
        }
        attrs.apply(&mut decl);
        decl
    }
}
