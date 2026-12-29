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
//! Every emitted [`EdgeDecl`] carries exact byte spans into the TOML source via [`inside::Text`].

use std::num::NonZeroUsize;

use tympan_model::diag::Code;
use tympan_model::figure::{EdgeDecl, JoinStyle, Lane, Port, RouteStyle, Side};
use tympan_model::head::HeadKind;
use tympan_model::id::Name;
use tympan_model::span::{Located, Span};

use crate::edges::{parse_lane, parse_port};
use crate::inside::Text;
use crate::sink::{Sink, quote};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Arrow,
    Tie,
    Bidi,
    CurveDashed,
}

struct Endpoint {
    box_name: Located<Name>,
    row: Option<Located<String>>,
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
    let mut out = Vec::new();
    let mut edge_num = start_index;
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
        let stmt_start = line_start.saturating_add(trim_lead);
        let stmt_end = stmt_start.saturating_add(trimmed.len());
        let stmt_span = text.span(stmt_start, stmt_end);

        // 1. Extract optional trailing `[key = value, ...]` attribute block.
        let (before_attrs, attrs_part) = split_attrs(trimmed, stmt_start);
        let mut attrs = EdgeAttrs::default();
        if let Some((attr_str, attr_offset)) = attrs_part {
            parse_attrs(sink, &text, path, attr_str, attr_offset, &mut attrs);
        }

        // 2. Extract optional `: "label"` after endpoints (ignoring `:` inside quotes).
        let (expr_str, label_loc) = split_label(sink, &text, path, before_attrs, stmt_start);

        // 3. Tokenize endpoint groups separated by operators (`<->`, `->`, `~>`, `--`).
        let parts = split_chain(expr_str, stmt_start);
        if parts.len() < 2 {
            sink.error(Code::S013, None, Some(path), stmt_span, || {
                format!(
                    "Expected an edge like `a -> b`, `a -- b`, `a <-> b` or `a ~> b`, found {}.",
                    quote(trimmed)
                )
            });
            continue;
        }

        // Walk each hop `(lhs, op, rhs)` in the chain.
        for window in parts.windows(2) {
            let Some((lhs_str, lhs_off, Some(op))) = window.first() else {
                continue;
            };
            let Some((rhs_str, rhs_off, _)) = window.get(1) else {
                continue;
            };
            let lhs_list = parse_endpoint_list(sink, &text, path, lhs_str, *lhs_off);
            let rhs_list = parse_endpoint_list(sink, &text, path, rhs_str, *rhs_off);
            if lhs_list.is_empty() || rhs_list.is_empty() {
                continue;
            }
            if lhs_list.len() > 1 && rhs_list.len() > 1 {
                sink.error(Code::S013, None, Some(path), stmt_span, || {
                    "An edge line may list multiple sources or multiple targets, not both."
                        .to_owned()
                });
                continue;
            }
            let total_pairs = lhs_list.len().saturating_mul(rhs_list.len());
            let mut pair_idx = 0usize;
            for src in &lhs_list {
                for dst in &rhs_list {
                    let mut decl =
                        EdgeDecl::new(stmt_span, src.box_name.clone(), dst.box_name.clone());
                    decl.from_row.clone_from(&src.row);
                    decl.to_row.clone_from(&dst.row);
                    // Attach label on single-edge hops, or on the first leg of a whisker/fan.
                    if (total_pairs == 1 || pair_idx == 0)
                        && let Some(lbl) = &label_loc
                    {
                        decl.label = Some(lbl.clone());
                    }
                    match op {
                        Op::Arrow => {}
                        Op::Tie => {
                            decl.to_head = Some(Located::new(None, stmt_span, path.to_owned()));
                            decl.quiet = true;
                        }
                        Op::Bidi => {
                            decl.from_head = Some(Located::new(
                                Some(HeadKind::Triangle),
                                stmt_span,
                                path.to_owned(),
                            ));
                        }
                        Op::CurveDashed => {
                            decl.route =
                                Some(Located::new(RouteStyle::Curve, stmt_span, path.to_owned()));
                            if attrs.style.is_none()
                                && let Some(dashed) = Name::new("dashed")
                            {
                                decl.style = Some(Located::new(dashed, stmt_span, path.to_owned()));
                            }
                        }
                    }
                    apply_attrs(&attrs, &mut decl);
                    out.push((edge_num, decl));
                    edge_num = edge_num.saturating_add(1);
                    pair_idx = pair_idx.saturating_add(1);
                }
            }
        }
    }
    out
}

#[derive(Default)]
struct EdgeAttrs {
    id: Option<Located<Name>>,
    color: Option<Located<Name>>,
    style: Option<Located<Name>>,
    lane: Option<Located<Lane>>,
    trunk: Option<Located<Name>>,
    from_port: Option<Located<Port>>,
    to_port: Option<Located<Port>>,
    from_head: Option<Located<Option<HeadKind>>>,
    to_head: Option<Located<Option<HeadKind>>>,
    from_label: Option<Located<String>>,
    to_label: Option<Located<String>>,
    route: Option<Located<RouteStyle>>,
    join: Option<Located<JoinStyle>>,
    quiet: Option<bool>,
    bow: Option<Located<Side>>,
    label_at: Option<Located<NonZeroUsize>>,
    reveal: Option<Located<u8>>,
    wrap: Option<Located<bool>>,
}

fn apply_attrs(attrs: &EdgeAttrs, decl: &mut EdgeDecl) {
    if let Some(v) = &attrs.id {
        decl.id = Some(v.clone());
    }
    if let Some(v) = &attrs.color {
        decl.color = Some(v.clone());
    }
    if let Some(v) = &attrs.style {
        decl.style = Some(v.clone());
    }
    if let Some(v) = &attrs.lane {
        decl.lane = Some(v.clone());
    }
    if let Some(v) = &attrs.trunk {
        decl.trunk = Some(v.clone());
    }
    if let Some(v) = &attrs.from_port {
        decl.from_port = Some(v.clone());
    }
    if let Some(v) = &attrs.to_port {
        decl.to_port = Some(v.clone());
    }
    if let Some(v) = &attrs.from_head {
        decl.from_head = Some(v.clone());
    }
    if let Some(v) = &attrs.to_head {
        decl.to_head = Some(v.clone());
    }
    if let Some(v) = &attrs.from_label {
        decl.from_label = Some(v.clone());
    }
    if let Some(v) = &attrs.to_label {
        decl.to_label = Some(v.clone());
    }
    if let Some(v) = &attrs.route {
        decl.route = Some(v.clone());
    }
    if let Some(v) = &attrs.join {
        decl.join = Some(v.clone());
    }
    if let Some(q) = attrs.quiet {
        decl.quiet = q;
    }
    if let Some(b) = &attrs.bow
        && decl.from_port.is_none()
        && decl.to_port.is_none()
    {
        let side_str = match b.value {
            Side::N => "n",
            Side::E => "e",
            Side::S => "s",
            Side::W => "w",
        };
        if let Some(port) = parse_port(side_str) {
            decl.from_port = Some(Located::new(port, b.span, b.path.clone()));
            decl.to_port = Some(Located::new(port, b.span, b.path.clone()));
        }
    }
    if let Some(v) = &attrs.label_at {
        decl.label_at = Some(v.clone());
    }
    if let Some(v) = &attrs.reveal {
        decl.reveal = Some(v.clone());
    }
    if let Some(v) = &attrs.wrap {
        decl.wrap = Some(v.clone());
    }
}

fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && in_quotes {
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == '#' && !in_quotes {
            return &line[..i];
        }
    }
    line
}

fn split_attrs(stmt: &str, base: usize) -> (&str, Option<(&str, usize)>) {
    let trimmed = stmt.trim_end();
    if !trimmed.ends_with(']') {
        return (trimmed, None);
    }
    let mut in_quotes = false;
    let mut escaped = false;
    let mut open_pos = None;
    for (i, ch) in trimmed.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && in_quotes {
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == '[' && !in_quotes {
            open_pos = Some(i);
        }
    }
    let Some(open) = open_pos else {
        return (trimmed, None);
    };
    let inner = &trimmed[open + 1..trimmed.len() - 1];
    // Distinguish trailing `[key = val, ...]` attributes from `[box_a, box_b]` endpoint lists.
    if !inner.contains('=') {
        return (trimmed, None);
    }
    let before = trimmed[..open].trim_end();
    (before, Some((inner, base.saturating_add(open + 1))))
}

fn split_label<'a>(
    sink: &mut Sink,
    text: &Text,
    path: &str,
    stmt: &'a str,
    base: usize,
) -> (&'a str, Option<Located<String>>) {
    let mut in_quotes = false;
    let mut escaped = false;
    let mut colon = None;
    for (i, ch) in stmt.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && in_quotes {
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == ':' && !in_quotes {
            colon = Some(i);
            break;
        }
    }
    let Some(pos) = colon else {
        return (stmt, None);
    };
    let before = stmt[..pos].trim_end();
    let raw_after = &stmt[pos + 1..];
    let lead = raw_after.len().saturating_sub(raw_after.trim_start().len());
    let after = raw_after.trim();
    let l_start = base.saturating_add(pos + 1).saturating_add(lead);
    let l_span = text.span(l_start, l_start.saturating_add(after.len()));
    let value = if let Some(inner) = unquote(after) {
        inner
    } else if after.starts_with('"') {
        sink.error(Code::S013, None, Some(path), l_span, || {
            "Unterminated quoted edge label.".to_owned()
        });
        return (before, None);
    } else {
        after.to_owned()
    };
    (before, Some(Located::new(value, l_span, path.to_owned())))
}

fn unquote(s: &str) -> Option<String> {
    let inner = s.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => return None,
            }
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

fn split_chain(expr: &str, base: usize) -> Vec<(&str, usize, Option<Op>)> {
    let mut out = Vec::new();
    let bytes = expr.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let rest = &expr[i..];
        let matched = if rest.starts_with("<->") {
            Some((Op::Bidi, 3))
        } else if rest.starts_with("->") {
            Some((Op::Arrow, 2))
        } else if rest.starts_with("~>") {
            Some((Op::CurveDashed, 2))
        } else if rest.starts_with("--")
            && (i == 0 || bytes[i - 1].is_ascii_whitespace())
            && bytes.get(i + 2).is_none_or(u8::is_ascii_whitespace)
        {
            Some((Op::Tie, 2))
        } else {
            None
        };
        if let Some((op, len)) = matched {
            out.push((&expr[start..i], base.saturating_add(start), Some(op)));
            i = i.saturating_add(len);
            start = i;
        } else {
            i = i.saturating_add(1);
        }
    }
    if start < expr.len() || !out.is_empty() {
        out.push((&expr[start..], base.saturating_add(start), None));
    }
    out
}

fn parse_endpoint_list(
    sink: &mut Sink,
    text: &Text,
    path: &str,
    raw: &str,
    base: usize,
) -> Vec<Endpoint> {
    let lead_ws = raw.len().saturating_sub(raw.trim_start().len());
    let trimmed_raw = raw.trim();
    let (inner, inner_base) = if let Some(s) = trimmed_raw
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
    {
        (s, base.saturating_add(lead_ws).saturating_add(1))
    } else {
        (trimmed_raw, base.saturating_add(lead_ws))
    };
    let mut out = Vec::new();
    let mut pos = 0usize;
    for part in inner.split(',') {
        let part_len = part.len();
        let lead = part.len().saturating_sub(part.trim_start().len());
        let trimmed = part.trim();
        let start = inner_base.saturating_add(pos).saturating_add(lead);
        let span = text.span(start, start.saturating_add(trimmed.len()));
        pos = pos.saturating_add(part_len).saturating_add(1);
        if trimmed.is_empty() {
            continue;
        }
        let (box_str, row_str) = match trimmed.split_once('.') {
            Some((b, r)) => (b, Some(r)),
            None => (trimmed, None),
        };
        let Some(box_name) = Name::new(box_str) else {
            sink.error(Code::S005, Some(box_str), Some(path), span, || {
                format!("Invalid box id {} in edge line.", quote(box_str))
            });
            continue;
        };
        let box_span = text.span(start, start.saturating_add(box_str.len()));
        let row = row_str.map(|r| {
            let r_start = start.saturating_add(box_str.len()).saturating_add(1);
            let r_span = text.span(r_start, r_start.saturating_add(r.len()));
            Located::new(r.to_owned(), r_span, path.to_owned())
        });
        out.push(Endpoint {
            box_name: Located::new(box_name, box_span, path.to_owned()),
            row,
        });
    }
    out
}

fn parse_attrs(
    sink: &mut Sink,
    text: &Text,
    path: &str,
    raw: &str,
    base: usize,
    attrs: &mut EdgeAttrs,
) {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut in_quotes = false;
    let mut escaped = false;
    for (i, ch) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && in_quotes {
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == ',' && !in_quotes {
            parts.push((&raw[start..i], base.saturating_add(start)));
            start = i.saturating_add(1);
        }
    }
    if start < raw.len() {
        parts.push((&raw[start..], base.saturating_add(start)));
    }

    for (entry, entry_base) in parts {
        let lead = entry.len().saturating_sub(entry.trim_start().len());
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        let span = text.span(
            entry_base.saturating_add(lead),
            entry_base
                .saturating_add(lead)
                .saturating_add(trimmed.len()),
        );
        let Some((k_raw, v_raw)) = trimmed.split_once('=') else {
            sink.error(Code::S013, None, Some(path), span, || {
                format!(
                    "Expected `key = value` in edge attributes, found {}.",
                    quote(trimmed)
                )
            });
            continue;
        };
        let key = k_raw.trim();
        let val_trimmed = v_raw.trim();
        let val_str = unquote(val_trimmed).unwrap_or_else(|| val_trimmed.to_owned());
        let p = format!("{path}.{key}");
        match key {
            "id" => match Name::new(&val_str) {
                Some(n) => attrs.id = Some(Located::new(n, span, p)),
                None => sink.error(Code::S005, None, Some(&p), span, || {
                    format!("Invalid edge id {}.", quote(&val_str))
                }),
            },
            "color" => match Name::new(&val_str) {
                Some(n) => attrs.color = Some(Located::new(n, span, p)),
                None => sink.error(Code::S005, None, Some(&p), span, || {
                    format!("Invalid colour name {}.", quote(&val_str))
                }),
            },
            "style" => match Name::new(&val_str) {
                Some(n) => attrs.style = Some(Located::new(n, span, p)),
                None => sink.error(Code::S005, None, Some(&p), span, || {
                    format!("Invalid edge style {}.", quote(&val_str))
                }),
            },
            "trunk" => match Name::new(&val_str) {
                Some(n) => attrs.trunk = Some(Located::new(n, span, p)),
                None => sink.error(Code::S005, None, Some(&p), span, || {
                    format!("Invalid trunk name {}.", quote(&val_str))
                }),
            },
            "lane" => match parse_lane(&val_str) {
                Some(l) => attrs.lane = Some(Located::new(l, span, p)),
                None => sink.error(Code::S014, None, Some(&p), span, || {
                    format!("Invalid lane {}.", quote(&val_str))
                }),
            },
            "from_port" => match parse_port(&val_str) {
                Some(pt) => attrs.from_port = Some(Located::new(pt, span, p)),
                None => sink.error(Code::S014, None, Some(&p), span, || {
                    format!("Invalid from_port {}.", quote(&val_str))
                }),
            },
            "to_port" => match parse_port(&val_str) {
                Some(pt) => attrs.to_port = Some(Located::new(pt, span, p)),
                None => sink.error(Code::S014, None, Some(&p), span, || {
                    format!("Invalid to_port {}.", quote(&val_str))
                }),
            },
            "from_head" => match parse_head(&val_str) {
                Some(h) => attrs.from_head = Some(Located::new(h, span, p)),
                None => sink.error(Code::S013, None, Some(&p), span, || {
                    format!("Invalid from_head {}.", quote(&val_str))
                }),
            },
            "to_head" => match parse_head(&val_str) {
                Some(h) => attrs.to_head = Some(Located::new(h, span, p)),
                None => sink.error(Code::S013, None, Some(&p), span, || {
                    format!("Invalid to_head {}.", quote(&val_str))
                }),
            },
            "from_label" => attrs.from_label = Some(Located::new(val_str, span, p)),
            "to_label" => attrs.to_label = Some(Located::new(val_str, span, p)),
            "route" => match val_str.as_str() {
                "ortho" => attrs.route = Some(Located::new(RouteStyle::Ortho, span, p)),
                "curve" => attrs.route = Some(Located::new(RouteStyle::Curve, span, p)),
                "direct" => attrs.route = Some(Located::new(RouteStyle::Direct, span, p)),
                _ => sink.error(Code::S013, None, Some(&p), span, || {
                    format!(
                        "Invalid route {}: write \"ortho\", \"curve\" or \"direct\".",
                        quote(&val_str)
                    )
                }),
            },
            "join" => match val_str.as_str() {
                "separate" => attrs.join = Some(Located::new(JoinStyle::Separate, span, p)),
                "trunk" => attrs.join = Some(Located::new(JoinStyle::Trunk, span, p)),
                "whisker" => attrs.join = Some(Located::new(JoinStyle::Whisker, span, p)),
                _ => sink.error(Code::S013, None, Some(&p), span, || {
                    format!(
                        "Invalid join {}: write \"separate\", \"trunk\" or \"whisker\".",
                        quote(&val_str)
                    )
                }),
            },
            "quiet" => match val_str.as_str() {
                "true" => attrs.quiet = Some(true),
                "false" => attrs.quiet = Some(false),
                _ => sink.error(Code::S013, None, Some(&p), span, || {
                    format!("Invalid quiet {}: write true or false.", quote(&val_str))
                }),
            },
            "bow" => match val_str.as_str() {
                "n" => attrs.bow = Some(Located::new(Side::N, span, p)),
                "e" => attrs.bow = Some(Located::new(Side::E, span, p)),
                "s" => attrs.bow = Some(Located::new(Side::S, span, p)),
                "w" => attrs.bow = Some(Located::new(Side::W, span, p)),
                _ => sink.error(Code::S013, None, Some(&p), span, || {
                    format!(
                        "Invalid bow {}: write \"n\", \"e\", \"s\" or \"w\".",
                        quote(&val_str)
                    )
                }),
            },
            "label_at" => match val_str.parse::<NonZeroUsize>() {
                Ok(n) => attrs.label_at = Some(Located::new(n, span, p)),
                Err(_) => sink.error(Code::S013, None, Some(&p), span, || {
                    format!(
                        "Invalid label_at {}: write a positive integer.",
                        quote(&val_str)
                    )
                }),
            },
            "reveal" => match val_str.parse::<u8>().ok().filter(|&n| n >= 1) {
                Some(n) => attrs.reveal = Some(Located::new(n, span, p)),
                None => sink.error(Code::S013, None, Some(&p), span, || {
                    format!(
                        "Invalid reveal {}: write a positive integer.",
                        quote(&val_str)
                    )
                }),
            },
            "wrap" => match val_str.as_str() {
                "true" => attrs.wrap = Some(Located::new(true, span, p)),
                "false" => attrs.wrap = Some(Located::new(false, span, p)),
                _ => sink.error(Code::S004, None, Some(&p), span, || {
                    format!("Invalid wrap {}: write true or false.", quote(&val_str))
                }),
            },
            _ => sink.error(Code::S003, None, Some(&p), span, || {
                format!("Unknown edge attribute {}.", quote(key))
            }),
        }
    }
}

fn parse_head(text: &str) -> Option<Option<HeadKind>> {
    if text == "none" {
        return Some(None);
    }
    HeadKind::from_name(text).map(Some)
}
