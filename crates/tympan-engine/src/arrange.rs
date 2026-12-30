//! Stage-2 finalist verification and TOML writeback for `tympan arrange` ([arrange RFC], #42).
//!
//! Follows `spec/ArrangeSearch.tla`:
//! - Stage 1 (`tympan-arrange`) scores candidate grids deterministically and returns at most
//!   `max_finalists` distinct finalists.
//! - Stage 2 runs the full pipeline (without fix trials) on each finalist and selects the unique
//!   canonical minimum **sound** finalist by `(errors, blocking_warnings, warnings, crossings,
//!   canvas_area, rank)`.
//! - Never writes back an unsound grid (`NeverWritesUnsound`).

use std::collections::BTreeMap;

use tympan_arrange::{ArrangeOptions, BoxSize, GridPlacement, format_areas};
use tympan_kit::KitFiles;
use tympan_model::chart::DataFiles;
use tympan_model::diag::{
    ArrangedFinalist, ArrangedSummary, Code, Reading, Report, RunInfo, Severity,
};
use tympan_model::figure::UnarrangedFigure;
use tympan_model::id::Name;
use tympan_model::span::Span;

use crate::catalogue;
use crate::pipeline::{Options, VERSION, failure, run_with};

/// Options for [`arrange`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArrangeConfig<'a> {
    /// Check options used to evaluate each Stage-2 finalist (theme, width, scale, upscale).
    pub check: Options<'a>,
    /// Keep boxes already placed in existing `areas` pinned in their relative order (`--keep`).
    /// Pass `false` for `--all`.
    pub keep: bool,
    /// When `true`, include the rewritten TOML in `report.fixed_source` without modifying disk.
    pub dry_run: bool,
}

/// Output of [`arrange`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Arranged {
    /// Report of the winning finalist (or best unsound finalist if none passed), with `arranged`
    /// summary attached.
    pub report: Report,
    /// The rewritten TOML source text; `Some` ONLY when a sound finalist was found.
    pub source: Option<String>,
}

/// Runs 2-stage `tympan arrange` on `bytes`, returning the verified winning report and (only when
/// sound) the rewritten TOML source with `areas` written and `holds` removed.
#[tauten::pure]
#[must_use]
pub fn arrange(
    file_name: &str,
    bytes: &[u8],
    kit: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    config: &ArrangeConfig<'_>,
) -> Arranged {
    let unarranged = match tympan_source::parse_unarranged_with(file_name, bytes, data) {
        Ok(u) => u,
        Err(diagnostics) => {
            let report = Report::new(
                RunInfo {
                    tympan: VERSION.to_owned(),
                    figure: file_name.to_owned(),
                    kit: None,
                    canvas: None,
                },
                diagnostics,
                |code| catalogue::slug(code).to_owned(),
            );
            return Arranged {
                report,
                source: None,
            };
        }
    };
    let Ok(source_text) = std::str::from_utf8(bytes) else {
        return Arranged {
            report: failure(
                file_name,
                Code::S001,
                "The file is not valid UTF-8.".to_owned(),
            ),
            source: None,
        };
    };

    let sizes = estimate_box_sizes(&unarranged);
    let target_width = unarranged
        .parts
        .settings
        .target
        .as_ref()
        .and_then(|t| t.screen.as_ref())
        .map(|s| s.width_px.value);
    let stage1_opts = ArrangeOptions {
        keep: config.keep,
        max_finalists: 16,
        node_budget: 512,
    };
    let stage1 = tympan_arrange::search(&unarranged, &sizes, target_width, &stage1_opts);
    if stage1.finalists.is_empty() {
        return Arranged {
            report: failure(
                file_name,
                Code::S004,
                "No valid grid arrangement could be constructed for this figure.".to_owned(),
            ),
            source: None,
        };
    }

    let mut summaries = Vec::with_capacity(stage1.finalists.len());
    let mut best_sound: Option<(Stage2Key, Report, String, Vec<String>)> = None;
    let mut best_unsound: Option<(Stage2Key, Report)> = None;

    for (idx, candidate) in stage1.finalists.iter().enumerate() {
        let rank = idx.saturating_add(1);
        let (rewritten, written_paths) = rewrite_source(source_text, &unarranged, &candidate.grids);
        let outcome = run_with(file_name, rewritten.as_bytes(), kit, data, &config.check);
        let report = outcome.report;
        let counts = report.findings().counts;
        let blocking_warnings = report
            .findings()
            .diagnostics
            .iter()
            .filter(|d| d.severity() == Severity::Warning && d.blocks)
            .count();
        let crossings = match report.content.reading.as_ref() {
            Some(Reading::Diagram(d)) => d.crossings,
            _ => 0,
        };
        let canvas_area = report.run().canvas.map(|c| {
            let w = u64::try_from(c.width.0.max(0)).unwrap_or(0) / 1024;
            let h = u64::try_from(c.height.0.max(0)).unwrap_or(0) / 1024;
            w.saturating_mul(h)
        });
        let sound = report.sound();
        summaries.push(ArrangedFinalist {
            rank,
            sound,
            errors: counts.error,
            warnings: counts.warning,
            crossings,
            canvas_area,
        });
        let key = Stage2Key {
            errors: counts.error,
            blocking_warnings,
            zone_intrusions: candidate.score.non_neighbour / 4,
            warnings: counts.warning,
            crossings,
            canvas_area: canvas_area.unwrap_or(u64::MAX),
            rank,
        };
        if sound {
            if best_sound.as_ref().is_none_or(|(bk, ..)| key < *bk) {
                best_sound = Some((key, report, rewritten, written_paths));
            }
        } else if best_unsound.as_ref().is_none_or(|(bk, _)| key < *bk) {
            best_unsound = Some((key, report));
        }
    }

    let checked = summaries.len();
    if let Some((_, mut report, winning_text, written)) = best_sound {
        let fixed_source = config
            .dry_run
            .then(|| (winning_text != source_text).then(|| winning_text.clone()));
        report.edits.arranged = Some(ArrangedSummary {
            scored: stage1.scored,
            checked,
            written,
            finalists: summaries,
        });
        report.edits.fix.fixed_source = fixed_source;
        Arranged {
            report,
            source: Some(winning_text),
        }
    } else if let Some((_, mut report)) = best_unsound {
        report.edits.arranged = Some(ArrangedSummary {
            scored: stage1.scored,
            checked,
            written: Vec::new(),
            finalists: summaries,
        });
        report.edits.fix.fixed_source = config.dry_run.then_some(None);
        Arranged {
            report,
            source: None,
        }
    } else {
        Arranged {
            report: failure(
                file_name,
                Code::I001,
                "Stage 2 produced no finalist reports.".to_owned(),
            ),
            source: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Stage2Key {
    errors: usize,
    blocking_warnings: usize,
    zone_intrusions: usize,
    warnings: usize,
    crossings: usize,
    canvas_area: u64,
    rank: usize,
}

/// Estimates leaf box widths and heights in subunits from source metadata for Stage-1 target
/// width estimation.
fn estimate_box_sizes(unarranged: &UnarrangedFigure) -> BTreeMap<Name, BoxSize> {
    let mut out = BTreeMap::new();
    for decl in &unarranged.parts.boxes {
        let label_len = decl
            .label
            .value
            .lines()
            .map(str::len)
            .max()
            .unwrap_or(6)
            .min(24);
        let note_len = decl
            .note
            .as_ref()
            .and_then(|n| n.value.lines().map(str::len).max())
            .unwrap_or(0)
            .min(28);
        let slot_rows = decl.inside.slots.as_ref().map_or(0, |s| s.rows.len());
        let table_rows = decl.inside.table.as_ref().map_or(0, |t| t.rows().count());
        let chars = label_len.max(note_len).max(8);
        let default_w = i32::try_from(chars.saturating_mul(8).saturating_add(36))
            .unwrap_or(144)
            .clamp(84, 272)
            .saturating_mul(1024);
        let base_h = 48usize
            .saturating_add(if decl.note.is_some() { 20 } else { 0 })
            .saturating_add(slot_rows.saturating_mul(22))
            .saturating_add(table_rows.saturating_mul(22));
        let default_h = i32::try_from(base_h).unwrap_or(56).saturating_mul(1024);
        out.insert(
            decl.name.value.clone(),
            BoxSize {
                width: decl.geometry.width.as_ref().map_or(default_w, |w| w.value),
                height: decl.geometry.height.as_ref().map_or(default_h, |h| h.value),
            },
        );
    }
    out
}

/// Applies all arranged `areas` updates and removes replaced `holds` lines as one set of
/// non-overlapping byte-span splices.
fn rewrite_source(
    source: &str,
    unarranged: &UnarrangedFigure,
    grids: &[GridPlacement],
) -> (String, Vec<String>) {
    let mut splices: Vec<(usize, usize, String)> = Vec::new();
    let mut written_paths: Vec<String> = Vec::new();
    let mut prepend_figure_table: Option<String> = None;

    for placement in grids {
        let formatted = format_areas(&placement.areas);
        match &placement.owner {
            None => {
                written_paths.push("figure.areas".to_owned());
                if unarranged.has_figure_areas {
                    let sp = unarranged.parts.grid.areas.span;
                    splices.push((sp.start(), sp.end(), formatted));
                } else if unarranged.figure_span != Span::default() {
                    let at = line_end_after(source, unarranged.figure_span.start());
                    splices.push((at, at, format!("areas = {formatted}\n")));
                } else {
                    prepend_figure_table = Some(format!("[figure]\nareas = {formatted}\n\n"));
                }
            }
            Some(owner) => {
                written_paths.push(format!("box.{owner}.areas"));
                if let Some(decl) = unarranged
                    .parts
                    .boxes
                    .iter()
                    .find(|b| &b.name.value == owner)
                {
                    if let Some(container) = &decl.inside.container {
                        let sp = container.grid.areas.span;
                        splices.push((sp.start(), sp.end(), formatted));
                    } else if let Some(holds_sp) = decl.arranging.holds_span {
                        // Replace the whole `holds = [...]` line cleanly with `areas = ...`.
                        let (ls, le) = full_line_span(source, holds_sp);
                        splices.push((ls, le, format!("areas = {formatted}\n")));
                    } else {
                        let at = line_end_after(source, decl.name.span.start());
                        splices.push((at, at, format!("areas = {formatted}\n")));
                    }
                    // If a box had both existing `areas` and `holds`, remove the `holds` line.
                    if decl.inside.container.is_some()
                        && let Some(holds_sp) = decl.arranging.holds_span
                    {
                        let (ls, le) = full_line_span(source, holds_sp);
                        splices.push((ls, le, String::new()));
                    }
                }
            }
        }
    }

    // Apply splices from highest byte offset to lowest so earlier offsets stay exact.
    splices.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    let mut out = source.to_owned();
    let mut last_start = out.len();
    for (start, end, replacement) in splices {
        if start <= end
            && end <= last_start
            && out.is_char_boundary(start)
            && out.is_char_boundary(end)
        {
            out.replace_range(start..end, &replacement);
            last_start = start;
        }
    }
    if let Some(prefix) = prepend_figure_table {
        out.insert_str(0, &prefix);
    }
    (out, written_paths)
}

/// Byte offset immediately after the newline terminating the line containing `pos`.
fn line_end_after(source: &str, pos: usize) -> usize {
    let clamped = pos.min(source.len());
    match source.get(clamped..).and_then(|rest| rest.find('\n')) {
        Some(rel) => clamped.saturating_add(rel).saturating_add(1),
        None => source.len(),
    }
}

/// Byte span covering the full line(s) containing `span`, including trailing newline if any.
fn full_line_span(source: &str, span: Span) -> (usize, usize) {
    let start = span.start().min(source.len());
    let end = span.end().min(source.len());
    let line_start = source
        .get(..start)
        .and_then(|head| head.rfind('\n'))
        .map_or(0, |nl| nl.saturating_add(1));
    let line_end = match source.get(end..).and_then(|tail| tail.find('\n')) {
        Some(rel) => end.saturating_add(rel).saturating_add(1),
        None => source.len(),
    };
    (line_start, line_end)
}
